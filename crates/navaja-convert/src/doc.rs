use crate::data::{
    ConvertFileResult, TextBatch, decode_html_entities, ensure_local, escape_html,
    parse_html_table, parse_markdown_table, read_text, resolve_output_path, strip_bom,
    write_markdown_table,
};
use navaja_core::ext_of;
use std::{
    fs,
    io::{self, Write},
    path::Path,
    time::Instant,
};

pub const DOC_TARGETS: &[&str] = &["html", "md", "txt"];

fn render_inline_md(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut i = 0;

    while i < n {
        // Inline code: `...`
        if chars[i] == '`' {
            if let Some(end) = (i + 1..n).find(|&j| chars[j] == '`') {
                let code: String = chars[i + 1..end].iter().collect();
                out.push_str("<code>");
                out.push_str(&escape_html(&code));
                out.push_str("</code>");
                i = end + 1;
                continue;
            }
        }
        // Link: [label](url)
        if chars[i] == '['
            && let Some(mid) = (i + 1..n).find(|&j| chars[j] == ']')
            && mid + 1 < n
            && chars[mid + 1] == '('
            && let Some(end) = (mid + 2..n).find(|&j| chars[j] == ')')
        {
            let label: String = chars[i + 1..mid].iter().collect();
            let href: String = chars[mid + 2..end].iter().collect();
            let safe_href = href.trim();
            if !safe_href.to_ascii_lowercase().starts_with("javascript:") {
                out.push_str("<a href=\"");
                out.push_str(&escape_html(safe_href));
                out.push_str("\">");
                out.push_str(&render_inline_md(&label));
                out.push_str("</a>");
                i = end + 1;
                continue;
            }
        }
        // Bold: **...** or __...__
        if i + 1 < n
            && ((chars[i] == '*' && chars[i + 1] == '*')
                || (chars[i] == '_' && chars[i + 1] == '_'))
        {
            let marker = chars[i];
            if let Some(end) =
                (i + 2..n.saturating_sub(1)).find(|&j| chars[j] == marker && chars[j + 1] == marker)
            {
                let inner: String = chars[i + 2..end].iter().collect();
                out.push_str("<strong>");
                out.push_str(&render_inline_md(&inner));
                out.push_str("</strong>");
                i = end + 2;
                continue;
            }
        }
        // Italic: *...* or _..._
        if chars[i] == '*' || chars[i] == '_' {
            let marker = chars[i];
            if let Some(end) = (i + 1..n).find(|&j| chars[j] == marker)
                && end > i + 1
            {
                let inner: String = chars[i + 1..end].iter().collect();
                out.push_str("<em>");
                out.push_str(&render_inline_md(&inner));
                out.push_str("</em>");
                i = end + 1;
                continue;
            }
        }
        let mut buf = [0u8; 4];
        out.push_str(&escape_html(chars[i].encode_utf8(&mut buf)));
        i += 1;
    }
    out
}

