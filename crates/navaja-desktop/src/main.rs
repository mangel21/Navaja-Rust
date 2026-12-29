#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use navaja_convert::{
    DATA_TARGETS, DOC_TARGETS, TableSummary, ZipCreateResult, ZipExtractResult, convert_data_file,
    TextBatch, describe_table, zip_create, zip_extract,
};
use navaja_core::{Kind, ext_of, human_size, kind_of, persist_unique};
use navaja_fs::{
    BatchRenamePlan, BatchRenameResult, DriveInfo, DuplicateFilesResult, Entry, F_CLOUD, F_DIR,
    MoveStep, QuickPlace, Sort, UndoAction, UndoOutcome, UndoStack, create_folder, is_cloud_only,
    list_dir, list_drives, move_entries, open_default, quick_places, rename_entry,
    reveal_in_explorer, search_dir, sha256_file, sort_entries, sort_entries_with_options,
    trash_paths,
};
use navaja_image::{
    Options as ImageOptions, TARGETS as IMAGE_TARGETS, convert_batch, parse_background,
};
use navaja_media::{
    MediaDescriptor, MediaServer, PlaybackAnalysis, PlaybackPlanKind, TranscodeMode, VersionKey,
    classify_playback_plan,
};
use navaja_pdf::{
    PdfInfo, PdfOpResult, PdfSearchMatch, pdf_extract, pdf_extract_text, pdf_info, pdf_merge,
    pdf_render_page_png, pdf_rotate, pdf_search_text,
};
use navaja_video::{
    OutputFormat, Preset, PresetInfo, ShrinkOptions, TargetLimit, VideoInfo,
    copy_files_to_clipboard, plan_limit, presets_catalog, probe_video, shrink_batch,
    video_capabilities,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{DragDropEvent, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

mod instance;
#[cfg(windows)]
mod startup;
mod win_shell;

#[derive(Default, Serialize)]
struct EarlyInput {
    paths: Vec<String>,
    query: Option<String>,
    start: u32,
    end: u32,
    photo: bool,
}

#[tauri::command]
fn finish_startup(webview: tauri::Webview) -> Result<EarlyInput, String> {
    if webview.label() != "main" {
        return Ok(EarlyInput::default());
    }
    #[cfg(windows)]
    {
        let hwnd = webview.window().hwnd().map_err(|e| e.to_string())?;
        let input = startup::finish(hwnd.0.cast());
        if webview.window().is_focused().unwrap_or(false) {
            let _ = webview.set_focus();
        }
        Ok(input)
    }
    #[cfg(not(windows))]
    Ok(EarlyInput::default())
}

struct AppState {
    preloaded: bool,
    descriptor: Arc<OnceLock<Option<MediaDescriptor>>>,
    media: Arc<OnceLock<Option<Arc<MediaServer>>>>,
    initial_open: Option<String>,
    tray_mode: Arc<AtomicBool>,
    hidden_in_tray: Arc<AtomicBool>,
    frontend_ready: Arc<AtomicBool>,
    early_drag_active: Arc<AtomicBool>,
    pending_early_drops: Arc<Mutex<Vec<String>>>,
    dropped_by_us: Arc<AtomicBool>,
    dropped_by_us_until: Arc<Mutex<Option<Instant>>>,
    undo_stack: Arc<Mutex<UndoStack>>,
    always_on_top: Arc<Mutex<HashMap<String, bool>>>,
    delay_list_ms: u64,
    muted: bool,
    next_viewer_id: Arc<AtomicUsize>,
}

fn start_media_server_with_icons() -> Option<Arc<MediaServer>> {
    let srv = MediaServer::start().ok().map(Arc::new)?;
    srv.set_shell_icon_provider(Arc::new(|p: &Path, sz: i32| {
        win_shell::get_shell_icon_png(p, sz)
    }));
    Some(srv)
}

impl AppState {
    fn ensure_media(&self) -> Option<Arc<MediaServer>> {
        self.media
            .get_or_init(start_media_server_with_icons)
            .clone()
    }
}

fn timing_log_path() -> Option<PathBuf> {
    if env::var("NAVAJA_TIMING").ok().as_deref() != Some("1") {
        return None;
    }
    let home = env::var_os("NAVAJA_HOME").map(PathBuf::from)?;
    Some(home.join("arranque.log"))
}

fn mark_timing(label: &str) {
    let Some(path) = timing_log_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{now:.6}\t{label}");
    }
}

fn parse_initial_open_arg() -> Option<String> {
    let args: Vec<std::ffi::OsString> = env::args_os().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_string_lossy();
        if a == "--puerto-instancia" {
            i += 2;
            continue;
        }
        if (a == "--abrir" || a == "--open") && i + 1 < args.len() {
            return Some(args[i + 1].to_string_lossy().into_owned());
        }
        if !a.starts_with('-') {
            let p = Path::new(&args[i]);
            if p.is_file() {
                return Some(a.into_owned());
            }
        }
        i += 1;
    }
    None
}

