pub mod clipboard;

pub use clipboard::copy_files_to_clipboard;

use navaja_core::{BatchOutputs, Reservation, ext_of};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    ffi::{OsStr, OsString},
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    time::Instant,
};
use tempfile::NamedTempFile;

pub const DECIMAL_MB: u64 = 1_000_000;
const CONTAINER_OVERHEAD_BYTES: u64 = 16_384;
const SAFETY_FACTOR: f64 = 0.96;
const MIN_VIDEO_KBPS: u32 = 80;
const MAX_VIDEO_KBPS: u32 = 24_000;
const MAX_ATTEMPTS: u8 = 3;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn new_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    Discord,
    Nitro,
    Whatsapp,
    WhatsappLigero,
    Messenger,
    Correo,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresetInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub mb: f64,
    pub limit_bytes: u64,
}

pub const ALL_PRESETS: &[Preset] = &[
    Preset::Discord,
    Preset::Nitro,
    Preset::Whatsapp,
    Preset::WhatsappLigero,
    Preset::Messenger,
    Preset::Correo,
];

impl Preset {
    pub fn id(self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Nitro => "nitro",
            Self::Whatsapp => "whatsapp",
            Self::WhatsappLigero => "whatsapp-ligero",
            Self::Messenger => "messenger",
            Self::Correo => "correo",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Discord => "Discord",
            Self::Nitro => "Discord Nitro",
            Self::Whatsapp => "WhatsApp",
            Self::WhatsappLigero => "WhatsApp ligero",
            Self::Messenger => "Messenger",
            Self::Correo => "Correo",
        }
    }

    pub fn target_mb(self) -> f64 {
        match self {
            Self::Discord => 20.0,
            Self::Nitro => 50.0,
            Self::Whatsapp => 64.0,
            Self::WhatsappLigero => 16.0,
            Self::Messenger => 25.0,
            Self::Correo => 18.0,
        }
    }

    pub fn limit_bytes(self) -> u64 {
        (self.target_mb() * DECIMAL_MB as f64).round() as u64
    }

    pub fn info(self) -> PresetInfo {
        PresetInfo {
            id: self.id(),
            label: self.label(),
            mb: self.target_mb(),
            limit_bytes: self.limit_bytes(),
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "discord" => Some(Self::Discord),
            "nitro" | "discord-nitro" => Some(Self::Nitro),
            "whatsapp" | "wa" => Some(Self::Whatsapp),
            "whatsapp-ligero" | "wa-ligero" => Some(Self::WhatsappLigero),
            "messenger" => Some(Self::Messenger),
            "correo" | "email" | "mail" => Some(Self::Correo),
            _ => None,
        }
    }
}