/// Convierte Markdown a un documento HTML5 monocromo estilizado en Rust puro.
pub fn markdown_to_html(md: &str, title: &str) -> String {
    let clean = strip_bom(md);
    let lines: Vec<&str> = clean.lines().collect();
    let mut body = String::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Bloque de código cercado ```
        if let Some(rest) = trimmed.strip_prefix("```") {
            let lang = rest.trim();
            i += 1;
            let mut code = String::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code.push_str(lines[i]);
                code.push('\n');
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            if lang.is_empty() {
                body.push_str("<pre><code>");
            } else {
                body.push_str("<pre><code class=\"language-");
                body.push_str(&escape_html(lang));
                body.push_str("\">");
            }
            body.push_str(&escape_html(&code));
            body.push_str("</code></pre>\n");
            continue;
        }

        // Regla horizontal
        if trimmed.len() >= 3
            && (trimmed.chars().all(|c| c == '-' || c == ' ') && trimmed.contains("---")
                || trimmed.chars().all(|c| c == '*' || c == ' ') && trimmed.contains("***")
                || trimmed.chars().all(|c| c == '_' || c == ' ') && trimmed.contains("___"))
        {
            body.push_str("<hr>\n");
            i += 1;
            continue;
        }

        // Encabezados ATX (# .. ######)
        let hashes = trimmed.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && trimmed.chars().nth(hashes) == Some(' ') {
            let text = trimmed[hashes..].trim().trim_end_matches('#').trim();
            body.push_str(&format!(
                "<h{hashes}>{}</h{hashes}>\n",
                render_inline_md(text)
            ));
            i += 1;
            continue;
        }

        // Citas (> ...)
        if trimmed.starts_with('>') {
            let mut quote_lines = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('>') {
                let q = lines[i].trim().trim_start_matches('>').trim();
                quote_lines.push(render_inline_md(q));
                i += 1;
            }
            body.push_str("<blockquote><p>");
            body.push_str(&quote_lines.join("<br>"));
            body.push_str("</p></blockquote>\n");
            continue;
        }

        // Tabla GFM
        if trimmed.contains('|')
            && i + 1 < lines.len()
            && lines[i + 1].trim().contains('|')
            && lines[i + 1].trim().contains("---")
        {
            let mut tbl_lines = Vec::new();
            while i < lines.len() && lines[i].trim().contains('|') {
                tbl_lines.push(lines[i]);
                i += 1;
            }
            if let Ok(tbl) = parse_markdown_table(&tbl_lines.join("\n")) {
                body.push_str("<table><thead><tr>");
                for h in &tbl.headers {
                    body.push_str("<th>");
                    body.push_str(&render_inline_md(h));
                    body.push_str("</th>");
                }
                body.push_str("</tr></thead><tbody>");
                for row in &tbl.rows {
                    body.push_str("<tr>");
                    for cell in row {
                        body.push_str("<td>");
                        body.push_str(&render_inline_md(cell));
                        body.push_str("</td>");
                    }
                    body.push_str("</tr>");
                }
                body.push_str("</tbody></table>\n");
                continue;
            }
        }

        // Lista no ordenada
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
            body.push_str("<ul>\n");
            while i < lines.len() {
                let lt = lines[i].trim();
                if let Some(item) = lt
                    .strip_prefix("- ")
                    .or_else(|| lt.strip_prefix("* "))
                    .or_else(|| lt.strip_prefix("+ "))
                {
                    body.push_str("<li>");
                    body.push_str(&render_inline_md(item));
                    body.push_str("</li>\n");
                    i += 1;
                } else {
                    break;
                }
            }
            body.push_str("</ul>\n");
            continue;
        }

        // Lista ordenada
        let is_ol = |s: &str| {
            let digits = s.chars().take_while(|c| c.is_ascii_digit()).count();
            digits > 0 && s[digits..].starts_with(". ")
        };
        if is_ol(trimmed) {
            body.push_str("<ol>\n");
            while i < lines.len() && is_ol(lines[i].trim()) {
                let lt = lines[i].trim();
                let dot = lt.find(". ").unwrap();
                body.push_str("<li>");
                body.push_str(&render_inline_md(&lt[dot + 2..]));
                body.push_str("</li>\n");
                i += 1;
            }
            body.push_str("</ol>\n");
            continue;
        }

        // Párrafo
        let mut para = Vec::new();
        while i < lines.len() {
            let lt = lines[i].trim();
            if lt.is_empty()
                || lt.starts_with('#')
                || lt.starts_with("```")
                || lt.starts_with('>')
                || lt.starts_with("- ")
                || lt.starts_with("* ")
                || lt.starts_with("+ ")
                || is_ol(lt)
            {
                break;
            }
            para.push(render_inline_md(lt));
            i += 1;
        }
        body.push_str("<p>");
        body.push_str(&para.join(" "));
        body.push_str("</p>\n");
    }

    format!(
        "<!DOCTYPE html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>{}</title>\n<style>\n:root{{color-scheme:light}}body{{max-width:740px;margin:40px auto;padding:0 20px;background:#fff;color:#111;font:16px/1.6 system-ui,-apple-system,Segoe UI,sans-serif}}h1,h2,h3,h4,h5,h6{{line-height:1.25;margin:1.4em 0 .5em;font-weight:600}}h1{{font-size:1.85em;border-bottom:1px solid #e4e4e7;padding-bottom:.25em}}h2{{font-size:1.4em}}code{{font:13.5px/1.4 ui-monospace,Consolas,monospace;background:#f4f4f5;padding:2px 5px;border-radius:3px}}pre{{background:#f4f4f5;border:1px solid #e4e4e7;padding:12px 14px;border-radius:4px;overflow-x:auto}}pre code{{background:none;padding:0}}blockquote{{margin:1em 0;padding:4px 14px;border-left:3px solid #18181b;color:#3f3f46}}hr{{border:0;border-top:1px solid #d4d4d8;margin:1.6em 0}}table{{border-collapse:collapse;width:100%;margin:1em 0}}th,td{{border:1px solid #d4d4d8;padding:6px 10px;text-align:left}}th{{background:#f4f4f5}}a{{color:#111;text-decoration:underline;text-underline-offset:2px}}\n</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        escape_html(title)
    )
}

