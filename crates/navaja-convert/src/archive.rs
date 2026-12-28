use navaja_core::unique_path;
use navaja_fs::is_cloud_only;
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Component, Path, PathBuf},
    time::Instant,
};
use tempfile::NamedTempFile;
use walkdir::WalkDir;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Debug, Clone, Serialize)]
pub struct ZipCreateResult {
    pub output: PathBuf,
    pub files: usize,
    pub skipped_cloud: usize,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ZipExtractResult {
    pub output_dir: PathBuf,
    pub files: usize,
    pub bytes: u64,
    pub elapsed_ms: u64,
}

/// Valida estrictamente una ruta interna de ZIP contra *zip-slip* (`..`, rutas absolutas,
/// prefijos de unidad Windows o bytes NUL) y devuelve la ruta relativa segura.
fn sanitize_zip_entry_path(raw_name: &str) -> io::Result<PathBuf> {
    if raw_name.is_empty() || raw_name.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Entrada ZIP vacía o con bytes nulos.",
        ));
    }
    if raw_name.starts_with('/') || raw_name.starts_with('\\') {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("Ruta absoluta bloqueada (zip-slip): «{raw_name}»"),
        ));
    }
    let normalized = raw_name.replace('\\', "/");
    if normalized.len() >= 2 && normalized.as_bytes()[1] == b':' {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("Prefijo de unidad bloqueado (zip-slip): «{raw_name}»"),
        ));
    }

    let mut clean = PathBuf::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Recorrido padre «..» bloqueado (zip-slip): «{raw_name}»"),
            ));
        }
        let seg_path = Path::new(seg);
        let mut comps = seg_path.components();
        match (comps.next(), comps.next()) {
            (Some(Component::Normal(part)), None) => clean.push(part),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("Componente inseguro en ZIP (zip-slip): «{raw_name}»"),
                ));
            }
        }
    }
    Ok(clean)
}

