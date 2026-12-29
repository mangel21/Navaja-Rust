use calamine::{Reader, open_workbook_auto};
use navaja_core::{BatchOutputs, ext_of, persist_unique};
use navaja_fs::is_cloud_only;
use rust_xlsxwriter::{Format, Workbook, XlsxError};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::Instant,
};
use tempfile::NamedTempFile;

pub const DATA_TARGETS: &[&str] = &["csv", "json", "tsv", "md", "html", "xlsx"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableData {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TableSummary {
    pub rows: usize,
    pub columns: usize,
    pub headers: Vec<String>,
    pub delimiter: Option<char>,
    pub preview: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConvertFileResult {
    pub input: PathBuf,
    pub output: PathBuf,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub target: String,
    pub elapsed_ms: u64,
}

pub(crate) fn strip_bom(s: &str) -> &str {
    s.strip_prefix('\u{FEFF}').unwrap_or(s)
}

pub(crate) fn ensure_local(path: &Path) -> io::Result<()> {
    if is_cloud_only(path) {
        return Err(io::Error::other(
            "Archivo solo en la nube (OneDrive CLOUD_ONLY): conversión omitida.",
        ));
    }
    Ok(())
}

pub(crate) fn resolve_output_path(
    input: &Path,
    target_ext: &str,
    output: Option<&Path>,
) -> io::Result<PathBuf> {
    let raw_target = match output {
        Some(out) if out.is_dir() => {
            let stem = input
                .file_stem()
                .ok_or_else(|| io::Error::other("Falta el nombre del archivo de entrada."))?;
            let mut name = stem.to_os_string();
            name.push(".");
            name.push(target_ext);
            out.join(name)
        }
        Some(out) => out.to_path_buf(),
        None => {
            let stem = input
                .file_stem()
                .ok_or_else(|| io::Error::other("Falta el nombre del archivo de entrada."))?;
            let mut name = stem.to_os_string();
            name.push(".");
            name.push(target_ext);
            input.with_file_name(name)
        }
    };

    if let Some(parent) = raw_target.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    Ok(raw_target)
}

/// El lote protege todos los originales y los resultados ya escritos. Si una entrada
/// no está disponible, conservamos el resto del trabajo, sin reemplazar archivos.
pub struct TextBatch {
    replacements: Option<BatchOutputs>,
}

impl TextBatch {
    pub fn new(inputs: &[PathBuf], overwrite: bool) -> Self {
        let replacements = if overwrite && !inputs.iter().any(|p| is_cloud_only(p)) {
            BatchOutputs::new(inputs).ok()
        } else {
            None
        };
        Self { replacements }
    }

    pub(crate) fn write_atomic(
        &mut self,
        path: &Path,
        write: impl FnOnce(&mut fs::File) -> io::Result<()>,
    ) -> io::Result<(PathBuf, u64)> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut tmp = NamedTempFile::new_in(parent)?;
        write(tmp.as_file_mut())?;
        tmp.as_file_mut().flush()?;
        let size = tmp.as_file().metadata()?.len();
        let saved = if let Some(outputs) = &mut self.replacements {
            let slot = outputs.reserve(path, true)?;
            tmp.persist(slot.path()).map_err(|e| e.error)?;
            slot.commit()
        } else {
            persist_unique(tmp, path)?
        };
        Ok((saved, size))
    }
}

/// Leer texto de Excel sin sustituir silenciosamente pares UTF-16 dañados.
pub(crate) fn read_text(path: &Path) -> io::Result<String> {
    decode_text(path, fs::read(path)?)
}

fn decode_text(path: &Path, raw: Vec<u8>) -> io::Result<String> {
    use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
    if let Some((encoding, skip)) = Encoding::for_bom(&raw) {
        let text = encoding
            .decode_without_bom_handling_and_without_replacement(&raw[skip..])
            .filter(|s| !s.contains('\0'))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Texto {} incompleto, dañado o con caracteres nulos.",
                        encoding.name()
                    ),
                )
            })?;
        return Ok(text.into_owned());
    }
    match String::from_utf8(raw) {
        Ok(s) => Ok(s),
        Err(e) if matches!(ext_of(path).as_str(), "csv" | "tsv") => Ok(WINDOWS_1252
            .decode_without_bom_handling(e.as_bytes())
            .0
            .into_owned()),
        Err(_) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "Texto {} no válido. Usa UTF-8 o UTF-16 con BOM.",
                UTF_8.name()
            ),
        )),
    }
}

