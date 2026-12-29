use navaja_core::{Kind, ext_of, kind_of};
use navaja_fs::is_cloud_only;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque},
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    net::SocketAddr,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::UNIX_EPOCH,
};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub fn mime_type(path: &Path) -> &'static str {
    match ext_of(path).as_str() {
        "oga" | "ogg" | "opus" => "audio/ogg",
        "m4a" | "m4b" => "audio/mp4",
        "weba" => "audio/webm",
        "mka" => "audio/x-matroska",
        "jpe" | "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "apng" | "png" => "image/png",
        "ogv" => "video/ogg",
        "3g2" => "video/3gpp2",
        "mp3" => "audio/mpeg",
        "aac" => "audio/aac",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "mp4" | "m4v" | "mov" | "3gp" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "avif" => "image/avif",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        _ => mime_guess::from_path(path)
            .first_raw()
            .unwrap_or("application/octet-stream"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackPlanKind {
    Direct,
    RemuxAudio,
    TranscodeHevc,
    TranscodeOther,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlaybackAnalysis {
    pub plan: PlaybackPlanKind,
    pub video_codec: String,
    pub audio_codecs: Vec<String>,
    pub has_audio: bool,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration_secs: f64,
    pub rotation: i32,
    pub is_hevc: bool,
    pub needs_transcode: bool,
    pub transcode_url: Option<String>,
}

/// Descriptor versionado por `(ruta, tamaño, mtime)` para entregar URL y metadatos
/// en la primera entrega al visor abierto y evitar lecturas redundantes o desactualizadas.
#[derive(Debug, Clone, Serialize)]
pub struct MediaDescriptor {
    pub path: String,
    pub name: String,
    pub ext: String,
    pub kind: Option<Kind>,
    pub size: u64,
    pub mtime_ms: i64,
    pub version: String,
    pub cloud_only: bool,
    pub media_url: Option<String>,
    pub preload_native_hint: bool,
    pub cached_plan: Option<PlaybackAnalysis>,
    pub page_count: Option<usize>,
    pub pdf_page_base_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VersionKey {
    pub path: String,
    pub size: u64,
    pub mtime_ms: i64,
}

impl VersionKey {
    pub fn token_string(&self) -> String {
        format!("{}|{}|{}", self.path, self.size, self.mtime_ms)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscodeMode {
    HevcToH264,
    AudioToAac,
    GenericToH264,
}

#[derive(Debug, Clone)]
enum ResourceEntry {
    File(PathBuf),
    Transcode { path: PathBuf, mode: TranscodeMode },
    Pdf(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PdfPageCacheKey {
    resource: String,
    page: u32,
    scale_centi: u32,
}

const PLAN_CACHE_CAP: usize = 64;
const URL_CACHE_CAP: usize = 128;
const PDF_PAGE_CACHE_CAP: usize = 48;
const IMAGE_CACHE_CAP: usize = 16;
const IMAGE_CACHE_BYTES: usize = 128 * 1024 * 1024;

pub type ShellIconProvider = Arc<dyn Fn(&Path, i32) -> Option<Arc<Vec<u8>>> + Send + Sync>;

#[derive(Default)]
struct ServerRegistry {
    resources: HashMap<String, ResourceEntry>,
    url_by_version: HashMap<VersionKey, String>,
    url_order: VecDeque<VersionKey>,
    pdf_url_by_version: HashMap<VersionKey, String>,
    pdf_url_order: VecDeque<VersionKey>,
    pdf_page_cache: HashMap<PdfPageCacheKey, Arc<Vec<u8>>>,
    pdf_page_order: VecDeque<PdfPageCacheKey>,
    images: VecDeque<(VersionKey, Arc<Vec<u8>>)>,
    plan_by_version: HashMap<VersionKey, PlaybackAnalysis>,
    plan_order: VecDeque<VersionKey>,
    shell_icon_route: String,
    shell_icon_provider: Option<ShellIconProvider>,
}

fn random_id() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
}

fn file_version(path: &Path) -> io::Result<(u64, i64)> {
    let meta = fs::metadata(path)?;
    if !meta.is_file() {
        return Err(io::Error::other("Se necesita un archivo."));
    }
    let size = meta.len();
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Ok((size, mtime_ms))
}

fn stream_rotation(video: &Value) -> i32 {
    if let Some(side_data) = video.get("side_data_list").and_then(Value::as_array) {
        for sd in side_data {
            if let Some(rot) = sd.get("rotation").and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            }) {
                return ((-rot).round() as i32).rem_euclid(360);
            }
        }
    }
    if let Some(rot) = video
        .get("tags")
        .and_then(|t| t.get("rotate"))
        .and_then(|v| v.as_str().and_then(|s| s.parse::<i32>().ok()))
    {
        return rot.rem_euclid(360);
    }
    0
}

fn is_direct_container(ext: &str) -> bool {
    matches!(ext, "mp4" | "mov" | "m4v" | "mkv" | "webm")
}

fn is_direct_video_codec(codec: &str) -> bool {
    matches!(codec, "h264" | "avc1" | "vp8" | "vp9" | "av1")
}

fn is_direct_audio_codec(codec: &str) -> bool {
    matches!(
        codec,
        "aac" | "mp3" | "opus" | "vorbis" | "flac"
    ) || codec.starts_with("pcm_")
}

fn parse_fps(video: &Value) -> f64 {
    for key in ["avg_frame_rate", "r_frame_rate"] {
        if let Some(raw) = video.get(key).and_then(Value::as_str) {
            if let Some((num, den)) = raw.split_once('/') {
                if let (Ok(n), Ok(d)) = (num.trim().parse::<f64>(), den.trim().parse::<f64>())
                    && d > 0.0
                    && n > 0.0
                {
                    let fps = n / d;
                    if fps.is_finite() && fps >= 1.0 && fps <= 240.0 {
                        return fps;
                    }
                }
            } else if let Ok(fps) = raw.trim().parse::<f64>()
                && fps.is_finite()
                && fps >= 1.0
                && fps <= 240.0
            {
                return fps;
            }
        }
    }
    30.0
}

/// Clasifica un vídeo analizado con FFprobe separando explícitamente HEVC con transcodificación,
/// remux solo-audio (p. ej. H.264 + ALAC) y reproducción directa nativa en WebView2.
pub fn classify_playback_plan(json: &Value, ext: &str) -> Result<PlaybackAnalysis, String> {
    let streams = json
        .get("streams")
        .and_then(Value::as_array)
        .ok_or_else(|| "FFprobe no devolvió pistas.".to_owned())?;

    let video = streams
        .iter()
        .find(|s| {
            s.get("codec_type").and_then(Value::as_str) == Some("video")
                && s.get("disposition")
                    .and_then(|d| d.get("attached_pic"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    == 0
        })
        .ok_or_else(|| "El archivo no tiene pista de vídeo.".to_owned())?;

    let video_codec = video
        .get("codec_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let raw_w = video.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
    let raw_h = video.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
    let rotation = stream_rotation(video);
    let (width, height) = if matches!(rotation, 90 | 270) {
        (raw_h, raw_w)
    } else {
        (raw_w, raw_h)
    };
    let fps = parse_fps(video);
    let duration_secs = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        })
        .unwrap_or(0.0);

    let mut audio_codecs = Vec::new();
    for s in streams {
        if s.get("codec_type").and_then(Value::as_str) == Some("audio") {
            let codec = s
                .get("codec_name")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_ascii_lowercase();
            audio_codecs.push(codec);
        }
    }
    let has_audio = !audio_codecs.is_empty();
    let audio_ok = audio_codecs.iter().all(|c| is_direct_audio_codec(c));
    let is_hevc = matches!(video_codec.as_str(), "hevc" | "h265" | "hev1" | "hvc1");
    let ext_low = ext.trim_start_matches('.').to_ascii_lowercase();

    let plan = if is_hevc {
        PlaybackPlanKind::TranscodeHevc
    } else if is_direct_container(&ext_low) && is_direct_video_codec(&video_codec) && audio_ok {
        PlaybackPlanKind::Direct
    } else if is_direct_video_codec(&video_codec) && !audio_ok {
        PlaybackPlanKind::RemuxAudio
    } else {
        PlaybackPlanKind::TranscodeOther
    };

    Ok(PlaybackAnalysis {
        plan,
        video_codec,
        audio_codecs,
        has_audio,
        width,
        height,
        fps,
        duration_secs,
        rotation,
        is_hevc,
        needs_transcode: plan != PlaybackPlanKind::Direct,
        transcode_url: None,
    })
}

pub struct MediaServer {
    server: Arc<Server>,
    reg: Arc<RwLock<ServerRegistry>>,
    token: String,
    addr: SocketAddr,
    stopped: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl MediaServer {
    pub fn start() -> io::Result<Self> {
        let server = Arc::new(Server::http(("127.0.0.1", 0)).map_err(io::Error::other)?);
        let addr = server.server_addr().to_ip().unwrap();
        let token = random_id()?;
        let mut initial_reg = ServerRegistry::default();
        initial_reg.shell_icon_route = format!("/shell-icon/{token}");
        let reg = Arc::new(RwLock::new(initial_reg));
        let stopped = Arc::new(AtomicBool::new(false));
        let workers = (0..4)
            .map(|_| {
                let server = server.clone();
                let reg = reg.clone();
                let stopped = stopped.clone();
                thread::spawn(move || {
                    while !stopped.load(Ordering::Acquire) {
                        let Ok(req) = server.recv() else { break };
                        let _ = serve(req, &reg);
                    }
                })
            })
            .collect();
        Ok(Self {
            server,
            reg,
            token,
            addr,
            stopped,
            workers,
        })
    }

    /// Devuelve la URL de sesión. Ninguna parte de la petición se interpreta como ruta.
    pub fn register(&self, path: &Path) -> io::Result<String> {
        if is_cloud_only(path) {
            return Err(io::Error::other(
                "Archivo solo en la nube (OneDrive CLOUD_ONLY): no se descarga para vista previa.",
            ));
        }
        let canon = path.canonicalize()?;
        let (size, mtime_ms) = file_version(&canon)?;
        let key = VersionKey {
            path: canon.to_string_lossy().into_owned(),
            size,
            mtime_ms,
        };
        if let Some(existing) = self.reg.read().unwrap().url_by_version.get(&key).cloned() {
            return Ok(existing);
        }
        let resource = format!("/{}/{}", self.token, random_id()?);
        let url = format!("http://{}{resource}", self.addr);
        let mut reg = self.reg.write().unwrap();
        reg.resources
            .insert(resource, ResourceEntry::File(canon));
        if reg.url_order.len() >= URL_CACHE_CAP
            && let Some(old_key) = reg.url_order.pop_front()
        {
            reg.url_by_version.remove(&old_key);
        }
        reg.url_by_version.insert(key.clone(), url.clone());
        reg.url_order.push_back(key);
        Ok(url)
    }

    /// Registra un endpoint `/pdf-page/<token>/<id>` para renderizar páginas PDF bajo demanda en PNG con caché LRU.
    pub fn register_pdf(&self, path: &Path) -> io::Result<String> {
        if is_cloud_only(path) {
            return Err(io::Error::other(
                "PDF solo en la nube (OneDrive CLOUD_ONLY): no se descarga para lectura.",
            ));
        }
        let canon = path.canonicalize()?;
        let (size, mtime_ms) = file_version(&canon)?;
        let key = VersionKey {
            path: canon.to_string_lossy().into_owned(),
            size,
            mtime_ms,
        };
        if let Some(existing) = self
            .reg
            .read()
            .unwrap()
            .pdf_url_by_version
            .get(&key)
            .cloned()
        {
            return Ok(existing);
        }
        let resource = format!("/pdf-page/{}/{}", self.token, random_id()?);
        let url = format!("http://{}{resource}", self.addr);
        let mut reg = self.reg.write().unwrap();
        reg.resources
            .insert(resource, ResourceEntry::Pdf(canon));
        if reg.pdf_url_order.len() >= URL_CACHE_CAP
            && let Some(old_key) = reg.pdf_url_order.pop_front()
        {
            reg.pdf_url_by_version.remove(&old_key);
        }
        reg.pdf_url_by_version.insert(key.clone(), url.clone());
        reg.pdf_url_order.push_back(key);
        Ok(url)
    }

    /// Construye el descriptor completo versionado por `(ruta, tamaño, mtime)` en una sola entrega,
    /// sin bloquear en FFprobe y protegiendo archivos OneDrive `CLOUD_ONLY`.
    pub fn describe(&self, path: &Path) -> io::Result<MediaDescriptor> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let ext = ext_of(path);
        let kind = kind_of(path);
        if is_cloud_only(path) {
            let meta = fs::metadata(path).ok();
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime_ms = meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let path_s = path.to_string_lossy().into_owned();
            let key = VersionKey {
                path: path_s.clone(),
                size,
                mtime_ms,
            };
            return Ok(MediaDescriptor {
                path: path_s,
                name,
                ext,
                kind,
                size,
                mtime_ms,
                version: key.token_string(),
                cloud_only: true,
                media_url: None,
                preload_native_hint: false,
                cached_plan: None,
                page_count: None,
                pdf_page_base_url: None,
            });
        }
        let canon = path.canonicalize()?;
        let (size, mtime_ms) = file_version(&canon)?;
        let path_s = canon.to_string_lossy().into_owned();
        let key = VersionKey {
            path: path_s.clone(),
            size,
            mtime_ms,
        };
        let url = self.register(&canon)?;
        let cached_plan = self.reg.read().unwrap().plan_by_version.get(&key).cloned();
        let preload_native_hint = kind == Some(Kind::Video) && is_direct_container(&ext);
        let (page_count, pdf_page_base_url) = if kind == Some(Kind::Pdf) {
            let pages = navaja_pdf::pdf_info(&canon).ok().map(|i| i.pages);
            let base = self.register_pdf(&canon).ok();
            (pages, base)
        } else {
            (None, None)
        };
        Ok(MediaDescriptor {
            path: path_s,
            name,
            ext,
            kind,
            size,
            mtime_ms,
            version: key.token_string(),
            cloud_only: false,
            media_url: Some(url),
            preload_native_hint,
            cached_plan,
            page_count,
            pdf_page_base_url,
        })
    }

    /// Registra una ruta de transcodificación al vuelo `/tx/<token>/<id>` para HEVC o audio incompatible.
    pub fn register_transcode(&self, path: &Path, mode: TranscodeMode) -> io::Result<String> {
        if is_cloud_only(path) {
            return Err(io::Error::other(
                "Archivo solo en la nube (OneDrive CLOUD_ONLY).",
            ));
        }
        let canon = path.canonicalize()?;
        let resource = format!("/tx/{}/{}", self.token, random_id()?);
        let url = format!("http://{}{resource}", self.addr);
        self.reg
            .write()
            .unwrap()
            .resources
            .insert(resource, ResourceEntry::Transcode { path: canon, mode });
        Ok(url)
    }

    pub fn set_shell_icon_provider(&self, provider: ShellIconProvider) {
        self.reg.write().unwrap().shell_icon_provider = Some(provider);
    }

    pub fn shell_icon_base_url(&self) -> String {
        format!("http://{}/shell-icon/{}", self.addr, self.token)
    }

    pub fn cached_plan(&self, key: &VersionKey) -> Option<PlaybackAnalysis> {
        self.reg.read().unwrap().plan_by_version.get(key).cloned()
    }

    pub fn cache_plan(&self, key: VersionKey, plan: PlaybackAnalysis) {
        let mut reg = self.reg.write().unwrap();
        if reg.plan_order.len() >= PLAN_CACHE_CAP
            && let Some(old) = reg.plan_order.pop_front()
        {
            reg.plan_by_version.remove(&old);
        }
        reg.plan_by_version.insert(key.clone(), plan);
        reg.plan_order.push_back(key);
    }
}

impl Drop for MediaServer {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        for _ in &self.workers {
            self.server.unblock()
        }
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

fn range(header: &str, len: u64) -> Option<(u64, u64)> {
    let last = len.checked_sub(1)?;
    let (a, b) = header.trim().strip_prefix("bytes=")?.split_once('-')?;
    let number = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<u64>().ok())
            .flatten()
    };
    let (start, end) = if a.is_empty() {
        (len.saturating_sub(number(b)?), last)
    } else {
        (
            number(a)?,
            if b.is_empty() {
                last
            } else {
                last.min(number(b)?)
            },
        )
    };
    (start <= end).then_some((start, end))
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).unwrap()
}

fn spawn_transcode_stream(path: &Path, mode: TranscodeMode) -> io::Result<std::process::Child> {
    let mut cmd = Command::new("ffmpeg");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args(["-hide_banner", "-v", "error", "-nostdin", "-i"])
        .arg(path);
    match mode {
        TranscodeMode::AudioToAac => {
            cmd.args([
                "-c:v",
                "copy",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-movflags",
                "frag_keyframe+empty_moov+default_base_moof",
                "-f",
                "mp4",
                "pipe:1",
            ]);
        }
        TranscodeMode::HevcToH264 | TranscodeMode::GenericToH264 => {
            cmd.args([
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-tune",
                "zerolatency",
                "-pix_fmt",
                "yuv420p",
                "-g",
                "30",
                "-c:a",
                "aac",
                "-b:a",
                "160k",
                "-movflags",
                "frag_keyframe+empty_moov+default_base_moof",
                "-f",
                "mp4",
                "pipe:1",
            ]);
        }
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn image_png(path: &Path, reg: &RwLock<ServerRegistry>) -> io::Result<Arc<Vec<u8>>> {
    let (size, mtime_ms) = file_version(path)?;
    let key = VersionKey {
        path: path.to_string_lossy().into_owned(),
        size,
        mtime_ms,
    };
    {
        let images = &mut reg.write().unwrap().images;
        if let Some(i) = images.iter().position(|(k, _)| k == &key) {
            let (_, hit) = images.remove(i).unwrap();
            images.push_back((key, hit.clone()));
            return Ok(hit);
        }
    }

    // La decodificación a resolución completa no debe bloquear otras peticiones.
    let png = Arc::new(navaja_image::decode_to_png_bytes(path, 0)?);
    if png.len() <= IMAGE_CACHE_BYTES {
        let images = &mut reg.write().unwrap().images;
        images.retain(|(k, _)| k != &key);
        images.push_back((key, png.clone()));
        while images.len() > IMAGE_CACHE_CAP
            || images.iter().map(|(_, p)| p.len()).sum::<usize>() > IMAGE_CACHE_BYTES
        {
            images.pop_front();
        }
    }
    Ok(png)
}

fn serve(req: Request, reg: &RwLock<ServerRegistry>) -> io::Result<()> {
    if *req.method() == Method::Options {
        let headers = vec![
            header("Access-Control-Allow-Origin", "*"),
            header("Access-Control-Allow-Methods", "GET, HEAD, OPTIONS"),
            header("Access-Control-Allow-Headers", "Range"),
            header(
                "Access-Control-Expose-Headers",
                "Content-Range, Accept-Ranges, Content-Length",
            ),
            header("Access-Control-Max-Age", "3600"),
        ];
        return req.respond(Response::new(
            StatusCode(204),
            headers,
            io::empty(),
            Some(0),
            None,
        ));
    }
    if !matches!(req.method(), Method::Get | Method::Head) {
        return req.respond(Response::empty(405));
    }
    let (clean_url, query_str) = req.url().split_once('?').unwrap_or((req.url(), ""));
    let icon_provider = {
        let guard = reg.read().unwrap();
        if clean_url == guard.shell_icon_route {
            guard.shell_icon_provider.clone()
        } else {
            None
        }
    };
    if let Some(provider) = icon_provider {
        let mut target_path = String::new();
        let mut size_px: i32 = 32;
        for pair in query_str.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k == "path" {
                    target_path = percent_decode(v);
                } else if k == "size"
                    && let Ok(sz) = v.parse::<i32>()
                {
                    size_px = sz.clamp(16, 128);
                }
            }
        }
        if target_path.is_empty() {
            return req.respond(Response::empty(400));
        }
        let Some(png) = provider(Path::new(&target_path), size_px) else {
            return req.respond(Response::empty(404));
        };
        let headers = vec![
            header("Cache-Control", "private, max-age=3600"),
            header("Content-Type", "image/png"),
            header("Access-Control-Allow-Origin", "*"),
        ];
        let len = png.len();
        return req.respond(
            Response::new(
                StatusCode(200),
                headers,
                io::Cursor::new(png.as_ref().clone()),
                Some(len),
                None,
            )
            .with_chunked_threshold(usize::MAX),
        );
    }

    let entry = reg.read().unwrap().resources.get(clean_url).cloned();
    let Some(entry) = entry else {
        return req.respond(Response::empty(404));
    };

    match entry {
        ResourceEntry::Pdf(path) => {
            let mut page: u32 = 1;
            let mut scale: f32 = 1.5;
            for pair in query_str.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    if k == "page"
                        && let Ok(p) = v.parse::<u32>()
                    {
                        page = p;
                    } else if k == "scale"
                        && let Ok(s) = v.parse::<f32>()
                        && s.is_finite()
                    {
                        scale = s.clamp(0.15, 6.0);
                    }
                }
            }
            let scale_centi = (scale * 100.0).round() as u32;
            let cache_key = PdfPageCacheKey {
                resource: clean_url.to_owned(),
                page,
                scale_centi,
            };
            let png = if let Some(hit) = reg.read().unwrap().pdf_page_cache.get(&cache_key).cloned() {
                hit
            } else {
                let Ok(rendered) =
                    navaja_pdf::pdf_render_page_png(&path, page, scale_centi as f32 / 100.0)
                else {
                    return req.respond(Response::empty(404));
                };
                let arc = Arc::new(rendered);
                let mut w = reg.write().unwrap();
                if !w.pdf_page_cache.contains_key(&cache_key) {
                    if w.pdf_page_order.len() >= PDF_PAGE_CACHE_CAP
                        && let Some(old) = w.pdf_page_order.pop_front()
                    {
                        w.pdf_page_cache.remove(&old);
                    }
                    w.pdf_page_cache.insert(cache_key.clone(), Arc::clone(&arc));
                    w.pdf_page_order.push_back(cache_key);
                }
                arc
            };
            let headers = vec![
                header("Cache-Control", "private, max-age=3600, immutable"),
                header("Content-Type", "image/png"),
                header("Access-Control-Allow-Origin", "*"),
                header("Timing-Allow-Origin", "*"),
            ];
            let len = png.len();
            req.respond(
                Response::new(
                    StatusCode(200),
                    headers,
                    io::Cursor::new(png.as_ref().clone()),
                    Some(len),
                    None,
                )
                .with_chunked_threshold(usize::MAX),
            )
        }
        ResourceEntry::Transcode { path, mode } => {
            let Ok(mut child) = spawn_transcode_stream(&path, mode) else {
                return req.respond(Response::empty(500));
            };
            let Some(stdout) = child.stdout.take() else {
                let _ = child.kill();
                return req.respond(Response::empty(500));
            };
            let headers = vec![
                header("Cache-Control", "no-store"),
                header("Content-Type", "video/mp4"),
                header("Access-Control-Allow-Origin", "*"),
                header("Timing-Allow-Origin", "*"),
            ];
            let res = req.respond(Response::new(StatusCode(200), headers, stdout, None, None));
            let _ = child.kill();
            let _ = child.wait();
            res
        }
        ResourceEntry::File(path) => {
            if is_cloud_only(&path) {
                return req.respond(Response::empty(404));
            }
            if matches!(ext_of(&path).as_str(), "heic" | "heif") {
                let Ok(png) = image_png(&path, reg) else {
                    return req.respond(
                        Response::empty(422)
                            .with_header(header("Access-Control-Allow-Origin", "*")),
                    );
                };
                return serve_bytes(
                    req,
                    io::Cursor::new(png.as_slice()),
                    png.len() as u64,
                    "image/png",
                );
            }
            let Ok(file) = File::open(&path) else {
                return req.respond(Response::empty(404));
            };
            let len = file.metadata()?.len();
            serve_bytes(req, file, len, mime_type(&path))
        }
    }
}

fn serve_bytes(req: Request, mut file: impl Read + Seek, len: u64, mime: &str) -> io::Result<()> {
    let mut headers = vec![
        header("Accept-Ranges", "bytes"),
        header("Cache-Control", "private, max-age=3600, immutable"),
        header("Content-Type", mime),
        header("Access-Control-Allow-Origin", "*"),
        header(
            "Access-Control-Expose-Headers",
            "Content-Range, Accept-Ranges, Content-Length",
        ),
        header("Timing-Allow-Origin", "*"),
    ];
    let (status, count) = if let Some(h) = req.headers().iter().find(|h| h.field.equiv("Range")) {
        let Some((start, end)) = range(h.value.as_str(), len) else {
            return req.respond(
                Response::empty(416)
                    .with_header(header("Content-Range", &format!("bytes */{len}"))),
            );
        };
        file.seek(SeekFrom::Start(start))?;
        headers.push(header(
            "Content-Range",
            &format!("bytes {start}-{end}/{len}"),
        ));
        (206, end - start + 1)
    } else {
        (200, len)
    };
    req.respond(
        Response::new(
            StatusCode(status),
            headers,
            file.take(count),
            usize::try_from(count).ok(),
            None,
        )
        .with_chunked_threshold(usize::MAX),
    )
}

pub fn ffprobe(path: &Path) -> io::Result<Option<Value>> {
    if is_cloud_only(path) {
        return Err(io::Error::other(
            "Archivo solo en la nube (OneDrive CLOUD_ONLY): FFprobe omitido.",
        ));
    }
    let mut cmd = Command::new("ffprobe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let output = match cmd
        .args([
            "-v",
            "error",
            "-show_format",
            "-show_streams",
            "-of",
            "json",
            "-i",
        ])
        .arg(path.canonicalize()?)
        .output()
    {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(Some(serde_json::from_slice(&output.stdout)?))
}

pub fn ffprobe_async(path: PathBuf) -> JoinHandle<io::Result<Option<Value>>> {
    thread::spawn(move || ffprobe(&path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ranges() {
        assert_eq!(range("bytes=-5", 8), Some((3, 7)));
        assert_eq!(range("bytes=2-99", 8), Some((2, 7)));
        assert_eq!(range("bytes=2-", 8), Some((2, 7)));
        for s in [
            "bytes=8-",
            "bytes=4-1",
            "bytes=0-1,2-3",
            "bytes=-0",
            "bytes=-",
        ] {
            assert_eq!(range(s, 8), None)
        }
        assert_eq!(range("bytes=0-", 0), None);
    }

    #[test]
    fn mime() {
        assert_eq!(mime_type(Path::new("a.MOV")), "video/mp4");
        assert_eq!(mime_type(Path::new("b.opus")), "audio/ogg");
    }

    #[test]
    fn versioned_descriptor_reuses_and_invalidates_on_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("foto.jpg");
        fs::write(&f, b"12345678").unwrap();
        let srv = MediaServer::start().unwrap();
        let d1 = srv.describe(&f).unwrap();
        let d2 = srv.describe(&f).unwrap();
        assert_eq!(d1.version, d2.version);
        assert_eq!(d1.media_url, d2.media_url);

        // Sobrescribir con otro tamaño invalida la versión y entrega URL nueva.
        fs::write(&f, b"1234567890abcdef").unwrap();
        let d3 = srv.describe(&f).unwrap();
        assert_ne!(d1.version, d3.version);
        assert_ne!(d1.media_url, d3.media_url);
    }

    #[test]
    fn playback_plan_separates_direct_remux_and_hevc() {
        let h264_aac = json!({
            "format": {"duration": "3.0"},
            "streams": [
                {"codec_type": "video", "codec_name": "h264", "width": 1280, "height": 720},
                {"codec_type": "audio", "codec_name": "aac"}
            ]
        });
        let p1 = classify_playback_plan(&h264_aac, "mp4").unwrap();
        assert_eq!(p1.plan, PlaybackPlanKind::Direct);
        assert!(!p1.is_hevc);

        let h264_alac = json!({
            "format": {"duration": "3.0"},
            "streams": [
                {"codec_type": "video", "codec_name": "h264", "width": 1280, "height": 720},
                {"codec_type": "audio", "codec_name": "alac"}
            ]
        });
        let p2 = classify_playback_plan(&h264_alac, "mov").unwrap();
        assert_eq!(p2.plan, PlaybackPlanKind::RemuxAudio);

        let hevc = json!({
            "format": {"duration": "3.0"},
            "streams": [
                {"codec_type": "video", "codec_name": "hevc", "width": 1920, "height": 1080,
                 "tags": {"rotate": "90"}},
                {"codec_type": "audio", "codec_name": "aac"}
            ]
        });
        let p3 = classify_playback_plan(&hevc, "mov").unwrap();
        assert_eq!(p3.plan, PlaybackPlanKind::TranscodeHevc);
        assert!(p3.is_hevc);
        assert!(p3.needs_transcode);
        assert_eq!((p3.width, p3.height), (1080, 1920));
    }

    #[test]
    fn pdf_descriptor_and_http_page_render_with_lru_cache() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpStream;

        let dir = tempfile::tempdir().unwrap();
        let pdf_path = dir.path().join("muestra.pdf");
        navaja_pdf::create_synthetic_pdf(&pdf_path, 2, Some("Muestra"), None).unwrap();

        let srv = MediaServer::start().unwrap();
        let desc = srv.describe(&pdf_path).unwrap();
        assert_eq!(desc.kind, Some(Kind::Pdf));
        assert_eq!(desc.page_count, Some(2));
        let base_url = desc.pdf_page_base_url.expect("pdf_page_base_url esperado");

        let fetch = |query: &str| -> Vec<u8> {
            let full = format!("{base_url}{query}");
            let rest = full.strip_prefix("http://").unwrap();
            let (addr, req_path) = rest.split_once('/').unwrap();
            let mut stream = TcpStream::connect(addr).unwrap();
            write!(
                stream,
                "GET /{req_path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            let mut resp = Vec::new();
            stream.read_to_end(&mut resp).unwrap();
            resp
        };

        let r1 = fetch("?page=1&scale=1.0");
        let split1 = r1.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head1 = String::from_utf8_lossy(&r1[..split1]);
        let body1 = &r1[split1 + 4..];
        assert!(head1.starts_with("HTTP/1.1 200"), "{head1}");
        assert!(head1.contains("Content-Type: image/png"), "{head1}");
        assert!(body1.starts_with(b"\x89PNG\r\n\x1a\n"));

        // Segunda petición idéntica debe salir exactamente igual desde la caché LRU
        let r2 = fetch("?page=1&scale=1.0");
        let split2 = r2.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        assert_eq!(body1, &r2[split2 + 4..]);
    }
}
