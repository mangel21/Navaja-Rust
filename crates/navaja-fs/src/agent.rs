use crate::{
    F_CLOUD, F_DIR, F_LINK, SKIP_DIRS, list_dir, rename_entry, sha256_file, trash_paths,
};
use navaja_core::{Kind, human_size, kind_of};
use crate::explorer::norm_path_key;
use rayon::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Debug, Clone, Serialize)]
pub struct KindBucket {
    pub kind: String,
    pub count: usize,
    pub bytes: u64,
    pub human: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TopFile {
    pub path: String,
    pub bytes: u64,
    pub human: String,
    pub kind: String,
    pub cloud: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TopDir {
    pub name: String,
    pub path: String,
    pub files: usize,
    pub bytes: u64,
    pub human: String,
    pub cloud_files: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct FolderMap {
    pub root: String,
    pub files: usize,
    pub dirs: usize,
    pub total_bytes: u64,
    pub total_human: String,
    pub cloud_only_files: usize,
    pub cloud_only_bytes: u64,
    pub cloud_only_human: String,
    pub by_kind: Vec<KindBucket>,
    pub top_files: Vec<TopFile>,
    pub top_dirs: Vec<TopDir>,
    pub elapsed_ms: f64,
}

#[derive(Default)]
struct SubtreeAcc {
    files: usize,
    dirs: usize,
    bytes: u64,
    cloud_files: usize,
    cloud_bytes: u64,
    by_kind: HashMap<&'static str, (usize, u64)>,
    top_files: Vec<(u64, String, &'static str, bool)>,
}

fn kind_slug(name: &str) -> &'static str {
    match kind_of(Path::new(name)) {
        Some(Kind::Video) => "video",
        Some(Kind::Audio) => "audio",
        Some(Kind::Image) => "image",
        Some(Kind::Pdf) => "pdf",
        Some(Kind::Document) => "document",
        Some(Kind::Data) => "data",
        Some(Kind::Model3d) => "model3d",
        None => "other",
    }
}

fn is_skipped(name: &str) -> bool {
    SKIP_DIRS.iter().any(|s| s.eq_ignore_ascii_case(name))
}

fn scan_subtree(start: &Path, max_depth: Option<usize>, top_n: usize) -> SubtreeAcc {
    let mut acc = SubtreeAcc::default();
    let mut stack: Vec<(PathBuf, usize)> = vec![(start.to_path_buf(), 1)];
    let keep = top_n.max(1);

    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = list_dir(&dir) else {
            continue;
        };
        for e in entries {
            let is_dir = (e.1 & F_DIR) != 0;
            let is_link = (e.1 & F_LINK) != 0;
            let is_cloud = (e.1 & F_CLOUD) != 0;
            if is_dir {
                acc.dirs += 1;
                if !is_link
                    && !is_skipped(&e.0)
                    && max_depth.is_none_or(|limit| depth < limit)
                {
                    stack.push((dir.join(&e.0), depth + 1));
                }
            } else {
                acc.files += 1;
                acc.bytes = acc.bytes.saturating_add(e.2);
                if is_cloud {
                    acc.cloud_files += 1;
                    acc.cloud_bytes = acc.cloud_bytes.saturating_add(e.2);
                }
                let slug = kind_slug(&e.0);
                let bucket = acc.by_kind.entry(slug).or_insert((0, 0));
                bucket.0 += 1;
                bucket.1 = bucket.1.saturating_add(e.2);

                if acc.top_files.len() < keep * 4 {
                    acc.top_files
                        .push((e.2, dir.join(&e.0).to_string_lossy().into_owned(), slug, is_cloud));
                } else {
                    acc.top_files.sort_unstable_by(|a, b| b.0.cmp(&a.0));
                    acc.top_files.truncate(keep);
                    if let Some(last) = acc.top_files.last()
                        && e.2 > last.0
                    {
                        acc.top_files.push((
                            e.2,
                            dir.join(&e.0).to_string_lossy().into_owned(),
                            slug,
                            is_cloud,
                        ));
                    }
                }
            }
        }
    }
    acc.top_files.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    acc.top_files.truncate(keep);
    acc
}

/// Radiografía paralela de una carpeta pensada para agentes de IA:
/// nunca lee el contenido de los archivos (segura con OneDrive `CLOUD_ONLY`).
pub fn map_folder(root: &Path, max_depth: Option<usize>, top_n: usize) -> io::Result<FolderMap> {
    let t0 = Instant::now();
    let entries = list_dir(root)?;
    let keep = top_n.clamp(1, 200);

    let mut files = 0usize;
    let mut dirs = 0usize;
    let mut total_bytes = 0u64;
    let mut cloud_only_files = 0usize;
    let mut cloud_only_bytes = 0u64;
    let mut by_kind: BTreeMap<&'static str, (usize, u64)> = BTreeMap::new();
    let mut top_files_raw: Vec<(u64, String, &'static str, bool)> = Vec::new();
    let mut child_dirs: Vec<(String, PathBuf)> = Vec::new();

    for e in entries {
        let is_dir = (e.1 & F_DIR) != 0;
        let is_link = (e.1 & F_LINK) != 0;
        let is_cloud = (e.1 & F_CLOUD) != 0;
        if is_dir {
            dirs += 1;
            if !is_link
                && !is_skipped(&e.0)
                && max_depth.is_none_or(|limit| limit > 0)
            {
                child_dirs.push((e.0.clone(), root.join(&e.0)));
            }
        } else {
            files += 1;
            total_bytes = total_bytes.saturating_add(e.2);
            if is_cloud {
                cloud_only_files += 1;
                cloud_only_bytes = cloud_only_bytes.saturating_add(e.2);
            }
            let slug = kind_slug(&e.0);
            let b = by_kind.entry(slug).or_insert((0, 0));
            b.0 += 1;
            b.1 = b.1.saturating_add(e.2);
            top_files_raw.push((
                e.2,
                root.join(&e.0).to_string_lossy().into_owned(),
                slug,
                is_cloud,
            ));
        }
    }

    let sub_results: Vec<(String, PathBuf, SubtreeAcc)> = child_dirs
        .into_par_iter()
        .map(|(name, path)| {
            let acc = scan_subtree(&path, max_depth, keep);
            (name, path, acc)
        })
        .collect();

    let mut top_dirs: Vec<TopDir> = Vec::with_capacity(sub_results.len());
    for (name, path, acc) in sub_results {
        files += acc.files;
        dirs += acc.dirs;
        total_bytes = total_bytes.saturating_add(acc.bytes);
        cloud_only_files += acc.cloud_files;
        cloud_only_bytes = cloud_only_bytes.saturating_add(acc.cloud_bytes);
        for (k, (c, b)) in acc.by_kind {
            let entry = by_kind.entry(k).or_insert((0, 0));
            entry.0 += c;
            entry.1 = entry.1.saturating_add(b);
        }
        top_files_raw.extend(acc.top_files);
        top_dirs.push(TopDir {
            name,
            path: path.to_string_lossy().into_owned(),
            files: acc.files,
            bytes: acc.bytes,
            human: human_size(acc.bytes),
            cloud_files: acc.cloud_files,
        });
    }

    top_files_raw.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    top_files_raw.truncate(keep);
    let top_files = top_files_raw
        .into_iter()
        .map(|(bytes, path, kind, cloud)| TopFile {
            path,
            bytes,
            human: human_size(bytes),
            kind: kind.to_owned(),
            cloud,
        })
        .collect();

    top_dirs.sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes));
    top_dirs.truncate(keep);

    let mut kind_vec: Vec<KindBucket> = by_kind
        .into_iter()
        .map(|(kind, (count, bytes))| KindBucket {
            kind: kind.to_owned(),
            count,
            bytes,
            human: human_size(bytes),
        })
        .collect();
    kind_vec.sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes));

    Ok(FolderMap {
        root: root.to_string_lossy().into_owned(),
        files,
        dirs,
        total_bytes,
        total_human: human_size(total_bytes),
        cloud_only_files,
        cloud_only_bytes,
        cloud_only_human: human_size(cloud_only_bytes),
        by_kind: kind_vec,
        top_files,
        top_dirs,
        elapsed_ms: (t0.elapsed().as_secs_f64() * 10000.0).round() / 10.0,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub bytes: u64,
    pub human: String,
    pub wasted_bytes: u64,
    pub wasted_human: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateReport {
    pub root: String,
    pub scanned_files: usize,
    pub skipped_cloud_files: usize,
    pub total_groups: usize,
    pub total_wasted_bytes: u64,
    pub total_wasted_human: String,
    pub groups: Vec<DuplicateGroup>,
    pub elapsed_ms: f64,
}

fn partial_sha256(path: &Path) -> io::Result<[u8; 32]> {
    let mut f = File::open(path)?;
    let mut buf = [0u8; 4096];
    let n = f.read(&mut buf)?;
    let mut h = Sha256::new();
    h.update(&buf[..n]);
    Ok(h.finalize().into())
}

fn collect_local_files(start: &Path, min_bytes: u64) -> (Vec<(u64, PathBuf)>, usize, usize) {
    let mut out = Vec::new();
    let mut scanned = 0usize;
    let mut skipped_cloud = 0usize;
    let mut stack = vec![start.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = list_dir(&dir) else {
            continue;
        };
        for e in entries {
            let is_dir = (e.1 & F_DIR) != 0;
            let is_link = (e.1 & F_LINK) != 0;
            let is_cloud = (e.1 & F_CLOUD) != 0;
            if is_dir {
                if !is_link && !is_skipped(&e.0) {
                    stack.push(dir.join(&e.0));
                }
            } else {
                scanned += 1;
                if is_cloud {
                    skipped_cloud += 1;
                    continue;
                }
                if e.2 >= min_bytes {
                    out.push((e.2, dir.join(&e.0)));
                }
            }
        }
    }
    (out, scanned, skipped_cloud)
}

/// Detector exacto de duplicados en 3 fases:
/// tamaño -> hash parcial 4 KB en paralelo -> SHA-256 completo en paralelo.
/// Omite automáticamente archivos OneDrive solo-nube (`F_CLOUD`).
pub fn find_duplicates(
    root: &Path,
    min_bytes: u64,
    limit: usize,
) -> io::Result<DuplicateReport> {
    let t0 = Instant::now();
    let top_entries = list_dir(root)?;
    let mut top_files = Vec::new();
    let mut subdirs = Vec::new();
    let mut scanned_files = 0usize;
    let mut skipped_cloud_files = 0usize;

    for e in top_entries {
        let is_dir = (e.1 & F_DIR) != 0;
        let is_link = (e.1 & F_LINK) != 0;
        let is_cloud = (e.1 & F_CLOUD) != 0;
        if is_dir {
            if !is_link && !is_skipped(&e.0) {
                subdirs.push(root.join(&e.0));
            }
        } else {
            scanned_files += 1;
            if is_cloud {
                skipped_cloud_files += 1;
            } else if e.2 >= min_bytes {
                top_files.push((e.2, root.join(&e.0)));
            }
        }
    }

    let sub_collected: Vec<(Vec<(u64, PathBuf)>, usize, usize)> = subdirs
        .par_iter()
        .map(|d| collect_local_files(d, min_bytes))
        .collect();

    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (sz, p) in top_files {
        by_size.entry(sz).or_default().push(p);
    }
    for (files, sc, sk) in sub_collected {
        scanned_files += sc;
        skipped_cloud_files += sk;
        for (sz, p) in files {
            by_size.entry(sz).or_default().push(p);
        }
    }

    // Fase 2: solo tamaños con >= 2 archivos -> hash de los primeros 4 KB en paralelo.
    let size_candidates: Vec<(u64, PathBuf)> = by_size
        .into_iter()
        .filter(|(_, v)| v.len() >= 2)
        .flat_map(|(sz, v)| v.into_iter().map(move |p| (sz, p)))
        .collect();

    let partial_hashed: Vec<(u64, [u8; 32], PathBuf)> = size_candidates
        .into_par_iter()
        .filter_map(|(sz, p)| partial_sha256(&p).ok().map(|h| (sz, h, p)))
        .collect();

    let mut by_partial: HashMap<(u64, [u8; 32]), Vec<PathBuf>> = HashMap::new();
    for (sz, h, p) in partial_hashed {
        by_partial.entry((sz, h)).or_default().push(p);
    }

    // Fase 3: solo colisiones de hash parcial -> SHA-256 completo en paralelo.
    let full_candidates: Vec<(u64, PathBuf)> = by_partial
        .into_iter()
        .filter(|(_, v)| v.len() >= 2)
        .flat_map(|((sz, _), v)| v.into_iter().map(move |p| (sz, p)))
        .collect();

    let full_hashed: Vec<(u64, String, PathBuf)> = full_candidates
        .into_par_iter()
        .filter_map(|(sz, p)| sha256_file(&p).ok().map(|h| (sz, h, p)))
        .collect();

    let mut by_full: HashMap<(u64, String), Vec<PathBuf>> = HashMap::new();
    for (sz, h, p) in full_hashed {
        by_full.entry((sz, h)).or_default().push(p);
    }

    let mut groups: Vec<DuplicateGroup> = by_full
        .into_iter()
        .filter(|(_, v)| v.len() >= 2)
        .map(|((bytes, sha256), mut paths)| {
            paths.sort();
            let wasted_bytes = bytes.saturating_mul((paths.len() - 1) as u64);
            DuplicateGroup {
                sha256,
                bytes,
                human: human_size(bytes),
                wasted_bytes,
                wasted_human: human_size(wasted_bytes),
                files: paths
                    .into_iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect(),
            }
        })
        .collect();

    groups.sort_unstable_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes));
    let total_groups = groups.len();
    let total_wasted_bytes: u64 = groups.iter().map(|g| g.wasted_bytes).sum();
    if limit > 0 && groups.len() > limit {
        groups.truncate(limit);
    }

    Ok(DuplicateReport {
        root: root.to_string_lossy().into_owned(),
        scanned_files,
        skipped_cloud_files,
        total_groups,
        total_wasted_bytes,
        total_wasted_human: human_size(total_wasted_bytes),
        groups,
        elapsed_ms: (t0.elapsed().as_secs_f64() * 10000.0).round() / 10.0,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct MoveStep {
    pub from: String,
    pub to: String,
    pub collision_renamed: bool,
    pub dry_run: bool,
}

fn preview_unique_dest(
    dest_dir: &Path, file_name: &str, overwrite: bool, planned: &HashSet<String>,
) -> (PathBuf, bool) {
    let base = dest_dir.join(file_name);
    if (overwrite || !base.exists()) && !planned.contains(&norm_path_key(&base)) {
        return (base, false);
    }
    let stem = base
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = base.extension().and_then(|e| e.to_str());
    for n in 1u64.. {
        let candidate_name = match ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        let cand = dest_dir.join(candidate_name);
        if !cand.exists() && !planned.contains(&norm_path_key(&cand)) {
            return (cand, true);
        }
    }
    unreachable!()
}

// No quitar una reserva antes de renombrar: otra aplicación podría ocupar el nombre.
#[cfg(windows)]
pub(crate) fn rename_new(src: &Path, dst: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    fn wide(path: &Path) -> io::Result<Vec<u16>> {
        let absolute = std::path::absolute(path)?;
        let mut name: Vec<_> = absolute.as_os_str().encode_wide().collect();
        if name.contains(&0) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Ruta no válida."));
        }
        if name.len() >= 248 && !name.starts_with(&[92, 92, 63, 92]) {
            if name.starts_with(&[92, 92]) {
                name.splice(..2, r"\\?\UNC\".encode_utf16());
            } else {
                name.splice(..0, r"\\?\".encode_utf16());
            }
        }
        name.push(0);
        Ok(name)
    }
    let from = wide(src)?;
    let to = wide(dst)?;
    // SAFETY: las dos rutas UTF-16 terminan en NUL y viven hasta el retorno.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn rename_new(src: &Path, dst: &Path) -> io::Result<()> {
    if dst.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(src, dst)
}

pub(crate) fn move_exact(src: &Path, dst: &Path, replace: bool) -> io::Result<()> {
    let result = if replace { fs::rename(src, dst) } else { rename_new(src, dst) };
    match result {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            if !fs::symlink_metadata(src)?.is_file() || crate::is_cloud_only(src) {
                return Err(io::Error::other("Entre unidades solo se mueven archivos locales."));
            }
            let tmp = tempfile::NamedTempFile::new_in(dst.parent().unwrap_or(Path::new(".")))?;
            let size = fs::metadata(src)?.len();
            if fs::copy(src, tmp.path())? != size || tmp.as_file().metadata()?.len() != size {
                return Err(io::Error::other("La copia no tiene el tamaño esperado."));
            }
            tmp.as_file().sync_all()?;
            if replace {
                tmp.persist(dst).map_err(|e| e.error)?;
            } else {
                tmp.persist_noclobber(dst).map_err(|e| e.error)?;
            }
            fs::remove_file(src).map_err(|e| io::Error::other(format!(
                "Se copió a «{}», pero se conserva el original: {e}", dst.display()
            )))
        }
        other => other,
    }
}

/// El simulador y la ejecución comparten el mismo plan, incluidas las colisiones internas.
pub fn move_entries(
    paths: &[PathBuf],
    dest_dir: &Path,
    overwrite: bool,
    dry_run: bool,
) -> io::Result<Vec<MoveStep>> {
    if paths.is_empty() || dest_dir.as_os_str().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Indica origen y destino."));
    }
    let mut planned = HashSet::new();
    let mut dirs = Vec::new();
    let mut steps = Vec::with_capacity(paths.len());
    let dest_key = norm_path_key(dest_dir);
    for src in paths {
        let meta = fs::symlink_metadata(src)?;
        let key = norm_path_key(src);
        if meta.is_dir() && Path::new(&dest_key).starts_with(&key) {
            return Err(io::Error::other("Una carpeta no se puede mover dentro de sí misma."));
        }
        if !planned.insert(key.clone()) {
            return Err(io::Error::other("Se ha indicado dos veces la misma ruta."));
        }
        if meta.is_dir() {
            dirs.push(key);
        }
    }
    for src in paths {
        let key = norm_path_key(src);
        if dirs.iter().any(|dir| dir != &key && Path::new(&key).starts_with(dir)) {
            return Err(io::Error::other(
                "No se puede mover a la vez una carpeta y un elemento que contiene.",
            ));
        }
    }
    for src in paths {
        let name = src.file_name().and_then(|n| n.to_str())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Ruta sin nombre final."))?;
        let (target, renamed) = preview_unique_dest(dest_dir, name, overwrite, &planned);
        planned.insert(norm_path_key(&target));
        steps.push(MoveStep {
            from: src.to_string_lossy().into_owned(),
            to: target.to_string_lossy().into_owned(),
            collision_renamed: renamed,
            dry_run,
        });
    }
    if !dry_run {
        fs::create_dir_all(dest_dir)?;
        for (src, step) in paths.iter().zip(&steps) {
            move_exact(src, Path::new(&step.to), overwrite && !step.collision_renamed)?;
        }
    }
    Ok(steps)
}

#[derive(Debug, Clone, Serialize)]
pub struct TrashPlan {
    pub dry_run: bool,
    pub count: usize,
    pub total_bytes: u64,
    pub total_human: String,
    pub items: Vec<String>,
}

/// Envía rutas a la Papelera de Windows (reversible). Con `dry_run = true` solo devuelve el plan.
pub fn safe_trash(paths: &[PathBuf], dry_run: bool) -> io::Result<TrashPlan> {
    if paths.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Indica al menos una ruta para enviar a la Papelera.",
        ));
    }
    let mut total_bytes = 0u64;
    let mut items = Vec::with_capacity(paths.len());
    for p in paths {
        let meta = fs::symlink_metadata(p)?;
        if meta.is_file() {
            total_bytes = total_bytes.saturating_add(meta.len());
        }
        items.push(p.to_string_lossy().into_owned());
    }
    if !dry_run {
        trash_paths(paths)?;
    }
    Ok(TrashPlan {
        dry_run,
        count: items.len(),
        total_bytes,
        total_human: human_size(total_bytes),
        items,
    })
}