/// Una vista previa puede terminar a mitad de carácter. Nunca cargar el resto del
/// archivo para completar el fragmento ni tratar un corte de UTF-8 como Windows-1252.
pub fn decode_preview(path: &Path, mut raw: Vec<u8>, truncated: bool) -> Option<String> {
    if truncated {
        if raw.starts_with(&[0xff, 0xfe]) || raw.starts_with(&[0xfe, 0xff]) {
            raw.truncate(raw.len() & !1);
            let pair = [raw[raw.len() - 2], raw[raw.len() - 1]];
            let unit = if raw[0] == 0xff {
                u16::from_le_bytes(pair)
            } else {
                u16::from_be_bytes(pair)
            };
            if (0xd800..=0xdbff).contains(&unit) {
                raw.truncate(raw.len() - 2);
            }
        } else if let Err(e) = std::str::from_utf8(&raw)
            && e.error_len().is_none()
        {
            raw.truncate(e.valid_up_to());
        }
    }
    decode_text(path, raw).ok().filter(|s| !s.contains('\0'))
}

/// Autodetecta el delimitador tabular entre `,`, `;` y `\t` ignorando texto entrecomillado.
pub fn detect_delimiter(text: &str) -> char {
    let clean = strip_bom(text);
    let candidates = [',', ';', '\t'];
    let mut sample_lines = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = clean.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                cur.push(chars.next().unwrap());
            } else {
                in_quotes = !in_quotes;
                cur.push(c);
            }
        } else if (c == '\n' || c == '\r') && !in_quotes {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if !cur.trim().is_empty() {
                sample_lines.push(std::mem::take(&mut cur));
                if sample_lines.len() >= 12 {
                    break;
                }
            } else {
                cur.clear();
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.trim().is_empty() && sample_lines.len() < 12 {
        sample_lines.push(cur);
    }
    if sample_lines.is_empty() {
        return ',';
    }

    let count_unquoted = |line: &str, delim: char| -> usize {
        let mut q = false;
        let mut cnt = 0usize;
        let mut it = line.chars().peekable();
        while let Some(ch) = it.next() {
            if ch == '"' {
                if q && it.peek() == Some(&'"') {
                    it.next();
                } else {
                    q = !q;
                }
            } else if !q && ch == delim {
                cnt += 1;
            }
        }
        cnt
    };

    let mut best = ',';
    let mut best_score = 0i64;
    for delim in candidates {
        let counts: Vec<usize> = sample_lines
            .iter()
            .map(|l| count_unquoted(l, delim))
            .collect();
        let total: usize = counts.iter().sum();
        if total == 0 {
            continue;
        }
        let first = counts[0];
        let consistent = counts.iter().filter(|&&c| c == first && c > 0).count();
        let score = (consistent as i64 * 1000) + total as i64;
        if score > best_score {
            best_score = score;
            best = delim;
        }
    }
    best
}

/// Parser RFC-4180 completo con soporte de UTF-8 BOM, comillas escapadas `""` y campos multilínea.
pub fn parse_delimited(text: &str, delimiter: char) -> TableData {
    let clean = strip_bom(text);
    let mut raw_rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut chars = clean.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && !field_started {
            in_quotes = true;
            field_started = true;
        } else if c == delimiter {
            row.push(std::mem::take(&mut field));
            field_started = false;
        } else if c == '\r' || c == '\n' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if field_started || !row.is_empty() {
                row.push(std::mem::take(&mut field));
                raw_rows.push(std::mem::take(&mut row));
                field_started = false;
            }
        } else {
            field.push(c);
            field_started = true;
        }
    }
    if field_started || !row.is_empty() {
        row.push(field);
        raw_rows.push(row);
    }

    rows_to_table(raw_rows)
}

fn rows_to_table(mut raw_rows: Vec<Vec<String>>) -> TableData {
    if raw_rows.is_empty() {
        return TableData {
            headers: Vec::new(),
            rows: Vec::new(),
        };
    }
    let mut headers = raw_rows.remove(0);
    let max_cols = raw_rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(headers.len());
    while headers.len() < max_cols {
        headers.push(format!("col_{}", headers.len() + 1));
    }
    for (idx, h) in headers.iter_mut().enumerate() {
        if h.trim().is_empty() {
            *h = format!("col_{}", idx + 1);
        }
    }
    for r in &mut raw_rows {
        r.resize(max_cols, String::new());
    }
    TableData {
        headers,
        rows: raw_rows,
    }
}

