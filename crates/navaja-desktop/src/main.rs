#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use navaja_core::{Kind, ext_of, human_size, kind_of};
use navaja_fs::{F_DIR, Sort, list_dir, search_dir, sha256_file, sort_entries};
use navaja_image::{Options as ImageOptions, TARGETS as IMAGE_TARGETS, convert_batch, parse_background};
use navaja_video::{
    OutputFormat, Preset, PresetInfo, ShrinkOptions, TargetLimit, VideoInfo,
    copy_files_to_clipboard, plan_limit, probe_video, shrink_batch, video_capabilities,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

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
    image: Option<navaja_image::Probe>,
    video: Option<VideoInfo>,
    ffprobe: Option<Value>,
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
    video_formats: Vec<&'static str>,
    video_presets: Vec<PresetInfo>,
    default_dir: String,
    quick_dirs: Vec<QuickDir>,
}

#[derive(Debug, Clone, Serialize)]
struct QuickDir {
    label: &'static str,
    path: String,
}

fn default_user_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

fn quick_directories() -> Vec<QuickDir> {
    let base = default_user_dir();
    let candidates = [
        ("Inicio", base.clone()),
        ("Escritorio", base.join("Desktop")),
        ("Escritorio", base.join("OneDrive").join("Escritorio")),
        ("Descargas", base.join("Downloads")),
        ("Documentos", base.join("Documents")),
        ("Documentos", base.join("OneDrive").join("Documents")),
    ];
    let mut out = Vec::new();
    let mut seen_labels = std::collections::HashSet::new();
    for (label, path) in candidates {
        if path.is_dir() && seen_labels.insert(label) {
            out.push(QuickDir {
                label,
                path: path.to_string_lossy().into_owned(),
            });
        }
    }
    out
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

fn cmd_list_directory(path: String, sort: Option<String>) -> Result<ListDirResponse, String> {
    let start = Instant::now();
    let dir = if path.trim().is_empty() {
        default_user_dir()
    } else {
        PathBuf::from(path.trim())
    };
    let canonical = std::path::absolute(&dir).unwrap_or(dir);
    let mut entries = list_dir(&canonical).map_err(|e| format!("No se pudo leer la carpeta: {e}"))?;
    sort_entries(&mut entries, parse_sort(sort.as_deref()));

    let parent = canonical
        .parent()
        .map(|p| p.to_string_lossy().into_owned());
    let mapped: Vec<DirEntryDto> = entries
        .into_iter()
        .map(|e| {
            let is_dir = (e.1 & F_DIR) != 0;
            let full = canonical.join(&e.0);
            let ext = if is_dir { String::new() } else { ext_of(&full) };
            let kind = if is_dir { None } else { kind_of(&full) };
            DirEntryDto {
                name: e.0,
                full_path: full.to_string_lossy().into_owned(),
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
        path: canonical.to_string_lossy().into_owned(),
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
    let cap = limit.unwrap_or(300).clamp(1, 5000);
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
                    image: None,
                    video: None,
                    ffprobe: None,
                    error: Some(e.to_string()),
                });
                continue;
            }
        };
        let size = meta.len();
        let mut image = None;
        let mut video = None;
        let mut ffprobe = None;
        let mut error = None;

        match kind {
            Some(Kind::Image) => match navaja_image::probe(&p) {
                Ok(info) => image = Some(info),
                Err(e) => error = Some(e.to_string()),
            },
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
            image,
            video,
            ffprobe,
            error,
        });
    }
    Ok(out)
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
    let bg = match background.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(hex) => parse_background(hex)?,
        None => [255, 255, 255],
    };
    let opts = ImageOptions {
        quality: quality.unwrap_or(85),
        max_side: max_side.unwrap_or(0),
        background: bg,
        overwrite: overwrite.unwrap_or(false),
        output_dir: output_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from),
    };
    let results = convert_batch(&inputs, &format, &opts).map_err(|e| e.to_string())?;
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

    Ok(ConvertBatchResponse {
        ok: all_ok,
        target: format.trim_start_matches('.').to_ascii_lowercase(),
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        items,
    })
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
        video_formats: vec!["mp4", "gif"],
        video_presets: caps.presets,
        default_dir: default_user_dir().to_string_lossy().into_owned(),
        quick_dirs: quick_directories(),
    }
}

#[tauri::command]
async fn list_directory(path: String, sort: Option<String>) -> Result<ListDirResponse, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_list_directory(path, sort))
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
            paths,
            format,
            quality,
            max_side,
            background,
            output_dir,
            overwrite,
        )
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
async fn copy_to_clipboard(paths: Vec<String>) -> Result<CopyResponse, String> {
    tauri::async_runtime::spawn_blocking(move || cmd_copy_to_clipboard(paths))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn system_status() -> Result<SystemStatus, String> {
    tauri::async_runtime::spawn_blocking(cmd_system_status)
        .await
        .map_err(|e| e.to_string())
}

fn attach_parent_console_if_needed() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        // SAFETY: si el proceso fue lanzado desde una consola interactiva, adjunta stdout/stderr;
        // si stdout ya está redirigido a una tubería, Win32 conserva el handle heredado.
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

fn run_smoke() -> Result<Value, String> {
    let start = Instant::now();

    // 1. Verificar que los recursos embebidos de Tauri v2 existen y contienen la UI monocroma.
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
    let index_asset = context
        .assets()
        .get(&"index.html".into())
        .unwrap();
    let html = String::from_utf8_lossy(index_asset.as_ref());
    if !html.contains("Navaja") || !html.contains("app.css") || !html.contains("app.js") {
        return Err("index.html embebido no tiene la estructura esperada.".into());
    }

    // 2. Verificar list_directory, search_directory, hash_file, probe_files y convert_images.
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let sub = tmp.path().join("muestra");
    fs::create_dir_all(&sub).map_err(|e| e.to_string())?;
    let txt = sub.join("aguja_smoke.txt");
    fs::write(&txt, b"abc").map_err(|e| e.to_string())?;

    let png = tmp.path().join("cuadro.png");
    image::RgbaImage::from_pixel(64, 48, image::Rgba([242, 242, 239, 255]))
        .save(&png)
        .map_err(|e| e.to_string())?;

    let listed = cmd_list_directory(tmp.path().to_string_lossy().into_owned(), None)?;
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

    let hashed = cmd_hash_file(txt.to_string_lossy().into_owned())?;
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

    // 3. Verificar planificador puro de vídeo (Discord 20 MB, 60 fps -> 30 fps)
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

    // 4. Diagnóstico del sistema
    let status = cmd_system_status();
    let _ = Path::new(&out_jpg);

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
            "video_presets": status.video_presets.len()
        }
    }))
}

fn main() -> ExitCode {
    if env::args().any(|a| a == "--smoke") {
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

    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_directory,
            search_directory,
            hash_file,
            probe_files,
            convert_images,
            shrink_videos,
            copy_to_clipboard,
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
    fn smoke_verification_passes() {
        let report = run_smoke().expect("smoke check should pass");
        assert_eq!(report["ok"], true);
        assert_eq!(report["checks"]["search_directory"]["count"], 1);
        assert_eq!(report["checks"]["convert_images"]["out_dims"], "32x24");
    }
}
