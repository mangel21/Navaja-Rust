use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, content::Content};
use navaja_core::parse_pages;
use navaja_fs::is_cloud_only;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    fs,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::{Instant, UNIX_EPOCH},
};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PdfSearchMatch {
    pub page: u32,
    pub snippet: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PdfCacheKey {
    path: PathBuf,
    size: u64,
    mtime_ms: i64,
}

#[derive(Default)]
struct ParsedPdfCache {
    map: HashMap<PdfCacheKey, Arc<Pdf>>,
    order: VecDeque<PdfCacheKey>,
}

const PDF_PARSE_CACHE_CAP: usize = 6;

fn parsed_pdf_cache() -> &'static Mutex<ParsedPdfCache> {
    static CACHE: OnceLock<Mutex<ParsedPdfCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(ParsedPdfCache::default()))
}

fn ensure_local_pdf(path: &Path) -> io::Result<()> {
    if is_cloud_only(path) {
        return Err(io::Error::other(
            "Archivo solo en la nube (OneDrive CLOUD_ONLY): operación PDF omitida.",
        ));
    }
    Ok(())
}

fn load_hayro_pdf(path: &Path) -> io::Result<Arc<Pdf>> {
    ensure_local_pdf(path)?;
    let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let meta = fs::metadata(&canon)?;
    let size = meta.len();
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let key = PdfCacheKey {
        path: canon.clone(),
        size,
        mtime_ms,
    };
    if let Ok(guard) = parsed_pdf_cache().lock()
        && let Some(cached) = guard.map.get(&key)
    {
        return Ok(Arc::clone(cached));
    }
    let bytes = fs::read(&canon)?;
    let pdf = Arc::new(
        Pdf::new(bytes)
            .map_err(|e| io::Error::other(format!("No se pudo interpretar el PDF «{}»: {e:?}", path.display())))?,
    );
    if let Ok(mut guard) = parsed_pdf_cache().lock() {
        if !guard.map.contains_key(&key) {
            if guard.order.len() >= PDF_PARSE_CACHE_CAP
                && let Some(old) = guard.order.pop_front()
            {
                guard.map.remove(&old);
            }
            guard.map.insert(key.clone(), Arc::clone(&pdf));
            guard.order.push_back(key);
        }
    }
    Ok(pdf)
}

/// Renderiza una página (1-based) del PDF a PNG RGBA en Rust puro usando `hayro`.
/// Nunca abre archivos OneDrive `CLOUD_ONLY`.
pub fn pdf_render_page_png(path: &Path, page_1based: u32, scale: f32) -> io::Result<Vec<u8>> {
    if page_1based == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "El número de página debe empezar en 1.",
        ));
    }
    let pdf = load_hayro_pdf(path)?;
    let pages = pdf.pages();
    let total = pages.len();
    let idx = (page_1based - 1) as usize;
    let page = pages.get(idx).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("La página {page_1based} no existe: el PDF tiene {total} página(s)."),
        )
    })?;

    let req_scale = if scale.is_finite() {
        scale.clamp(0.15, 6.0)
    } else {
        1.5
    };
    let (raw_w, raw_h) = page.render_dimensions();
    let max_dim = raw_w.max(raw_h).max(1.0);
    let max_scale = (4096.0 / max_dim).min(6.0);
    let eff_scale = req_scale.min(max_scale).max(0.15);

    let cache = RenderCache::new();
    let interpreter_settings = InterpreterSettings::default();
    let render_settings = RenderSettings::default();
    let pixmap_settings = PixmapSettings {
        x_scale: eff_scale,
        y_scale: eff_scale,
        bg_color: WHITE,
    };

    let pixmap = render(
        page,
        &cache,
        &interpreter_settings,
        &render_settings,
        &pixmap_settings,
    );
    pixmap
        .into_png()
        .map_err(|e| io::Error::other(format!("No se pudo codificar la página PDF a PNG: {e}")))
}