pub fn write_delimited(table: &TableData, delimiter: char) -> String {
    let mut out = String::new();
    let escape = |s: &str, out: &mut String| {
        let needs_quote = s.contains(delimiter)
            || s.contains('"')
            || s.contains('\n')
            || s.contains('\r')
            || s.starts_with(' ')
            || s.ends_with(' ');
        if needs_quote {
            out.push('"');
            for ch in s.chars() {
                if ch == '"' {
                    out.push_str("\"\"");
                } else {
                    out.push(ch);
                }
            }
            out.push('"');
        } else {
            out.push_str(s);
        }
    };

    let write_row = |cols: &[String], out: &mut String| {
        for (i, col) in cols.iter().enumerate() {
            if i > 0 {
                out.push(delimiter);
            }
            escape(col, out);
        }
        out.push('\n');
    };

    if !table.headers.is_empty() {
        write_row(&table.headers, &mut out);
    }
    for row in &table.rows {
        write_row(row, &mut out);
    }
    out
}

fn json_val_to_cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

pub fn parse_json_table(text: &str) -> io::Result<TableData> {
    let clean = strip_bom(text).trim();
    if clean.is_empty() {
        return Ok(TableData {
            headers: Vec::new(),
            rows: Vec::new(),
        });
    }
    let val: Value = serde_json::from_str(clean)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("JSON inválido: {e}")))?;

    json_table(val)
}

fn parse_jsonl_table(text: &str) -> io::Result<TableData> {
    let mut rows = Vec::new();
    for (n, line) in strip_bom(text).lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let row: Value = serde_json::from_str(line).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("JSONL no válido en la línea {}: {e}", n + 1),
            )
        })?;
        if !row.is_object() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Se esperaba un objeto JSON en la línea {}.", n + 1),
            ));
        }
        rows.push(row);
    }
    let table = json_table(Value::Array(rows))?;
    if table.headers.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "El JSONL no tiene campos.",
        ));
    }
    Ok(table)
}

fn json_table(val: Value) -> io::Result<TableData> {
    match val {
        Value::Array(items) => {
            if items.is_empty() {
                return Ok(TableData {
                    headers: Vec::new(),
                    rows: Vec::new(),
                });
            }
            if items.iter().all(Value::is_object) {
                let mut headers = Vec::new();
                let mut seen = HashSet::new();
                for item in &items {
                    if let Value::Object(map) = item {
                        for k in map.keys() {
                            if seen.insert(k.clone()) {
                                headers.push(k.clone());
                            }
                        }
                    }
                }
                let mut rows = Vec::with_capacity(items.len());
                for item in &items {
                    if let Value::Object(map) = item {
                        let row = headers
                            .iter()
                            .map(|h| map.get(h).map(json_val_to_cell).unwrap_or_default())
                            .collect();
                        rows.push(row);
                    }
                }
                Ok(TableData { headers, rows })
            } else if items.iter().all(Value::is_array) {
                let raw: Vec<Vec<String>> = items
                    .into_iter()
                    .map(|row| match row {
                        Value::Array(cols) => cols.iter().map(json_val_to_cell).collect(),
                        _ => Vec::new(),
                    })
                    .collect();
                Ok(rows_to_table(raw))
            } else {
                let rows = items.iter().map(|v| vec![json_val_to_cell(v)]).collect();
                Ok(TableData {
                    headers: vec!["valor".to_owned()],
                    rows,
                })
            }
        }
        Value::Object(map) => {
            let headers: Vec<String> = map.keys().cloned().collect();
            let row: Vec<String> = headers
                .iter()
                .map(|k| map.get(k).map(json_val_to_cell).unwrap_or_default())
                .collect();
            Ok(TableData {
                headers,
                rows: vec![row],
            })
        }
        other => Ok(TableData {
            headers: vec!["valor".to_owned()],
            rows: vec![vec![json_val_to_cell(&other)]],
        }),
    }
}

/// Serializa una tabla a JSON (array de objetos) preservando el orden exacto de columnas.
pub fn write_json_table(table: &TableData) -> String {
    if table.rows.is_empty() {
        return "[]\n".to_owned();
    }
    // Las claves JSON repetidas ocultarían columnas al leer el resultado.
    let mut seen = HashSet::new();
    let mut suffixes = std::collections::HashMap::new();
    let keys: Vec<String> = table
        .headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let base = if h.is_empty() {
                format!("col_{}", i + 1)
            } else {
                h.clone()
            };
            let mut name = base.clone();
            let suffix = suffixes.entry(base.clone()).or_insert(2usize);
            while !seen.insert(name.clone()) {
                name = format!("{base}_{suffix}");
                *suffix += 1;
            }
            serde_json::to_string(&name).expect("serializar texto no falla")
        })
        .collect();
    let mut out = String::from("[\n");
    for (r_idx, row) in table.rows.iter().enumerate() {
        out.push_str("  {\n");
        for (c_idx, k) in keys.iter().enumerate() {
            let cell = row.get(c_idx).map(String::as_str).unwrap_or("");
            let v = serde_json::to_string(cell).unwrap_or_else(|_| "\"\"".to_owned());
            out.push_str("    ");
            out.push_str(k);
            out.push_str(": ");
            out.push_str(&v);
            if c_idx + 1 < table.headers.len() {
                out.push(',');
            }
            out.push('\n');
        }
        out.push_str("  }");
        if r_idx + 1 < table.rows.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("]\n");
    out
}