fn path_to_zip_name(rel: &Path) -> String {
    rel.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Crea un archivo ZIP (DEFLATE puro en Rust) a partir de archivos y carpetas recursivas,
/// omitiendo archivos OneDrive `CLOUD_ONLY`.
pub fn zip_create(paths: &[PathBuf], output_zip: &Path) -> io::Result<ZipCreateResult> {
    if paths.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Indica al menos un archivo o carpeta para comprimir.",
        ));
    }
    let start = Instant::now();
    if let Some(parent) = output_zip.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let out_abs = std::path::absolute(output_zip).unwrap_or_else(|_| output_zip.to_path_buf());
    let parent = output_zip
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    let tmp = NamedTempFile::new_in(parent)?;
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut files = 0usize;
    let mut skipped_cloud = 0usize;
    let mut input_bytes = 0u64;

    {
        let writer = BufWriter::with_capacity(256 * 1024, tmp.as_file());
        let mut zip = ZipWriter::new(writer);

        for src in paths {
            if !src.exists() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("No existe «{}».", src.display()),
                ));
            }
            if is_cloud_only(src) {
                skipped_cloud += 1;
                continue;
            }
            if src.is_file() {
                let abs = std::path::absolute(src).unwrap_or_else(|_| src.clone());
                if abs == out_abs {
                    continue;
                }
                let name = src
                    .file_name()
                    .ok_or_else(|| io::Error::other("Nombre de archivo inválido."))?
                    .to_string_lossy()
                    .into_owned();
                zip.start_file(&name, options).map_err(io::Error::other)?;
                let mut f = File::open(src)?;
                input_bytes += io::copy(&mut f, &mut zip)?;
                files += 1;
            } else if src.is_dir() {
                let root_name = src
                    .file_name()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("carpeta"));
                for entry in WalkDir::new(src).sort_by_file_name() {
                    let entry = entry.map_err(io::Error::other)?;
                    let p = entry.path();
                    if is_cloud_only(p) {
                        skipped_cloud += 1;
                        continue;
                    }
                    let rel = p.strip_prefix(src).unwrap_or(p);
                    let in_zip = if rel.as_os_str().is_empty() {
                        root_name.clone()
                    } else {
                        root_name.join(rel)
                    };
                    let zname = path_to_zip_name(&in_zip);
                    if zname.is_empty() {
                        continue;
                    }
                    if entry.file_type().is_dir() {
                        zip.add_directory(format!("{zname}/"), options)
                            .map_err(io::Error::other)?;
                    } else if entry.file_type().is_file() {
                        let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
                        if abs == out_abs {
                            continue;
                        }
                        zip.start_file(&zname, options).map_err(io::Error::other)?;
                        let mut f = File::open(p)?;
                        input_bytes += io::copy(&mut f, &mut zip)?;
                        files += 1;
                    }
                }
            }
        }

        let mut inner = zip.finish().map_err(io::Error::other)?;
        inner.flush()?;
    }

    tmp.persist(output_zip).map_err(|e| e.error)?;
    let output_bytes = fs::metadata(output_zip)?.len();
    Ok(ZipCreateResult {
        output: output_zip.to_path_buf(),
        files,
        skipped_cloud,
        input_bytes,
        output_bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

/// Extrae un archivo ZIP en `dest_dir` con protección estricta contra *zip-slip*
/// y preservando archivos existentes mediante `unique_path`.
pub fn zip_extract(zip_path: &Path, dest_dir: &Path) -> io::Result<ZipExtractResult> {
    if is_cloud_only(zip_path) {
        return Err(io::Error::other(
            "Archivo ZIP solo en la nube (OneDrive CLOUD_ONLY): extracción omitida.",
        ));
    }
    let start = Instant::now();
    fs::create_dir_all(dest_dir)?;
    let dest_canon = dest_dir.canonicalize()?;

    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("ZIP inválido: {e}")))?;

    // Validar TODAS las entradas antes de escribir nada (rechazo atómico de zip-slip).
    let mut validated: Vec<(usize, PathBuf, bool)> = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(io::Error::other)?;
        let raw_name = entry
            .name()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
            .into_owned();
        let is_dir = entry.is_dir() || raw_name.ends_with('/') || raw_name.ends_with('\\');
        let rel = sanitize_zip_entry_path(&raw_name)?;
        validated.push((i, rel, is_dir));
    }

    let mut extracted_files = 0usize;
    let mut extracted_bytes = 0u64;

    for (idx, rel, is_dir) in validated {
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dest_canon.join(&rel);
        if !target.starts_with(&dest_canon) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Destino fuera de la carpeta de extracción (zip-slip).",
            ));
        }

        if is_dir {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let final_target = if target.exists() {
            unique_path(&target)?
        } else {
            target
        };
        let mut entry = archive.by_index(idx).map_err(io::Error::other)?;
        let mut out_file = File::create(&final_target)?;
        extracted_bytes += io::copy(&mut entry, &mut out_file)?;
        extracted_files += 1;
    }

    Ok(ZipExtractResult {
        output_dir: dest_dir.to_path_buf(),
        files: extracted_files,
        bytes: extracted_bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_create_and_extract_roundtrip_with_unique_path() {
        let dir = tempfile::tempdir().unwrap();
        let src_dir = dir.path().join("proyecto");
        fs::create_dir_all(src_dir.join("sub")).unwrap();
        fs::write(src_dir.join("nota.txt"), "Hola España ñ".as_bytes()).unwrap();
        fs::write(src_dir.join("sub").join("datos.csv"), b"a,b\n1,2\n").unwrap();
        let loose = dir.path().join("suelto.txt");
        fs::write(&loose, b"archivo suelto").unwrap();

        let archive_path = dir.path().join("paquete.zip");
        let created = zip_create(&[src_dir.clone(), loose.clone()], &archive_path).unwrap();
        assert_eq!(created.files, 3);
        assert_eq!(created.skipped_cloud, 0);
        assert!(created.output_bytes > 0);

        let dest = dir.path().join("extraido");
        let ex1 = zip_extract(&archive_path, &dest).unwrap();
        assert_eq!(ex1.files, 3);
        assert_eq!(
            fs::read_to_string(dest.join("proyecto").join("nota.txt")).unwrap(),
            "Hola España ñ"
        );
        assert_eq!(
            fs::read_to_string(dest.join("suelto.txt")).unwrap(),
            "archivo suelto"
        );

        // Segunda extracción en la misma carpeta: no sobrescribe, usa unique_path
        let ex2 = zip_extract(&archive_path, &dest).unwrap();
        assert_eq!(ex2.files, 3);
        assert!(dest.join("suelto (1).txt").exists());
    }

    #[test]
    fn zip_extract_rejects_zip_slip_entries() {
        let dir = tempfile::tempdir().unwrap();

        // Caso 1: traversal con "../"
        let evil1 = dir.path().join("evil_rel.zip");
        {
            let f = File::create(&evil1).unwrap();
            let mut z = ZipWriter::new(f);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            z.start_file("../escape.txt", opts).unwrap();
            z.write_all(b"boom").unwrap();
            z.finish().unwrap();
        }
        let dest1 = dir.path().join("out1");
        let err1 = zip_extract(&evil1, &dest1).unwrap_err();
        assert_eq!(err1.kind(), io::ErrorKind::PermissionDenied);
        assert!(!dir.path().join("escape.txt").exists());

        // Caso 2: ruta absoluta Windows / POSIX
        let evil2 = dir.path().join("evil_abs.zip");
        {
            let f = File::create(&evil2).unwrap();
            let mut z = ZipWriter::new(f);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            z.start_file("C:\\escape.txt", opts).unwrap();
            z.write_all(b"boom").unwrap();
            z.finish().unwrap();
        }
        let dest2 = dir.path().join("out2");
        let err2 = zip_extract(&evil2, &dest2).unwrap_err();
        assert_eq!(err2.kind(), io::ErrorKind::PermissionDenied);
    }
}
