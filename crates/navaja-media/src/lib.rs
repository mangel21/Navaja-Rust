use navaja_core::ext_of;
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    net::SocketAddr,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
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

fn random_id() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
}

type Registry = RwLock<HashMap<String, PathBuf>>;
pub struct MediaServer {
    server: Arc<Server>,
    paths: Arc<Registry>,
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
        let paths = Arc::new(Registry::default());
        let stopped = Arc::new(AtomicBool::new(false));
        let workers = (0..4)
            .map(|_| {
                let server = server.clone();
                let paths = paths.clone();
                let stopped = stopped.clone();
                thread::spawn(move || {
                    while !stopped.load(Ordering::Acquire) {
                        let Ok(req) = server.recv() else { break };
                        let _ = serve(req, &paths);
                    }
                })
            })
            .collect();
        Ok(Self {
            server,
            paths,
            token,
            addr,
            stopped,
            workers,
        })
    }
    /// Devuelve la URL de sesión. Ninguna parte de la petición se interpreta como ruta.
    pub fn register(&self, path: &Path) -> io::Result<String> {
        let path = path.canonicalize()?;
        if !path.is_file() {
            return Err(io::Error::other("Se necesita un archivo."));
        }
        let resource = format!("/{}/{}", self.token, random_id()?);
        self.paths.write().unwrap().insert(resource.clone(), path);
        Ok(format!("http://{}{resource}", self.addr))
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
fn serve(req: Request, paths: &Registry) -> io::Result<()> {
    if !matches!(req.method(), Method::Get | Method::Head) {
        return req.respond(Response::empty(405));
    }
    let path = paths.read().unwrap().get(req.url()).cloned();
    let Some(path) = path else {
        return req.respond(Response::empty(404));
    };
    let Ok(mut file) = File::open(&path) else {
        return req.respond(Response::empty(404));
    };
    let len = file.metadata()?.len();
    let mut headers = vec![
        header("Accept-Ranges", "bytes"),
        header("Cache-Control", "no-store"),
        header("Content-Type", mime_type(&path)),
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

pub fn ffprobe(path: &Path) -> io::Result<Option<serde_json::Value>> {
    let mut cmd = Command::new("ffprobe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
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
pub fn ffprobe_async(path: PathBuf) -> JoinHandle<io::Result<Option<serde_json::Value>>> {
    thread::spawn(move || ffprobe(&path))
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