fn split_md_row(line: &str) -> Vec<String> {
    let mut trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix('|') {
        trimmed = rest;
    }
    if let Some(rest) = trimmed.strip_suffix('|')
        && !rest.ends_with('\\')
    {
        trimmed = rest;
    }
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                if next == '|' || next == '\\' {
                    cur.push(chars.next().unwrap());
                    continue;
                }
            }
            cur.push(c);
        } else if c == '|' {
            cells.push(cur.trim().replace("<br>", "\n").replace("<br/>", "\n"));
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    cells.push(cur.trim().replace("<br>", "\n").replace("<br/>", "\n"));
    cells
}

fn is_md_separator_row(cells: &[String]) -> bool {
    !cells.is_empty()
        && cells.iter().all(|c| {
            let t = c.trim();
            !t.is_empty() && t.chars().all(|ch| matches!(ch, '-' | ':' | ' ')) && t.contains('-')
        })
}

pub fn parse_markdown_table(text: &str) -> io::Result<TableData> {
    let mut raw_rows = Vec::new();
    for line in strip_bom(text).lines() {
        let t = line.trim();
        if !t.contains('|') {
            continue;
        }
        let cells = split_md_row(t);
        if raw_rows.len() == 1 && is_md_separator_row(&cells) {
            continue;
        }
        raw_rows.push(cells);
    }
    if raw_rows.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "No se encontró ninguna tabla Markdown válida.",
        ));
    }
    Ok(rows_to_table(raw_rows))
}

pub fn write_markdown_table(table: &TableData) -> String {
    if table.headers.is_empty() {
        return String::new();
    }
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('|', "\\|")
            .replace("\r\n", "<br>")
            .replace('\n', "<br>")
    };
    let mut out = String::new();
    out.push_str("| ");
    out.push_str(
        &table
            .headers
            .iter()
            .map(|h| esc(h))
            .collect::<Vec<_>>()
            .join(" | "),
    );
    out.push_str(" |\n| ");
    out.push_str(&vec!["---"; table.headers.len()].join(" | "));
    out.push_str(" |\n");
    for row in &table.rows {
        out.push_str("| ");
        let cols: Vec<String> = (0..table.headers.len())
            .map(|i| esc(row.get(i).map(String::as_str).unwrap_or("")))
            .collect();
        out.push_str(&cols.join(" | "));
        out.push_str(" |\n");
    }
    out
}

pub(crate) fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub(crate) fn decode_html_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&'
            && let Some(rel_end) = s[i..].find(';')
            && rel_end <= 12
        {
            let entity = &s[i + 1..i + rel_end];
            let decoded = match entity {
                "amp" => Some("&".to_owned()),
                "lt" => Some("<".to_owned()),
                "gt" => Some(">".to_owned()),
                "quot" => Some("\"".to_owned()),
                "apos" | "#39" => Some("'".to_owned()),
                "nbsp" => Some(" ".to_owned()),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string())
                }
                _ if entity.starts_with('#') => entity[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string()),
                _ => None,
            };
            if let Some(rep) = decoded {
                out.push_str(&rep);
                i += rel_end + 1;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn find_tag_ci(haystack: &str, needle_lower: &str, from: usize) -> Option<usize> {
    let hay_low = haystack[from..].to_ascii_lowercase();
    hay_low.find(needle_lower).map(|pos| from + pos)
}

fn strip_inner_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::new();
            for tc in chars.by_ref() {
                if tc == '>' {
                    break;
                }
                tag.push(tc);
            }
            let tag_low = tag.trim().to_ascii_lowercase();
            if tag_low == "br" || tag_low == "br/" || tag_low == "br /" {
                out.push('\n');
            }
        } else {
            out.push(c);
        }
    }
    decode_html_entities(&out)
}