fn normalize_extracted_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            prev_space = false;
        } else if ch.is_whitespace() {
            if !prev_space && !out.is_empty() && !out.ends_with('\n') {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_owned()
}

/// Extrae el texto plano de una página (1-based) usando `lopdf`.
pub fn pdf_extract_text(path: &Path, page_1based: u32) -> io::Result<String> {
    ensure_local_pdf(path)?;
    if page_1based == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "El número de página debe empezar en 1.",
        ));
    }
    let doc = Document::load(path)
        .map_err(|e| io::Error::other(format!("No se pudo leer el PDF «{}»: {e}", path.display())))?;
    let pages = doc.get_pages();
    if !pages.contains_key(&page_1based) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "La página {page_1based} no existe: el PDF tiene {} página(s).",
                pages.len()
            ),
        ));
    }
    let text = doc.extract_text(&[page_1based]).unwrap_or_default();
    Ok(normalize_extracted_text(&text))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PdfPageText {
    pub page: u32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PdfTextResult {
    pub path: String,
    pub total_pages: usize,
    pub extracted_pages: usize,
    pub truncated: bool,
    pub pages: Vec<PdfPageText>,
}

/// Extrae el texto de las páginas de `pages_spec` (`"1-3, 5"`; vacío = todas) abriendo el PDF una
/// sola vez. `max_chars` limita el total de caracteres Unicode: al superarlo se recorta la página
/// en curso, se omiten las siguientes y `truncated` queda en `true`.
pub fn pdf_extract_text_pages(
    path: &Path,
    pages_spec: &str,
    max_chars: Option<usize>,
) -> io::Result<PdfTextResult> {
    ensure_local_pdf(path)?;
    let doc = Document::load(path)
        .map_err(|e| io::Error::other(format!("No se pudo leer el PDF «{}»: {e}", path.display())))?;
    if doc.is_encrypted() {
        return Err(io::Error::other(format!(
            "«{}» está cifrado y no se puede leer su texto.",
            path.display()
        )));
    }
    let page_numbers: Vec<u32> = doc.get_pages().into_keys().collect();
    let selected = parse_pages(pages_spec, page_numbers.len()).map_err(io::Error::other)?;

    let mut remaining = max_chars.unwrap_or(usize::MAX);
    let mut truncated = false;
    let mut pages = Vec::with_capacity(selected.len());
    for idx in selected {
        let page = page_numbers[idx];
        let raw = doc.extract_text(&[page]).unwrap_or_default();
        let mut text = normalize_extracted_text(&raw);
        if let Some((cut, _)) = text.char_indices().nth(remaining) {
            text.truncate(cut);
            truncated = true;
            if !text.is_empty() {
                pages.push(PdfPageText { page, text });
            }
            break;
        }
        remaining -= text.chars().count();
        pages.push(PdfPageText { page, text });
    }

    Ok(PdfTextResult {
        path: path.to_string_lossy().into_owned(),
        total_pages: page_numbers.len(),
        extracted_pages: pages.len(),
        truncated,
        pages,
    })
}

/// Busca texto sin distinguir mayúsculas/minúsculas en todas las páginas del PDF.
pub fn pdf_search_text(path: &Path, query: &str) -> io::Result<Vec<PdfSearchMatch>> {
    ensure_local_pdf(path)?;
    let needle = query.trim();
    if needle.is_empty() {
        return Ok(Vec::new());
    }
    let needle_low = needle.to_lowercase();
    let doc = Document::load(path)
        .map_err(|e| io::Error::other(format!("No se pudo leer el PDF «{}»: {e}", path.display())))?;
    let pages = doc.get_pages();
    let mut matches = Vec::new();

    for (&page_num, _) in &pages {
        let raw = doc.extract_text(&[page_num]).unwrap_or_default();
        let clean = normalize_extracted_text(&raw);
        if clean.is_empty() {
            continue;
        }
        let clean_low = clean.to_lowercase();
        let count = clean_low.matches(&needle_low).count();
        if count == 0 {
            continue;
        }
        let snippet = build_snippet(&clean, &needle_low);
        matches.push(PdfSearchMatch {
            page: page_num,
            snippet,
            count,
        });
    }
    Ok(matches)
}

fn build_snippet(text: &str, needle_low: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c == '\n' { ' ' } else { c })
        .collect();
    let flat_low = flat.to_lowercase();
    let Some(byte_pos) = flat_low.find(needle_low) else {
        return flat.chars().take(120).collect();
    };
    let char_start = flat_low[..byte_pos].chars().count();
    let needle_chars = needle_low.chars().count();
    let all_chars: Vec<char> = flat.chars().collect();
    let from = char_start.saturating_sub(36);
    let to = (char_start + needle_chars + 56).min(all_chars.len());
    let mut out = String::new();
    if from > 0 {
        out.push('…');
    }
    out.extend(&all_chars[from..to]);
    if to < all_chars.len() {
        out.push('…');
    }
    out.trim().to_owned()
}

