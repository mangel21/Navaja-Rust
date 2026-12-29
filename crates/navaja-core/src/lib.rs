use serde::Serialize;
use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Video,
    Audio,
    Image,
    Pdf,
    Document,
    Data,
    Model3d,
}

#[derive(Serialize)]
pub struct Family {
    pub kind: Kind,
    pub id: &'static str,
    pub label: &'static str,
    pub exts: &'static [&'static str],
}
pub const KINDS: &[Family] = &[
    Family {
        kind: Kind::Video,
        id: "video",
        label: "Vídeo",
        exts: &[
            "mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv", "flv", "mpg", "mpeg", "3gp", "3g2",
            "ts", "mts", "m2ts", "vob", "ogv", "asf",
        ],
    },
    Family {
        kind: Kind::Audio,
        id: "audio",
        label: "Audio",
        exts: &[
            "mp3", "wav", "flac", "aac", "m4a", "ogg", "opus", "wma", "aiff", "aif", "alac", "oga",
            "m4b", "weba", "mka",
        ],
    },
    Family {
        kind: Kind::Image,
        id: "image",
        label: "Imagen",
        exts: &[
            "jpg", "jpeg", "jfif", "png", "webp", "avif", "heic", "heif", "bmp", "tif", "tiff",
            "gif", "ico", "svg", "psd", "tga", "jpe", "apng", "jp2", "j2k",
        ],
    },
    Family {
        kind: Kind::Pdf,
        id: "pdf",
        label: "PDF",
        exts: &["pdf"],
    },
    Family {
        kind: Kind::Document,
        id: "document",
        label: "Documento",
        exts: &[
            "docx", "doc", "odt", "rtf", "md", "markdown", "html", "htm", "txt", "epub", "pptx",
            "tex",
        ],
    },
    Family {
        kind: Kind::Data,
        id: "data",
        label: "Datos",
        exts: &["csv", "tsv", "xlsx", "xls", "ods", "json", "jsonl", "xml"],
    },
    Family {
        kind: Kind::Model3d,
        id: "model3d",
        label: "3D",
        exts: &["stl", "obj", "ply", "glb", "gltf", "off", "3mf", "dae"],
    },
];

pub fn ext_of(path: impl AsRef<Path>) -> String {
    path.as_ref()
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn kind_of(path: impl AsRef<Path>) -> Option<Kind> {
    let ext = ext_of(path);
    // QOI se añade al motor nativo sin alterar el catálogo histórico.
    if ext == "qoi" {
        return Some(Kind::Image);
    }
    KINDS
        .iter()
        .find(|f| f.exts.contains(&ext.as_str()))
        .map(|f| f.kind)
}

pub fn viewer_kind<P: AsRef<Path>>(paths: &[P]) -> Option<Kind> {
    let kind = kind_of(paths.first()?)?;
    (matches!(kind, Kind::Video | Kind::Audio | Kind::Image | Kind::Pdf)
        && paths
            .iter()
            .all(|p| kind_of(p) == Some(kind) && p.as_ref().is_file()))
    .then_some(kind)
}

/// Selección en base uno, resultado en base cero y en orden de aparición.
pub fn parse_pages(spec: &str, count: usize) -> Result<Vec<usize>, String> {
    if count == 0 {
        return Err("El PDF no tiene páginas.".into());
    }
    let text = spec.trim().to_lowercase();
    if matches!(text.as_str(), "" | "todas" | "todo" | "all") {
        return Ok((0..count).collect());
    }
    let mut pages = Vec::new();
    let mut seen = HashSet::new();
    for part in text
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|p| !p.is_empty())
    {
        let number = |s: &str, default| {
            if s.is_empty() {
                return Ok(default);
            }
            if s.bytes().all(|b| b.is_ascii_digit())
                && let Ok(n) = s.parse::<usize>()
            {
                return Ok(n);
            }
            Err(format!(
                "No entiendo «{part}» en las páginas. Ejemplos: 1-3, 5, 8-  (vacío = todas)"
            ))
        };
        let (a, b, step) = match part {
            "impares" => (1, count, 2),
            "pares" => (2, count, 2),
            _ => {
                let (a, b) = part.split_once('-').unwrap_or((part, part));
                let (a, b) = (number(a, 1)?, number(b, count)?);
                if a < 1 || b > count || a > b {
                    return Err(format!(
                        "Las páginas «{part}» no existen: el PDF tiene {count}."
                    ));
                }
                (a, b, 1)
            }
        };
        pages.extend((a - 1..b).step_by(step).filter(|p| seen.insert(*p)));
    }
    if pages.is_empty() {
        return Err(format!(
            "Ninguna página coincide con «{text}» en un PDF de {count} página(s)."
        ));
    }
    Ok(pages)
}

pub fn human_size(bytes: u64) -> String {
    let mut n = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB"] {
        if n < 1024.0 {
            break;
        }
        n /= 1024.0;
        unit = next;
    }
    if unit == "B" || n >= 100.0 {
        format!("{n:.0} {unit}")
    } else {
        format!("{n:.1} {unit}").replace('.', ",")
    }
}
pub fn size_change(before: u64, after: u64) -> String {
    format!(
        "{} → {} ({:.0}%)",
        human_size(before),
        human_size(after),
        after as f64 / before.max(1) as f64 * 100.0
    )
}