pub fn parse_html_table(text: &str) -> io::Result<TableData> {
    let clean = strip_bom(text);
    let scope = if let Some(t_start) = find_tag_ci(clean, "<table", 0) {
        let t_end = find_tag_ci(clean, "</table>", t_start).unwrap_or(clean.len());
        &clean[t_start..t_end]
    } else {
        clean
    };

    let mut raw_rows = Vec::new();
    let mut pos = 0;
    while let Some(tr_start) = find_tag_ci(scope, "<tr", pos) {
        let Some(gt_rel) = scope[tr_start..].find('>') else {
            break;
        };
        let row_body_start = tr_start + gt_rel + 1;
        let row_body_end = find_tag_ci(scope, "</tr>", row_body_start).unwrap_or(scope.len());
        let row_slice = &scope[row_body_start..row_body_end];

        let mut cells = Vec::new();
        let mut cpos = 0;
        while cpos < row_slice.len() {
            let next_th = find_tag_ci(row_slice, "<th", cpos);
            let next_td = find_tag_ci(row_slice, "<td", cpos);
            let Some((cell_start, close_tag)) = (match (next_th, next_td) {
                (Some(a), Some(b)) if a < b => Some((a, "</th>")),
                (Some(_), Some(b)) => Some((b, "</td>")),
                (Some(a), None) => Some((a, "</th>")),
                (None, Some(b)) => Some((b, "</td>")),
                (None, None) => None,
            }) else {
                break;
            };
            let Some(c_gt) = row_slice[cell_start..].find('>') else {
                break;
            };
            let inner_start = cell_start + c_gt + 1;
            let inner_end =
                find_tag_ci(row_slice, close_tag, inner_start).unwrap_or(row_slice.len());
            cells.push(strip_inner_html_tags(&row_slice[inner_start..inner_end]));
            cpos = (inner_end + close_tag.len()).min(row_slice.len());
        }
        if !cells.is_empty() {
            raw_rows.push(cells);
        }
        pos = (row_body_end + 5).min(scope.len());
    }

    if raw_rows.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "No se encontró ninguna tabla HTML válida.",
        ));
    }
    Ok(rows_to_table(raw_rows))
}

pub fn write_html_table(table: &TableData, title: &str) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n<title>");
    out.push_str(&escape_html(title));
    out.push_str("</title>\n<style>\nbody{margin:24px;background:#fff;color:#111;font:14px/1.45 system-ui,-apple-system,Segoe UI,sans-serif}\ntable{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}\nth,td{border:1px solid #d4d4d8;padding:6px 10px;text-align:left;vertical-align:top}\nth{background:#f4f4f5;font-weight:600}\ntr:nth-child(even) td{background:#fafafa}\n</style>\n</head>\n<body>\n<table>\n<thead>\n<tr>");
    for h in &table.headers {
        out.push_str("<th>");
        out.push_str(&escape_html(h).replace('\n', "<br>"));
        out.push_str("</th>");
    }
    out.push_str("</tr>\n</thead>\n<tbody>\n");
    for row in &table.rows {
        out.push_str("<tr>");
        for i in 0..table.headers.len() {
            let cell = row.get(i).map(String::as_str).unwrap_or("");
            out.push_str("<td>");
            out.push_str(&escape_html(cell).replace('\n', "<br>"));
            out.push_str("</td>");
        }
        out.push_str("</tr>\n");
    }
    out.push_str("</tbody>\n</table>\n</body>\n</html>\n");
    out
}

fn read_spreadsheet(path: &Path) -> io::Result<TableData> {
    let mut book = open_workbook_auto(path).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("No se pudo abrir el libro: {e}"),
        )
    })?;
    for name in book.sheet_names() {
        let range = book.worksheet_range(&name).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("No se pudo leer la hoja «{name}»: {e}"),
            )
        })?;
        let rows: Vec<Vec<String>> = range
            .rows()
            .map(|row| row.iter().map(ToString::to_string).collect::<Vec<_>>())
            .skip_while(|row| row.iter().all(|cell| cell.trim().is_empty()))
            .collect();
        if !rows.is_empty() {
            return Ok(rows_to_table(rows));
        }
    }
    Ok(rows_to_table(Vec::new()))
}

fn write_xlsx(file: &mut fs::File, table: &TableData) -> Result<(), XlsxError> {
    if table.headers.len() > 16_384 || table.rows.len() >= 1_048_576 {
        return Err(XlsxError::RowColumnLimitError);
    }
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    let bold = Format::new().set_bold();
    for (col, header) in table.headers.iter().enumerate() {
        sheet.write_string_with_format(0, col as u16, header, &bold)?;
    }
    // Los datos tabulares son texto, incluidos los ceros iniciales y los signos «=».
    for (row, cells) in table.rows.iter().enumerate() {
        for (col, cell) in cells.iter().enumerate() {
            sheet.write_string(row as u32 + 1, col as u16, cell)?;
        }
    }
    sheet.set_autofit_max_width(360).autofit();
    book.save_to_writer(file)
}