fn parse_env_u64(name: &str) -> u64 {
    env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn window_hwnd_u64(window: &tauri::WebviewWindow) -> u64 {
    #[cfg(windows)]
    {
        window.hwnd().map(|h| h.0 as usize as u64).unwrap_or(0)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        0
    }
}

#[derive(Debug, Clone, Serialize)]
struct DirEntryDto {
    name: String,
    full_path: String,
    is_dir: bool,
    flags: u8,
    size: u64,
    human_size: String,
    modified: i64,
    ext: String,
    kind: Option<Kind>,
}

#[derive(Debug, Clone, Serialize)]
struct MediaSiblingItem {
    path: String,
    name: String,
    media_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct MediaSiblingsResponse {
    index: usize,
    items: Vec<MediaSiblingItem>,
}

#[derive(Debug, Clone, Serialize)]
struct ListDirResponse {
    path: String,
    parent: Option<String>,
    entries: Vec<DirEntryDto>,
    total: usize,
    elapsed_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
struct SearchHitDto {
    path: String,
    name: String,
    folder: String,
    ext: String,
    kind: Option<Kind>,
}

#[derive(Debug, Clone, Serialize)]
struct SearchDirResponse {
    root: String,
    pattern: String,
    results: Vec<SearchHitDto>,
    count: usize,
    elapsed_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
struct HashResponse {
    path: String,
    sha256: String,
    bytes: u64,
    elapsed_ms: f64,
}

#[derive(Debug, Serialize)]
struct FileProbeItem {
    path: String,
    name: String,
    ext: String,
    kind: Option<Kind>,
    size: u64,
    human_size: String,
    cloud_only: bool,
    image: Option<navaja_image::Probe>,
    video: Option<VideoInfo>,
    pdf: Option<PdfInfo>,
    table: Option<TableSummary>,
    ffprobe: Option<Value>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct QuickLookResponse {
    path: String,
    name: String,
    ext: String,
    kind: Option<Kind>,
    is_dir: bool,
    cloud_only: bool,
    size: u64,
    human_size: String,
    media_url: Option<String>,
    image: Option<navaja_image::Probe>,
    video: Option<VideoInfo>,
    pdf: Option<PdfInfo>,
    table: Option<TableSummary>,
    ffprobe: Option<Value>,
    text_preview: Option<String>,
    text_truncated: bool,
    elapsed_ms: f64,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct ConvertJobResult {
    ok: bool,
    input: String,
    output: String,
    input_bytes: u64,
    output_bytes: u64,
    elapsed_ms: f64,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct ConvertItemResult {
    input: String,
    output: Option<String>,
    input_bytes: u64,
    output_bytes: Option<u64>,
    status: &'static str,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct ConvertBatchResponse {
    ok: bool,
    target: String,
    elapsed_ms: f64,
    items: Vec<ConvertItemResult>,
}

#[derive(Debug, Clone, Serialize)]
struct ShrinkItemResult {
    input: String,
    output: Option<String>,
    input_bytes: u64,
    output_bytes: Option<u64>,
    limit_bytes: u64,
    encoder: Option<String>,
    attempts: u8,
    fast_remux: bool,
    hdr_to_sdr: bool,
    target_height: Option<u32>,
    target_fps: Option<u32>,
    elapsed_ms: u64,
    status: &'static str,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct ShrinkBatchResponse {
    ok: bool,
    target_mb: f64,
    format: String,
    elapsed_ms: f64,
    copied: bool,
    copy_error: Option<String>,
    items: Vec<ShrinkItemResult>,
}

#[derive(Debug, Clone, Serialize)]
struct CopyResponse {
    copied: usize,
}

/// Arranque ultrarrápido (<1 ms): sin procesos externos (`ffmpeg`/`ffprobe`) ni enumeración de discos.
#[derive(Debug, Clone, Serialize)]
struct FastBootInfo {
    preloaded: bool,
    native_panel: bool,
    app_version: &'static str,
    rust_version: &'static str,
    cpu_threads: usize,
    os: &'static str,
    arch: &'static str,
    default_dir: String,
    image_targets: Vec<&'static str>,
    video_formats: Vec<&'static str>,
    video_presets: Vec<PresetInfo>,
    data_targets: Vec<&'static str>,
    doc_targets: Vec<&'static str>,
    pdf_ready: bool,
    hwnd: u64,
    window_label: String,
    tray_mode: bool,
    muted: bool,
    initial_open: Option<String>,
    initial_descriptor: Option<MediaDescriptor>,
    shell_icon_base_url: Option<String>,
    early_drag_active: bool,
    pending_early_drops: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct PlacesAndDrives {
    quick_dirs: Vec<QuickPlace>,
    drives: Vec<DriveInfo>,
}

#[derive(Debug, Clone, Serialize)]
struct SystemStatus {
    app_version: &'static str,
    rust_version: &'static str,
    cpu_threads: usize,
    os: &'static str,
    arch: &'static str,
    ffmpeg: bool,
    ffprobe: bool,
    gpu_encoder: Option<String>,
    gpu_label: Option<String>,
    image_targets: Vec<&'static str>,
    pub audio_targets: Vec<String>,
    video_formats: Vec<&'static str>,
    video_presets: Vec<PresetInfo>,
    data_targets: Vec<&'static str>,
    doc_targets: Vec<&'static str>,
    pdf_ready: bool,
    default_dir: String,
    quick_dirs: Vec<QuickPlace>,
    drives: Vec<DriveInfo>,
}

#[derive(Debug, Clone, Serialize)]
struct WindowMetrics {
    label: String,
    hwnd: u64,
    is_fullscreen: bool,
    is_visible: bool,
    is_always_on_top: bool,
    hidden_in_tray: bool,
    tray_mode: bool,
    outer_x: i32,
    outer_y: i32,
    outer_w: u32,
    outer_h: u32,
    scale_factor: f64,
}

#[derive(Debug, Clone, Serialize)]
struct ViewerWindowInfo {
    label: String,
    hwnd: u64,
    path: String,
}

fn default_user_dir() -> PathBuf {
    if let Some(custom) = env::var_os("NAVAJA_START_DIR") {
        let p = PathBuf::from(custom);
        if p.is_dir() {
            return p;
        }
    }
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

fn parse_sort(sort: Option<&str>) -> Sort {
    match sort
        .unwrap_or("nombre")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "tamano" | "tamaño" | "size" => Sort::Size,
        "fecha" | "date" => Sort::Date,
        _ => Sort::Name,
    }
}

fn is_text_preview_ext(ext: &str) -> bool {
    matches!(
        ext,
        "txt"
            | "md"
            | "markdown"
            | "csv"
            | "tsv"
            | "json"
            | "jsonl"
            | "xml"
            | "yaml"
            | "yml"
            | "toml"
            | "ini"
            | "cfg"
            | "conf"
            | "log"
            | "rs"
            | "py"
            | "js"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "jsx"
            | "html"
            | "htm"
            | "css"
            | "scss"
            | "sql"
            | "sh"
            | "ps1"
            | "bat"
            | "cmd"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cs"
            | "java"
            | "go"
            | "rb"
            | "php"
            | "tex"
            | "bib"
            | "env"
            | "gitignore"
            | "svg"
    )
}

fn read_text_snippet(path: &Path, max_bytes: usize) -> Option<(String, bool)> {
    let mut file = File::open(path).ok()?;
    let mut buf = vec![0u8; max_bytes + 1];
    let n = file.read(&mut buf).ok()?;
    let truncated = n > max_bytes;
    buf.truncate(n.min(max_bytes));
    let text = navaja_convert::data::decode_preview(path, buf, truncated)?;
    Some((text, truncated))
}

fn cmd_list_directory(
    path: String,
    sort: Option<String>,
    dirs_first: Option<bool>,
    delay_ms: u64,
) -> Result<ListDirResponse, String> {
    let start = Instant::now();
    if delay_ms > 0 {
        std::thread::sleep(Duration::from_millis(delay_ms));
    }
    let dir = if path.trim().is_empty() {
        default_user_dir()
    } else {
        PathBuf::from(path.trim())
    };
    let canonical = std::path::absolute(&dir).unwrap_or(dir);
    let mut entries =
        list_dir(&canonical).map_err(|e| format!("No se pudo leer la carpeta: {e}"))?;
    sort_entries_with_options(
        &mut entries,
        parse_sort(sort.as_deref()),
        dirs_first.unwrap_or(true),
    );

    let parent = canonical.parent().map(|p| p.to_string_lossy().into_owned());
    let base_str = canonical.to_string_lossy().into_owned();
    let needs_sep = !base_str.ends_with('\\') && !base_str.ends_with('/');

    let mapped: Vec<DirEntryDto> = entries
        .into_iter()
        .map(|e| {
            let is_dir = (e.1 & F_DIR) != 0;
            let mut full = String::with_capacity(base_str.len() + 1 + e.0.len());
            full.push_str(&base_str);
            if needs_sep {
                full.push('\\');
            }
            full.push_str(&e.0);
            let ext = if is_dir { String::new() } else { ext_of(&e.0) };
            let kind = if is_dir { None } else { kind_of(&e.0) };
            DirEntryDto {
                name: e.0,
                full_path: full,
                is_dir,
                flags: e.1,
                size: e.2,
                human_size: if is_dir {
                    "—".to_owned()
                } else {
                    human_size(e.2)
                },
                modified: e.3,
                ext,
                kind,
            }
        })
        .collect();
    let total = mapped.len();
    Ok(ListDirResponse {
        path: base_str,
        parent,
        entries: mapped,
        total,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

fn cmd_search_directory(
    root: String,
    pattern: String,
    limit: Option<usize>,
) -> Result<SearchDirResponse, String> {
    let start = Instant::now();
    let root_path = if root.trim().is_empty() {
        default_user_dir()
    } else {
        PathBuf::from(root.trim())
    };
    let cap = limit.unwrap_or(500).clamp(1, 5000);
    let hits = search_dir(&root_path, &pattern, cap)
        .map_err(|e| format!("No se pudo buscar en «{}»: {e}", root_path.display()))?;
    let results: Vec<SearchHitDto> = hits
        .into_iter()
        .map(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let folder = p
                .parent()
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default();
            let ext = ext_of(&p);
            let kind = kind_of(&p);
            SearchHitDto {
                path: p.to_string_lossy().into_owned(),
                name,
                folder,
                ext,
                kind,
            }
        })
        .collect();
    let count = results.len();
    Ok(SearchDirResponse {
        root: root_path.to_string_lossy().into_owned(),
        pattern,
        results,
        count,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

fn cmd_hash_file(path: String) -> Result<HashResponse, String> {
    let start = Instant::now();
    let p = PathBuf::from(path.trim());
    if is_cloud_only(&p) {
        return Err(
            "Archivo solo en la nube (OneDrive CLOUD_ONLY): no se descarga para calcular SHA-256."
                .into(),
        );
    }
    let bytes = fs::metadata(&p)
        .map_err(|e| format!("No se puede leer el archivo: {e}"))?
        .len();
    let sha256 = sha256_file(&p).map_err(|e| format!("No se pudo calcular SHA-256: {e}"))?;
    Ok(HashResponse {
        path: p.to_string_lossy().into_owned(),
        sha256,
        bytes,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

fn cmd_probe_files(paths: Vec<String>) -> Result<Vec<FileProbeItem>, String> {
    let mut out = Vec::with_capacity(paths.len());
    for raw in paths {
        let p = PathBuf::from(raw.trim());
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| raw.clone());
        let ext = ext_of(&p);
        let kind = kind_of(&p);
        let cloud_only = is_cloud_only(&p);
        let meta = match fs::metadata(&p) {
            Ok(m) => m,
            Err(e) => {
                out.push(FileProbeItem {
                    path: raw,
                    name,
                    ext,
                    kind,
                    size: 0,
                    human_size: "0 B".to_owned(),
                    cloud_only,
                    image: None,
                    video: None,
                    pdf: None,
                    table: None,
                    ffprobe: None,
                    error: Some(e.to_string()),
                });
                continue;
            }
        };
        let size = meta.len();
        if cloud_only {
            out.push(FileProbeItem {
                path: p.to_string_lossy().into_owned(),
                name,
                ext,
                kind,
                size,
                human_size: human_size(size),
                cloud_only: true,
                image: None,
                video: None,
                pdf: None,
                table: None,
                ffprobe: None,
                error: Some(
                    "Solo en la nube (OneDrive CLOUD_ONLY): no se descarga automáticamente.".into(),
                ),
            });
            continue;
        }
        let mut image = None;
        let mut video = None;
        let mut pdf = None;
        let mut table = None;
        let mut ffprobe = None;
        let mut error = None;

        match kind {
            Some(Kind::Image) => match navaja_image::probe(&p) {
                Ok(info) => image = Some(info),
                Err(e) => error = Some(e.to_string()),
            },
            Some(Kind::Pdf) => match pdf_info(&p) {
                Ok(info) => pdf = Some(info),
                Err(e) => error = Some(e.to_string()),
            },
            Some(Kind::Data) if matches!(ext.as_str(), "csv" | "tsv" | "json" | "jsonl") => {
                match describe_table(&p) {
                    Ok(summary) => table = Some(summary),
                    Err(e) => error = Some(e.to_string()),
                }
            }
            Some(Kind::Video) => match probe_video(&p) {
                Ok(info) => video = Some(info),
                Err(e) => {
                    if let Ok(Some(v)) = navaja_media::ffprobe(&p) {
                        ffprobe = Some(v);
                    } else {
                        error = Some(e.to_string());
                    }
                }
            },
            Some(Kind::Audio) => match navaja_media::ffprobe(&p) {
                Ok(Some(v)) => ffprobe = Some(v),
                Ok(None) => {}
                Err(e) => error = Some(e.to_string()),
            },
            _ => {}
        }

        out.push(FileProbeItem {
            path: p.to_string_lossy().into_owned(),
            name,
            ext,
            kind,
            size,
            human_size: human_size(size),
            cloud_only: false,
            image,
            video,
            pdf,
            table,
            ffprobe,
            error,
        });
    }
    Ok(out)
}

fn cmd_quick_look(
    path: String,
    media: Option<Arc<MediaServer>>,
) -> Result<QuickLookResponse, String> {
    let start = Instant::now();
    let p = PathBuf::from(path.trim());
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let ext = ext_of(&p);
    let kind = kind_of(&p);
    let cloud_only = is_cloud_only(&p);
    let meta = fs::metadata(&p).map_err(|e| format!("No se pudo leer «{}»: {e}", p.display()))?;
    let is_dir = meta.is_dir();
    let size = if is_dir { 0 } else { meta.len() };

    if !is_dir && cloud_only {
        return Ok(QuickLookResponse {
            path: p.to_string_lossy().into_owned(),
            name,
            ext,
            kind,
            is_dir: false,
            cloud_only: true,
            size,
            human_size: human_size(size),
            media_url: None,
            image: None,
            video: None,
            pdf: None,
            table: None,
            ffprobe: None,
            text_preview: None,
            text_truncated: false,
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
            error: Some("Solo en la nube (OneDrive CLOUD_ONLY): vista previa omitida para no descargar el archivo.".into()),
        });
    }

    let mut media_url = None;
    let mut image = None;
    let mut video = None;
    let mut pdf = None;
    let mut table = None;
    let mut ffprobe = None;
    let mut text_preview = None;
    let mut text_truncated = false;
    let mut error = None;

    if !is_dir {
        match kind {
            Some(Kind::Image) => {
                if let Some(srv) = media.as_ref()
                    && let Ok(url) = srv.register(&p)
                {
                    media_url = Some(url);
                }
                match navaja_image::probe(&p) {
                    Ok(info) => image = Some(info),
                    Err(e) => {
                        if ext != "svg" {
                            error = Some(e.to_string());
                        }
                    }
                }
            }
            Some(Kind::Pdf) => {
                if let Some(srv) = media.as_ref()
                    && let Ok(base) = srv.register_pdf(&p)
                {
                    media_url = Some(format!("{base}?page=1&scale=0.65"));
                }
                match pdf_info(&p) {
                    Ok(info) => pdf = Some(info),
                    Err(e) => error = Some(e.to_string()),
                }
            }
            Some(Kind::Video) => {
                if let Some(srv) = media.as_ref()
                    && let Ok(url) = srv.register(&p)
                {
                    media_url = Some(url);
                }
                match probe_video(&p) {
                    Ok(info) => video = Some(info),
                    Err(e) => {
                        if let Ok(Some(v)) = navaja_media::ffprobe(&p) {
                            ffprobe = Some(v);
                        } else {
                            error = Some(e.to_string());
                        }
                    }
                }
            }
            Some(Kind::Audio) => {
                if let Some(srv) = media.as_ref()
                    && let Ok(url) = srv.register(&p)
                {
                    media_url = Some(url);
                }
                match navaja_media::ffprobe(&p) {
                    Ok(Some(v)) => ffprobe = Some(v),
                    Ok(None) => {}
                    Err(e) => error = Some(e.to_string()),
                }
            }
            _ => {
                if matches!(ext.as_str(), "csv" | "tsv" | "json" | "jsonl")
                    && let Ok(summary) = describe_table(&p)
                {
                    table = Some(summary);
                }
                if is_text_preview_ext(&ext) || size <= 64 * 1024 {
                    if let Some((snippet, trunc)) = read_text_snippet(&p, 16 * 1024) {
                        text_preview = Some(snippet);
                        text_truncated = trunc;
                    }
                }
            }
        }
    }

    Ok(QuickLookResponse {
        path: p.to_string_lossy().into_owned(),
        name,
        ext,
        kind,
        is_dir,
        cloud_only: false,
        size,
        human_size: if is_dir {
            "—".to_owned()
        } else {
            human_size(size)
        },
        media_url,
        image,
        video,
        pdf,
        table,
        ffprobe,
        text_preview,
        text_truncated,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        error,
    })
}

fn optional_dir(dir: Option<String>) -> Option<PathBuf> {
    dir.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn image_options(
    quality: Option<u8>,
    max_side: Option<u32>,
    background: Option<String>,
    output_dir: Option<String>,
    overwrite: Option<bool>,
) -> Result<ImageOptions, String> {
    let bg = match background
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(hex) => parse_background(hex)?,
        None => [255, 255, 255],
    };
    Ok(ImageOptions {
        quality: quality.unwrap_or(85),
        max_side: max_side.unwrap_or(0),
        background: bg,
        overwrite: overwrite.unwrap_or(false),
        output_dir: optional_dir(output_dir),
    })
}

fn cmd_convert_images(
    paths: Vec<String>,
    format: String,
    quality: Option<u8>,
    max_side: Option<u32>,
    background: Option<String>,
    output_dir: Option<String>,
    overwrite: Option<bool>,
) -> Result<ConvertBatchResponse, String> {
    if paths.is_empty() {
        return Err("Añade al menos una imagen para convertir.".into());
    }
    let start = Instant::now();
    let inputs: Vec<PathBuf> = paths.iter().map(|s| PathBuf::from(s.trim())).collect();
    let opts = image_options(quality, max_side, background, output_dir, overwrite)?;
    let results = convert_batch(&inputs, &format, &opts).map_err(|e| e.to_string())?;
    Ok(batch_response(&inputs, &format, start, results))
}

fn batch_response(
    inputs: &[PathBuf],
    format: &str,
    start: Instant,
    results: impl IntoIterator<Item = std::io::Result<PathBuf>>,
) -> ConvertBatchResponse {
    let mut items = Vec::with_capacity(inputs.len());
    let mut all_ok = true;

    for (input, res) in inputs.iter().zip(results) {
        let input_bytes = fs::metadata(input).map(|m| m.len()).unwrap_or(0);
        match res {
            Ok(out_path) => {
                let output_bytes = fs::metadata(&out_path).map(|m| m.len()).ok();
                items.push(ConvertItemResult {
                    input: input.to_string_lossy().into_owned(),
                    output: Some(out_path.to_string_lossy().into_owned()),
                    input_bytes,
                    output_bytes,
                    status: "done",
                    error: None,
                });
            }
            Err(e) => {
                all_ok = false;
                items.push(ConvertItemResult {
                    input: input.to_string_lossy().into_owned(),
                    output: None,
                    input_bytes,
                    output_bytes: None,
                    status: "error",
                    error: Some(e.to_string()),
                });
            }
        }
    }

    ConvertBatchResponse {
        ok: all_ok,
        target: format.trim().trim_start_matches('.').to_ascii_lowercase(),
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        items,
    }
}

fn cmd_shrink_videos(
    paths: Vec<String>,
    preset_or_mb: String,
    format: Option<String>,
    gpu: Option<bool>,
    keep_fps: Option<bool>,
    output_dir: Option<String>,
    auto_copy: Option<bool>,
) -> Result<ShrinkBatchResponse, String> {
    if paths.is_empty() {
        return Err("Añade al menos un vídeo para encoger.".into());
    }
    let start = Instant::now();
    let target = TargetLimit::parse(&preset_or_mb)?;
    let out_fmt = OutputFormat::parse(format.as_deref().unwrap_or("mp4"))?;
    let inputs: Vec<PathBuf> = paths.iter().map(|s| PathBuf::from(s.trim())).collect();
    let opts = ShrinkOptions {
        target,
        format: out_fmt,
        use_gpu: gpu.unwrap_or(true),
        keep_fps: keep_fps.unwrap_or(false),
        max_height: None,
        output_dir: output_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from),
        overwrite: false,
    };

    let results = shrink_batch(&inputs, &opts).map_err(|e| e.to_string())?;
    let mut items = Vec::with_capacity(inputs.len());
    let mut outputs = Vec::new();
    let mut all_ok = true;

    for (input, res) in inputs.iter().zip(results) {
        let input_bytes = fs::metadata(input).map(|m| m.len()).unwrap_or(0);
        match res {
            Ok(r) => {
                outputs.push(r.output.clone());
                items.push(ShrinkItemResult {
                    input: input.to_string_lossy().into_owned(),
                    output: Some(r.output.to_string_lossy().into_owned()),
                    input_bytes: r.input_bytes,
                    output_bytes: Some(r.output_bytes),
                    limit_bytes: r.limit_bytes,
                    encoder: Some(r.encoder),
                    attempts: r.attempts,
                    fast_remux: r.fast_remux,
                    hdr_to_sdr: r.hdr_to_sdr,
                    target_height: r.target_height,
                    target_fps: r.target_fps,
                    elapsed_ms: r.elapsed_ms,
                    status: "done",
                    error: None,
                });
            }
            Err(e) => {
                all_ok = false;
                items.push(ShrinkItemResult {
                    input: input.to_string_lossy().into_owned(),
                    output: None,
                    input_bytes,
                    output_bytes: None,
                    limit_bytes: target.limit_bytes(),
                    encoder: None,
                    attempts: 0,
                    fast_remux: false,
                    hdr_to_sdr: false,
                    target_height: None,
                    target_fps: None,
                    elapsed_ms: 0,
                    status: "error",
                    error: Some(e.to_string()),
                });
            }
        }
    }

    let mut copied = false;
    let mut copy_error = None;
    if auto_copy.unwrap_or(false) && !outputs.is_empty() {
        match copy_files_to_clipboard(&outputs) {
            Ok(()) => copied = true,
            Err(e) => copy_error = Some(e.to_string()),
        }
    }

    Ok(ShrinkBatchResponse {
        ok: all_ok,
        target_mb: target.target_mb(),
        format: out_fmt.ext().to_owned(),
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        copied,
        copy_error,
        items,
    })
}

fn resolve_pdf_output(
    default_base: &Path,
    suffix: &str,
    explicit: Option<String>,
) -> Result<PathBuf, String> {
    if let Some(raw) = explicit.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let mut p = PathBuf::from(raw);
        if p.extension().is_none() {
            p.set_extension("pdf");
        }
        return Ok(p);
    }
    let parent = default_base.parent().unwrap_or(Path::new("."));
    let stem = default_base
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "documento".to_owned());
    Ok(parent.join(format!("{stem}_{suffix}.pdf")))
}

fn cmd_pdf_probe(paths: Vec<String>) -> Result<Vec<PdfInfo>, String> {
    paths
        .into_iter()
        .map(|raw| {
            let p = Path::new(raw.trim());
            if is_cloud_only(p) {
                return Err("PDF solo en la nube (OneDrive CLOUD_ONLY).".into());
            }
            pdf_info(p).map_err(|e| e.to_string())
        })
        .collect()
}

fn cmd_pdf_merge(paths: Vec<String>, output: Option<String>) -> Result<PdfOpResult, String> {
    if paths.len() < 2 {
        return Err("Añade al menos 2 archivos PDF para unir.".into());
    }
    let inputs: Vec<PathBuf> = paths.iter().map(|s| PathBuf::from(s.trim())).collect();
    let out = resolve_pdf_output(&inputs[0], "unido", output)?;
    pdf_merge(&inputs, &out).map_err(|e| e.to_string())
}

fn cmd_pdf_extract(
    path: String,
    pages: String,
    output: Option<String>,
) -> Result<PdfOpResult, String> {
    let src = PathBuf::from(path.trim());
    let out = resolve_pdf_output(&src, "extraido", output)?;
    pdf_extract(&src, &pages, &out).map_err(|e| e.to_string())
}

fn cmd_pdf_rotate(
    path: String,
    pages: String,
    degrees: i64,
    output: Option<String>,
) -> Result<PdfOpResult, String> {
    let src = PathBuf::from(path.trim());
    let out = resolve_pdf_output(&src, &format!("rotado_{degrees}"), output)?;
    pdf_rotate(&src, &pages, degrees, &out).map_err(|e| e.to_string())
}

fn cmd_convert_data_files(
    paths: Vec<String>,
    format: String,
    kind: Option<String>,
    output_dir: Option<String>,
    overwrite: Option<bool>,
) -> Result<ConvertBatchResponse, String> {
    if paths.is_empty() {
        return Err("Añade al menos un archivo para convertir.".into());
    }
    let start = Instant::now();
    let out_dir_path = output_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    if let Some(ref d) = out_dir_path {
        fs::create_dir_all(d).map_err(|e| format!("No se pudo crear la carpeta de salida: {e}"))?;
    }
    let ow = overwrite.unwrap_or(false);
    let mode_hint = kind
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    let mut items = Vec::with_capacity(paths.len());
    let mut all_ok = true;

    let inputs: Vec<_> = paths.iter().map(|p| PathBuf::from(p.trim())).collect();
    let mut batch = TextBatch::new(&inputs, ow);
    for input in inputs {
        let input_bytes = fs::metadata(&input).map(|m| m.len()).unwrap_or(0);
        let ext = ext_of(&input);
        let is_doc = mode_hint == "doc"
            || (mode_hint != "data"
                && matches!(ext.as_str(), "md" | "markdown" | "html" | "htm" | "txt")
                && matches!(
                    format.trim().trim_start_matches('.').to_ascii_lowercase().as_str(),
                    "html" | "htm" | "md" | "markdown" | "txt"
                ));

        let res = if is_doc {
            batch.convert_doc(&input, &format, out_dir_path.as_deref())
        } else {
            batch.convert_data(&input, &format, out_dir_path.as_deref())
        };

        match res {
            Ok(r) => items.push(ConvertItemResult {
                input: input.to_string_lossy().into_owned(),
                output: Some(r.output.to_string_lossy().into_owned()),
                input_bytes: r.input_bytes,
                output_bytes: Some(r.output_bytes),
                status: "done",
                error: None,
            }),
            Err(e) => {
                all_ok = false;
                items.push(ConvertItemResult {
                    input: input.to_string_lossy().into_owned(),
                    output: None,
                    input_bytes,
                    output_bytes: None,
                    status: "error",
                    error: Some(e.to_string()),
                });
            }
        }
    }

    Ok(ConvertBatchResponse {
        ok: all_ok,
        target: format.trim_start_matches('.').to_ascii_lowercase(),
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        items,
    })
}

fn cmd_zip_create(paths: Vec<String>, output: Option<String>) -> Result<ZipCreateResult, String> {
    if paths.is_empty() {
        return Err("Selecciona al menos un archivo o carpeta para comprimir.".into());
    }
    let inputs: Vec<PathBuf> = paths.iter().map(|s| PathBuf::from(s.trim())).collect();
    let out_path = if let Some(raw) = output.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let mut p = PathBuf::from(raw);
        if p.extension().is_none() {
            p.set_extension("zip");
        }
        p
    } else {
        let first = &inputs[0];
        let parent = first.parent().unwrap_or(Path::new("."));
        let stem = if inputs.len() == 1 {
            first
                .file_stem()
                .or_else(|| first.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "archivo".to_owned())
        } else {
            parent
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "archivos".to_owned())
        };
        parent.join(format!("{stem}.zip"))
    };
    zip_create(&inputs, &out_path).map_err(|e| e.to_string())
}

fn cmd_zip_extract(path: String, output_dir: Option<String>) -> Result<ZipExtractResult, String> {
    let zip_path = PathBuf::from(path.trim());
    let dest = if let Some(raw) = output_dir.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        PathBuf::from(raw)
    } else {
        let parent = zip_path.parent().unwrap_or(Path::new("."));
        let stem = zip_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "extraido".to_owned());
        parent.join(stem)
    };
    zip_extract(&zip_path, &dest).map_err(|e| e.to_string())
}

fn cmd_export_pdf_page_png(
    path: String,
    page: u32,
    scale: Option<f32>,
    output: Option<String>,
) -> Result<String, String> {
    let src = PathBuf::from(path.trim());
    let sc = scale.unwrap_or(2.0).clamp(0.25, 6.0);
    let png_bytes = pdf_render_page_png(&src, page, sc).map_err(|e| e.to_string())?;
    let out_path = if let Some(raw) = output.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let mut p = PathBuf::from(raw);
        if p.extension().is_none() {
            p.set_extension("png");
        }
        p
    } else {
        let parent = src.parent().unwrap_or(Path::new("."));
        let stem = src
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "pagina".to_owned());
        parent.join(format!("{stem}_p{page}.png"))
    };
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let parent = out_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    tmp.write_all(&png_bytes).map_err(|e| e.to_string())?;
    let saved = persist_unique(tmp, &out_path).map_err(|e| e.to_string())?;
    Ok(saved.to_string_lossy().into_owned())
}

fn cmd_copy_to_clipboard(paths: Vec<String>) -> Result<CopyResponse, String> {
    let bufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    let count = bufs.len();
    copy_files_to_clipboard(&bufs).map_err(|e| format!("Error al copiar al portapapeles: {e}"))?;
    Ok(CopyResponse { copied: count })
}

fn cmd_system_status() -> SystemStatus {
    let caps = video_capabilities();
    SystemStatus {
        app_version: env!("CARGO_PKG_VERSION"),
        rust_version: env!("NAVAJA_RUSTC_VERSION"),
        cpu_threads: std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1),
        os: env::consts::OS,
        arch: env::consts::ARCH,
        ffmpeg: caps.ffmpeg,
        ffprobe: caps.ffprobe,
        gpu_encoder: caps.gpu_encoder,
        gpu_label: caps.gpu_label,
        image_targets: IMAGE_TARGETS.to_vec(),
        audio_targets: navaja_video::AUDIO_TARGETS
            .iter()
            .map(|&s| s.to_owned())
            .collect(),
        video_formats: vec!["mp4", "webm", "gif"],
        video_presets: caps.presets,
        data_targets: DATA_TARGETS.to_vec(),
        doc_targets: DOC_TARGETS.to_vec(),
        pdf_ready: true,
        default_dir: default_user_dir().to_string_lossy().into_owned(),
        quick_dirs: quick_places(),
        drives: list_drives(),
    }
}

fn metrics_of(window: &tauri::WebviewWindow, state: &AppState) -> WindowMetrics {
    let pos = window.outer_position().ok();
    let size = window.outer_size().ok();
    let is_always_on_top = state
        .always_on_top
        .lock()
        .unwrap()
        .get(window.label())
        .copied()
        .unwrap_or(false);
    WindowMetrics {
        label: window.label().to_owned(),
        hwnd: window_hwnd_u64(window),
        is_fullscreen: window.is_fullscreen().unwrap_or(false),
        is_visible: window.is_visible().unwrap_or(false),
        is_always_on_top,
        hidden_in_tray: state.hidden_in_tray.load(Ordering::Acquire),
        tray_mode: state.tray_mode.load(Ordering::Acquire),
        outer_x: pos.map(|p| p.x).unwrap_or(0),
        outer_y: pos.map(|p| p.y).unwrap_or(0),
        outer_w: size.map(|s| s.width).unwrap_or(0),
        outer_h: size.map(|s| s.height).unwrap_or(0),
        scale_factor: window.scale_factor().unwrap_or(1.0),
    }
}

#[tauri::command]
fn fast_boot_info(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<FastBootInfo, String> {
    let is_main = window.label() == "main";
    if is_main {
        state.frontend_ready.store(true, Ordering::Release);
    }
    let pending_early_drops = if is_main {
        let mut q = state.pending_early_drops.lock().unwrap();
        std::mem::take(&mut *q)
    } else {
        Vec::new()
    };

    let initial_open = if is_main {
        state.initial_open.clone()
    } else {
        None
    };

    let initial_descriptor = if let Some(ref open_path) = initial_open {
        let p = Path::new(open_path);
        state
            .descriptor
            .get_or_init(|| state.ensure_media().and_then(|srv| srv.describe(p).ok()))
            .clone()
    } else {
        None
    };

    let shell_icon_base_url = state
        .ensure_media()
        .map(|srv| srv.shell_icon_base_url());

    Ok(FastBootInfo {
        preloaded: state.preloaded && is_main,
        native_panel: cfg!(windows) && is_main && !state.preloaded,
        app_version: env!("CARGO_PKG_VERSION"),
        rust_version: env!("NAVAJA_RUSTC_VERSION"),
        cpu_threads: std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1),
        os: env::consts::OS,
        arch: env::consts::ARCH,
        default_dir: default_user_dir().to_string_lossy().into_owned(),
        image_targets: IMAGE_TARGETS.to_vec(),
        video_formats: vec!["mp4", "webm", "gif"],
        video_presets: presets_catalog(),
        data_targets: DATA_TARGETS.to_vec(),
        doc_targets: DOC_TARGETS.to_vec(),
        pdf_ready: true,
        hwnd: window_hwnd_u64(&window),
        window_label: window.label().to_owned(),
        tray_mode: state.tray_mode.load(Ordering::Acquire),
        muted: state.muted,
        initial_open,
        initial_descriptor,
        shell_icon_base_url,
        early_drag_active: state.early_drag_active.load(Ordering::Acquire),
        pending_early_drops,
    })
}

#[tauri::command]
fn mark_timing_event(label: String) {
    mark_timing(&label);
}

#[tauri::command]
async fn load_places_and_drives() -> Result<PlacesAndDrives, String> {
    tauri::async_runtime::spawn_blocking(|| PlacesAndDrives {
        quick_dirs: quick_places(),
        drives: list_drives(),
    })
    .await
    .map_err(|e| e.to_string())
}

fn parse_media_kind(kind: &str, path: &Path) -> Result<Kind, String> {
    match kind.trim().to_ascii_lowercase().as_str() {
        "image" => Ok(Kind::Image),
        "audio" => Ok(Kind::Audio),
        "video" => Ok(Kind::Video),
        "" => kind_of(path)
            .filter(|k| matches!(k, Kind::Image | Kind::Audio | Kind::Video))
            .ok_or_else(|| "Tipo de medio no compatible para navegación de carpeta.".to_owned()),
        other => Err(format!("Tipo de medio no soportado: «{other}».")),
    }
}

fn select_media_siblings_from_entries(
    dir: &Path,
    target_name: &str,
    target_kind: Kind,
    mut entries: Vec<Entry>,
    media: Option<&MediaServer>,
) -> MediaSiblingsResponse {
    sort_entries(&mut entries, Sort::Name);

    let base_str = dir.to_string_lossy().into_owned();
    let needs_sep = !base_str.ends_with('\\') && !base_str.ends_with('/');

    let filtered: Vec<(String, String)> = entries
        .into_iter()
        .filter(|e| {
            (e.1 & F_DIR) == 0
                && (e.1 & F_CLOUD) == 0
                && kind_of(&e.0) == Some(target_kind)
        })
        .map(|e| {
            let mut full = String::with_capacity(base_str.len() + 1 + e.0.len());
            full.push_str(&base_str);
            if needs_sep {
                full.push('\\');
            }
            full.push_str(&e.0);
            (full, e.0)
        })
        .collect();

    let index = filtered
        .iter()
        .position(|(_, name)| {
            #[cfg(windows)]
            {
                name.eq_ignore_ascii_case(target_name)
            }
            #[cfg(not(windows))]
            {
                name == target_name
            }
        })
        .unwrap_or(0);

    const PRELOAD_RADIUS: usize = 4;
    let items = filtered
        .into_iter()
        .enumerate()
        .map(|(idx, (full, name))| {
            let media_url = if idx.abs_diff(index) <= PRELOAD_RADIUS {
                media.and_then(|srv| srv.register(Path::new(&full)).ok())
            } else {
                None
            };
            MediaSiblingItem {
                path: full,
                name,
                media_url,
            }
        })
        .collect();

    MediaSiblingsResponse { index, items }
}

fn cmd_list_media_siblings(
    path: String,
    kind: String,
    media: Option<Arc<MediaServer>>,
) -> Result<MediaSiblingsResponse, String> {
    let raw = PathBuf::from(path.trim());
    let target_kind = parse_media_kind(&kind, &raw)?;
    let abs = std::path::absolute(&raw).unwrap_or(raw);
    let dir = abs
        .parent()
        .ok_or_else(|| "No se pudo determinar la carpeta del archivo.".to_owned())?;
    let target_name = abs
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let entries = list_dir(dir).map_err(|e| format!("No se pudo leer la carpeta: {e}"))?;
    Ok(select_media_siblings_from_entries(
        dir,
        &target_name,
        target_kind,
        entries,
        media.as_deref(),
    ))
}

#[tauri::command]
async fn list_media_siblings(
    path: String,
    kind: String,
    state: tauri::State<'_, AppState>,
) -> Result<MediaSiblingsResponse, String> {
    let media = state.ensure_media();
    tauri::async_runtime::spawn_blocking(move || cmd_list_media_siblings(path, kind, media))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_media_descriptor(
    path: String,
    state: tauri::State<'_, AppState>,
) -> Result<MediaDescriptor, String> {
    let media = state.ensure_media();
    tauri::async_runtime::spawn_blocking(move || {
        let srv = media.ok_or_else(|| "Servidor multimedia local no disponible.".to_owned())?;
        srv.describe(Path::new(path.trim()))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn probe_video_plan(
    path: String,
    size: u64,
    mtime_ms: i64,
    state: tauri::State<'_, AppState>,
) -> Result<PlaybackAnalysis, String> {
    let media = state.ensure_media();
    tauri::async_runtime::spawn_blocking(move || {
        let p = PathBuf::from(path.trim());
        if is_cloud_only(&p) {
            return Err("Archivo solo en la nube (OneDrive CLOUD_ONLY): FFprobe omitido.".into());
        }
        let srv = media.ok_or_else(|| "Servidor multimedia local no disponible.".to_owned())?;
        let canon = p.canonicalize().unwrap_or(p.clone());
        let key = VersionKey {
            path: canon.to_string_lossy().into_owned(),
            size,
            mtime_ms,
        };
        if let Some(cached) = srv.cached_plan(&key) {
            return Ok(cached);
        }
        let json = navaja_media::ffprobe(&canon)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "FFprobe no está disponible en PATH.".to_owned())?;
        let ext = ext_of(&canon);
        let mut plan = classify_playback_plan(&json, &ext)?;
        match plan.plan {
            PlaybackPlanKind::Direct => {}
            PlaybackPlanKind::RemuxAudio => {
                plan.transcode_url = Some(
                    srv.register_transcode(&canon, TranscodeMode::AudioToAac)
                        .map_err(|e| e.to_string())?,
                );
            }
            PlaybackPlanKind::TranscodeHevc => {
                plan.transcode_url = Some(
                    srv.register_transcode(&canon, TranscodeMode::HevcToH264)
                        .map_err(|e| e.to_string())?,
                );
            }
            PlaybackPlanKind::TranscodeOther => {
                plan.transcode_url = Some(
                    srv.register_transcode(&canon, TranscodeMode::GenericToH264)
                        .map_err(|e| e.to_string())?,
                );
            }
        }
        srv.cache_plan(key, plan.clone());
        Ok(plan)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn url_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                use std::fmt::Write as _;
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

#[tauri::command]
async fn open_viewer_window(
    path: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<ViewerWindowInfo, String> {
    let id = state.next_viewer_id.fetch_add(1, Ordering::Relaxed) + 1;
    let label = format!("viewer-{id}");
    let clean = path.trim().to_owned();
    let title = Path::new(&clean)
        .file_name()
        .map(|n| format!("Navaja · {}", n.to_string_lossy()))
        .unwrap_or_else(|| "Navaja · Visor".to_owned());
    let url = format!("index.html?viewer=1&path={}", url_encode_query(&clean));

    let mut builder = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(url.into()))
        .title(&title)
        .inner_size(1040.0, 720.0)
        .min_inner_size(640.0, 420.0)
        .theme(Some(tauri::Theme::Dark));
    if let Some(dir) = webview_data_dir() {
        builder = builder.data_directory(dir);
    }
    let win = builder.build().map_err(|e| e.to_string())?;
    let hwnd = window_hwnd_u64(&win);
    #[cfg(windows)]
    if let Ok(raw) = win.hwnd() {
        win_shell::apply_dwm_theme_hwnd(raw.0 as isize, "negro");
    }
    Ok(ViewerWindowInfo {
        label,
        hwnd,
        path: clean,
    })
}

#[tauri::command]
async fn close_viewer_window(label: String, app: tauri::AppHandle) -> Result<(), String> {
    if label == "main" {
        return Err("Usa quit_app o hide_to_tray para la ventana principal.".into());
    }
    if let Some(win) = app.get_webview_window(&label) {
        win.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn get_window_metrics(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> WindowMetrics {
    metrics_of(&window, &state)
}

#[tauri::command]
fn toggle_fullscreen(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<WindowMetrics, String> {
    // Sincronizar la visibilidad de Tao antes de que recalcule los estilos.
    if state.preloaded && window.label() == "main" {
        window.show().map_err(|e| e.to_string())?;
    }
    let cur = window.is_fullscreen().unwrap_or(false);
    window.set_fullscreen(!cur).map_err(|e| e.to_string())?;
    Ok(metrics_of(&window, &state))
}

#[tauri::command]
fn set_tray_mode(enabled: bool, state: tauri::State<'_, AppState>) -> bool {
    state.tray_mode.store(enabled, Ordering::Release);
    enabled
}

#[tauri::command]
fn hide_to_tray(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<WindowMetrics, String> {
    state.hidden_in_tray.store(true, Ordering::Release);
    let host = window
        .app_handle()
        .get_window(window.label())
        .ok_or("Ventana cerrada")?;
    instance::hide(&host).map_err(|e| e.to_string())?;
    mark_timing("oculta en bandeja");
    Ok(metrics_of(&window, &state))
}

#[tauri::command]
fn restore_from_tray(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<WindowMetrics, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "No existe la ventana principal.".to_owned())?;
    state.hidden_in_tray.store(false, Ordering::Release);
    win.show().map_err(|e| e.to_string())?;
    let _ = win.unminimize();
    let _ = win.set_focus();
    mark_timing("vuelta desde bandeja");
    Ok(metrics_of(&win, &state))
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn list_open_windows(app: tauri::AppHandle) -> Vec<String> {
    app.webview_windows().keys().cloned().collect()
}

#[tauri::command]
async fn list_directory(
    path: String,
    sort: Option<String>,
    dirs_first: Option<bool>,
    state: tauri::State<'_, AppState>,
) -> Result<ListDirResponse, String> {
    let delay = state.delay_list_ms;
    tauri::async_runtime::spawn_blocking(move || cmd_list_directory(path, sort, dirs_first, delay))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn search_directory(
    root: String,
    pattern: String,
    limit: Option<usize>,
) -> Result<SearchDirResponse, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_search_directory(root, pattern, limit))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn hash_file(path: String) -> Result<HashResponse, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_hash_file(path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn probe_files(paths: Vec<String>) -> Result<Vec<FileProbeItem>, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_probe_files(paths))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn quick_look(
    path: String,
    state: tauri::State<'_, AppState>,
) -> Result<QuickLookResponse, String> {
    let media = state.ensure_media();
    tauri::async_runtime::spawn_blocking(move || cmd_quick_look(path, media))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn rename_file(
    path: String,
    new_name: String,
    state: tauri::State<'_, AppState>,
) -> Result<String, String> {
    let undo = state.undo_stack.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let old_path = PathBuf::from(path.trim());
        let new_path = rename_entry(&old_path, new_name.trim()).map_err(|e| e.to_string())?;
        undo.lock().unwrap().push(UndoAction::Rename {
            pairs: vec![(old_path, new_path.clone())],
        });
        Ok(new_path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn create_directory(
    parent: String,
    name: String,
    state: tauri::State<'_, AppState>,
) -> Result<String, String> {
    let undo = state.undo_stack.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let created = create_folder(Path::new(parent.trim()), name.trim()).map_err(|e| e.to_string())?;
        undo.lock().unwrap().push(UndoAction::CreateDir {
            path: created.clone(),
        });
        Ok(created.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn batch_rename_plan(
    paths: Vec<String>,
    template: String,
) -> Result<BatchRenamePlan, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bufs: Vec<PathBuf> = paths.into_iter().map(|s| PathBuf::from(s.trim())).collect();
        Ok(navaja_fs::batch_rename_plan(&bufs, &template))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn batch_rename_apply(
    paths: Vec<String>,
    template: String,
    state: tauri::State<'_, AppState>,
) -> Result<BatchRenameResult, String> {
    let undo = state.undo_stack.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let bufs: Vec<PathBuf> = paths.into_iter().map(|s| PathBuf::from(s.trim())).collect();
        let res = navaja_fs::batch_rename_apply(&bufs, &template).map_err(|e| e.to_string())?;
        if !res.renamed.is_empty() {
            let pairs = res
                .renamed
                .iter()
                .map(|(a, b)| (PathBuf::from(a), PathBuf::from(b)))
                .collect();
            undo.lock().unwrap().push(UndoAction::Rename { pairs });
        }
        Ok(res)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn duplicate_files(paths: Vec<String>) -> Result<DuplicateFilesResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bufs: Vec<PathBuf> = paths.into_iter().map(|s| PathBuf::from(s.trim())).collect();
        navaja_fs::duplicate_files(&bufs).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct MoveReport {
    steps: Vec<MoveStep>,
    error: Option<String>,
}

fn move_selection(paths: Vec<String>, dest: &Path, undo: &Mutex<UndoStack>) -> MoveReport {
    let mut steps = Vec::with_capacity(paths.len());
    let mut error = None;
    for path in paths {
        match move_entries(&[PathBuf::from(&path)], dest, false, false) {
            Ok(moved) => steps.extend(moved),
            Err(e) => {
                error = Some(format!("«{path}»: {e}"));
                break;
            }
        }
    }
    if !steps.is_empty() {
        let pairs = steps.iter().map(|s| (PathBuf::from(&s.from), PathBuf::from(&s.to))).collect();
        undo.lock().unwrap().push(UndoAction::Move { pairs });
    }
    MoveReport { steps, error }
}

#[tauri::command]
async fn move_files(
    paths: Vec<String>,
    dest_dir: String,
    state: tauri::State<'_, AppState>,
) -> Result<MoveReport, String> {
    let undo = state.undo_stack.clone();
    tauri::async_runtime::spawn_blocking(move || move_selection(paths, Path::new(&dest_dir), &undo))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn undo_last_action(state: tauri::State<'_, AppState>) -> Result<UndoOutcome, String> {
    let undo = state.undo_stack.clone();
    tauri::async_runtime::spawn_blocking(move || {
        undo.lock()
            .unwrap()
            .undo_last()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_shell_icon(
    path: String,
    size: Option<i32>,
    state: tauri::State<'_, AppState>,
) -> Result<Option<String>, String> {
    let media = state.ensure_media();
    tauri::async_runtime::spawn_blocking(move || {
        let sz = size.unwrap_or(32).clamp(16, 128);
        let p = Path::new(path.trim());
        if win_shell::get_shell_icon_png(p, sz).is_none() {
            return Ok(None);
        }
        let Some(srv) = media else {
            return Ok(None);
        };
        let url = format!(
            "{}?path={}&size={sz}",
            srv.shell_icon_base_url(),
            url_encode_query(path.trim())
        );
        Ok(Some(url))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn start_drag_out(
    paths: Vec<String>,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    let bufs: Vec<PathBuf> = paths
        .into_iter()
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.exists())
        .collect();
    if bufs.is_empty() {
        return Ok(false);
    }
    let dropped_by_us = state.dropped_by_us.clone();
    let dropped_until = state.dropped_by_us_until.clone();
    dropped_by_us.store(true, Ordering::Release);
    *dropped_until.lock().unwrap() = Some(Instant::now() + Duration::from_secs(120));

    let (tx, rx) = std::sync::mpsc::channel::<bool>();
    let run_res = app.run_on_main_thread(move || {
        let ok = win_shell::start_drag_out_files(&bufs);
        let _ = tx.send(ok);
    });
    if let Err(e) = run_res {
        dropped_by_us.store(false, Ordering::Release);
        *dropped_until.lock().unwrap() = None;
        return Err(e.to_string());
    }

    let ok = tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(false))
        .await
        .unwrap_or(false);
    dropped_by_us.store(false, Ordering::Release);
    *dropped_until.lock().unwrap() = Some(Instant::now() + Duration::from_millis(400));
    Ok(ok)
}

#[tauri::command]
fn set_always_on_top(
    pinned: bool,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<WindowMetrics, String> {
    #[cfg(windows)]
    {
        let raw = window.hwnd().map_err(|e| e.to_string())?;
        if !win_shell::set_always_on_top_hwnd(raw.0 as isize, pinned) {
            return Err("No se pudo actualizar el estado fijado de la ventana.".into());
        }
    }
    #[cfg(not(windows))]
    {
        window
            .set_always_on_top(pinned)
            .map_err(|e| e.to_string())?;
    }
    state
        .always_on_top
        .lock()
        .unwrap()
        .insert(window.label().to_owned(), pinned);
    Ok(metrics_of(&window, &state))
}

#[tauri::command]
fn show_in_main_explorer(path: String, app: tauri::AppHandle) -> Result<(), String> {
    instance::show(&app, None);
    if let Some(main_win) = app.get_window("main") {
        let _ = main_win.emit_to("main", "navaja-reveal-in-explorer", path);
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RecentDirEntry {
    path: String,
    visits: u32,
    last_ts: u64,
}

fn recent_dirs_file() -> Option<PathBuf> {
    if let Some(home) = env::var_os("NAVAJA_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(home).join("recent_dirs.json"));
    }
    if let Some(local) = env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(local).join("Navaja").join("recent_dirs.json"));
    }
    None
}

fn read_recent_dirs_disk() -> Vec<RecentDirEntry> {
    let Some(file) = recent_dirs_file() else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(file) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn write_recent_dirs_disk(items: &[RecentDirEntry]) {
    let Some(file) = recent_dirs_file() else {
        return;
    };
    if let Some(parent) = file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(items) {
        let _ = fs::write(file, json);
    }
}

#[tauri::command]
async fn load_recent_dirs() -> Result<Vec<RecentDirEntry>, String> {
    tauri::async_runtime::spawn_blocking(read_recent_dirs_disk)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn record_recent_dir(path: String) -> Result<Vec<RecentDirEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let clean = path.trim();
        if clean.is_empty() {
            return read_recent_dirs_disk();
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut items = read_recent_dirs_disk();
        if let Some(existing) = items.iter_mut().find(|e| e.path.eq_ignore_ascii_case(clean)) {
            existing.visits = existing.visits.saturating_add(1);
            existing.last_ts = now;
            existing.path = clean.to_owned();
        } else {
            items.push(RecentDirEntry {
                path: clean.to_owned(),
                visits: 1,
                last_ts: now,
            });
        }
        items.sort_by(|a, b| b.last_ts.cmp(&a.last_ts).then_with(|| b.visits.cmp(&a.visits)));
        items.truncate(40);
        write_recent_dirs_disk(&items);
        items
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn trash_files(paths: Vec<String>) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bufs: Vec<PathBuf> = paths.into_iter().map(|s| PathBuf::from(s.trim())).collect();
        let count = bufs.len();
        trash_paths(&bufs).map_err(|e| e.to_string())?;
        Ok(count)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_file_default(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        open_default(Path::new(path.trim())).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn reveal_file(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        reveal_in_explorer(Path::new(path.trim())).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn convert_images(
    paths: Vec<String>,
    format: String,
    quality: Option<u8>,
    max_side: Option<u32>,
    background: Option<String>,
    output_dir: Option<String>,
    overwrite: Option<bool>,
) -> Result<ConvertBatchResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        cmd_convert_images(
            paths, format, quality, max_side, background, output_dir, overwrite,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn transform_image_cmd(
    path: String,
    target: Option<String>,
    quality: Option<u8>,
    max_side: Option<u32>,
    background: Option<String>,
    rotate: Option<u16>,
    flip_h: Option<bool>,
    flip_v: Option<bool>,
    crop: Option<navaja_image::CropRect>,
    output_dir: Option<String>,
    overwrite: Option<bool>,
) -> Result<ConvertJobResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let start = Instant::now();
        let src = Path::new(path.trim());
        let ext = ext_of(src);
        let target = target
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(if IMAGE_TARGETS.contains(&ext.as_str()) {
                &ext
            } else {
                "jpg"
            });
        let opts = image_options(quality, max_side, background, output_dir, overwrite)?;
        let transform = navaja_image::Transform {
            rotate: rotate.unwrap_or(0),
            flip_h: flip_h.unwrap_or(false),
            flip_v: flip_v.unwrap_or(false),
            crop,
        };
        let input_bytes = fs::metadata(src).map_err(|e| e.to_string())?.len();
        let out = navaja_image::transform_image(src, target, &opts, &transform)
            .map_err(|e| e.to_string())?;
        Ok(ConvertJobResult {
            ok: true,
            input: src.to_string_lossy().into_owned(),
            output: out.to_string_lossy().into_owned(),
            input_bytes,
            output_bytes: fs::metadata(&out).map_err(|e| e.to_string())?.len(),
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
            error: None,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn convert_audio_files(
    paths: Vec<String>,
    target: String,
    bitrate_kbps: Option<u32>,
    output_dir: Option<String>,
    overwrite: Option<bool>,
) -> Result<ConvertBatchResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let start = Instant::now();
        let inputs: Vec<PathBuf> = paths.iter().map(|s| PathBuf::from(s.trim())).collect();
        let opts = navaja_video::AudioConvertOptions {
            bitrate_kbps: bitrate_kbps.unwrap_or(192),
            output_dir: optional_dir(output_dir),
            overwrite: overwrite.unwrap_or(false),
        };
        let results = navaja_video::convert_audio_batch(&inputs, &target, &opts)
            .map_err(|e| e.to_string())?;
        Ok(batch_response(
            &inputs,
            &target,
            start,
            results.into_iter().map(|r| r.map(|info| info.output)),
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn shrink_videos(
    paths: Vec<String>,
    preset_or_mb: String,
    format: Option<String>,
    gpu: Option<bool>,
    keep_fps: Option<bool>,
    output_dir: Option<String>,
    auto_copy: Option<bool>,
) -> Result<ShrinkBatchResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        cmd_shrink_videos(
            paths,
            preset_or_mb,
            format,
            gpu,
            keep_fps,
            output_dir,
            auto_copy,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_probe(paths: Vec<String>) -> Result<Vec<PdfInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_pdf_probe(paths))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_merge_cmd(paths: Vec<String>, output: Option<String>) -> Result<PdfOpResult, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_pdf_merge(paths, output))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_extract_cmd(
    path: String,
    pages: String,
    output: Option<String>,
) -> Result<PdfOpResult, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_pdf_extract(path, pages, output))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_rotate_cmd(
    path: String,
    pages: String,
    degrees: i64,
    output: Option<String>,
) -> Result<PdfOpResult, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_pdf_rotate(path, pages, degrees, output))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_sign_cmd(
    path: String,
    page: u32,
    rgba: Vec<u8>,
    img_width: u32,
    img_height: u32,
    rect: navaja_pdf::PdfSignatureRect,
    output: Option<String>,
) -> Result<PdfOpResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(path.trim());
        let sign = |out: &Path| {
            navaja_pdf::pdf_add_signature_rgba(&src, page, &rgba, img_width, img_height, rect, out)
                .map_err(|e| e.to_string())
        };
        if let Some(raw) = output.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return sign(Path::new(raw));
        }
        let mut name = src
            .file_stem()
            .ok_or("Falta el nombre del PDF.")?
            .to_owned();
        name.push(" (firmado).pdf");
        sign(&src.with_file_name(name))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn search_pdf_text(path: String, query: String) -> Result<Vec<PdfSearchMatch>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_search_text(Path::new(path.trim()), &query).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn extract_pdf_text(path: String, page: u32) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_extract_text(Path::new(path.trim()), page).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn export_pdf_page_png(
    path: String,
    page: u32,
    scale: Option<f32>,
    output: Option<String>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        cmd_export_pdf_page_png(path, page, scale, output)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn convert_data_files(
    paths: Vec<String>,
    format: String,
    kind: Option<String>,
    output_dir: Option<String>,
    overwrite: Option<bool>,
) -> Result<ConvertBatchResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        cmd_convert_data_files(paths, format, kind, output_dir, overwrite)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn zip_create_cmd(
    paths: Vec<String>,
    output: Option<String>,
) -> Result<ZipCreateResult, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_zip_create(paths, output))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn zip_extract_cmd(
    path: String,
    output_dir: Option<String>,
) -> Result<ZipExtractResult, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_zip_extract(path, output_dir))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn copy_to_clipboard(paths: Vec<String>) -> Result<CopyResponse, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_copy_to_clipboard(paths))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_window_theme(theme: String, window: tauri::Window) -> Result<(), String> {
    let target = match theme.trim().to_ascii_lowercase().as_str() {
        "claro" | "crema" => tauri::Theme::Light,
        _ => tauri::Theme::Dark,
    };
    let _ = window.set_theme(Some(target));
    #[cfg(windows)]
    if let Ok(raw) = window.hwnd() {
        win_shell::apply_dwm_theme_hwnd(raw.0 as isize, &theme);
    }
    Ok(())
}

#[tauri::command]
async fn windows_integration_status() -> Result<win_shell::WindowsIntegrationStatus, String> {
    tauri::async_runtime::spawn_blocking(win_shell::windows_integration_status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn windows_integration_apply(
    context_menu: bool,
    desktop_shortcut: bool,
    quick_start: bool,
    lang: Option<String>,
) -> Result<win_shell::WindowsIntegrationStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        win_shell::windows_integration_apply(
            context_menu,
            desktop_shortcut,
            quick_start,
            lang.as_deref().unwrap_or("es"),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn system_status() -> Result<SystemStatus, String> {
    tauri::async_runtime::spawn_blocking(cmd_system_status)
        .await
        .map_err(|e| e.to_string())
}

fn webview_data_dir() -> Option<PathBuf> {
    if let Some(wv) = env::var_os("WEBVIEW2_USER_DATA_FOLDER") {
        let p = PathBuf::from(wv);
        let _ = fs::create_dir_all(&p);
        return Some(p);
    }
    if let Some(home) = env::var_os("NAVAJA_HOME") {
        let p = PathBuf::from(home).join("webview");
        let _ = fs::create_dir_all(&p);
        return Some(p);
    }
    None
}

fn attach_parent_console_if_needed() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

fn run_smoke() -> Result<Value, String> {
    let start = Instant::now();

    // 1. Verificar recursos embebidos de Tauri v2
    let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
    let required_assets = [
        "index.html",
        "app.css",
        "app.js",
        "fonts/barlow-latin-400-normal.woff2",
        "fonts/jetbrains-mono-latin-400-normal.woff2",
    ];
    let mut asset_bytes = serde_json::Map::new();
    for key in required_assets {
        let asset = context
            .assets()
            .get(&key.into())
            .ok_or_else(|| format!("Falta el recurso embebido «{key}»."))?;
        if asset.is_empty() {
            return Err(format!("Recurso embebido vacío: «{key}»."));
        }
        asset_bytes.insert(key.to_owned(), json!(asset.len()));
    }
    let index_asset = context.assets().get(&"index.html".into()).unwrap();
    let html = String::from_utf8_lossy(index_asset.as_ref());
    if !html.contains("Navaja") || !html.contains("app.css") || !html.contains("app.js") {
        return Err("index.html embebido no tiene la estructura esperada.".into());
    }

    // 2. Verificar list_directory, search_directory, hash_file, probe_files, convert_images
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let sub = create_folder(tmp.path(), "muestra").map_err(|e| e.to_string())?;
    let txt = sub.join("aguja_smoke.txt");
    fs::write(&txt, b"abc").map_err(|e| e.to_string())?;
    let renamed = rename_entry(&txt, "aguja_smoke_ok.txt").map_err(|e| e.to_string())?;

    let png = tmp.path().join("cuadro.png");
    image::RgbaImage::from_pixel(64, 48, image::Rgba([242, 242, 239, 255]))
        .save(&png)
        .map_err(|e| e.to_string())?;

    let listed = cmd_list_directory(tmp.path().to_string_lossy().into_owned(), None, Some(true), 0)?;
    if listed.total < 2 {
        return Err("list_directory devolvió menos entradas de las esperadas.".into());
    }

    let searched = cmd_search_directory(
        tmp.path().to_string_lossy().into_owned(),
        "*aguja*".to_owned(),
        Some(50),
    )?;
    if searched.count != 1 {
        return Err(format!(
            "search_directory esperaba 1 resultado y devolvió {}.",
            searched.count
        ));
    }

    let hashed = cmd_hash_file(renamed.to_string_lossy().into_owned())?;
    if hashed.sha256 != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" {
        return Err("hash_file no coincide con SHA-256('abc').".into());
    }

    let out_dir = tmp.path().join("salida");
    let converted = cmd_convert_images(
        vec![png.to_string_lossy().into_owned()],
        "jpg".to_owned(),
        Some(85),
        Some(32),
        Some("#0b0b0c".to_owned()),
        Some(out_dir.to_string_lossy().into_owned()),
        Some(true),
    )?;
    if !converted.ok || converted.items.len() != 1 {
        return Err("convert_images falló en la prueba smoke.".into());
    }
    let out_jpg = converted.items[0]
        .output
        .clone()
        .ok_or_else(|| "convert_images no devolvió ruta de salida.".to_owned())?;
    let probed = cmd_probe_files(vec![out_jpg.clone()])?;
    let img_meta = probed[0]
        .image
        .as_ref()
        .ok_or_else(|| "probe_files no devolvió metadatos de imagen.".to_owned())?;
    if img_meta.width != 32 || img_meta.height != 24 {
        return Err(format!(
            "Dimensiones inesperadas tras reescalado: {}x{}",
            img_meta.width, img_meta.height
        ));
    }

    // 3. Verificar navaja-pdf (merge + extract + render hayro + search)
    let pdf_a = tmp.path().join("doc_a.pdf");
    let pdf_b = tmp.path().join("doc_b.pdf");
    navaja_pdf::create_synthetic_pdf(&pdf_a, 3, Some("Smoke A"), Some("Navaja"))
        .map_err(|e| e.to_string())?;
    navaja_pdf::create_synthetic_pdf(&pdf_b, 2, Some("Smoke B"), None)
        .map_err(|e| e.to_string())?;
    let merged_pdf = tmp.path().join("merged.pdf");
    let merge_res = pdf_merge(&[pdf_a.clone(), pdf_b], &merged_pdf).map_err(|e| e.to_string())?;
    if merge_res.pages != 5 {
        return Err(format!(
            "pdf_merge esperaba 5 páginas, obtuvo {}",
            merge_res.pages
        ));
    }
    let extracted_pdf = tmp.path().join("extracted.pdf");
    let extract_res =
        pdf_extract(&merged_pdf, "1-2, 5", &extracted_pdf).map_err(|e| e.to_string())?;
    if extract_res.pages != 3 {
        return Err(format!(
            "pdf_extract esperaba 3 páginas, obtuvo {}",
            extract_res.pages
        ));
    }
    let rendered_png = pdf_render_page_png(&pdf_a, 1, 1.0).map_err(|e| e.to_string())?;
    if !rendered_png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("pdf_render_page_png no devolvió un PNG válido.".into());
    }
    let pdf_hits = pdf_search_text(&pdf_a, "Pagina 2").map_err(|e| e.to_string())?;
    if pdf_hits.len() != 1 || pdf_hits[0].page != 2 {
        return Err("pdf_search_text no encontró la coincidencia esperada.".into());
    }

    // 3b. Verificar navaja-convert (datos CSV->JSON y ZIP crear/extraer)
    let sample_csv = tmp.path().join("tabla.csv");
    fs::write(&sample_csv, "Nombre,Nota\nAna,España\n").map_err(|e| e.to_string())?;
    let data_res = convert_data_file(&sample_csv, "json", None, true).map_err(|e| e.to_string())?;
    if !data_res.output.exists() {
        return Err("convert_data_file no creó el JSON esperado.".into());
    }
    let zip_out = tmp.path().join("pack.zip");
    let zip_created =
        zip_create(&[sample_csv, data_res.output.clone()], &zip_out).map_err(|e| e.to_string())?;
    if zip_created.files != 2 {
        return Err("zip_create no empaquetó los 2 archivos esperados.".into());
    }
    let zip_dest = tmp.path().join("unzipped");
    let zip_extracted = zip_extract(&zip_out, &zip_dest).map_err(|e| e.to_string())?;
    if zip_extracted.files != 2 {
        return Err("zip_extract no extrajo los 2 archivos esperados.".into());
    }

    // 4. Verificar drives + quick_places + planificador de vídeo + OneDrive guard
    let drives = list_drives();
    if drives.is_empty() {
        return Err("list_drives devolvió una lista vacía.".into());
    }
    let places = quick_places();
    if places.is_empty() {
        return Err("quick_places devolvió una lista vacía.".into());
    }
    if is_cloud_only(Path::new(&out_jpg)) {
        return Err("Un archivo local temporal no puede ser CLOUD_ONLY.".into());
    }

    let sample_video = VideoInfo {
        duration_secs: 60.0,
        width: 1920,
        height: 1080,
        fps: 60.0,
        video_codec: "hevc".into(),
        video_index: 0,
        audio_tracks: vec![navaja_video::AudioTrack {
            index: 1,
            codec: "aac".into(),
        }],
        is_hdr: false,
        color_transfer: Some("bt709".into()),
        size_bytes: 80_000_000,
        is_mp4: true,
    };
    let plan = plan_limit(
        &sample_video,
        &ShrinkOptions {
            target: TargetLimit::Preset(Preset::Discord),
            ..Default::default()
        },
    )?;
    if plan.target_fps != Some(30) || plan.limit_bytes != 20_000_000 {
        return Err("plan_limit no aplicó el plan esperado para Discord 20 MB.".into());
    }

    // 5. Verificar descriptor versionado (ruta, tamaño, mtime) y clasificación HEVC/Direct
    let media_srv = MediaServer::start().ok().map(Arc::new);
    let desc = media_srv
        .as_ref()
        .ok_or_else(|| "MediaServer no arrancó.".to_owned())?
        .describe(Path::new(&out_jpg))
        .map_err(|e| e.to_string())?;
    if desc.media_url.is_none() || desc.cloud_only || desc.version.is_empty() {
        return Err("MediaDescriptor versionado incompleto.".into());
    }
    let ql = cmd_quick_look(out_jpg, media_srv)?;
    if ql.media_url.is_none() {
        return Err("quick_look no registró URL local para la imagen.".into());
    }

    let hevc_plan = classify_playback_plan(
        &json!({
            "format": {"duration": "2.0"},
            "streams": [
                {"codec_type": "video", "codec_name": "hevc", "width": 1280, "height": 720},
                {"codec_type": "audio", "codec_name": "aac"}
            ]
        }),
        "mov",
    )?;
    if hevc_plan.plan != PlaybackPlanKind::TranscodeHevc {
        return Err("HEVC debe separarse explícitamente como TranscodeHevc.".into());
    }

    let status = cmd_system_status();
    Ok(json!({
        "ok": true,
        "mode": "smoke",
        "elapsed_ms": (start.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
        "assets": asset_bytes,
        "checks": {
            "list_directory": { "total": listed.total, "elapsed_ms": listed.elapsed_ms },
            "search_directory": { "count": searched.count, "elapsed_ms": searched.elapsed_ms },
            "hash_file": { "sha256_ok": true, "elapsed_ms": hashed.elapsed_ms },
            "convert_images": { "ok": converted.ok, "out_dims": format!("{}x{}", img_meta.width, img_meta.height), "elapsed_ms": converted.elapsed_ms },
            "pdf_merge_extract": { "merged_pages": merge_res.pages, "extracted_pages": extract_res.pages, "render_png_bytes": rendered_png.len(), "search_hits": pdf_hits.len() },
            "convert_data_and_zip": { "data_out_bytes": data_res.output_bytes, "zip_files": zip_created.files, "unzip_files": zip_extracted.files },
            "drives_and_places": { "drives": drives.len(), "quick_places": places.len() },
            "quick_look": { "media_url_ok": ql.media_url.is_some(), "elapsed_ms": ql.elapsed_ms },
            "versioned_descriptor": { "version": desc.version, "cloud_only": desc.cloud_only },
            "hevc_plan": { "plan": hevc_plan.plan, "is_hevc": hevc_plan.is_hevc },
            "video_plan_discord": { "video_kbps": plan.video_kbps, "audio_kbps": plan.audio_kbps, "target_fps": plan.target_fps }
        },
        "system": {
            "app_version": status.app_version,
            "rust_version": status.rust_version,
            "cpu_threads": status.cpu_threads,
            "ffmpeg": status.ffmpeg,
            "ffprobe": status.ffprobe,
            "gpu_encoder": status.gpu_encoder,
            "image_targets": status.image_targets.len(),
            "video_presets": status.video_presets.len(),
            "pdf_ready": status.pdf_ready
        }
    }))
}

fn main() -> ExitCode {
    mark_timing("proceso");

    if env::args_os().any(|a| a == "--smoke") {
        attach_parent_console_if_needed();
        return match run_smoke() {
            Ok(report) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_else(|_| report.to_string())
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{}", json!({ "ok": false, "error": err }));
                ExitCode::FAILURE
            }
        };
    }

    let initial_open = parse_initial_open_arg();
    let preloaded = env::args_os().any(|a| a == "--precargar");
    let Ok(addr) = instance::address() else {
        return ExitCode::FAILURE;
    };
    let listener = if preloaded {
        match std::net::TcpListener::bind(addr) {
            Ok(listener) => Some(listener),
            Err(_) => return ExitCode::FAILURE,
        }
    } else {
        if instance::forward(addr, &instance::Request::new(initial_open.as_deref())).is_ok() {
            return ExitCode::SUCCESS;
        }
        None
    };
    let tray_mode = Arc::new(AtomicBool::new(
        preloaded || env::var("NAVAJA_TRAY").ok().as_deref() == Some("1"),
    ));
    let hidden_in_tray = Arc::new(AtomicBool::new(preloaded));
    let frontend_ready = Arc::new(AtomicBool::new(false));
    let early_drag_active = Arc::new(AtomicBool::new(false));
    let pending_early_drops = Arc::new(Mutex::new(Vec::<String>::new()));
    let media_cell = Arc::new(OnceLock::<Option<Arc<MediaServer>>>::new());
    let delay_list_ms = parse_env_u64("NAVAJA_DELAY_LIST_MS");
    let muted = env::var("NAVAJA_MUTED").ok().as_deref() == Some("1");

    // Pre-cargar un único MediaServer en paralelo con la creación del WebView2 (nunca bloquea el arranque).
    let media_bg = media_cell.clone();
    let descriptor = Arc::new(OnceLock::new());
    let ready = descriptor.clone();
    let path = initial_open.clone();
    std::thread::spawn(move || {
        let server = media_bg.get_or_init(start_media_server_with_icons);
        if let (Some(srv), Some(path)) = (server, path) {
            ready.get_or_init(|| srv.describe(Path::new(&path)).ok());
        }
    });

    #[cfg(windows)]
    let preview = initial_open
        .clone()
        .filter(|_| !preloaded)
        .map(startup::prepare);
    let open_for_setup = initial_open.clone();
    let dropped_by_us = Arc::new(AtomicBool::new(false));
    let dropped_by_us_until = Arc::new(Mutex::new(None::<Instant>));
    let state = AppState {
        descriptor,
        preloaded,
        media: media_cell,
        initial_open,
        tray_mode: tray_mode.clone(),
        hidden_in_tray: hidden_in_tray.clone(),
        frontend_ready: frontend_ready.clone(),
        early_drag_active: early_drag_active.clone(),
        pending_early_drops: pending_early_drops.clone(),
        dropped_by_us: dropped_by_us.clone(),
        dropped_by_us_until: dropped_by_us_until.clone(),
        undo_stack: Arc::new(Mutex::new(UndoStack::new())),
        always_on_top: Arc::new(Mutex::new(HashMap::new())),
        delay_list_ms,
        muted,
        next_viewer_id: Arc::new(AtomicUsize::new(0)),
    };

    let result = tauri::Builder::default()
        .manage(state)
        .manage(instance::Inbox(Mutex::new(Some(Vec::new()))))
        .setup(move |app| {
            let url = if open_for_setup.is_some() {
                "index.html?viewer=1"
            } else {
                "index.html"
            };
            let title = open_for_setup
                .as_deref()
                .and_then(|p| Path::new(p).file_name())
                .map(|n| format!("Navaja · {}", n.to_string_lossy()))
                .unwrap_or_else(|| "Navaja".to_owned());
            let dark = tauri::window::Color(11, 11, 12, 255);
            let win = tauri::window::WindowBuilder::new(app, "main")
                .title(&title)
                .inner_size(1280.0, 800.0)
                .min_inner_size(960.0, 600.0)
                .visible(if cfg!(windows) { false } else { !preloaded })
                .focused(false)
                .background_color(dark)
                .theme(Some(tauri::Theme::Dark))
                .build()?;
            #[cfg(windows)]
            if let Ok(raw) = win.hwnd() {
                win_shell::apply_dwm_theme_hwnd(raw.0 as isize, "negro");
            }
            mark_timing("ventana creada");
            if let Some(listener) = listener {
                instance::tray(app)?;
                instance::serve(listener, app.handle().clone());
            } else {
                #[cfg(windows)]
                startup::install(win.hwnd()?.0.cast(), preview)?;
                #[cfg(not(windows))]
                win.set_focus()?;
            }
            let mut builder =
                tauri::webview::WebviewBuilder::new("main", WebviewUrl::App(url.into()))
                    .auto_resize()
                    .focused(false)
                    .background_color(dark);
            if let Some(dir) = webview_data_dir() {
                builder = builder.data_directory(dir);
            }
            let view = win.add_child(
                builder,
                tauri::PhysicalPosition::new(0, 0),
                win.inner_size()?,
            )?;
            view.set_size(win.inner_size()?)?;
            mark_timing("webview creada");
            Ok(())
        })
        .on_webview_event(move |webview, event| {
            let window = webview.window();
            let own_drag = dropped_by_us.load(Ordering::Acquire)
                || dropped_by_us_until
                    .lock()
                    .unwrap()
                    .is_some_and(|until| Instant::now() < until);
            if own_drag {
                return;
            }
            match event {
                tauri::WebviewEvent::DragDrop(DragDropEvent::Enter { .. }) => {
                    if window.label() == "main" && !frontend_ready.load(Ordering::Acquire) {
                        early_drag_active.store(true, Ordering::Release);
                    }
                }
                tauri::WebviewEvent::DragDrop(DragDropEvent::Leave) => {
                    if window.label() == "main" {
                        early_drag_active.store(false, Ordering::Release);
                    }
                }
                tauri::WebviewEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                    if window.label() == "main" {
                        early_drag_active.store(false, Ordering::Release);
                        let strs: Vec<String> = paths
                            .iter()
                            .map(|p| p.to_string_lossy().into_owned())
                            .collect();
                        if !frontend_ready.load(Ordering::Acquire) {
                            let mut q = pending_early_drops.lock().unwrap();
                            for s in strs {
                                if !q.iter().any(|e| e.eq_ignore_ascii_case(&s)) {
                                    q.push(s);
                                }
                            }
                        } else {
                            let _ = window.emit("navaja-native-drop", strs);
                        }
                    }
                }
                _ => {}
            }
        })
        .on_window_event(move |window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                if window.label() == "main" {
                    if tray_mode.load(Ordering::Acquire) {
                        api.prevent_close();
                        hidden_in_tray.store(true, Ordering::Release);
                        let _ = instance::hide(window);
                        mark_timing("oculta en bandeja");
                    } else {
                        // Cierre limpio inmediato: no reabrir ni dejar procesos WebView2 colgados.
                        mark_timing("cierre solicitado");
                        window.app_handle().exit(0);
                    }
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            fast_boot_info,
            finish_startup,
            instance::resident_ready,
            mark_timing_event,
            load_places_and_drives,
            open_media_descriptor,
            list_media_siblings,
            probe_video_plan,
            open_viewer_window,
            close_viewer_window,
            get_window_metrics,
            toggle_fullscreen,
            set_tray_mode,
            hide_to_tray,
            restore_from_tray,
            quit_app,
            list_open_windows,
            list_directory,
            search_directory,
            hash_file,
            probe_files,
            quick_look,
            rename_file,
            create_directory,
            batch_rename_plan,
            batch_rename_apply,
            duplicate_files,
            move_files,
            undo_last_action,
            get_shell_icon,
            start_drag_out,
            set_always_on_top,
            show_in_main_explorer,
            load_recent_dirs,
            record_recent_dir,
            trash_files,
            open_file_default,
            reveal_file,
            convert_images,
            transform_image_cmd,
            convert_audio_files,
            shrink_videos,
            pdf_probe,
            pdf_merge_cmd,
            pdf_extract_cmd,
            pdf_rotate_cmd,
            pdf_sign_cmd,
            search_pdf_text,
            extract_pdf_text,
            export_pdf_page_png,
            convert_data_files,
            zip_create_cmd,
            zip_extract_cmd,
            copy_to_clipboard,
            set_window_theme,
            windows_integration_status,
            windows_integration_apply,
            system_status,
        ])
        .run(tauri::generate_context!());

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error al iniciar Navaja Desktop: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_move_can_be_undone_without_touching_a_collision() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("destino");
        fs::create_dir(&dest).unwrap();
        let a = tmp.path().join("a.txt");
        fs::write(&a, "nuevo").unwrap();
        fs::write(dest.join("a.txt"), "previo").unwrap();
        let undo = Mutex::new(UndoStack::new());
        let paths = ["a.txt","falta.txt"].map(|s| tmp.path().join(s).to_string_lossy().into_owned());
        let report = move_selection(paths.to_vec(), &dest, &undo);
        assert!(report.error.is_some());
        assert_eq!(report.steps.len(), 1);
        assert!(report.steps[0].collision_renamed);
        assert_eq!(undo.lock().unwrap().undo_last().unwrap().undone.len(), 1);
        assert_eq!(fs::read(a).unwrap(), b"nuevo");
        assert_eq!(fs::read(dest.join("a.txt")).unwrap(), b"previo");
        assert!(!dest.join("a (1).txt").exists());
    }

    #[test]
    fn transform_defaults_to_input_format_and_rotates_crop() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("foto.png");
        image::RgbImage::new(8, 6).save(&path).unwrap();
        let crop = navaja_image::CropRect {
            x: 1,
            y: 1,
            width: 4,
            height: 3,
        };
        let result = tauri::async_runtime::block_on(transform_image_cmd(
            path.to_string_lossy().into_owned(),
            Some("  ".into()),
            None,
            None,
            None,
            Some(90),
            Some(true),
            None,
            Some(crop),
            None,
            None,
        ))
        .unwrap();
        assert!(result.ok && result.error.is_none());
        assert_ne!(result.input, result.output);
        assert_eq!(ext_of(&result.output), "png");
        assert_eq!(image::image_dimensions(&result.output).unwrap(), (3, 4));
        assert_eq!(result.input_bytes, path.metadata().unwrap().len());
        assert_eq!(
            result.output_bytes,
            fs::metadata(result.output).unwrap().len()
        );
    }

    #[test]
    fn sign_pdf_reserves_unique_names_and_cleans_failed_outputs() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("nota.pdf");
        navaja_pdf::create_synthetic_pdf(&path, 1, None, None).unwrap();
        let sign = |page| {
            tauri::async_runtime::block_on(pdf_sign_cmd(
                path.to_string_lossy().into_owned(),
                page,
                vec![0, 0, 0, 255],
                1,
                1,
                navaja_pdf::PdfSignatureRect {
                    x: 0.1,
                    y: 0.2,
                    width: 0.4,
                    height: 0.2,
                },
                Some(" ".into()),
            ))
        };
        assert!(sign(2).is_err());
        let first = sign(1).unwrap();
        assert_eq!(first.output, tmp.path().join("nota (firmado).pdf"));
        assert_eq!(
            sign(1).unwrap().output,
            tmp.path().join("nota (firmado) (1).pdf")
        );
        assert!(first.output.is_file());
    }

    #[test]
    fn smoke_verification_passes() {
        let report = run_smoke().expect("smoke check should pass");
        assert_eq!(report["ok"], true);
        assert_eq!(report["checks"]["search_directory"]["count"], 1);
        assert_eq!(report["checks"]["convert_images"]["out_dims"], "32x24");
        assert_eq!(report["checks"]["pdf_merge_extract"]["merged_pages"], 5);
        assert_eq!(report["checks"]["pdf_merge_extract"]["extracted_pages"], 3);
        assert_eq!(report["checks"]["hevc_plan"]["is_hevc"], true);
        assert!(
            report["checks"]["drives_and_places"]["drives"]
                .as_u64()
                .unwrap()
                >= 1
        );
        assert!(
            report["checks"]["drives_and_places"]["quick_places"]
                .as_u64()
                .unwrap()
                >= 1
        );
    }

    #[test]
    fn list_media_siblings_natural_order_and_preload_window() {
        let tmp = tempfile::tempdir().unwrap();
        for i in [10, 2, 1, 12, 3, 4, 5, 6, 7, 8, 9, 11] {
            fs::write(tmp.path().join(format!("foto{i}.jpg")), b"jpg").unwrap();
        }
        fs::write(tmp.path().join("nota.txt"), b"txt").unwrap();
        fs::write(tmp.path().join("clip.mp4"), b"mp4").unwrap();
        fs::create_dir(tmp.path().join("sub")).unwrap();

        let srv = Arc::new(MediaServer::start().unwrap());
        let target = tmp.path().join("foto6.jpg");
        let res = cmd_list_media_siblings(
            target.to_string_lossy().into_owned(),
            "image".to_owned(),
            Some(srv),
        )
        .unwrap();

        let names: Vec<&str> = res.items.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "foto1.jpg",
                "foto2.jpg",
                "foto3.jpg",
                "foto4.jpg",
                "foto5.jpg",
                "foto6.jpg",
                "foto7.jpg",
                "foto8.jpg",
                "foto9.jpg",
                "foto10.jpg",
                "foto11.jpg",
                "foto12.jpg"
            ]
        );
        assert_eq!(res.index, 5);
        for (idx, item) in res.items.iter().enumerate() {
            if idx.abs_diff(5) <= 4 {
                assert!(
                    item.media_url.is_some(),
                    "esperaba media_url para vecino cercano {idx}"
                );
            } else {
                assert!(
                    item.media_url.is_none(),
                    "no esperaba media_url fuera de ventana ±4 en {idx}"
                );
            }
        }
    }

    #[test]
    fn list_media_siblings_skips_cloud_only_and_dirs() {
        let dir = Path::new(r"C:\muestra");
        let entries = vec![
            Entry("carpeta".into(), F_DIR, 0, 0),
            Entry("pista10.mp3".into(), 0, 100, 0),
            Entry("pista2.mp3".into(), F_CLOUD, 200, 0),
            Entry("pista1.wav".into(), 0, 300, 0),
            Entry("pista3.flac".into(), 0, 400, 0),
            Entry("nube.ogg".into(), F_CLOUD, 500, 0),
            Entry("foto.jpg".into(), 0, 600, 0),
        ];
        let res = select_media_siblings_from_entries(dir, "pista3.flac", Kind::Audio, entries, None);
        let names: Vec<&str> = res.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["pista1.wav", "pista3.flac", "pista10.mp3"]);
        assert_eq!(res.index, 1);
    }

    fn write_wav(wav: &Path) {
        // Cabecera RIFF/WAVE mínima válida con 16 bytes de datos PCM
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&52u32.to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&8000u32.to_le_bytes());
        bytes.extend_from_slice(&16000u32.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 16]);
        fs::write(wav, &bytes).unwrap();
    }

    #[test]
    fn audio_conversion_reports_each_output() {
        if !navaja_video::ffmpeg_available() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let wav = tmp.path().join("tono.wav");
        write_wav(&wav);
        let result = tauri::async_runtime::block_on(convert_audio_files(
            vec![wav.to_string_lossy().into_owned()],
            ".FLAC".into(),
            None,
            None,
            None,
        ))
        .unwrap();
        assert!(result.ok, "{result:?}");
        assert_eq!(result.target, "flac");
        assert_eq!(result.items[0].status, "done");
        assert!(result.items[0].output_bytes.unwrap() > 0);
        assert!(wav.with_extension("flac").is_file());
    }

    #[test]
    fn audio_descriptor_and_http_range_206() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpStream;

        let tmp = tempfile::tempdir().unwrap();
        let wav = tmp.path().join("tono.wav");
        write_wav(&wav);

        let srv = MediaServer::start().unwrap();
        let desc = srv.describe(&wav).unwrap();
        assert_eq!(desc.kind, Some(Kind::Audio));
        assert!(!desc.cloud_only);
        let url = desc.media_url.expect("audio debe tener media_url");

        let rest = url.strip_prefix("http://").unwrap();
        let (addr, req_path) = rest.split_once('/').unwrap();
        let mut stream = TcpStream::connect(addr).unwrap();
        write!(
            stream,
            "GET /{req_path} HTTP/1.1\r\nHost: {addr}\r\nRange: bytes=0-3\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut resp = Vec::new();
        stream.read_to_end(&mut resp).unwrap();
        let resp_str = String::from_utf8_lossy(&resp);
        assert!(resp_str.starts_with("HTTP/1.1 206"), "esperaba 206: {resp_str}");
        assert!(resp_str.contains("Content-Range: bytes 0-3/"), "{resp_str}");
        assert!(resp.ends_with(b"RIFF"), "payload parcial inesperado");
    }
}