#[derive(Debug, Clone, Serialize)]
pub struct PdfInfo {
    pub path: String,
    pub pages: usize,
    pub bytes: u64,
    pub title: Option<String>,
    pub author: Option<String>,
    pub producer: Option<String>,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PdfOpResult {
    pub output: PathBuf,
    pub pages: usize,
    pub bytes: u64,
    pub elapsed_ms: u64,
}

fn decode_pdf_string(obj: &Object) -> Option<String> {
    let bytes = match obj {
        Object::String(b, _) => b.as_slice(),
        _ => return None,
    };
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16_lossy(&units).trim().to_owned();
        return (!text.is_empty()).then_some(text);
    }
    if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
        let text = String::from_utf8_lossy(&bytes[3..]).trim().to_owned();
        return (!text.is_empty()).then_some(text);
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s.trim().to_owned(),
        Err(_) => bytes.iter().map(|&b| b as char).collect::<String>().trim().to_owned(),
    };
    (!text.is_empty()).then_some(text)
}

fn info_field(doc: &Document, info_dict: &Dictionary, key: &[u8]) -> Option<String> {
    let raw = info_dict.get(key).ok()?;
    let resolved = match raw {
        Object::Reference(id) => doc.get_object(*id).ok()?,
        other => other,
    };
    decode_pdf_string(resolved)
}

pub fn pdf_info(path: &Path) -> io::Result<PdfInfo> {
    ensure_local_pdf(path)?;
    let bytes = fs::metadata(path)?.len();
    let doc = Document::load(path)
        .map_err(|e| io::Error::other(format!("No se pudo leer el PDF «{}»: {e}", path.display())))?;
    let encrypted = doc.is_encrypted();
    let pages = doc.get_pages().len();

    let mut title = None;
    let mut author = None;
    let mut producer = None;
    if let Ok(info_obj) = doc.trailer.get(b"Info") {
        let dict = match info_obj {
            Object::Reference(id) => doc.get_dictionary(*id).ok(),
            Object::Dictionary(d) => Some(d),
            _ => None,
        };
        if let Some(d) = dict {
            title = info_field(&doc, d, b"Title");
            author = info_field(&doc, d, b"Author");
            producer = info_field(&doc, d, b"Producer");
        }
    }

    Ok(PdfInfo {
        path: path.to_string_lossy().into_owned(),
        pages,
        bytes,
        title,
        author,
        producer,
        encrypted,
    })
}

/// Copia atributos heredables (`/MediaBox`, `/CropBox`, `/Resources`, `/Rotate`) de los nodos
/// `/Pages` ancestros a cada página antes de recombinar páginas entre documentos.
fn materialize_inherited_page_attrs(doc: &mut Document) {
    let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let inheritable: &[&[u8]] = &[b"MediaBox", b"CropBox", b"Resources", b"Rotate"];

    for page_id in page_ids {
        let mut missing: Vec<(&[u8], Object)> = Vec::new();
        for &key in inheritable {
            let has_key = doc
                .get_dictionary(page_id)
                .map(|d| d.has(key))
                .unwrap_or(true);
            if has_key {
                continue;
            }
            // Subir por la cadena /Parent hasta encontrar el atributo heredado.
            let mut cursor = page_id;
            let mut hops = 0;
            while hops < 32 {
                hops += 1;
                let parent_id = match doc
                    .get_dictionary(cursor)
                    .ok()
                    .and_then(|d| d.get(b"Parent").ok())
                    .and_then(|o| o.as_reference().ok())
                {
                    Some(pid) => pid,
                    None => break,
                };
                if let Ok(pdict) = doc.get_dictionary(parent_id) {
                    if let Ok(val) = pdict.get(key) {
                        missing.push((key, val.clone()));
                        break;
                    }
                }
                cursor = parent_id;
            }
        }
        if !missing.is_empty()
            && let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id)
        {
            for (k, v) in missing {
                dict.set(k, v);
            }
        }
    }
}

fn save_pdf_atomic(doc: &mut Document, out_path: &Path) -> io::Result<(PathBuf, u64)> {
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let parent = out_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = NamedTempFile::new_in(parent)?;
    {
        let mut writer = BufWriter::with_capacity(256 * 1024, tmp.as_file_mut());
        doc.save_to(&mut writer)
            .map_err(|e| io::Error::other(format!("Error al escribir PDF: {e}")))?;
        writer.flush()?;
    }
    let bytes = tmp.as_file().metadata()?.len();
    Ok((navaja_core::persist_unique(tmp, out_path)?, bytes))
}