pub fn presets_catalog() -> Vec<PresetInfo> {
    ALL_PRESETS.iter().map(|p| p.info()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TargetLimit {
    Preset(Preset),
    CustomMb(f64),
}

impl TargetLimit {
    pub fn parse(raw: &str) -> Result<Self, String> {
        if let Some(preset) = Preset::parse(raw) {
            return Ok(Self::Preset(preset));
        }
        let cleaned = raw
            .trim()
            .to_ascii_lowercase()
            .replace(',', ".")
            .trim_end_matches("mb")
            .trim()
            .to_owned();
        let mb: f64 = cleaned.parse().map_err(|_| {
            format!(
                "Límite desconocido «{raw}». Usa un preset (discord, nitro, whatsapp, whatsapp-ligero, messenger, correo) o un número en MB."
            )
        })?;
        Self::custom_mb(mb)
    }

    pub fn custom_mb(mb: f64) -> Result<Self, String> {
        if !mb.is_finite() || !(0.1..=100_000.0).contains(&mb) {
            return Err("Indica un límite de 0,1 a 100 000 MB.".into());
        }
        Ok(Self::CustomMb(mb))
    }

    pub fn target_mb(self) -> f64 {
        match self {
            Self::Preset(p) => p.target_mb(),
            Self::CustomMb(mb) => mb,
        }
    }

    pub fn limit_bytes(self) -> u64 {
        (self.target_mb() * DECIMAL_MB as f64).round() as u64
    }

    pub fn suffix(self) -> String {
        match self {
            Self::Preset(p) => format!(" ({})", p.id()),
            Self::CustomMb(mb) => {
                if (mb - mb.round()).abs() < 1e-6 {
                    format!(" ({:.0} MB)", mb)
                } else {
                    format!(" ({mb} MB)")
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Mp4,
    Webm,
    Gif,
}

impl OutputFormat {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().trim_start_matches('.') {
            "mp4" => Ok(Self::Mp4),
            "webm" => Ok(Self::Webm),
            "gif" => Ok(Self::Gif),
            other => Err(format!(
                "Formato de salida no soportado «{other}». Usa mp4, webm o gif."
            )),
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Webm => "webm",
            Self::Gif => "gif",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpuEncoder {
    Nvenc,
    Qsv,
    Amf,
}

impl GpuEncoder {
    pub fn ffmpeg_name(self) -> &'static str {
        match self {
            Self::Nvenc => "h264_nvenc",
            Self::Qsv => "h264_qsv",
            Self::Amf => "h264_amf",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Nvenc => "NVIDIA NVENC (h264_nvenc)",
            Self::Qsv => "Intel QuickSync (h264_qsv)",
            Self::Amf => "AMD AMF (h264_amf)",
        }
    }

    pub fn pix_fmt(self) -> &'static str {
        match self {
            Self::Qsv => "nv12",
            Self::Nvenc | Self::Amf => "yuv420p",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct VideoCapabilities {
    pub ffmpeg: bool,
    pub ffprobe: bool,
    pub gpu_encoder: Option<String>,
    pub gpu_label: Option<String>,
    pub presets: Vec<PresetInfo>,
}

pub fn ffmpeg_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        new_command("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

pub fn ffprobe_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        new_command("ffprobe")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

/// Detecta el primer codificador H.264 por hardware que responde realmente en este equipo.
pub fn detect_gpu_encoder() -> Option<GpuEncoder> {
    static GPU: OnceLock<Option<GpuEncoder>> = OnceLock::new();
    *GPU.get_or_init(|| {
        if !ffmpeg_available() {
            return None;
        }
        for candidate in [GpuEncoder::Nvenc, GpuEncoder::Qsv, GpuEncoder::Amf] {
            let ok = new_command("ffmpeg")
                .args([
                    "-hide_banner",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=c=black:s=256x144:d=0.2",
                    "-c:v",
                    candidate.ffmpeg_name(),
                    "-f",
                    "null",
                    "-",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if ok {
                return Some(candidate);
            }
        }
        None
    })
}

pub fn video_capabilities() -> VideoCapabilities {
    let gpu = detect_gpu_encoder();
    VideoCapabilities {
        ffmpeg: ffmpeg_available(),
        ffprobe: ffprobe_available(),
        gpu_encoder: gpu.map(|g| g.ffmpeg_name().to_owned()),
        gpu_label: gpu.map(|g| g.label().to_owned()),
        presets: presets_catalog(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AudioTrack {
    pub index: usize,
    pub codec: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VideoInfo {
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub video_codec: String,
    pub video_index: usize,
    pub audio_tracks: Vec<AudioTrack>,
    pub is_hdr: bool,
    pub color_transfer: Option<String>,
    pub size_bytes: u64,
    pub is_mp4: bool,
}

fn parse_fps_ratio(raw: &str) -> Option<f64> {
    let (n, d) = raw.split_once('/').unwrap_or((raw, "1"));
    let num: f64 = n.trim().parse().ok()?;
    let den: f64 = d.trim().parse().ok()?;
    if den > 0.0 && num > 0.0 {
        let fps = num / den;
        if fps.is_finite() && fps > 0.0 && fps <= 1000.0 {
            return Some(fps);
        }
    }
    None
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

pub fn is_hdr_transfer(transfer: Option<&str>) -> bool {
    matches!(
        transfer.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("smpte2084" | "arib-std-b67")
    )
}

pub fn parse_video_info(json: &Value, size_bytes: u64, is_mp4: bool) -> Result<VideoInfo, String> {
    let streams = json
        .get("streams")
        .and_then(Value::as_array)
        .ok_or_else(|| "FFprobe no devolvió información de pistas.".to_owned())?;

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

    let duration_secs = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        })
        .or_else(|| {
            video.get("duration").and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            })
        })
        .unwrap_or(0.0);

    if !duration_secs.is_finite() || duration_secs <= 0.0 {
        return Err("No se pudo determinar la duración del vídeo.".into());
    }

    let raw_w = video.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
    let raw_h = video.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
    let (width, height) = if matches!(stream_rotation(video), 90 | 270) {
        (raw_h, raw_w)
    } else {
        (raw_w, raw_h)
    };

    let fps = video
        .get("avg_frame_rate")
        .and_then(Value::as_str)
        .and_then(parse_fps_ratio)
        .or_else(|| {
            video
                .get("r_frame_rate")
                .and_then(Value::as_str)
                .and_then(parse_fps_ratio)
        })
        .unwrap_or(30.0);

    let video_codec = video
        .get("codec_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let video_index = video.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
    let color_transfer = video
        .get("color_transfer")
        .and_then(Value::as_str)
        .map(|s| s.to_ascii_lowercase());
    let is_hdr = is_hdr_transfer(color_transfer.as_deref());

    let mut all_audio = 0usize;
    let mut audio_tracks = Vec::new();
    for s in streams {
        if s.get("codec_type").and_then(Value::as_str) == Some("audio") {
            all_audio += 1;
            let codec = s
                .get("codec_name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            if !codec.is_empty() && codec != "none" && codec != "unknown" {
                let index = s.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                audio_tracks.push(AudioTrack { index, codec });
            }
        }
    }
    if all_audio > 0 && audio_tracks.is_empty() {
        return Err(
            "FFmpeg no reconoce el códec de las pistas de audio de este archivo. No se ha procesado para evitar perder el sonido."
                .into(),
        );
    }

    Ok(VideoInfo {
        duration_secs,
        width,
        height,
        fps,
        video_codec,
        video_index,
        audio_tracks,
        is_hdr,
        color_transfer,
        size_bytes,
        is_mp4,
    })
}

pub fn probe_video(path: &Path) -> io::Result<VideoInfo> {
    let size_bytes = fs::metadata(path)?.len();
    let is_mp4 = ext_of(path) == "mp4";
    let json = navaja_media::ffprobe(path)?
        .ok_or_else(|| io::Error::other("FFprobe no está disponible en PATH."))?;
    parse_video_info(&json, size_bytes, is_mp4).map_err(io::Error::other)
}

#[derive(Debug, Clone)]
pub struct ShrinkOptions {
    pub target: TargetLimit,
    pub format: OutputFormat,
    pub use_gpu: bool,
    pub keep_fps: bool,
    pub max_height: Option<u32>,
    pub output_dir: Option<PathBuf>,
    pub overwrite: bool,
}

impl Default for ShrinkOptions {
    fn default() -> Self {
        Self {
            target: TargetLimit::Preset(Preset::Discord),
            format: OutputFormat::Mp4,
            use_gpu: true,
            keep_fps: false,
            max_height: None,
            output_dir: None,
            overwrite: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LimitPlan {
    pub target_mb: f64,
    pub limit_bytes: u64,
    pub format: OutputFormat,
    pub fast_remux: bool,
    pub video_kbps: u32,
    pub audio_kbps: u32,
    pub target_height: Option<u32>,
    pub target_fps: Option<u32>,
    pub hdr_to_sdr: bool,
    pub gif_fps: u32,
    pub gif_width: u32,
}

/// Escalera de resolución basada en la tasa de vídeo disponible: 360 / 480 / 720 / 1080 / original.
pub fn resolution_ladder(video_kbps: u32) -> Option<u32> {
    if video_kbps < 450 {
        Some(360)
    } else if video_kbps < 900 {
        Some(480)
    } else if video_kbps < 2200 {
        Some(720)
    } else if video_kbps < 5000 {
        Some(1080)
    } else {
        None
    }
}

fn short_side(info: &VideoInfo) -> u32 {
    if info.width > 0 && info.height > 0 {
        info.width.min(info.height)
    } else {
        info.height
    }
}

fn effective_target_height(
    info: &VideoInfo,
    ladder_cap: Option<u32>,
    user_cap: Option<u32>,
) -> Option<u32> {
    let cap = match (ladder_cap, user_cap.filter(|&h| h > 0)) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }?;
    let src_short = short_side(info);
    if src_short > 0 && src_short <= cap {
        None
    } else {
        Some(cap)
    }
}

/// Regla "nitidez antes que fluidez" (sharp before smooth):
/// recorta 60 fps → 30 fps cuando el origen supera 35 fps y la tasa de vídeo baja de 3500 kbps.
pub fn sharp_before_smooth_fps(src_fps: f64, video_kbps: u32, keep_fps: bool) -> Option<u32> {
    if !keep_fps && src_fps > 35.0 && video_kbps < 3500 {
        Some(30)
    } else {
        None
    }
}

/// Planificador puro en Rust para ajustar un vídeo a un límite estricto en bytes decimales.
pub fn plan_limit(info: &VideoInfo, opts: &ShrinkOptions) -> Result<LimitPlan, String> {
    if !info.duration_secs.is_finite() || info.duration_secs <= 0.0 {
        return Err("La duración del vídeo debe ser mayor que cero.".into());
    }
    let target_mb = opts.target.target_mb();
    let limit_bytes = opts.target.limit_bytes();

    if opts.format == OutputFormat::Gif {
        let bps = limit_bytes as f64 / info.duration_secs;
        let (gif_fps, raw_width) = if bps >= 600_000.0 {
            (15, 640)
        } else if bps >= 300_000.0 {
            (12, 480)
        } else if bps >= 150_000.0 {
            (10, 360)
        } else {
            (8, 280)
        };
        let gif_width = if info.width > 0 {
            raw_width.min(info.width)
        } else {
            raw_width
        }
        .max(160);
        let gif_width = gif_width - (gif_width % 2);
        return Ok(LimitPlan {
            target_mb,
            limit_bytes,
            format: OutputFormat::Gif,
            fast_remux: false,
            video_kbps: 0,
            audio_kbps: 0,
            target_height: None,
            target_fps: Some(gif_fps),
            hdr_to_sdr: info.is_hdr,
            gif_fps,
            gif_width,
        });
    }

    let user_needs_scale = effective_target_height(info, None, opts.max_height).is_some();
    let audio_all_aac = info.audio_tracks.iter().all(|a| a.codec == "aac");
    let fast_remux = opts.format == OutputFormat::Mp4
        && info.size_bytes > 0
        && info.size_bytes <= limit_bytes
        && info.is_mp4
        && info.video_codec == "h264"
        && audio_all_aac
        && !info.is_hdr
        && !user_needs_scale;

    if fast_remux {
        return Ok(LimitPlan {
            target_mb,
            limit_bytes,
            format: OutputFormat::Mp4,
            fast_remux: true,
            video_kbps: 0,
            audio_kbps: 0,
            target_height: None,
            target_fps: None,
            hdr_to_sdr: false,
            gif_fps: 0,
            gif_width: 0,
        });
    }

    let usable_bytes = limit_bytes.saturating_sub(CONTAINER_OVERHEAD_BYTES) as f64 * SAFETY_FACTOR;
    let total_kbps = usable_bytes * 8.0 / info.duration_secs / 1000.0;
    let track_count = info.audio_tracks.len() as u32;
    let audio_kbps = if track_count == 0 {
        0
    } else {
        ((total_kbps * 0.16 / track_count as f64) as u32).clamp(48, 128)
    };
    let video_raw = total_kbps - (audio_kbps * track_count) as f64;
    if !video_raw.is_finite() || video_raw < MIN_VIDEO_KBPS as f64 {
        return Err(format!(
            "El vídeo ({:.1} s) no cabe en {:.1} MB con una calidad útil. Amplía el límite o recórtalo.",
            info.duration_secs, target_mb
        ));
    }
    let video_kbps = (video_raw as u32).min(MAX_VIDEO_KBPS);
    let target_height =
        effective_target_height(info, resolution_ladder(video_kbps), opts.max_height);
    let target_fps = sharp_before_smooth_fps(info.fps, video_kbps, opts.keep_fps);

    Ok(LimitPlan {
        target_mb,
        limit_bytes,
        format: opts.format,
        fast_remux: false,
        video_kbps,
        audio_kbps,
        target_height,
        target_fps,
        hdr_to_sdr: info.is_hdr,
        gif_fps: 0,
        gif_width: 0,
    })
}

fn build_video_filters(
    info: &VideoInfo,
    target_height: Option<u32>,
    target_fps: Option<u32>,
    hdr_to_sdr: bool,
) -> Vec<String> {
    let mut filters = Vec::new();
    if hdr_to_sdr {
        filters.push(
            "zscale=t=linear:npl=100,format=gbrpf32le,tonemap=tonemap=hable:desat=0,zscale=p=bt709:t=bt709:m=bt709:r=tv,format=yuv420p"
                .to_owned(),
        );
    }
    if let Some(cap) = target_height {
        if info.height > info.width && info.width > 0 {
            filters.push(format!("scale={cap}:-2:flags=lanczos"));
        } else {
            filters.push(format!("scale=-2:{cap}:flags=lanczos"));
        }
    } else if info.width % 2 == 1 || info.height % 2 == 1 {
        filters.push("pad=ceil(iw/2)*2:ceil(ih/2)*2".to_owned());
    }
    if let Some(fps) = target_fps {
        filters.push(format!("fps={fps}"));
    }
    filters
}

fn run_ffmpeg_checked(args: &[impl AsRef<OsStr>]) -> io::Result<()> {
    let output = new_command("ffmpeg")
        .args(["-hide_banner", "-v", "error", "-nostdin", "-y"])
        .args(args)
        .output()?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    let msg = if stderr.is_empty() {
        format!("FFmpeg falló con código {:?}", output.status.code())
    } else {
        stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or(&stderr)
            .to_owned()
    };
    Err(io::Error::other(format!("FFmpeg: {msg}")))
}

pub const AUDIO_TARGETS: &[&str] = &["mp3", "m4a", "wav", "flac", "ogg", "opus"];

#[derive(Clone, Debug)]
pub struct AudioConvertOptions {
    pub bitrate_kbps: u32,
    pub output_dir: Option<PathBuf>,
    pub overwrite: bool,
}

impl Default for AudioConvertOptions {
    fn default() -> Self {
        Self {
            bitrate_kbps: 192,
            output_dir: None,
            overwrite: false,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AudioConvertResult {
    pub input: PathBuf,
    pub output: PathBuf,
    pub target: String,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub elapsed_ms: u64,
}

struct AudioPlan {
    target: String,
    codec: &'static str,
    bitrate: Option<u32>,
}

impl AudioPlan {
    fn new(target: &str, bitrate_kbps: u32) -> io::Result<Self> {
        let target = target.trim().trim_start_matches('.').to_ascii_lowercase();
        let codec = match target.as_str() {
            "mp3" => "libmp3lame",
            "m4a" => "aac",
            "wav" => "pcm_s16le",
            "flac" => "flac",
            "ogg" => "libvorbis",
            "opus" => "libopus",
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "Formato de audio desconocido «{target}». Usa {}.",
                        AUDIO_TARGETS.join(", ")
                    ),
                ));
            }
        };
        let bitrate = (!matches!(target.as_str(), "wav" | "flac")).then_some(bitrate_kbps);
        if bitrate == Some(0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "La tasa de audio debe ser mayor que cero.",
            ));
        }
        Ok(Self {
            target,
            codec,
            bitrate,
        })
    }

    fn args(&self, src: &Path, dest: &Path) -> Vec<OsString> {
        let mut args = vec![
            "-i".into(),
            src.as_os_str().to_owned(),
            "-map".into(),
            "0:a:0".into(),
            "-vn".into(),
            "-c:a".into(),
            self.codec.into(),
        ];
        if let Some(kbps) = self.bitrate {
            args.extend(["-b:a".into(), format!("{kbps}k").into()]);
        }
        args.push(dest.as_os_str().to_owned());
        args
    }

    fn convert(&self, src: &Path, slot: Reservation) -> io::Result<AudioConvertResult> {
        let start = Instant::now();
        let input_bytes = fs::metadata(src)?.len();
        let dir = slot.path().parent().unwrap_or(Path::new("."));
        let tmp = NamedTempFile::with_suffix_in(format!(".{}", self.target), dir)?;
        run_ffmpeg_checked(&self.args(src, tmp.path()))?;
        let output_bytes = tmp.as_file().metadata()?.len();
        if output_bytes == 0 {
            return Err(io::Error::other("FFmpeg generó un archivo de audio vacío."));
        }
        tmp.persist(slot.path()).map_err(|e| e.error)?;
        Ok(AudioConvertResult {
            input: src.to_owned(),
            output: slot.commit(),
            target: self.target.clone(),
            input_bytes,
            output_bytes,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    }
}

/// Convierte la primera pista de audio de un vídeo o archivo de sonido.
pub fn convert_audio_file(
    src: &Path,
    target: &str,
    opts: &AudioConvertOptions,
) -> io::Result<AudioConvertResult> {
    convert_audio_batch(&[src.to_owned()], target, opts)?
        .pop()
        .ok_or_else(|| io::Error::other("Sin resultado de audio."))?
}

pub fn convert_audio_batch(
    inputs: &[PathBuf],
    target: &str,
    opts: &AudioConvertOptions,
) -> io::Result<Vec<io::Result<AudioConvertResult>>> {
    let plan = AudioPlan::new(target, opts.bitrate_kbps)?;
    if inputs.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Indica al menos un archivo de audio o vídeo.",
        ));
    }
    if !ffmpeg_available() {
        return Err(io::Error::other("FFmpeg no está disponible en PATH."));
    }
    let mut batch = BatchOutputs::new(inputs)?;
    if let Some(dir) = &opts.output_dir {
        fs::create_dir_all(dir)?;
    }
    let slots: Vec<_> = inputs
        .iter()
        .map(|src| {
            let name = src
                .file_name()
                .ok_or_else(|| io::Error::other("Falta el nombre de entrada."))?;
            let dest = opts
                .output_dir
                .as_ref()
                .map_or_else(|| src.clone(), |dir| dir.join(name));
            batch.reserve(&dest.with_extension(&plan.target), opts.overwrite)
        })
        .collect();
    Ok(inputs
        .iter()
        .zip(slots)
        .map(|(src, slot)| plan.convert(src, slot?))
        .collect())
}

fn build_mp4_args(
    src: &Path,
    tmp_out: &Path,
    info: &VideoInfo,
    video_kbps: u32,
    audio_kbps: u32,
    target_height: Option<u32>,
    target_fps: Option<u32>,
    hdr_to_sdr: bool,
    gpu: Option<GpuEncoder>,
) -> Vec<String> {
    let mut args = vec![
        "-i".to_owned(),
        src.to_string_lossy().into_owned(),
        "-map".to_owned(),
        format!("0:{}", info.video_index),
    ];
    if info.audio_tracks.is_empty() {
        args.push("-an".to_owned());
    } else {
        for track in &info.audio_tracks {
            args.push("-map".to_owned());
            args.push(format!("0:{}", track.index));
        }
    }

    let encoder_name = gpu.map_or("libx264", GpuEncoder::ffmpeg_name);
    let pix_fmt = gpu.map_or("yuv420p", GpuEncoder::pix_fmt);
    args.extend([
        "-c:v".to_owned(),
        encoder_name.to_owned(),
        "-b:v".to_owned(),
        format!("{video_kbps}k"),
        "-maxrate".to_owned(),
        format!("{}k", video_kbps.saturating_mul(2)),
        "-bufsize".to_owned(),
        format!("{}k", video_kbps.saturating_mul(2)),
        "-pix_fmt".to_owned(),
        pix_fmt.to_owned(),
        "-colorspace".to_owned(),
        "bt709".to_owned(),
        "-color_primaries".to_owned(),
        "bt709".to_owned(),
        "-color_trc".to_owned(),
        "bt709".to_owned(),
        "-color_range".to_owned(),
        "tv".to_owned(),
    ]);
    if gpu.is_none() {
        args.extend(["-preset".to_owned(), "veryfast".to_owned()]);
    }

    if !info.audio_tracks.is_empty() {
        args.extend([
            "-c:a".to_owned(),
            "aac".to_owned(),
            "-b:a".to_owned(),
            format!("{audio_kbps}k"),
            "-ac".to_owned(),
            "2".to_owned(),
        ]);
    }

    let vf = build_video_filters(info, target_height, target_fps, hdr_to_sdr);
    if !vf.is_empty() {
        args.push("-vf".to_owned());
        args.push(vf.join(","));
    }

    args.extend([
        "-map_metadata".to_owned(),
        "-1".to_owned(),
        "-map_chapters".to_owned(),
        "-1".to_owned(),
        "-movflags".to_owned(),
        "+faststart".to_owned(),
        tmp_out.to_string_lossy().into_owned(),
    ]);
    args
}

fn build_webm_args(
    src: &Path,
    tmp_out: &Path,
    info: &VideoInfo,
    video_kbps: u32,
    audio_kbps: u32,
    target_height: Option<u32>,
    target_fps: Option<u32>,
    hdr_to_sdr: bool,
) -> Vec<String> {
    let mut args = vec![
        "-i".to_owned(),
        src.to_string_lossy().into_owned(),
        "-map".to_owned(),
        format!("0:{}", info.video_index),
    ];
    if info.audio_tracks.is_empty() {
        args.push("-an".to_owned());
    } else {
        for track in &info.audio_tracks {
            args.push("-map".to_owned());
            args.push(format!("0:{}", track.index));
        }
    }
    args.extend([
        "-c:v".to_owned(),
        "libvpx-vp9".to_owned(),
        "-b:v".to_owned(),
        format!("{video_kbps}k"),
        "-maxrate".to_owned(),
        format!("{}k", video_kbps.saturating_mul(2)),
        "-bufsize".to_owned(),
        format!("{}k", video_kbps.saturating_mul(2)),
        "-deadline".to_owned(),
        "realtime".to_owned(),
        "-cpu-used".to_owned(),
        "4".to_owned(),
        "-row-mt".to_owned(),
        "1".to_owned(),
        "-pix_fmt".to_owned(),
        "yuv420p".to_owned(),
    ]);
    if !info.audio_tracks.is_empty() {
        args.extend([
            "-c:a".to_owned(),
            "libopus".to_owned(),
            "-b:a".to_owned(),
            format!("{}k", audio_kbps.clamp(48, 128)),
            "-ac".to_owned(),
            "2".to_owned(),
        ]);
    }
    let vf = build_video_filters(info, target_height, target_fps, hdr_to_sdr);
    if !vf.is_empty() {
        args.push("-vf".to_owned());
        args.push(vf.join(","));
    }
    args.extend([
        "-map_metadata".to_owned(),
        "-1".to_owned(),
        "-map_chapters".to_owned(),
        "-1".to_owned(),
        tmp_out.to_string_lossy().into_owned(),
    ]);
    args
}

#[derive(Debug, Clone, Serialize)]
pub struct ShrinkResult {
    pub input: PathBuf,
    pub output: PathBuf,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub limit_bytes: u64,
    pub target_mb: f64,
    pub format: OutputFormat,
    pub encoder: String,
    pub attempts: u8,
    pub fast_remux: bool,
    pub hdr_to_sdr: bool,
    pub target_height: Option<u32>,
    pub target_fps: Option<u32>,
    pub elapsed_ms: u64,
}

fn shrink_with_slot(
    src: &Path,
    slot: Reservation,
    opts: &ShrinkOptions,
) -> io::Result<ShrinkResult> {
    let start = Instant::now();
    if !ffmpeg_available() {
        return Err(io::Error::other("FFmpeg no está disponible en PATH."));
    }
    let info = probe_video(src)?;
    let plan = plan_limit(&info, opts).map_err(io::Error::other)?;
    let dest_dir = slot.path().parent().unwrap_or(Path::new(".")).to_path_buf();

    if plan.format == OutputFormat::Gif {
        return shrink_gif(src, slot, &dest_dir, &info, &plan, start);
    }
    if plan.format == OutputFormat::Webm {
        return shrink_webm(src, slot, &dest_dir, &info, &plan, opts, start);
    }

    // Camino rápido: remux sin recodificar cuando el MP4 H.264/AAC ya cabe.
    if plan.fast_remux {
        let tmp = NamedTempFile::with_suffix_in(".mp4", &dest_dir)?;
        let mut args = vec![
            "-i".to_owned(),
            src.to_string_lossy().into_owned(),
            "-map".to_owned(),
            format!("0:{}", info.video_index),
        ];
        if info.audio_tracks.is_empty() {
            args.push("-an".to_owned());
        } else {
            for track in &info.audio_tracks {
                args.push("-map".to_owned());
                args.push(format!("0:{}", track.index));
            }
        }
        args.extend([
            "-c".to_owned(),
            "copy".to_owned(),
            "-map_metadata".to_owned(),
            "-1".to_owned(),
            "-map_chapters".to_owned(),
            "-1".to_owned(),
            "-movflags".to_owned(),
            "+faststart".to_owned(),
            tmp.path().to_string_lossy().into_owned(),
        ]);
        if run_ffmpeg_checked(&args).is_ok() {
            let size = fs::metadata(tmp.path())?.len();
            if size > 0 && size <= plan.limit_bytes {
                tmp.persist(slot.path()).map_err(|e| e.error)?;
                let output = slot.commit();
                return Ok(ShrinkResult {
                    input: src.to_path_buf(),
                    output,
                    input_bytes: info.size_bytes,
                    output_bytes: size,
                    limit_bytes: plan.limit_bytes,
                    target_mb: plan.target_mb,
                    format: OutputFormat::Mp4,
                    encoder: "copy".to_owned(),
                    attempts: 1,
                    fast_remux: true,
                    hdr_to_sdr: false,
                    target_height: None,
                    target_fps: None,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                });
            }
        }
    }

    // Recalculamos bitrate inicial si falló el remux rápido.
    let mut video_kbps = if plan.video_kbps > 0 {
        plan.video_kbps
    } else {
        let usable =
            plan.limit_bytes.saturating_sub(CONTAINER_OVERHEAD_BYTES) as f64 * SAFETY_FACTOR;
        let total_kbps = usable * 8.0 / info.duration_secs / 1000.0;
        let track_count = info.audio_tracks.len() as u32;
        let audio = if track_count == 0 {
            0
        } else {
            ((total_kbps * 0.16 / track_count as f64) as u32).clamp(48, 128)
        };
        ((total_kbps - (audio * track_count) as f64) as u32).clamp(MIN_VIDEO_KBPS, MAX_VIDEO_KBPS)
    };
    let audio_kbps = if info.audio_tracks.is_empty() {
        0
    } else if plan.audio_kbps > 0 {
        plan.audio_kbps
    } else {
        96
    };

    let hw_candidate = if opts.use_gpu {
        detect_gpu_encoder()
    } else {
        None
    };

    for attempt in 0..MAX_ATTEMPTS {
        if video_kbps < MIN_VIDEO_KBPS {
            break;
        }
        let target_height =
            effective_target_height(&info, resolution_ladder(video_kbps), opts.max_height);
        let target_fps = sharp_before_smooth_fps(info.fps, video_kbps, opts.keep_fps);

        let tmp = NamedTempFile::with_suffix_in(".mp4", &dest_dir)?;
        // GPU solo en el primer intento; en reintentos libx264 ofrece mejor precisión de tasa.
        let use_hw = if attempt == 0 { hw_candidate } else { None };
        let mut used_encoder = use_hw.map_or("libx264", GpuEncoder::ffmpeg_name).to_owned();

        let args = build_mp4_args(
            src,
            tmp.path(),
            &info,
            video_kbps,
            audio_kbps,
            target_height,
            target_fps,
            plan.hdr_to_sdr,
            use_hw,
        );
        if let Err(err) = run_ffmpeg_checked(&args) {
            if use_hw.is_some() {
                used_encoder = "libx264".to_owned();
                let fallback = build_mp4_args(
                    src,
                    tmp.path(),
                    &info,
                    video_kbps,
                    audio_kbps,
                    target_height,
                    target_fps,
                    plan.hdr_to_sdr,
                    None,
                );
                run_ffmpeg_checked(&fallback)?;
            } else {
                return Err(err);
            }
        }

        let size = fs::metadata(tmp.path())?.len();
        if size > 0 && size <= plan.limit_bytes {
            tmp.persist(slot.path()).map_err(|e| e.error)?;
            let output = slot.commit();
            return Ok(ShrinkResult {
                input: src.to_path_buf(),
                output,
                input_bytes: info.size_bytes,
                output_bytes: size,
                limit_bytes: plan.limit_bytes,
                target_mb: plan.target_mb,
                format: OutputFormat::Mp4,
                encoder: used_encoder,
                attempts: attempt + 1,
                fast_remux: false,
                hdr_to_sdr: plan.hdr_to_sdr,
                target_height,
                target_fps,
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }

        let next_kbps =
            (video_kbps as f64 * 0.90 * (plan.limit_bytes as f64 / size.max(1) as f64)) as u32;
        video_kbps = next_kbps.min(video_kbps.saturating_sub(1));
    }

    Err(io::Error::other(format!(
        "El vídeo completo no cabe en {:.1} MB tras {MAX_ATTEMPTS} intentos. Amplía el límite o recórtalo.",
        plan.target_mb
    )))
}

fn shrink_webm(
    src: &Path,
    slot: Reservation,
    dest_dir: &Path,
    info: &VideoInfo,
    plan: &LimitPlan,
    opts: &ShrinkOptions,
    start: Instant,
) -> io::Result<ShrinkResult> {
    let mut video_kbps = plan.video_kbps.clamp(MIN_VIDEO_KBPS, MAX_VIDEO_KBPS);
    let audio_kbps = if info.audio_tracks.is_empty() {
        0
    } else {
        plan.audio_kbps.clamp(48, 128)
    };

    for attempt in 0..MAX_ATTEMPTS {
        if video_kbps < MIN_VIDEO_KBPS {
            break;
        }
        let target_height =
            effective_target_height(info, resolution_ladder(video_kbps), opts.max_height);
        let target_fps = sharp_before_smooth_fps(info.fps, video_kbps, opts.keep_fps);

        let tmp = NamedTempFile::with_suffix_in(".webm", dest_dir)?;
        let args = build_webm_args(
            src,
            tmp.path(),
            info,
            video_kbps,
            audio_kbps,
            target_height,
            target_fps,
            plan.hdr_to_sdr,
        );
        run_ffmpeg_checked(&args)?;

        let size = fs::metadata(tmp.path())?.len();
        if size > 0 && size <= plan.limit_bytes {
            tmp.persist(slot.path()).map_err(|e| e.error)?;
            let output = slot.commit();
            return Ok(ShrinkResult {
                input: src.to_path_buf(),
                output,
                input_bytes: info.size_bytes,
                output_bytes: size,
                limit_bytes: plan.limit_bytes,
                target_mb: plan.target_mb,
                format: OutputFormat::Webm,
                encoder: "libvpx-vp9".to_owned(),
                attempts: attempt + 1,
                fast_remux: false,
                hdr_to_sdr: plan.hdr_to_sdr,
                target_height,
                target_fps,
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }

        let next_kbps =
            (video_kbps as f64 * 0.90 * (plan.limit_bytes as f64 / size.max(1) as f64)) as u32;
        video_kbps = next_kbps.min(video_kbps.saturating_sub(1));
    }

    Err(io::Error::other(format!(
        "El WebM no cabe en {:.1} MB tras {MAX_ATTEMPTS} intentos. Amplía el límite o recórtalo.",
        plan.target_mb
    )))
}

fn shrink_gif(
    src: &Path,
    slot: Reservation,
    dest_dir: &Path,
    info: &VideoInfo,
    plan: &LimitPlan,
    start: Instant,
) -> io::Result<ShrinkResult> {
    let mut fps = plan.gif_fps.max(6);
    let mut width = plan.gif_width.max(160);

    for attempt in 0..MAX_ATTEMPTS {
        let palette = NamedTempFile::with_suffix_in(".png", dest_dir)?;
        let tmp_gif = NamedTempFile::with_suffix_in(".gif", dest_dir)?;
        let scale_chain = format!("fps={fps},scale='min({width},iw)':-2:flags=lanczos");

        // Pasada 1: generar paleta óptima
        let pass1 = vec![
            "-i".to_owned(),
            src.to_string_lossy().into_owned(),
            "-vf".to_owned(),
            format!("{scale_chain},palettegen=stats_mode=diff"),
            "-frames:v".to_owned(),
            "1".to_owned(),
            palette.path().to_string_lossy().into_owned(),
        ];
        run_ffmpeg_checked(&pass1)?;

        // Pasada 2: codificar GIF con paleta
        let pass2 = vec![
            "-i".to_owned(),
            src.to_string_lossy().into_owned(),
            "-i".to_owned(),
            palette.path().to_string_lossy().into_owned(),
            "-lavfi".to_owned(),
            format!("{scale_chain}[x];[x][1:v]paletteuse=dither=sierra2_4a:diff_mode=rectangle"),
            "-loop".to_owned(),
            "0".to_owned(),
            tmp_gif.path().to_string_lossy().into_owned(),
        ];
        run_ffmpeg_checked(&pass2)?;

        let size = fs::metadata(tmp_gif.path())?.len();
        if size > 0 && size <= plan.limit_bytes {
            tmp_gif.persist(slot.path()).map_err(|e| e.error)?;
            let output = slot.commit();
            return Ok(ShrinkResult {
                input: src.to_path_buf(),
                output,
                input_bytes: info.size_bytes,
                output_bytes: size,
                limit_bytes: plan.limit_bytes,
                target_mb: plan.target_mb,
                format: OutputFormat::Gif,
                encoder: "gif-2pass".to_owned(),
                attempts: attempt + 1,
                fast_remux: false,
                hdr_to_sdr: plan.hdr_to_sdr,
                target_height: None,
                target_fps: Some(fps),
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }

        width = (((width as f64) * 0.75) as u32).max(160);
        width -= width % 2;
        fps = fps.saturating_sub(2).max(6);
    }

    Err(io::Error::other(format!(
        "El GIF no cabe en {:.1} MB tras {MAX_ATTEMPTS} intentos. Reduce la duración o sube el límite.",
        plan.target_mb
    )))
}

fn planned_output_path(src: &Path, opts: &ShrinkOptions) -> io::Result<PathBuf> {
    let stem = src
        .file_stem()
        .ok_or_else(|| io::Error::other("Falta el nombre del vídeo de entrada."))?;
    let mut name = stem.to_os_string();
    name.push(opts.target.suffix());
    name.push(".");
    name.push(opts.format.ext());
    let dest = match &opts.output_dir {
        Some(dir) => dir.join(name),
        None => src.with_file_name(name),
    };
    Ok(dest)
}

pub fn shrink_video(src: &Path, opts: &ShrinkOptions) -> io::Result<ShrinkResult> {
    let inputs = vec![src.to_path_buf()];
    let mut results = shrink_batch(&inputs, opts)?;
    results
        .pop()
        .unwrap_or_else(|| Err(io::Error::other("Sin resultado.")))
}

pub fn shrink_batch(
    inputs: &[PathBuf],
    opts: &ShrinkOptions,
) -> io::Result<Vec<io::Result<ShrinkResult>>> {
    if inputs.is_empty() {
        return Err(io::Error::other("Indica al menos un vídeo."));
    }
    let mut batch = BatchOutputs::new(inputs)?;
    if let Some(dir) = &opts.output_dir {
        fs::create_dir_all(dir)?;
    }
    let slots: Vec<io::Result<Reservation>> = inputs
        .iter()
        .map(|p| {
            let dest = planned_output_path(p, opts)?;
            batch.reserve(&dest, opts.overwrite)
        })
        .collect();

    // Procesamos los vídeos secuencialmente para no saturar sesiones NVENC/CPU.
    Ok(inputs
        .iter()
        .zip(slots)
        .map(|(src, slot)| shrink_with_slot(src, slot?, opts))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_plans_map_first_track_and_use_bitrate_only_when_lossy() {
        assert_eq!(AudioConvertOptions::default().bitrate_kbps, 192);
        for (&ext, codec) in AUDIO_TARGETS.iter().zip([
            "libmp3lame",
            "aac",
            "pcm_s16le",
            "flac",
            "libvorbis",
            "libopus",
        ]) {
            let plan = AudioPlan::new(&format!(".{}", ext.to_ascii_uppercase()), 128).unwrap();
            assert_eq!(plan.target, ext);
            assert_eq!(plan.codec, codec);
            let args = plan.args(Path::new("clip.mp4"), Path::new("salida"));
            assert!(args.iter().any(|a| a == "-vn"));
            assert!(args.windows(2).any(|p| p[0] == "-map" && p[1] == "0:a:0"));
            let lossy = !matches!(ext, "wav" | "flac");
            assert_eq!(args.iter().any(|a| a == "-b:a"), lossy);
            assert_eq!(args.iter().any(|a| a == "128k"), lossy);
            assert_eq!(AudioPlan::new(ext, 0).is_err(), lossy);
        }
        for ext in ["", "mp4", "aac", "../mp3"] {
            assert!(AudioPlan::new(ext, 192).is_err());
        }
        assert!(convert_audio_batch(&[], "mp3", &AudioConvertOptions::default()).is_err());
    }

    #[test]
    fn real_audio_conversion_and_batch_rollback() {
        if !ffmpeg_available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("señal corta.wav");
        let mut args: Vec<OsString> = [
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.25",
            "-c:a",
            "pcm_s16le",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        args.push(wav.clone().into_os_string());
        run_ffmpeg_checked(&args).unwrap();
        let original = fs::read(&wav).unwrap();
        let opts = AudioConvertOptions {
            overwrite: true,
            ..Default::default()
        };
        for ext in ["mp3", "flac", "m4a", "ogg", "opus"] {
            let result = convert_audio_file(&wav, ext, &opts).unwrap();
            assert_eq!(result.input_bytes, original.len() as u64);
            assert_eq!(result.target, ext);
            assert_eq!(result.output, wav.with_extension(ext));
            let data = fs::read(&result.output).unwrap();
            assert_eq!(result.output_bytes, data.len() as u64);
            match ext {
                "mp3" => assert!(data.starts_with(b"ID3") || data.starts_with(&[0xff])),
                "flac" => assert!(data.starts_with(b"fLaC")),
                "m4a" => assert_eq!(&data[4..8], b"ftyp"),
                "ogg" | "opus" => assert!(data.starts_with(b"OggS")),
                _ => unreachable!(),
            }
        }
        let bad = dir.path().join("roto.mp4");
        fs::write(&bad, b"sin audio").unwrap();
        fs::write(bad.with_extension("wav"), b"anterior").unwrap();
        let results = convert_audio_batch(
            &[wav.clone(), wav.with_extension("mp3"), bad.clone()],
            "wav",
            &opts,
        )
        .unwrap();
        let a = results[0].as_ref().unwrap();
        let b = results[1].as_ref().unwrap();
        assert_ne!(a.output, b.output);
        assert_ne!(a.output, wav);
        assert_ne!(b.output, wav);
        assert!(results[2].is_err());
        assert_eq!(fs::read(bad.with_extension("wav")).unwrap(), b"anterior");
        assert_eq!(fs::read(wav).unwrap(), original);
    }

    fn sample_info() -> VideoInfo {
        VideoInfo {
            duration_secs: 60.0,
            width: 1920,
            height: 1080,
            fps: 60.0,
            video_codec: "hevc".into(),
            video_index: 0,
            audio_tracks: vec![AudioTrack {
                index: 1,
                codec: "aac".into(),
            }],
            is_hdr: false,
            color_transfer: Some("bt709".into()),
            size_bytes: 90_000_000,
            is_mp4: true,
        }
    }

    #[test]
    fn preset_lookup_and_decimal_bytes() {
        assert_eq!(Preset::Discord.limit_bytes(), 20_000_000);
        assert_eq!(Preset::Nitro.limit_bytes(), 50_000_000);
        assert_eq!(Preset::Whatsapp.limit_bytes(), 64_000_000);
        assert_eq!(Preset::WhatsappLigero.limit_bytes(), 16_000_000);
        assert_eq!(Preset::Messenger.limit_bytes(), 25_000_000);
        assert_eq!(Preset::Correo.limit_bytes(), 18_000_000);
        assert_eq!(
            TargetLimit::parse("whatsapp-ligero").unwrap(),
            TargetLimit::Preset(Preset::WhatsappLigero)
        );
        assert_eq!(
            TargetLimit::parse("10,5").unwrap().limit_bytes(),
            10_500_000
        );
        assert!(TargetLimit::parse("0.01").is_err());
        assert!(TargetLimit::parse("desconocido").is_err());
    }

    #[test]
    fn resolution_ladder_thresholds() {
        assert_eq!(resolution_ladder(300), Some(360));
        assert_eq!(resolution_ladder(700), Some(480));
        assert_eq!(resolution_ladder(1500), Some(720));
        assert_eq!(resolution_ladder(3500), Some(1080));
        assert_eq!(resolution_ladder(8000), None);
    }

    #[test]
    fn sharp_before_smooth_drops_60fps_under_tight_bitrate() {
        let info = sample_info(); // 60s, 1080p60 -> en 20 MB (~2558 kbps total) < 3500 kbps
        let opts = ShrinkOptions {
            target: TargetLimit::Preset(Preset::Discord),
            keep_fps: false,
            ..Default::default()
        };
        let plan = plan_limit(&info, &opts).unwrap();
        assert!(!plan.fast_remux);
        assert_eq!(plan.target_fps, Some(30));
        assert_eq!(plan.audio_kbps, 128);
        assert!(plan.video_kbps > 2000 && plan.video_kbps < 2600);

        let keep_opts = ShrinkOptions {
            keep_fps: true,
            ..opts
        };
        let plan_keep = plan_limit(&info, &keep_opts).unwrap();
        assert_eq!(plan_keep.target_fps, None);
    }

    #[test]
    fn fast_remux_when_h264_aac_mp4_already_fits() {
        let mut info = sample_info();
        info.video_codec = "h264".into();
        info.size_bytes = 12_000_000;
        let opts = ShrinkOptions {
            target: TargetLimit::Preset(Preset::Discord),
            ..Default::default()
        };
        let plan = plan_limit(&info, &opts).unwrap();
        assert!(plan.fast_remux);
    }

    #[test]
    fn hdr_prevents_fast_remux_and_sets_sdr_tonemap() {
        assert!(is_hdr_transfer(Some("smpte2084")));
        assert!(is_hdr_transfer(Some("arib-std-b67")));
        assert!(!is_hdr_transfer(Some("bt709")));

        let mut info = sample_info();
        info.video_codec = "h264".into();
        info.size_bytes = 5_000_000;
        info.is_hdr = true;
        info.color_transfer = Some("smpte2084".into());
        let plan = plan_limit(&info, &ShrinkOptions::default()).unwrap();
        assert!(!plan.fast_remux);
        assert!(plan.hdr_to_sdr);
    }

    #[test]
    fn rejects_impossible_bitrate() {
        let mut info = sample_info();
        info.duration_secs = 7200.0; // 2 horas en 1 MB -> imposible
        let opts = ShrinkOptions {
            target: TargetLimit::CustomMb(1.0),
            ..Default::default()
        };
        assert!(plan_limit(&info, &opts).is_err());
    }

    #[test]
    fn gif_plan_respects_source_width() {
        let mut info = sample_info();
        info.duration_secs = 5.0;
        info.width = 400;
        info.height = 300;
        let opts = ShrinkOptions {
            target: TargetLimit::CustomMb(4.0),
            format: OutputFormat::Gif,
            ..Default::default()
        };
        let plan = plan_limit(&info, &opts).unwrap();
        assert_eq!(plan.format, OutputFormat::Gif);
        assert_eq!(plan.gif_width, 400);
        assert_eq!(plan.gif_fps, 15);
    }
}