pub fn read_table(path: &Path) -> io::Result<(TableData, Option<char>)> {
    ensure_local(path)?;
    let ext = ext_of(path);
    if matches!(ext.as_str(), "xlsx" | "xls" | "ods") {
        return Ok((read_spreadsheet(path)?, None));
    }
    let raw = read_text(path)?;
    match ext.as_str() {
        "json" => Ok((parse_json_table(&raw)?, None)),
        "jsonl" => Ok((parse_jsonl_table(&raw)?, None)),
        "tsv" => Ok((parse_delimited(&raw, '\t'), Some('\t'))),
        "md" | "markdown" => Ok((parse_markdown_table(&raw)?, None)),
        "html" | "htm" => Ok((parse_html_table(&raw)?, None)),
        _ => {
            // Las exportaciones de Excel pueden indicar el separador en la primera línea.
            if let Some((line, rest)) = raw.split_once(['\r', '\n'])
                && line.len() == 5
                && line.as_bytes()[..4].eq_ignore_ascii_case(b"sep=")
                && matches!(line.as_bytes()[4], b',' | b';' | b'\t' | b'|')
            {
                let delim = line.as_bytes()[4] as char;
                return Ok((
                    parse_delimited(rest.trim_start_matches('\n'), delim),
                    Some(delim),
                ));
            }
            let delim = detect_delimiter(&raw);
            Ok((parse_delimited(&raw, delim), Some(delim)))
        }
    }
}

pub fn describe_table(path: &Path) -> io::Result<TableSummary> {
    let (table, delimiter) = read_table(path)?;
    let preview = table.rows.iter().take(5).cloned().collect();
    Ok(TableSummary {
        rows: table.rows.len(),
        columns: table.headers.len(),
        headers: table.headers,
        delimiter,
        preview,
    })
}

pub fn convert_data_file(
    input: &Path,
    target_fmt: &str,
    output: Option<&Path>,
    overwrite: bool,
) -> io::Result<ConvertFileResult> {
    TextBatch::new(&[input.to_path_buf()], overwrite).convert_data(input, target_fmt, output)
}

