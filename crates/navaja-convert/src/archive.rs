use navaja_core::persist_unique;
use navaja_fs::is_cloud_only;
use serde::Serialize;
use std::{
    collections::HashSet,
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
        navaja_fs::validate_windows_name(seg)
            .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;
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

// No comparar rutas completas por texto: una entrada puede venir de una carpeta
// relativa, con otra capitalización o a través de un alias del directorio.
fn same_output(path: &Path, output: &Path) -> bool {
    if path == output {
        return true;
    }
    let Some(name) = path.file_name() else {
        return false;
    };
    if !output.file_name().is_some_and(|s| {
        s.to_string_lossy().to_lowercase() == name.to_string_lossy().to_lowercase()
    }) {
        return false;
    }
    matches!((path.canonicalize(), output.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn archive_root(src: &Path, used: &mut HashSet<String>) -> PathBuf {
    let base = PathBuf::from(
        src.file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("carpeta")),
    );
    let mut name = base.clone();
    let mut index = 1u64;
    while !used.insert(name.to_string_lossy().to_lowercase()) {
        let mut next = base.file_stem().unwrap_or_default().to_owned();
        next.push(format!(" ({index})"));
        if let Some(ext) = base.extension() {
            next.push(".");
            next.push(ext);
        }
        name = PathBuf::from(next);
        index += 1;
    }
    name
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
    let mut roots = HashSet::new();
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
            let root_name = archive_root(src, &mut roots);
            if src.is_file() {
                let name = path_to_zip_name(&root_name);
                zip.start_file(&name, options).map_err(io::Error::other)?;
                let mut f = File::open(src)?;
                input_bytes += io::copy(&mut f, &mut zip)?;
                files += 1;
            } else if src.is_dir() {
                let mut entries = WalkDir::new(src).sort_by_file_name().into_iter();
                while let Some(entry) = entries.next() {
                    let entry = entry.map_err(io::Error::other)?;
                    let p = entry.path();
                    if is_cloud_only(p) {
                        if entry.file_type().is_dir() {
                            entries.skip_current_dir();
                        }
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
                        if same_output(p, tmp.path()) || same_output(p, output_zip) {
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

    let output_bytes = tmp.as_file().metadata()?.len();
    let output = persist_unique(tmp, output_zip)?;
    Ok(ZipCreateResult {
        output,
        files,
        skipped_cloud,
        input_bytes,
        output_bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

/// Extrae un archivo ZIP en `dest_dir` con protección estricta contra *zip-slip*
/// y preservando archivos existentes mediante `persist_unique`.
pub fn zip_extract(zip_path: &Path, dest_dir: &Path) -> io::Result<ZipExtractResult> {
    if is_cloud_only(zip_path) {
        return Err(io::Error::other(
            "Archivo ZIP solo en la nube (OneDrive CLOUD_ONLY): extracción omitida.",
        ));
    }
    let start = Instant::now();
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

    fs::create_dir_all(dest_dir)?;
    let dest_canon = dest_dir.canonicalize()?;
    let mut extracted_files = 0usize;
    let mut extracted_bytes = 0u64;

    for (idx, rel, is_dir) in validated {
        if rel.as_os_str().is_empty() {
            continue;
        }
        let mut dir = dest_canon.clone();
        let dirs = if is_dir {
            rel.as_path()
        } else {
            rel.parent().unwrap_or(Path::new(""))
        };
        for part in dirs.components() {
            dir.push(part);
            // Inspeccionar cada nivel antes de crear hijos en una carpeta ya existente.
            match fs::symlink_metadata(&dir) {
                Ok(m) if m.is_symlink() || !m.is_dir() => {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        format!("La ruta no es una carpeta normal: «{}».", dir.display()),
                    ));
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => fs::create_dir(&dir)?,
                Err(e) => return Err(e),
            }
        }
        if is_dir {
            continue;
        }
        let mut entry = archive.by_index(idx).map_err(io::Error::other)?;
        let mut tmp = NamedTempFile::new_in(&dir)?;
        extracted_bytes += io::copy(&mut entry, &mut tmp)?;
        tmp.flush()?;
        persist_unique(tmp, &dest_canon.join(&rel))?;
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
    fn zip_in_source_folder_excludes_temporary_and_preserves_existing_output() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("entrada");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("nota.txt"), b"nota").unwrap();
        let out = src.join("datos.zip");
        fs::write(&out, b"previo").unwrap();
        let created = zip_create(&[src.clone()], &out).unwrap();
        assert_eq!(fs::read(out).unwrap(), b"previo");
        assert_eq!(created.output, src.join("datos (1).zip"));
        assert_eq!((created.files, created.input_bytes), (1, 4));
        let mut z = ZipArchive::new(File::open(created.output).unwrap()).unwrap();
        assert_eq!(z.len(), 2);
        assert!(z.by_name("entrada/nota.txt").is_ok());
    }

    #[test]
    fn zip_keeps_both_files_with_same_name_and_rejects_invalid_windows_names() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a/nota.txt");
        let b = d.path().join("b/nota.txt");
        for (f, text) in [(&a, "uno"), (&b, "dos")] {
            fs::create_dir(f.parent().unwrap()).unwrap();
            fs::write(f, text).unwrap();
        }
        let path = d.path().join("salida.zip");
        zip_create(&[a, b], &path).unwrap();
        zip_extract(&path, d.path()).unwrap();
        assert_eq!(fs::read(d.path().join("nota.txt")).unwrap(), b"uno");
        assert_eq!(fs::read(d.path().join("nota (1).txt")).unwrap(), b"dos");
        for name in ["aux.txt", "a/b.", "a/b ", "nota:datos"] {
            assert!(sanitize_zip_entry_path(name).is_err());
        }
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