fn strip_tag_block(html: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(html.len());
    let mut pos = 0;
    while pos < html.len() {
        let low = html[pos..].to_ascii_lowercase();
        let Some(start_rel) = low.find(&open) else {
            out.push_str(&html[pos..]);
            break;
        };
        out.push_str(&html[pos..pos + start_rel]);
        let after_start = pos + start_rel + open.len();
        let low_after = html[after_start..].to_ascii_lowercase();
        if let Some(end_rel) = low_after.find(&close) {
            pos = after_start + end_rel + close.len();
        } else {
            break;
        }
    }
    out
}

fn strip_html_comments(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut pos = 0;
    while pos < html.len() {
        if let Some(start) = html[pos..].find("<!--") {
            out.push_str(&html[pos..pos + start]);
            if let Some(end) = html[pos + start + 4..].find("-->") {
                pos = pos + start + 4 + end + 3;
            } else {
                break;
            }
        } else {
            out.push_str(&html[pos..]);
            break;
        }
    }
    out
}

fn extract_attr(tag_content: &str, attr: &str) -> Option<String> {
    let low = tag_content.to_ascii_lowercase();
    let needle = format!("{attr}=");
    let pos = low.find(&needle)?;
    let rest = tag_content[pos + needle.len()..].trim_start();
    if let Some(q) = rest.chars().next().filter(|&c| c == '"' || c == '\'') {
        let inner = &rest[1..];
        let end = inner.find(q)?;
        Some(decode_html_entities(&inner[..end]))
    } else {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        Some(decode_html_entities(&rest[..end]))
    }
}

fn collapse_blank_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut blank_run = 0usize;
    for line in s.lines() {
        let trimmed = line.trim_end();
        if trimmed.trim().is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(trimmed);
            out.push('\n');
        }
    }
    out.trim().to_owned() + "\n"
}