impl TextBatch {
    pub fn convert_data(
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
            "csv" => "csv",
            "json" => "json",
            "tsv" => "tsv",
            "md" | "markdown" => "md",
            "html" | "htm" => "html",
            "xlsx" => "xlsx",
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "Formato tabular no soportado «{other}». Usa: csv, json, tsv, md, html o xlsx."
                    ),
                ));
            }
        };

        let input_bytes = fs::metadata(input)?.len();
        let (table, _) = read_table(input)?;
        let title = input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Tabla".to_owned());

        let path = resolve_output_path(input, norm_target, output)?;
        let (out_path, output_bytes) = if norm_target == "xlsx" {
            self.write_atomic(&path, |file| {
                write_xlsx(file, &table).map_err(io::Error::other)
            })?
        } else {
            let serialized = match norm_target {
                "csv" => write_delimited(&table, ','),
                "tsv" => write_delimited(&table, '\t'),
                "json" => write_json_table(&table),
                "md" => write_markdown_table(&table),
                "html" => write_html_table(&table, &title),
                _ => unreachable!(),
            };
            self.write_atomic(&path, |f| f.write_all(serialized.as_bytes()))?
        };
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
    fn jsonl_column_order_and_physical_line_numbers() {
        let table =
            parse_jsonl_table("{\"id\":\"007\"}\r\n\n{\"id\":2,\"valor\":\"ñ\"}\n").unwrap();
        assert_eq!(table.headers, ["id", "valor"]);
        assert_eq!(table.rows[0], ["007", ""]);
        assert_eq!(table.rows[1], ["2", "ñ"]);
        assert!(
            parse_jsonl_table("{}\n\n[1]")
                .unwrap_err()
                .to_string()
                .contains("línea 3")
        );
        assert!(
            parse_jsonl_table("{}\n{")
                .unwrap_err()
                .to_string()
                .contains("línea 2")
        );
    }

    #[test]
    fn previews_stop_at_character_boundaries() {
        let p = Path::new("tabla.csv");
        assert_eq!(
            decode_preview(p, vec![b'a', 0xc3], true).as_deref(),
            Some("a")
        );
        assert_eq!(
            decode_preview(p, vec![255, 254, 241, 0, 0x3d, 0xd8], true).as_deref(),
            Some("ñ")
        );
        assert_eq!(decode_preview(p, vec![0, 1, 2], false), None);
    }

    #[test]
    fn excel_encodings_separator_and_duplicate_columns() {
        let d = tempfile::tempdir().unwrap();
        let csv = d.path().join("datos.csv");
        let text = "sep=;\r\nAño;Coste;Coste;Coste_2\r\n2026;5 €;6 €;🚀\r\n";
        for le in [false, true] {
            let bytes: Vec<_> = "\u{feff}"
                .encode_utf16()
                .chain(text.encode_utf16())
                .flat_map(|u| if le { u.to_le_bytes() } else { u.to_be_bytes() })
                .collect();
            fs::write(&csv, bytes).unwrap();
            let (table, sep) = read_table(&csv).unwrap();
            assert_eq!(sep, Some(';'));
            let result: Value = serde_json::from_str(&write_json_table(&table)).unwrap();
            assert_eq!(
                result[0],
                serde_json::json!({"Año":"2026","Coste":"5 €","Coste_2":"6 €","Coste_2_2":"🚀"})
            );
        }
        fs::write(&csv, b"A\xf1o;Precio\r\n2026;5 \x80").unwrap();
        let preview = describe_table(&csv).unwrap();
        assert_eq!(preview.headers, ["Año", "Precio"]);
        assert_eq!(preview.preview[0][1], "5 €");
        for bad in [
            &[255u8, 254, 65][..],
            &[254, 255, 216, 0],
            &[239, 187, 191, 255],
        ] {
            fs::write(&csv, bad).unwrap();
            assert!(convert_data_file(&csv, "json", None, false).is_err());
            assert!(!csv.with_extension("json").exists());
        }
    }

    #[test]
    fn text_batch_protects_later_input_and_previous_results() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.csv");
        let b = d.path().join("a.json");
        fs::write(&a, "k\nuno\n").unwrap();
        fs::write(&b, r#"[{"k":"dos"}]"#).unwrap();
        let mut batch = TextBatch::new(&[a.clone(), b.clone()], true);
        let one = batch.convert_data(&a, "json", None).unwrap();
        let two = batch.convert_data(&b, "json", None).unwrap();
        assert_eq!(one.output, d.path().join("a (1).json"));
        assert_eq!(two.output, d.path().join("a (2).json"));
        assert_eq!(read_table(&one.output).unwrap().0.rows[0][0], "uno");
        assert_eq!(read_table(&two.output).unwrap().0.rows[0][0], "dos");
        assert_eq!(fs::read_to_string(&b).unwrap(), r#"[{"k":"dos"}]"#);
        let dest = d.path().join("previo.json");
        fs::write(&dest, "previo").unwrap();
        let first = batch.convert_data(&a, "json", Some(&dest)).unwrap();
        let second = batch.convert_data(&b, "json", Some(&dest)).unwrap();
        assert_eq!(first.output, dest);
        assert_ne!(first.output, second.output);
        assert_eq!(read_table(&dest).unwrap().0.rows[0][0], "uno");
    }

    #[test]
    fn csv_xlsx_json_csv_preserves_text_and_column_order() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("datos.csv");
        let csv = "Nombre,Código,Nota\n\"Pérez, Ana\",00123,\"Dijo \"\"hola\"\"\ny adiós\"\nÓscar,=2+2,\n";
        fs::write(&src, csv).unwrap();
        let xlsx = convert_data_file(&src, ".XLSX", None, false).unwrap();
        assert_eq!(xlsx.target, "xlsx");
        assert_eq!(xlsx.input_bytes, csv.len() as u64);
        assert_eq!(xlsx.output_bytes, fs::metadata(&xlsx.output).unwrap().len());
        let summary = describe_table(&xlsx.output).unwrap();
        assert_eq!(
            (summary.rows, summary.columns, summary.delimiter),
            (2, 3, None)
        );
        assert_eq!(summary.headers, ["Nombre", "Código", "Nota"]);
        assert_eq!(
            summary.preview[0],
            ["Pérez, Ana", "00123", "Dijo \"hola\"\ny adiós"]
        );
        assert_eq!(summary.preview[1], ["Óscar", "=2+2", ""]);
        let json = convert_data_file(&xlsx.output, "json", None, false).unwrap();
        let back = convert_data_file(&json.output, "csv", None, false).unwrap();
        assert_ne!(back.output, src);
        assert_eq!(read_table(&src).unwrap(), read_table(&back.output).unwrap());
        assert_eq!(fs::read_to_string(src).unwrap(), csv);
    }

    #[test]
    fn describe_xlsx_skips_empty_sheets_and_limits_preview() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("varias.xlsx");
        let mut book = Workbook::new();
        book.add_worksheet();
        let sheet = book.add_worksheet();
        sheet.write_string(0, 0, "Número").unwrap();
        for i in 1..=6 {
            sheet.write_number(i, 0, i).unwrap();
        }
        book.add_worksheet().write_string(0, 0, "Otra").unwrap();
        book.save(&path).unwrap();
        let summary = describe_table(&path).unwrap();
        assert_eq!(summary.headers, ["Número"]);
        assert_eq!(summary.rows, 6);
        assert_eq!(summary.preview.len(), 5);
        assert_eq!(summary.preview[4], ["5"]);
    }

    #[test]
    fn failed_xlsx_write_preserves_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("datos.csv");
        let dest = src.with_extension("xlsx");
        fs::write(&src, format!("Dato\n{}\n", "a".repeat(32_768))).unwrap();
        fs::write(&dest, b"anterior").unwrap();
        assert!(convert_data_file(&src, "xlsx", None, true).is_err());
        assert_eq!(fs::read(dest).unwrap(), b"anterior");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn ods_first_nonempty_sheet() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tabla.ods");
        let mut ods = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        ods.start_file("mimetype", opts).unwrap();
        ods.write_all(b"application/vnd.oasis.opendocument.spreadsheet")
            .unwrap();
        ods.start_file("META-INF/manifest.xml", opts).unwrap();
        ods.write_all(br#"<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0">
            <manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/>
            <manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/>
            </manifest:manifest>"#).unwrap();
        ods.start_file("content.xml", opts).unwrap();
        ods.write_all(br#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
            xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
            <office:body><office:spreadsheet>
            <table:table table:name="Vacia"></table:table>
            <table:table table:name="Datos">
            <table:table-row><table:table-cell office:value-type="string"><text:p>Total</text:p></table:table-cell></table:table-row>
            <table:table-row><table:table-cell office:value-type="float" office:value="12.5"/></table:table-row>
            </table:table></office:spreadsheet></office:body></office:document-content>"#).unwrap();
        drop(ods.finish().unwrap());
        let summary = describe_table(&path).unwrap();
        assert_eq!(summary.headers, ["Total"]);
        assert_eq!(summary.preview[0], ["12.5"]);
        let csv = convert_data_file(&path, "csv", None, false).unwrap();
        assert_eq!(fs::read_to_string(csv.output).unwrap(), "Total\n12.5\n");
    }

    #[test]
    fn roundtrip_csv_json_tsv_md_html_with_quotes_commas_and_accents() {
        let dir = tempfile::tempdir().unwrap();
        let src_csv = dir.path().join("datos.csv");
        let csv_content = "\u{FEFF}Nombre,Ciudad,Nota\r\n\"Pérez, Ana\",\"A Coruña\",\"Dijo \"\"hola\"\" con ñ\"\r\n\"López, Óscar\",\"Málaga\",\"Café, té y piña\"\r\n";
        fs::write(&src_csv, csv_content).unwrap();

        let summary = describe_table(&src_csv).unwrap();
        assert_eq!(summary.rows, 2);
        assert_eq!(summary.columns, 3);
        assert_eq!(summary.headers, vec!["Nombre", "Ciudad", "Nota"]);
        assert_eq!(summary.delimiter, Some(','));

        let json_p = dir.path().join("out.json");
        let tsv_p = dir.path().join("out.tsv");
        let md_p = dir.path().join("out.md");
        let html_p = dir.path().join("out.html");
        let back_csv = dir.path().join("back.csv");

        convert_data_file(&src_csv, "json", Some(&json_p), true).unwrap();
        convert_data_file(&json_p, "tsv", Some(&tsv_p), true).unwrap();
        convert_data_file(&tsv_p, "md", Some(&md_p), true).unwrap();
        convert_data_file(&md_p, "html", Some(&html_p), true).unwrap();
        convert_data_file(&html_p, "csv", Some(&back_csv), true).unwrap();

        let (orig, _) = read_table(&src_csv).unwrap();
        let (final_t, _) = read_table(&back_csv).unwrap();
        assert_eq!(orig, final_t);
        assert_eq!(final_t.rows[0][0], "Pérez, Ana");
        assert_eq!(final_t.rows[0][1], "A Coruña");
        assert_eq!(final_t.rows[0][2], "Dijo \"hola\" con ñ");
        assert_eq!(final_t.rows[1][2], "Café, té y piña");
    }

    #[test]
    fn autodetects_semicolon_delimiter() {
        let raw = "Producto;Precio;Notas\nLápiz;1,50;Azul\nCuaderno;3,20;España\n";
        assert_eq!(detect_delimiter(raw), ';');
        let t = parse_delimited(raw, detect_delimiter(raw));
        assert_eq!(t.headers, vec!["Producto", "Precio", "Notas"]);
        assert_eq!(t.rows[0], vec!["Lápiz", "1,50", "Azul"]);
    }
}