pub fn pdf_merge(inputs: &[PathBuf], out_path: &Path) -> io::Result<PdfOpResult> {
    if inputs.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Se necesita al menos un archivo PDF para unir.",
        ));
    }
    let start = Instant::now();
    let mut max_id = 1u32;
    let mut merged = Document::with_version("1.5");
    let mut all_pages: Vec<ObjectId> = Vec::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();

    for path in inputs {
        ensure_local_pdf(path)?;
        let mut doc = Document::load(path).map_err(|e| {
            io::Error::other(format!("No se pudo abrir «{}»: {e}", path.display()))
        })?;
        if doc.is_encrypted() {
            return Err(io::Error::other(format!(
                "«{}» está cifrado y no se puede unir.",
                path.display()
            )));
        }
        materialize_inherited_page_attrs(&mut doc);
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        let page_map = doc.get_pages();
        for (_page_num, page_id) in page_map {
            all_pages.push(page_id);
        }

        for (object_id, object) in doc.objects {
            let skip = match object.type_name().ok() {
                Some(b"Catalog") | Some(b"Pages") | Some(b"Outlines") | Some(b"Outline") => true,
                _ => false,
            };
            if !skip {
                documents_objects.insert(object_id, object);
            }
        }
    }

    let pages_id = (max_id, 0);
    max_id += 1;
    let catalog_id = (max_id, 0);

    for &page_id in &all_pages {
        if let Some(Object::Dictionary(dict)) = documents_objects.get_mut(&page_id) {
            dict.set("Parent", Object::Reference(pages_id));
        }
    }

    let kids: Vec<Object> = all_pages.iter().map(|&id| Object::Reference(id)).collect();
    let mut pages_dict = Dictionary::new();
    pages_dict.set("Type", Object::Name(b"Pages".to_vec()));
    pages_dict.set("Count", Object::Integer(all_pages.len() as i64));
    pages_dict.set("Kids", Object::Array(kids));

    let mut catalog_dict = Dictionary::new();
    catalog_dict.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog_dict.set("Pages", Object::Reference(pages_id));

    merged.objects = documents_objects;
    merged.objects.insert(pages_id, Object::Dictionary(pages_dict));
    merged
        .objects
        .insert(catalog_id, Object::Dictionary(catalog_dict));
    merged.trailer.set("Root", Object::Reference(catalog_id));
    merged.max_id = catalog_id.0;
    merged.renumber_objects();

    let total_pages = all_pages.len();
    let (output, bytes) = save_pdf_atomic(&mut merged, out_path)?;
    Ok(PdfOpResult {
        output,
        pages: total_pages,
        bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

pub fn pdf_extract(src: &Path, page_spec: &str, out_path: &Path) -> io::Result<PdfOpResult> {
    ensure_local_pdf(src)?;
    let start = Instant::now();
    let mut doc = Document::load(src)
        .map_err(|e| io::Error::other(format!("No se pudo abrir «{}»: {e}", src.display())))?;
    if doc.is_encrypted() {
        return Err(io::Error::other(format!(
            "«{}» está cifrado y no se puede extraer.",
            src.display()
        )));
    }
    materialize_inherited_page_attrs(&mut doc);

    let page_map = doc.get_pages();
    let page_list: Vec<ObjectId> = page_map.into_values().collect();
    let selected_indices = parse_pages(page_spec, page_list.len()).map_err(io::Error::other)?;
    let selected_ids: Vec<ObjectId> = selected_indices.iter().map(|&i| page_list[i]).collect();

    // Crear un árbol /Pages plano y limpio solo con las páginas seleccionadas en el orden pedido.
    let pages_id = doc.new_object_id();
    let catalog_id = doc.new_object_id();

    for &pid in &selected_ids {
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(pid) {
            dict.set("Parent", Object::Reference(pages_id));
        }
    }

    let kids: Vec<Object> = selected_ids.iter().map(|&id| Object::Reference(id)).collect();
    let mut pages_dict = Dictionary::new();
    pages_dict.set("Type", Object::Name(b"Pages".to_vec()));
    pages_dict.set("Count", Object::Integer(selected_ids.len() as i64));
    pages_dict.set("Kids", Object::Array(kids));

    let mut catalog_dict = Dictionary::new();
    catalog_dict.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog_dict.set("Pages", Object::Reference(pages_id));

    doc.objects.insert(pages_id, Object::Dictionary(pages_dict));
    doc.objects
        .insert(catalog_id, Object::Dictionary(catalog_dict));
    doc.trailer.set("Root", Object::Reference(catalog_id));
    doc.prune_objects();
    doc.renumber_objects();

    let total_pages = selected_ids.len();
    let (output, bytes) = save_pdf_atomic(&mut doc, out_path)?;
    Ok(PdfOpResult {
        output,
        pages: total_pages,
        bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

pub fn pdf_rotate(
    src: &Path,
    page_spec: &str,
    degrees: i64,
    out_path: &Path,
) -> io::Result<PdfOpResult> {
    ensure_local_pdf(src)?;
    let norm = ((degrees % 360) + 360) % 360;
    if !matches!(norm, 90 | 180 | 270) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "La rotación debe ser 90, 180 o 270 grados.",
        ));
    }
    let start = Instant::now();
    let mut doc = Document::load(src)
        .map_err(|e| io::Error::other(format!("No se pudo abrir «{}»: {e}", src.display())))?;
    if doc.is_encrypted() {
        return Err(io::Error::other(format!(
            "«{}» está cifrado y no se puede rotar.",
            src.display()
        )));
    }
    materialize_inherited_page_attrs(&mut doc);

    let page_map = doc.get_pages();
    let page_list: Vec<ObjectId> = page_map.into_values().collect();
    let selected_indices = parse_pages(page_spec, page_list.len()).map_err(io::Error::other)?;

    for idx in selected_indices {
        let pid = page_list[idx];
        let current = doc
            .get_dictionary(pid)
            .ok()
            .and_then(|d| d.get(b"Rotate").ok())
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0);
        let next = ((current + norm) % 360 + 360) % 360;
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(pid) {
            dict.set("Rotate", Object::Integer(next));
        }
    }

    let total_pages = page_list.len();
    let (output, bytes) = save_pdf_atomic(&mut doc, out_path)?;
    Ok(PdfOpResult {
        output,
        pages: total_pages,
        bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

/// Zona de la firma en coordenadas normalizadas `0.0..=1.0` sobre la página tal como se ve en
/// pantalla (ya girada por `/Rotate`), con origen arriba a la izquierda.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PdfSignatureRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl PdfSignatureRect {
    fn is_valid(&self) -> bool {
        // Margen para el redondeo de `x + width` en f32 al tocar el borde.
        const MAX: f32 = 1.0 + 1e-4;
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite())
            && self.x >= 0.0
            && self.y >= 0.0
            && self.width > 0.0
            && self.height > 0.0
            && self.x + self.width <= MAX
            && self.y + self.height <= MAX
    }
}

fn page_box(doc: &Document, page: &Dictionary, key: &[u8]) -> Option<[f32; 4]> {
    let arr = page.get_deref(key, doc).ok()?.as_array().ok()?;
    let mut v = [0.0f32; 4];
    for (slot, obj) in v.iter_mut().zip(arr.get(..4)?) {
        *slot = doc.dereference(obj).ok()?.1.as_float().ok()?;
    }
    Some([
        v[0].min(v[2]),
        v[1].min(v[3]),
        v[0].max(v[2]),
        v[1].max(v[3]),
    ])
}

/// Matriz `cm` que coloca el cuadrado unidad de una imagen en `rect`, derecha respecto a la
/// pantalla. El área visible es `/CropBox` ∩ `/MediaBox`, igual que en el renderizado de `hayro`.
fn signature_matrix(
    doc: &Document,
    page: &Dictionary,
    rect: PdfSignatureRect,
) -> io::Result<[f32; 6]> {
    let media = page_box(doc, page, b"MediaBox").unwrap_or([0.0, 0.0, 595.0, 842.0]);
    let crop = page_box(doc, page, b"CropBox").unwrap_or(media);
    let (x0, y0) = (media[0].max(crop[0]), media[1].max(crop[1]));
    let (w, h) = (media[2].min(crop[2]) - x0, media[3].min(crop[3]) - y0);
    if !(w > 0.0 && h > 0.0) {
        return Err(io::Error::other("La página no tiene un área visible válida."));
    }
    let rotate = page
        .get_deref(b"Rotate", doc)
        .and_then(Object::as_float)
        .map_or(0, |r| (r as i64).rem_euclid(360));

    // Punto normalizado de pantalla (u →, v ↓) a espacio de usuario PDF (origen abajo-izquierda).
    let to_pdf = |u: f32, v: f32| {
        let (px, py) = match rotate {
            90 => (v, u),
            180 => (1.0 - u, v),
            270 => (1.0 - v, 1.0 - u),
            _ => (u, 1.0 - v),
        };
        (x0 + px * w, y0 + py * h)
    };
    let origin = to_pdf(rect.x, rect.y + rect.height);
    let right = to_pdf(rect.x + rect.width, rect.y + rect.height);
    let top = to_pdf(rect.x, rect.y);
    Ok([
        right.0 - origin.0,
        right.1 - origin.1,
        top.0 - origin.0,
        top.1 - origin.1,
        origin.0,
        origin.1,
    ])
}

/// Cuántos `q` hay que anteponer y cuántos `Q` añadir para que lo dibujado tras el contenido
/// original parta del estado gráfico inicial, aunque ese contenido deje `q`/`Q` descompensados.
fn graphics_state_guards(doc: &Document, page_id: ObjectId) -> (usize, usize) {
    let (mut depth, mut lowest) = (0i64, 0i64);
    if let Ok(bytes) =
        doc.get_page_content_with_limit(page_id, lopdf::DEFAULT_MAX_DECOMPRESSED_SIZE)
        && let Ok(content) = Content::decode(&bytes)
    {
        for op in &content.operations {
            match op.operator.as_str() {
                "q" => depth += 1,
                "Q" => depth -= 1,
                _ => {}
            }
            lowest = lowest.min(depth);
        }
    }
    let opens = 1 - lowest;
    (opens as usize, (opens + depth) as usize)
}

/// Estampa una imagen RGBA (alfa sin premultiplicar) como firma visible en una página y guarda el
/// resultado en `out_path`, que no puede ser el PDF de origen. Es una firma gráfica, no un
/// certificado digital; al reescribir el PDF, las firmas criptográficas previas dejan de validar.
pub fn pdf_add_signature_rgba(
    path: &Path,
    page_1based: u32,
    rgba: &[u8],
    img_width: u32,
    img_height: u32,
    rect: PdfSignatureRect,
    out_path: &Path,
) -> io::Result<PdfOpResult> {
    let invalid = |msg: &str| io::Error::new(io::ErrorKind::InvalidInput, msg.to_owned());
    ensure_local_pdf(path)?;
    let same_file = path == out_path
        || matches!((path.canonicalize(), out_path.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if same_file {
        return Err(invalid("El PDF firmado debe guardarse en un archivo distinto del original."));
    }
    let expected_len = (img_width as usize)
        .checked_mul(img_height as usize)
        .and_then(|px| px.checked_mul(4));
    if img_width == 0 || img_height == 0 || expected_len != Some(rgba.len()) {
        return Err(invalid("La imagen de la firma no coincide con sus dimensiones RGBA."));
    }
    if !rect.is_valid() {
        return Err(invalid(
            "La zona de la firma debe tener área y caber en la página (coordenadas de 0 a 1).",
        ));
    }

    let start = Instant::now();
    let mut doc = Document::load(path)
        .map_err(|e| io::Error::other(format!("No se pudo abrir «{}»: {e}", path.display())))?;
    if doc.is_encrypted() {
        return Err(io::Error::other(format!(
            "«{}» está cifrado y no se puede firmar.",
            path.display()
        )));
    }
    let page_map = doc.get_pages();
    let total_pages = page_map.len();
    let page_id = *page_map.get(&page_1based).ok_or_else(|| {
        invalid(&format!(
            "La página {page_1based} no existe: el PDF tiene {total_pages} página(s)."
        ))
    })?;
    materialize_inherited_page_attrs(&mut doc);

    let page = doc.get_dictionary(page_id).map_err(io::Error::other)?;
    let [a, b, c, d, e, f] = signature_matrix(&doc, page, rect)?;
    // Copias propias de la página: el original puede compartirse con otras páginas.
    let mut resources = page
        .get_deref(b"Resources", &doc)
        .and_then(Object::as_dict)
        .cloned()
        .unwrap_or_default();
    let mut xobjects = resources
        .get_deref(b"XObject", &doc)
        .and_then(Object::as_dict)
        .cloned()
        .unwrap_or_default();
    let original_contents = match page.get(b"Contents") {
        Ok(Object::Array(items)) => items.clone(),
        Ok(Object::Reference(id)) => match doc.get_object(*id) {
            Ok(Object::Array(items)) => items.clone(),
            _ => vec![Object::Reference(*id)],
        },
        _ => Vec::new(),
    };
    let (opens, closes) = graphics_state_guards(&doc, page_id);

    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    let mut alpha = Vec::with_capacity(rgba.len() / 4);
    for px in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
        alpha.push(px[3]);
    }
    let image_stream = |color_space: &str, data: Vec<u8>| {
        Stream::new(
            Dictionary::from_iter(vec![
                ("Type", Object::from("XObject")),
                ("Subtype", Object::from("Image")),
                ("Width", Object::from(img_width)),
                ("Height", Object::from(img_height)),
                ("ColorSpace", Object::from(color_space)),
                ("BitsPerComponent", Object::from(8)),
            ]),
            data,
        )
    };
    let mut smask = image_stream("DeviceGray", alpha);
    smask.compress().map_err(io::Error::other)?;
    let mut image = image_stream("DeviceRGB", rgb);
    image.compress().map_err(io::Error::other)?;
    image.dict.set("SMask", doc.add_object(smask));
    let image_id = doc.add_object(image);

    let name = (1u32..)
        .map(|n| format!("NavajaSig{n}"))
        .find(|name| !xobjects.has(name.as_bytes()))
        .expect("siempre queda un nombre libre");
    xobjects.set(name.as_str(), image_id);
    resources.set("XObject", xobjects);

    let prefix = "q\n".repeat(opens);
    let suffix = format!(
        "\n{}q {a:.4} {b:.4} {c:.4} {d:.4} {e:.4} {f:.4} cm /{name} Do Q\n",
        "Q\n".repeat(closes)
    );
    let mut contents = Vec::with_capacity(original_contents.len() + 2);
    contents.push(doc.add_object(Stream::new(Dictionary::new(), prefix.into_bytes())).into());
    contents.extend(original_contents);
    contents.push(doc.add_object(Stream::new(Dictionary::new(), suffix.into_bytes())).into());

    let page = doc.get_dictionary_mut(page_id).map_err(io::Error::other)?;
    page.set("Resources", resources);
    page.set("Contents", contents);
    // `/SMask` existe desde PDF 1.4.
    if doc.version.as_str() < "1.4" {
        doc.version = "1.4".into();
    }

    let (output, bytes) = save_pdf_atomic(&mut doc, out_path)?;
    Ok(PdfOpResult {
        output,
        pages: total_pages,
        bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

/// Utilidad pública para pruebas y smoke: crea un PDF sintético válido de `page_count` páginas.
pub fn create_synthetic_pdf(
    path: &Path,
    page_count: usize,
    title: Option<&str>,
    author: Option<&str>,
) -> io::Result<()> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(Dictionary::from_iter(vec![
        ("Type", Object::Name(b"Font".to_vec())),
        ("Subtype", Object::Name(b"Type1".to_vec())),
        ("BaseFont", Object::Name(b"Helvetica".to_vec())),
    ]));
    let resources_id = doc.add_object(Dictionary::from_iter(vec![(
        "Font",
        Object::Dictionary(Dictionary::from_iter(vec![(
            "F1",
            Object::Reference(font_id),
        )])),
    )]));

    let mut kids = Vec::with_capacity(page_count);
    for i in 1..=page_count {
        let content = format!(
            "BT /F1 18 Tf 72 720 Td (Navaja Pagina {i}) Tj ET\n"
        );
        let content_id = doc.add_object(Stream::new(Dictionary::new(), content.into_bytes()));
        let page_id = doc.add_object(Dictionary::from_iter(vec![
            ("Type", Object::Name(b"Page".to_vec())),
            ("Parent", Object::Reference(pages_id)),
            (
                "MediaBox",
                Object::Array(vec![0.into(), 0.into(), 595.into(), 842.into()]),
            ),
            ("Resources", Object::Reference(resources_id)),
            ("Contents", Object::Reference(content_id)),
        ]));
        kids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(Dictionary::from_iter(vec![
            ("Type", Object::Name(b"Pages".to_vec())),
            ("Kids", Object::Array(kids)),
            ("Count", Object::Integer(page_count as i64)),
        ])),
    );

    let catalog_id = doc.add_object(Dictionary::from_iter(vec![
        ("Type", Object::Name(b"Catalog".to_vec())),
        ("Pages", Object::Reference(pages_id)),
    ]));
    doc.trailer.set("Root", Object::Reference(catalog_id));

    let mut info = Dictionary::new();
    if let Some(t) = title {
        info.set(
            "Title",
            Object::String(t.as_bytes().to_vec(), lopdf::StringFormat::Literal),
        );
    }
    if let Some(a) = author {
        info.set(
            "Author",
            Object::String(a.as_bytes().to_vec(), lopdf::StringFormat::Literal),
        );
    }
    info.set(
        "Producer",
        Object::String(b"Navaja-PDF".to_vec(), lopdf::StringFormat::Literal),
    );
    let info_id = doc.add_object(Object::Dictionary(info));
    doc.trailer.set("Info", Object::Reference(info_id));

    save_pdf_atomic(&mut doc, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_to_original_keeps_both_versions() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("original.pdf");
        create_synthetic_pdf(&src, 2, None, None).unwrap();
        let before = fs::read(&src).unwrap();
        let result = pdf_extract(&src, "2", &src).unwrap();
        assert_eq!(result.output, d.path().join("original (1).pdf"));
        assert_eq!(pdf_info(&result.output).unwrap().pages, 1);
        assert_eq!(fs::read(&src).unwrap(), before);
    }

    #[test]
    fn info_merge_extract_and_rotate() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.pdf");
        let b = dir.path().join("b.pdf");
        create_synthetic_pdf(&a, 3, Some("Manual Navaja"), Some("Miguel")).unwrap();
        create_synthetic_pdf(&b, 2, Some("Anexo"), None).unwrap();

        let meta = pdf_info(&a).unwrap();
        assert_eq!(meta.pages, 3);
        assert!(meta.bytes > 0);
        assert_eq!(meta.title.as_deref(), Some("Manual Navaja"));
        assert_eq!(meta.author.as_deref(), Some("Miguel"));
        assert_eq!(meta.producer.as_deref(), Some("Navaja-PDF"));
        assert!(!meta.encrypted);

        let merged_path = dir.path().join("unido.pdf");
        let m = pdf_merge(&[a.clone(), b.clone()], &merged_path).unwrap();
        assert_eq!(m.pages, 5);
        assert!(m.bytes > 0);
        assert_eq!(pdf_info(&merged_path).unwrap().pages, 5);

        let extracted_path = dir.path().join("extraido.pdf");
        let ex = pdf_extract(&merged_path, "1-2, 5", &extracted_path).unwrap();
        assert_eq!(ex.pages, 3);
        assert_eq!(pdf_info(&extracted_path).unwrap().pages, 3);

        let rotated_path = dir.path().join("rotado.pdf");
        let rot = pdf_rotate(&extracted_path, "2", 90, &rotated_path).unwrap();
        assert_eq!(rot.pages, 3);
        let loaded = Document::load(&rotated_path).unwrap();
        let pages: Vec<ObjectId> = loaded.get_pages().into_values().collect();
        let r1 = loaded
            .get_dictionary(pages[0])
            .unwrap()
            .get(b"Rotate")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0);
        let r2 = loaded
            .get_dictionary(pages[1])
            .unwrap()
            .get(b"Rotate")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0);
        assert_eq!(r1, 0);
        assert_eq!(r2, 90);

        // Rotación acumulada: 90 + 180 = 270
        let rotated2_path = dir.path().join("rotado2.pdf");
        pdf_rotate(&rotated_path, "2", 180, &rotated2_path).unwrap();
        let loaded2 = Document::load(&rotated2_path).unwrap();
        let pages2: Vec<ObjectId> = loaded2.get_pages().into_values().collect();
        let r2_after = loaded2
            .get_dictionary(pages2[1])
            .unwrap()
            .get(b"Rotate")
            .unwrap()
            .as_i64()
            .unwrap();
        assert_eq!(r2_after, 270);

        // Grados inválidos
        assert!(pdf_rotate(&a, "1", 45, &dir.path().join("bad.pdf")).is_err());
    }

    #[test]
    fn hayro_renders_valid_non_blank_png_and_text_search_works() {
        let dir = tempfile::tempdir().unwrap();
        let pdf_path = dir.path().join("lectura.pdf");
        create_synthetic_pdf(&pdf_path, 2, Some("Lector"), Some("Navaja")).unwrap();

        let png_bytes = pdf_render_page_png(&pdf_path, 1, 1.5).unwrap();
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        let decoded = image::load_from_memory(&png_bytes).unwrap().to_rgba8();
        assert!(decoded.width() > 400);
        assert!(decoded.height() > 600);
        let dark_pixels = decoded
            .pixels()
            .filter(|px| px[0] < 200 || px[1] < 200 || px[2] < 200)
            .count();
        assert!(
            dark_pixels > 50,
            "La página renderizada debería contener trazos de texto oscuros (encontrados {dark_pixels})"
        );

        let png_p2 = pdf_render_page_png(&pdf_path, 2, 0.5).unwrap();
        assert!(png_p2.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(pdf_render_page_png(&pdf_path, 0, 1.0).is_err());
        assert!(pdf_render_page_png(&pdf_path, 3, 1.0).is_err());

        let text1 = pdf_extract_text(&pdf_path, 1).unwrap();
        assert!(
            text1.contains("Navaja Pagina 1"),
            "Texto página 1 inesperado: {text1:?}"
        );
        let hits_all = pdf_search_text(&pdf_path, "navaja").unwrap();
        assert_eq!(hits_all.len(), 2);
        assert_eq!(hits_all[0].page, 1);
        assert_eq!(hits_all[1].page, 2);

        let hits_p2 = pdf_search_text(&pdf_path, "pagina 2").unwrap();
        assert_eq!(hits_p2.len(), 1);
        assert_eq!(hits_p2[0].page, 2);
        assert!(hits_p2[0].snippet.contains("Pagina 2"));
    }
}