/// Convierte HTML a Markdown limpio en Rust puro.
pub fn html_to_markdown(html: &str) -> String {
    let cleaned = strip_html_comments(strip_bom(html));
    let cleaned = strip_tag_block(&cleaned, "script");
    let cleaned = strip_tag_block(&cleaned, "style");
    let cleaned = strip_tag_block(&cleaned, "head");

    let mut out = String::with_capacity(cleaned.len());
    let mut pos = 0;
    let mut in_pre = false;
    let mut link_href: Option<String> = None;

    while pos < cleaned.len() {
        // Convertir tablas enteras con el parser tabular
        if cleaned[pos..].to_ascii_lowercase().starts_with("<table")
            && let Some(end_rel) = cleaned[pos..].to_ascii_lowercase().find("</table>")
        {
            let slice = &cleaned[pos..pos + end_rel + 8];
            if let Ok(tbl) = parse_html_table(slice) {
                out.push_str("\n\n");
                out.push_str(&write_markdown_table(&tbl));
                out.push('\n');
                pos += end_rel + 8;
                continue;
            }
        }

        if cleaned.as_bytes()[pos] == b'<'
            && let Some(gt_rel) = cleaned[pos..].find('>')
        {
            let raw_tag = cleaned[pos + 1..pos + gt_rel].trim();
            let is_close = raw_tag.starts_with('/');
            let name = raw_tag
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();

            match (is_close, name.as_str()) {
                (false, "h1") => out.push_str("\n\n# "),
                (false, "h2") => out.push_str("\n\n## "),
                (false, "h3") => out.push_str("\n\n### "),
                (false, "h4") => out.push_str("\n\n#### "),
                (false, "h5") => out.push_str("\n\n##### "),
                (false, "h6") => out.push_str("\n\n###### "),
                (true, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") => out.push_str("\n\n"),
                (false, "p" | "div") => out.push_str("\n\n"),
                (true, "p" | "div") => out.push_str("\n\n"),
                (false, "br") => out.push('\n'),
                (false, "hr") => out.push_str("\n\n---\n\n"),
                (false, "strong" | "b") => out.push_str("**"),
                (true, "strong" | "b") => out.push_str("**"),
                (false, "em" | "i") => out.push('*'),
                (true, "em" | "i") => out.push('*'),
                (false, "pre") => {
                    in_pre = true;
                    out.push_str("\n\n```\n");
                }
                (true, "pre") => {
                    in_pre = false;
                    out.push_str("\n```\n\n");
                }
                (false, "code") if !in_pre => out.push('`'),
                (true, "code") if !in_pre => out.push('`'),
                (false, "blockquote") => out.push_str("\n\n> "),
                (true, "blockquote") => out.push_str("\n\n"),
                (false, "li") => out.push_str("\n- "),
                (true, "ul" | "ol") => out.push_str("\n\n"),
                (false, "a") => {
                    link_href = extract_attr(raw_tag, "href");
                    if link_href.is_some() {
                        out.push('[');
                    }
                }
                (true, "a") => {
                    if let Some(href) = link_href.take() {
                        out.push_str("](");
                        out.push_str(&href);
                        out.push(')');
                    }
                }
                _ => {}
            }
            pos += gt_rel + 1;
            continue;
        }

        let next_lt = cleaned[pos..]
            .find('<')
            .map(|r| pos + r)
            .unwrap_or(cleaned.len());
        let text = decode_html_entities(&cleaned[pos..next_lt]);
        if in_pre {
            out.push_str(&text);
        } else {
            let mut prev_ws = out.ends_with([' ', '\n', '\t']);
            for ch in text.chars() {
                if ch.is_whitespace() {
                    if !prev_ws {
                        out.push(' ');
                        prev_ws = true;
                    }
                } else {
                    out.push(ch);
                    prev_ws = false;
                }
            }
        }
        pos = next_lt;
    }

    collapse_blank_lines(&out)
}

/// Convierte HTML a texto plano limpio en Rust puro.
pub fn html_to_text(html: &str) -> String {
    let cleaned = strip_html_comments(strip_bom(html));
    let cleaned = strip_tag_block(&cleaned, "script");
    let cleaned = strip_tag_block(&cleaned, "style");
    let cleaned = strip_tag_block(&cleaned, "head");

    let mut out = String::with_capacity(cleaned.len());
    let mut pos = 0;
    let mut in_pre = false;
    while pos < cleaned.len() {
        if cleaned.as_bytes()[pos] == b'<'
            && let Some(gt_rel) = cleaned[pos..].find('>')
        {
            let raw_tag = cleaned[pos + 1..pos + gt_rel].trim();
            let is_close = raw_tag.starts_with('/');
            let name = raw_tag
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            match (is_close, name.as_str()) {
                (false, "pre") => {
                    in_pre = true;
                    out.push('\n');
                }
                (true, "pre") => {
                    in_pre = false;
                    out.push('\n');
                }
                (false, "br") => out.push('\n'),
                (false, "li") => out.push_str("\n- "),
                (true, "td" | "th") => out.push('\t'),
                (
                    false | true,
                    "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "tr" | "blockquote"
                    | "hr",
                ) => {
                    out.push('\n');
                }
                _ => {}
            }
            pos += gt_rel + 1;
            continue;
        }
        let next_lt = cleaned[pos..]
            .find('<')
            .map(|r| pos + r)
            .unwrap_or(cleaned.len());
        let text = decode_html_entities(&cleaned[pos..next_lt]);
        if in_pre {
            out.push_str(&text);
        } else {
            let mut prev_ws = out.ends_with([' ', '\n', '\t']);
            for ch in text.chars() {
                if ch.is_whitespace() {
                    if !prev_ws {
                        out.push(' ');
                        prev_ws = true;
                    }
                } else {
                    out.push(ch);
                    prev_ws = false;
                }
            }
        }
        pos = next_lt;
    }
    collapse_blank_lines(&out)
}

pub fn markdown_to_text(md: &str) -> String {
    let html = markdown_to_html(md, "");
    html_to_text(&html)
}

pub fn convert_doc_file(
    input: &Path,
    target_fmt: &str,
    output: Option<&Path>,
    overwrite: bool,
) -> io::Result<ConvertFileResult> {
    TextBatch::new(&[input.to_path_buf()], overwrite).convert_doc(input, target_fmt, output)
}

impl TextBatch {
    pub fn convert_doc(
        &mut self,
        input: &Path,
        target_fmt: &str,
        output: Option<&Path>,
    ) -> io::Result<ConvertFileResult> {
        ensure_local(input)?;
        let start = Instant::now();
        let target = target_fmt
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        let norm_target = match target.as_str() {
            "html" | "htm" => "html",
            "md" | "markdown" => "md",
            "txt" | "text" => "txt",
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("Formato de documento no soportado «{other}». Usa: html, md o txt."),
                ));
            }
        };

        let input_bytes = fs::metadata(input)?.len();
        let raw = read_text(input)?;
        let src_ext = ext_of(input);
        let title = input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Documento".to_owned());

        let converted = match (src_ext.as_str(), norm_target) {
            ("md" | "markdown", "html") => markdown_to_html(&raw, &title),
            ("md" | "markdown", "txt") => markdown_to_text(&raw),
            ("md" | "markdown", "md") => strip_bom(&raw).to_owned(),
            ("html" | "htm", "md") => html_to_markdown(&raw),
            ("html" | "htm", "txt") => html_to_text(&raw),
            ("html" | "htm", "html") => strip_bom(&raw).to_owned(),
            (_, "html") => markdown_to_html(&raw, &title),
            (_, "md") => strip_bom(&raw).to_owned(),
            (_, "txt") => strip_bom(&raw).to_owned(),
            _ => unreachable!(),
        };

        let path = resolve_output_path(input, norm_target, output)?;
        let (out_path, output_bytes) =
            self.write_atomic(&path, |f| f.write_all(converted.as_bytes()))?;
        Ok(ConvertFileResult {
            input: input.to_path_buf(),
            output: out_path,
            input_bytes,
            output_bytes,
            target: norm_target.to_owned(),
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_html_text_conversions() {
        let md =
            "# Título con ñ\n\nPárrafo con **negrita**, *cursiva* y `código`.\n\n- Uno\n- Dos\n";
        let html = markdown_to_html(md, "Prueba");
        assert!(html.contains("<h1>Título con ñ</h1>"));
        assert!(html.contains("<strong>negrita</strong>"));
        assert!(html.contains("<em>cursiva</em>"));
        assert!(html.contains("<code>código</code>"));
        assert!(html.contains("<li>Uno</li>"));

        let back_md = html_to_markdown(&html);
        assert!(back_md.contains("# Título con ñ"));
        assert!(back_md.contains("**negrita**"));
        assert!(back_md.contains("- Uno"));

        let txt = html_to_text(&html);
        assert!(txt.contains("Título con ñ"));
        assert!(txt.contains("negrita"));
        assert!(!txt.contains("<h1>"));
    }
}