fn numbered_path(path: &Path, index: u64) -> io::Result<PathBuf> {
    let stem = path
        .file_stem()
        .ok_or_else(|| io::Error::other("Falta el nombre de salida."))?;
    if index == 0 {
        return Ok(path.to_owned());
    }
    let mut name = stem.to_owned();
    name.push(format!(" ({index})"));
    if let Some(ext) = path.extension() {
        name.push(".");
        name.push(ext);
    }
    Ok(path.with_file_name(name))
}

/// Crea un archivo vacío de forma exclusiva, incluso entre procesos.
pub fn unique_path(path: &Path) -> io::Result<PathBuf> {
    for index in 0u64.. {
        let candidate = numbered_path(path, index)?;
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(_) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("No quedan nombres disponibles."))
}

/// Publica el temporal terminado sin abrir un intervalo entre comprobar y escribir.
/// Si otro proceso gana el nombre, reintenta con los mismos datos, sin volver a convertir.
pub fn persist_unique(mut tmp: tempfile::NamedTempFile, path: &Path) -> io::Result<PathBuf> {
    for index in 0u64.. {
        let candidate = numbered_path(path, index)?;
        match tmp.persist_noclobber(&candidate) {
            Ok(_) => return Ok(candidate),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => tmp = e.file,
            Err(e) => return Err(e.error),
        }
    }
    Err(io::Error::other("No quedan nombres disponibles."))
}

#[derive(Debug)]
pub struct Reservation {
    path: PathBuf,
    placeholder: bool,
}
impl Reservation {
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// Llamar después de publicar correctamente el archivo temporal.
    pub fn commit(mut self) -> PathBuf {
        self.placeholder = false;
        std::mem::take(&mut self.path)
    }
}
impl Drop for Reservation {
    fn drop(&mut self) {
        if self.placeholder {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn key(p: &Path) -> io::Result<PathBuf> {
    let absolute = p.canonicalize()?;
    #[cfg(windows)]
    let absolute = PathBuf::from(absolute.to_string_lossy().to_lowercase());
    Ok(absolute)
}

/// Planificar todas las salidas antes de repartir el lote entre hilos.
pub struct BatchOutputs {
    protected: HashSet<PathBuf>,
}
impl BatchOutputs {
    pub fn new(inputs: &[PathBuf]) -> io::Result<Self> {
        Ok(Self {
            protected: inputs.iter().map(|p| key(p)).collect::<io::Result<_>>()?,
        })
    }
    pub fn reserve(&mut self, path: &Path, overwrite: bool) -> io::Result<Reservation> {
        if overwrite && path.is_file() && self.protected.insert(key(path)?) {
            return Ok(Reservation {
                path: path.to_owned(),
                placeholder: false,
            });
        }
        let slot = Reservation {
            path: unique_path(path)?,
            placeholder: true,
        };
        self.protected.insert(key(slot.path())?);
        Ok(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry() {
        assert_eq!(KINDS.len(), 7);
        for f in KINDS {
            for e in f.exts {
                assert_eq!(kind_of(format!("doc.{}", e.to_uppercase())), Some(f.kind))
            }
        }
        assert_eq!(ext_of(".gitignore"), "");
        assert_eq!(kind_of("a.xyz"), None);
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.mp4");
        assert_eq!(viewer_kind(&[&a]), None);
        fs::write(&a, []).unwrap();
        assert_eq!(viewer_kind(&[&a]), Some(Kind::Video));
        assert_eq!(viewer_kind(&[a, d.path().join("b.png")]), None);
    }
    #[test]
    fn pages() {
        for s in ["", "todas", "TODO", "all", "-"] {
            assert_eq!(parse_pages(s, 3).unwrap(), [0, 1, 2])
        }
        assert_eq!(parse_pages("1-3, 5, 8-", 9).unwrap(), [0, 1, 2, 4, 7, 8]);
        assert_eq!(
            parse_pages("4; impares pares -3", 5).unwrap(),
            [3, 0, 2, 4, 1]
        );
        for s in ["0", "4", "3-2", "a", "--", "1-2-3", "+1", ";"] {
            assert!(parse_pages(s, 3).is_err())
        }
        assert!(parse_pages("pares", 1).is_err());
        assert!(parse_pages("", 0).is_err());
    }
    #[test]
    fn sizes() {
        assert_eq!(size_change(1536, 768), "1,5 KB → 768 B (50%)");
        assert_eq!(human_size(1024 * 100), "100 KB");
        assert_eq!(human_size(1 << 40), "1024 GB");
    }
    #[test]
    fn simultaneous_publications_do_not_clobber() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("tabla.csv");
        fs::write(&path, "original").unwrap();
        let values = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8u8)
                .map(|id| {
                    let path = &path;
                    scope.spawn(move || {
                        let tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
                        fs::write(tmp.path(), [id]).unwrap();
                        persist_unique(tmp, path).unwrap()
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| fs::read(h.join().unwrap()).unwrap()[0])
                .collect::<HashSet<_>>()
        });
        assert_eq!(values.len(), 8);
        assert_eq!(fs::read(path).unwrap(), b"original");
    }

    #[test]
    fn concurrent_reservations() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("foto.jpg");
        fs::write(&p, b"original").unwrap();
        let paths = std::thread::scope(|s| {
            let workers: Vec<_> = (0..16)
                .map(|_| s.spawn(|| unique_path(&p).unwrap()))
                .collect();
            workers
                .into_iter()
                .map(|w| w.join().unwrap())
                .collect::<HashSet<_>>()
        });
        assert_eq!(paths.len(), 16);
        assert!(paths.contains(&d.path().join("foto (16).jpg")));
        assert_eq!(fs::read(p).unwrap(), b"original");
    }
}