/// Renombra una ruta o devuelve el plan con `dry_run = true`.
pub fn safe_rename(path: &Path, new_name: &str, dry_run: bool) -> io::Result<MoveStep> {
    if !path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("No existe «{}».", path.display()),
        ));
    }
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Ruta sin carpeta padre."))?;
    if dry_run {
        let trimmed = new_name.trim();
        let target = parent.join(trimmed);
        if target.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("Ya existe «{trimmed}»."),
            ));
        }
        return Ok(MoveStep {
            from: path.to_string_lossy().into_owned(),
            to: target.to_string_lossy().into_owned(),
            collision_renamed: false,
            dry_run: true,
        });
    }
    let target = rename_entry(path, new_name)?;
    Ok(MoveStep {
        from: path.to_string_lossy().into_owned(),
        to: target.to_string_lossy().into_owned(),
        collision_renamed: false,
        dry_run: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_and_duplicates() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("fotos");
        fs::create_dir(&sub).unwrap();
        let payload = vec![42u8; 8192];
        fs::write(sub.join("a.jpg"), &payload).unwrap();
        fs::write(sub.join("b.jpg"), &payload).unwrap();
        fs::write(d.path().join("nota.pdf"), b"pdf-unico").unwrap();

        let map = map_folder(d.path(), None, 10).unwrap();
        assert_eq!(map.files, 3);
        assert_eq!(map.dirs, 1);
        assert!(map.by_kind.iter().any(|k| k.kind == "image" && k.count == 2));

        let dups = find_duplicates(d.path(), 1, 50).unwrap();
        assert_eq!(dups.total_groups, 1);
        assert_eq!(dups.total_wasted_bytes, 8192);
        assert_eq!(dups.groups[0].files.len(), 2);
    }

    #[test]
    fn preview_accounts_for_identical_names_in_one_batch() {
        let d = tempfile::tempdir().unwrap();
        let dest = d.path().join("out");
        let files = ["a", "b"].map(|dir| d.path().join(dir).join("nota.txt"));
        for f in &files {
            fs::create_dir(f.parent().unwrap()).unwrap();
            fs::write(f, "contenido").unwrap();
        }
        let preview = move_entries(&files, &dest, false, true).unwrap();
        assert!(!dest.exists());
        assert_ne!(preview[0].to, preview[1].to);
        let done = move_entries(&files, &dest, false, false).unwrap();
        assert_eq!(preview[1].to, done[1].to);
        assert!(move_exact(Path::new(&done[0].to), Path::new(&done[1].to), false).is_err());
        assert!(dest.join("nota.txt").exists());
    }

    #[test]
    fn move_and_rename_dry_run_and_collision() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("origen");
        let dst = d.path().join("destino");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dst).unwrap();

        let f = src.join("doc.txt");
        fs::write(&f, b"nuevo").unwrap();
        fs::write(dst.join("doc.txt"), b"existente").unwrap();

        let sim = move_entries(std::slice::from_ref(&f), &dst, false, true).unwrap();
        assert!(sim[0].dry_run);
        assert!(sim[0].collision_renamed);
        assert!(f.exists());

        let moved = move_entries(std::slice::from_ref(&f), &dst, false, false).unwrap();
        assert!(!moved[0].dry_run);
        assert!(moved[0].collision_renamed);
        assert!(!f.exists());
        assert!(Path::new(&moved[0].to).exists());
        assert_eq!(fs::read(dst.join("doc.txt")).unwrap(), b"existente");

        let ren_sim = safe_rename(Path::new(&moved[0].to), "final.txt", true).unwrap();
        assert!(ren_sim.dry_run);
        let ren = safe_rename(Path::new(&moved[0].to), "final.txt", false).unwrap();
        assert!(Path::new(&ren.to).exists());

        let tr_sim = safe_trash(&[PathBuf::from(&ren.to)], true).unwrap();
        assert!(tr_sim.dry_run);
        assert_eq!(tr_sim.count, 1);
        assert!(Path::new(&ren.to).exists());
    }

    #[test]
    fn move_rejects_folder_and_contained_file_consistently_in_dry_run_and_real() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("carpeta");
        let file = dir.join("dentro.txt");
        let dest = d.path().join("destino");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&file, b"datos").unwrap();

        let paths = [dir.clone(), file.clone()];
        assert!(move_entries(&paths, &dest, false, true).is_err());
        assert!(move_entries(&paths, &dest, false, false).is_err());
        assert!(dir.exists() && file.exists());
        assert!(!dest.exists());
    }
}
