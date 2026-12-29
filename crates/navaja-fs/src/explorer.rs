use crate::{agent::rename_new, is_cloud_only, validate_windows_name};
use navaja_core::unique_path;
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) fn norm_path_key(p: &Path) -> String {
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let s = abs.to_string_lossy();
    #[cfg(windows)]
    {
        s.strip_prefix(r"\\?\").unwrap_or(&s).to_lowercase()
    }
    #[cfg(not(windows))]
    {
        s.into_owned()
    }
}

fn split_name_ext(path: &Path, is_dir: bool) -> (String, String) {
    let full = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if is_dir {
        return (full, String::new());
    }
    if let Some(dot) = full.rfind('.')
        && dot > 0
        && dot + 1 < full.len()
    {
        return (full[..dot].to_owned(), full[dot + 1..].to_owned());
    }
    (full, String::new())
}

/// Expande tokens `{nombre}`, `{ext}`, `{carpeta}`, `{n}`, `{n:02}`, `{n:03}`, `{n:04}`, `{n+K}`, `{n+K:03}`.
fn expand_template(template: &str, path: &Path, is_dir: bool, index_1based: usize) -> String {
    let (stem, ext) = split_name_ext(path, is_dir);
    let folder = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut out = String::with_capacity(template.len() + stem.len() + 16);
    let bytes = template.as_bytes();
    let mut i = 0usize;
    let mut saw_ext_token = false;

    while i < bytes.len() {
        if bytes[i] == b'{'
            && let Some(rel_end) = template[i + 1..].find('}')
        {
            let token = &template[i + 1..i + 1 + rel_end];
            let token_low = token.trim().to_ascii_lowercase();
            let replaced: Option<String> = if token_low == "nombre" || token_low == "name" {
                Some(stem.clone())
            } else if token_low == "ext" {
                saw_ext_token = true;
                Some(ext.clone())
            } else if token_low == "carpeta" || token_low == "folder" {
                Some(folder.clone())
            } else if let Some(formatted) = parse_counter_token(&token_low, index_1based) {
                Some(formatted)
            } else {
                None
            };

            if let Some(val) = replaced {
                out.push_str(&val);
                i += rel_end + 2;
                continue;
            }
        }
        let ch = template[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    // Conservar extensión automáticamente si la plantilla no incluye `{ext}`.
    if !is_dir && !ext.is_empty() && !saw_ext_token {
        let suffix = format!(".{ext}");
        let already_has = out
            .to_ascii_lowercase()
            .ends_with(&suffix.to_ascii_lowercase());
        if !already_has {
            out.push_str(&suffix);
        }
    }

    out
}

fn parse_counter_token(token: &str, index_1based: usize) -> Option<String> {
    let rest = token.strip_prefix('n')?;
    let (offset_part, fmt_part) = match rest.split_once(':') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    let offset: usize = if offset_part.is_empty() {
        0
    } else if let Some(num) = offset_part.strip_prefix('+') {
        num.parse::<usize>().ok()?
    } else {
        return None;
    };
    let val = index_1based.saturating_add(offset);
    if let Some(fmt) = fmt_part {
        if fmt.is_empty() || !fmt.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let width = fmt.parse::<usize>().ok()?.min(12);
        Some(format!("{val:0width$}"))
    } else {
        Some(val.to_string())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchRenameItem {
    pub from: String,
    pub old_name: String,
    pub new_name: String,
    pub to: String,
    pub changed: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchRenamePlan {
    pub template: String,
    pub items: Vec<BatchRenameItem>,
    pub ok: bool,
    pub has_changes: bool,
    pub errors: Vec<String>,
    pub needs_two_phase: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchRenameResult {
    pub renamed: Vec<(String, String)>,
    pub two_phase: bool,
    pub count: usize,
}

/// Genera un plan validado para renombrado en lote sin modificar el disco.
pub fn batch_rename_plan(paths: &[PathBuf], template: &str) -> BatchRenamePlan {
    let mut items = Vec::with_capacity(paths.len());
    let mut errors = Vec::new();

    if paths.is_empty() {
        errors.push("Selecciona al menos un elemento para renombrar.".to_owned());
        return BatchRenamePlan {
            template: template.to_owned(),
            items,
            ok: false,
            has_changes: false,
            errors,
            needs_two_phase: false,
        };
    }

    if template.trim().is_empty() {
        errors.push("La plantilla no puede estar vacía.".to_owned());
    }

    let mut source_norms: HashSet<String> = HashSet::with_capacity(paths.len());
    for p in paths {
        source_norms.insert(norm_path_key(p));
    }

    let mut target_counts: HashMap<String, Vec<usize>> = HashMap::new();

    for (idx, src) in paths.iter().enumerate() {
        let old_name = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_dir = src.is_dir();
        let new_name = if template.trim().is_empty() {
            String::new()
        } else {
            expand_template(template, src, is_dir, idx + 1)
        };
        let target = src.with_file_name(&new_name);
        let changed = old_name != new_name;
        let mut item_err = None;

        if !src.exists() {
            item_err = Some(format!("No existe «{old_name}»."));
        } else if let Err(e) = validate_windows_name(&new_name) {
            item_err = Some(e.to_string());
        } else {
            let new_norm = norm_path_key(&target);
            target_counts.entry(new_norm).or_default().push(idx);
        }

        items.push(BatchRenameItem {
            from: src.to_string_lossy().into_owned(),
            old_name,
            new_name,
            to: target.to_string_lossy().into_owned(),
            changed,
            error: item_err,
        });
    }

    // Colisiones internas (dos entradas al mismo destino)
    for idxs in target_counts.values() {
        if idxs.len() > 1 {
            for &i in idxs {
                let msg = format!(
                    "Colisión interna: varios archivos producen «{}».",
                    items[i].new_name
                );
                if items[i].error.is_none() {
                    items[i].error = Some(msg);
                }
            }
        }
    }

    // Colisiones en disco y detección de renombrado en dos fases
    let mut needs_two_phase = false;
    for item in &mut items {
        if item.error.is_some() || !item.changed {
            continue;
        }
        let from_norm = norm_path_key(Path::new(&item.from));
        let to_path = Path::new(&item.to);
        let to_norm = norm_path_key(to_path);

        if from_norm == to_norm {
            // Cambio solo de mayúsculas/minúsculas en el mismo nombre.
            needs_two_phase = true;
            continue;
        }
        if source_norms.contains(&to_norm) {
            // Destino coincide con otro origen de la misma tanda (p. ej. a.txt <-> b.txt).
            needs_two_phase = true;
            continue;
        }
        if to_path.exists() {
            item.error = Some(format!(
                "Ya existe «{}» en esta carpeta.",
                item.new_name
            ));
        }
    }

    for item in &items {
        if let Some(ref e) = item.error
            && !errors.contains(e)
        {
            errors.push(e.clone());
        }
    }

    let has_changes = items.iter().any(|it| it.changed);
    let ok = errors.is_empty();

    BatchRenamePlan {
        template: template.to_owned(),
        items,
        ok,
        has_changes,
        errors,
        needs_two_phase,
    }
}

fn unique_temp_sibling(src: &Path, idx: usize) -> io::Result<PathBuf> {
    let parent = src
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Ruta sin carpeta padre."))?;
    let pid = std::process::id();
    for _ in 0..1024 {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let cand = parent.join(format!(".navaja-tmp-{pid}-{seq}-{idx}"));
        if !cand.exists() {
            return Ok(cand);
        }
    }
    Err(io::Error::other(
        "No se pudo reservar nombre temporal para renombrado atómico.",
    ))
}

/// Ejecuta un conjunto de renombrados `(from, to)` de forma atómica (dos fases si hace falta)
/// revirtiendo cualquier cambio parcial si algún paso falla.
pub fn execute_rename_pairs(
    pairs: &[(PathBuf, PathBuf)],
    force_two_phase: bool,
) -> io::Result<(Vec<(String, String)>, bool)> {
    let active: Vec<(PathBuf, PathBuf)> = pairs
        .iter()
        .filter(|(a, b)| a != b)
        .cloned()
        .collect();
    if active.is_empty() {
        return Ok((Vec::new(), false));
    }

    let src_norms: HashSet<String> = active.iter().map(|(a, _)| norm_path_key(a)).collect();
    let needs_two_phase = force_two_phase
        || active.iter().any(|(a, b)| {
            let an = norm_path_key(a);
            let bn = norm_path_key(b);
            an == bn || src_norms.contains(&bn)
        });

    if !needs_two_phase {
        let mut done: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(active.len());
        for (from, to) in &active {
            if let Err(err) = rename_new(from, to) {
                for (orig, dst) in done.into_iter().rev() {
                    let _ = rename_new(&dst, &orig);
                }
                return Err(err);
            }
            done.push((from.clone(), to.clone()));
        }
        let out = done
            .into_iter()
            .map(|(a, b)| (a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned()))
            .collect();
        return Ok((out, false));
    }

    // Fase 1: mover cada origen a un temporal único en la misma carpeta.
    let mut staged: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::with_capacity(active.len());
    for (idx, (from, to)) in active.iter().enumerate() {
        let tmp = match unique_temp_sibling(from, idx) {
            Ok(t) => t,
            Err(err) => {
                for (orig, tmp_path, _) in staged.into_iter().rev() {
                    let _ = rename_new(&tmp_path, &orig);
                }
                return Err(err);
            }
        };
        if let Err(err) = rename_new(from, &tmp) {
            for (orig, tmp_path, _) in staged.into_iter().rev() {
                let _ = rename_new(&tmp_path, &orig);
            }
            return Err(err);
        }
        staged.push((from.clone(), tmp, to.clone()));
    }

    // Fase 2: mover cada temporal a su destino final.
    let mut committed: Vec<usize> = Vec::with_capacity(staged.len());
    for (idx, (_, tmp, to)) in staged.iter().enumerate() {
        if let Err(err) = rename_new(tmp, to) {
            // Revertir fase 2 -> temporales
            for done_idx in committed.into_iter().rev() {
                let (_, ref t, ref dst) = staged[done_idx];
                let _ = rename_new(dst, t);
            }
            // Revertir fase 1 -> orígenes
            for (orig, tmp_path, _) in staged.into_iter().rev() {
                let _ = rename_new(&tmp_path, &orig);
            }
            return Err(err);
        }
        committed.push(idx);
    }

    let out = staged
        .into_iter()
        .map(|(a, _, b)| (a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned()))
        .collect();
    Ok((out, true))
}

/// Aplica el renombrado en lote tras revalidar en disco.
pub fn batch_rename_apply(paths: &[PathBuf], template: &str) -> io::Result<BatchRenameResult> {
    let plan = batch_rename_plan(paths, template);
    if !plan.ok {
        let msg = plan
            .errors
            .first()
            .cloned()
            .unwrap_or_else(|| "El plan de renombrado contiene errores.".to_owned());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, msg));
    }
    let pairs: Vec<(PathBuf, PathBuf)> = plan
        .items
        .iter()
        .filter(|it| it.changed)
        .map(|it| (PathBuf::from(&it.from), PathBuf::from(&it.to)))
        .collect();

    let (renamed, two_phase) = execute_rename_pairs(&pairs, plan.needs_two_phase)?;
    let count = renamed.len();
    Ok(BatchRenameResult {
        renamed,
        two_phase,
        count,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateFilesResult {
    pub created: Vec<String>,
    pub skipped_cloud: usize,
}

fn unique_dir_path(base: &Path) -> io::Result<PathBuf> {
    let name = base
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Carpeta sin nombre."))?;
    let parent = base
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Carpeta sin padre."))?;
    for n in 1u64.. {
        let cand = parent.join(format!("{name} ({n})"));
        if !cand.exists() {
            fs::create_dir(&cand)?;
            return Ok(cand);
        }
    }
    Err(io::Error::other("No quedan nombres disponibles."))
}

fn copy_dir_recursive_safe(src: &Path, dst: &Path, skipped_cloud: &mut usize) -> io::Result<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let target = dst.join(entry.file_name());
        if meta.is_dir() {
            fs::create_dir_all(&target)?;
            copy_dir_recursive_safe(&path, &target, skipped_cloud)?;
        } else {
            if is_cloud_only(&path) {
                *skipped_cloud += 1;
                continue;
            }
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

/// Duplica archivos o carpetas de forma segura usando `unique_path` y saltando archivos OneDrive `CLOUD_ONLY`.
pub fn duplicate_files(paths: &[PathBuf]) -> io::Result<DuplicateFilesResult> {
    if paths.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Selecciona al menos un elemento para duplicar.",
        ));
    }
    let mut created = Vec::new();
    let mut skipped_cloud = 0usize;

    for src in paths {
        if !src.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("No existe «{}».", src.display()),
            ));
        }
        if src.is_dir() {
            let dst = unique_dir_path(src)?;
            copy_dir_recursive_safe(src, &dst, &mut skipped_cloud)?;
            created.push(dst.to_string_lossy().into_owned());
        } else {
            if is_cloud_only(src) {
                skipped_cloud += 1;
                continue;
            }
            let dest = unique_path(src)?;
            if let Err(err) = fs::copy(src, &dest) {
                let _ = fs::remove_file(&dest);
                return Err(err);
            }
            created.push(dest.to_string_lossy().into_owned());
        }
    }

    Ok(DuplicateFilesResult {
        created,
        skipped_cloud,
    })
}

pub const UNDO_STACK_CAP: usize = 50;

#[derive(Debug, Clone)]
pub enum UndoAction {
    Rename { pairs: Vec<(PathBuf, PathBuf)> },
    Move { pairs: Vec<(PathBuf, PathBuf)> },
    CreateDir { path: PathBuf },
}

#[derive(Debug, Clone, Serialize)]
pub struct UndoOutcome {
    pub action_kind: &'static str,
    pub undone: Vec<String>,
    /// Rutas efectivamente restauradas (desde, hasta), incluso al deshacer desde otra ventana.
    pub restored: Vec<(String, String)>,
    pub skipped: Vec<String>,
    pub summary: String,
    pub remaining: usize,
}

#[derive(Debug, Default)]
pub struct UndoStack {
    actions: VecDeque<UndoAction>,
}

impl UndoStack {
    pub fn new() -> Self {
        Self {
            actions: VecDeque::with_capacity(UNDO_STACK_CAP),
        }
    }

    pub fn push(&mut self, action: UndoAction) {
        if self.actions.len() >= UNDO_STACK_CAP {
            self.actions.pop_front();
        }
        self.actions.push_back(action);
    }

    pub fn len(&self) -> usize {
        self.actions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    /// Revierte la última acción registrada verificando estrictamente que nunca se sobrescriban
    /// archivos ajenos creados después ni se borren carpetas que ya no estén vacías.
    pub fn undo_last(&mut self) -> io::Result<UndoOutcome> {
        let Some(action) = self.actions.pop_back() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "No hay acciones para deshacer.",
            ));
        };
        let remaining = self.actions.len();

        match action {
            UndoAction::Rename { pairs } => {
                undo_path_pairs("rename", &pairs, remaining)
            }
            UndoAction::Move { pairs } => {
                undo_path_pairs("move", &pairs, remaining)
            }
            UndoAction::CreateDir { path } => {
                let label = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.to_string_lossy().into_owned());
                if !path.exists() {
                    return Ok(UndoOutcome {
                        action_kind: "create_dir",
                        restored: Vec::new(),
                        undone: Vec::new(),
                        skipped: vec![format!("La carpeta «{label}» ya no existe.")],
                        summary: format!("Omitido: la carpeta «{label}» ya no existe."),
                        remaining,
                    });
                }
                if !path.is_dir() {
                    return Ok(UndoOutcome {
                        action_kind: "create_dir",
                        restored: Vec::new(),
                        undone: Vec::new(),
                        skipped: vec![format!("«{label}» ya no es una carpeta.")],
                        summary: format!("Omitido: «{label}» ya no es una carpeta."),
                        remaining,
                    });
                }
                match fs::remove_dir(&path) {
                    Ok(()) => Ok(UndoOutcome {
                        action_kind: "create_dir",
                        restored: Vec::new(),
                        undone: vec![path.to_string_lossy().into_owned()],
                        skipped: Vec::new(),
                        summary: format!("Se eliminó la carpeta vacía «{label}»."),
                        remaining,
                    }),
                    Err(_) => Ok(UndoOutcome {
                        action_kind: "create_dir",
                        restored: Vec::new(),
                        undone: Vec::new(),
                        skipped: vec![format!(
                            "No se eliminó «{label}» porque ya contiene archivos."
                        )],
                        summary: format!(
                            "Omitido por seguridad: la carpeta «{label}» no está vacía."
                        ),
                        remaining,
                    }),
                }
            }
        }
    }
}

fn undo_path_pairs(
    kind: &'static str,
    pairs: &[(PathBuf, PathBuf)],
    remaining: usize,
) -> io::Result<UndoOutcome> {
    let mut skipped = Vec::new();
    let new_norms: HashSet<String> = pairs.iter().map(|(_, new_p)| norm_path_key(new_p)).collect();

    // Para restaurar (old, new) debemos mover new -> old.
    let mut reverse_pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (old_p, new_p) in pairs {
        let old_label = old_p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| old_p.to_string_lossy().into_owned());
        let new_label = new_p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| new_p.to_string_lossy().into_owned());

        if !new_p.exists() {
            skipped.push(format!(
                "«{new_label}» ya no existe; no se puede restaurar a «{old_label}»."
            ));
            continue;
        }
        let old_norm = norm_path_key(old_p);
        let new_norm = norm_path_key(new_p);
        if old_p.exists() && old_norm != new_norm && !new_norms.contains(&old_norm) {
            skipped.push(format!(
                "«{old_label}» ya existe en disco; se omitió para no sobrescribirlo."
            ));
            continue;
        }
        if let Some(parent) = old_p.parent()
            && !parent.exists()
        {
            skipped.push(format!(
                "La carpeta original de «{old_label}» ya no existe."
            ));
            continue;
        }
        reverse_pairs.push((new_p.clone(), old_p.clone()));
    }

    // Si algún destino de la reversión era parte de un ciclo cuyo otro miembro faltaba, verificar de nuevo.
    let active_sources: HashSet<String> =
        reverse_pairs.iter().map(|(src, _)| norm_path_key(src)).collect();
    let mut safe_reverse: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(reverse_pairs.len());
    for (src, dst) in reverse_pairs {
        let sn = norm_path_key(&src);
        let dn = norm_path_key(&dst);
        if dst.exists() && sn != dn && !active_sources.contains(&dn) {
            let lbl = dst
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| dst.to_string_lossy().into_owned());
            skipped.push(format!(
                "«{lbl}» ya existe en disco; se omitió para no sobrescribirlo."
            ));
            continue;
        }
        safe_reverse.push((src, dst));
    }

    let restored = if kind == "move" {
        let mut done = Vec::new();
        for (src, dst) in safe_reverse {
            match crate::agent::move_exact(&src, &dst, false) {
                Ok(()) => done.push((
                    src.to_string_lossy().into_owned(),
                    dst.to_string_lossy().into_owned(),
                )),
                Err(e) => skipped.push(format!("No se pudo restaurar «{}»: {e}", dst.display())),
            }
        }
        done
    } else {
        execute_rename_pairs(&safe_reverse, false)?.0
    };
    let undone: Vec<_> = restored.iter().map(|(_, to)| to.clone()).collect();

    let summary = if undone.is_empty() && !skipped.is_empty() {
        format!(
            "No se deshizo ningún elemento ({} omitido{} por seguridad).",
            skipped.len(),
            if skipped.len() == 1 { "" } else { "s" }
        )
    } else if skipped.is_empty() {
        format!(
            "Deshecho: {} elemento{} restaurado{}.",
            undone.len(),
            if undone.len() == 1 { "" } else { "s" },
            if undone.len() == 1 { "" } else { "s" }
        )
    } else {
        format!(
            "Deshecho: {} restaurado{}, {} omitido{} por seguridad.",
            undone.len(),
            if undone.len() == 1 { "" } else { "s" },
            skipped.len(),
            if skipped.len() == 1 { "" } else { "s" }
        )
    };

    Ok(UndoOutcome {
        action_kind: kind,
        undone,
        restored,
        skipped,
        summary,
        remaining,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_rename_template_numbering_and_folder() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("vacaciones");
        fs::create_dir(&sub).unwrap();
        let p1 = sub.join("foto_a.jpg");
        let p2 = sub.join("foto_b.png");
        fs::write(&p1, b"1").unwrap();
        fs::write(&p2, b"22").unwrap();

        let plan = batch_rename_plan(&[p1.clone(), p2.clone()], "{nombre}_{n:03}");
        assert!(plan.ok, "plan should be valid: {:?}", plan.errors);
        assert_eq!(plan.items[0].new_name, "foto_a_001.jpg");
        assert_eq!(plan.items[1].new_name, "foto_b_002.png");

        let res = batch_rename_apply(&[p1.clone(), p2.clone()], "{nombre}_{n:03}").unwrap();
        assert_eq!(res.count, 2);
        assert!(!p1.exists());
        assert!(!p2.exists());
        assert_eq!(fs::read(sub.join("foto_a_001.jpg")).unwrap(), b"1");
        assert_eq!(fs::read(sub.join("foto_b_002.png")).unwrap(), b"22");

        // Verificar {carpeta} y {ext} explícito
        let q1 = sub.join("foto_a_001.jpg");
        let plan2 = batch_rename_plan(&[q1], "{carpeta}_{n:02}.{ext}");
        assert!(plan2.ok);
        assert_eq!(plan2.items[0].new_name, "vacaciones_01.jpg");
    }

    #[test]
    fn batch_rename_circular_swap_two_phase() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        let b = d.path().join("b.txt");
        fs::write(&a, b"contenido-A").unwrap();
        fs::write(&b, b"contenido-B").unwrap();

        // Intercambio circular directo a.txt <-> b.txt en 2 fases
        let (done, two_phase) =
            execute_rename_pairs(&[(a.clone(), b.clone()), (b.clone(), a.clone())], false).unwrap();
        assert!(two_phase);
        assert_eq!(done.len(), 2);
        assert_eq!(fs::read(&a).unwrap(), b"contenido-B");
        assert_eq!(fs::read(&b).unwrap(), b"contenido-A");

        // También probar intercambio vía batch_rename_apply con rotación 2->1, 1->2
        let f1 = d.path().join("1.txt");
        let f2 = d.path().join("2.txt");
        fs::write(&f1, b"uno").unwrap();
        fs::write(&f2, b"dos").unwrap();
        // Pasando [f2, f1] con plantilla "{n}" => f2 -> 1.txt y f1 -> 2.txt
        let plan = batch_rename_plan(&[f2.clone(), f1.clone()], "{n}");
        assert!(plan.ok, "{:?}", plan.errors);
        assert!(plan.needs_two_phase);
        let res = batch_rename_apply(&[f2.clone(), f1.clone()], "{n}").unwrap();
        assert!(res.two_phase);
        assert_eq!(fs::read(&f1).unwrap(), b"dos");
        assert_eq!(fs::read(&f2).unwrap(), b"uno");
    }

    #[test]
    fn batch_rename_rejects_reserved_and_collisions() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        let b = d.path().join("b.txt");
        let existing = d.path().join("ocupado.txt");
        fs::write(&a, b"a").unwrap();
        fs::write(&b, b"b").unwrap();
        fs::write(&existing, b"x").unwrap();

        // Nombre reservado Windows CON
        let p_con = batch_rename_plan(&[a.clone()], "CON");
        assert!(!p_con.ok);
        assert!(batch_rename_apply(&[a.clone()], "CON").is_err());

        // Colisión interna (dos archivos al mismo nombre)
        let p_dup = batch_rename_plan(&[a.clone(), b.clone()], "mismo");
        assert!(!p_dup.ok);
        assert!(batch_rename_apply(&[a.clone(), b.clone()], "mismo").is_err());

        // Colisión en disco
        let p_disk = batch_rename_plan(&[a.clone()], "ocupado");
        assert!(!p_disk.ok);
        assert!(batch_rename_apply(&[a.clone()], "ocupado").is_err());
        assert_eq!(fs::read(&existing).unwrap(), b"x");
    }

    #[test]
    fn rename_refuses_late_collisions_and_rolls_back() {
        for staged in [false, true] {
            let d = tempfile::tempdir().unwrap();
            let [a, b, x, y] = ["a", "b", "x", "y"].map(|n| d.path().join(n));
            fs::write(&a, "a").unwrap();
            fs::write(&b, "b").unwrap();
            fs::write(&y, "otro").unwrap();
            let pairs = [(a.clone(), x.clone()), (b.clone(), y.clone())];
            assert!(execute_rename_pairs(&pairs, staged).is_err());
            assert_eq!(fs::read(a).unwrap(), b"a");
            assert_eq!(fs::read(b).unwrap(), b"b");
            assert_eq!(fs::read(y).unwrap(), b"otro");
            assert!(!x.exists());
            assert_eq!(fs::read_dir(d.path()).unwrap().count(), 3);
        }
    }

    #[test]
    fn undo_reports_only_restored_folders() {
        let d = tempfile::tempdir().unwrap();
        let [a, b, x, y] = ["a", "b", "x", "y"].map(|n| d.path().join(n));
        for dir in [&x, &y, &b] {
            fs::create_dir(dir).unwrap();
        }
        let mut stack = UndoStack::new();
        stack.push(UndoAction::Move {
            pairs: vec![(a.clone(), x.clone()), (b, y.clone())],
        });
        let result = stack.undo_last().unwrap();
        assert_eq!(result.skipped.len(), 1);
        assert!(y.is_dir() && a.is_dir());
        assert_eq!(result.restored, vec![(
            x.to_string_lossy().into_owned(),
            a.to_string_lossy().into_owned(),
        )]);
    }

    #[test]
    fn undo_rename_safe_and_refuses_overwrite() {
        let d = tempfile::tempdir().unwrap();
        let orig = d.path().join("original.txt");
        let renamed = d.path().join("nuevo.txt");
        fs::write(&orig, b"v1").unwrap();
        fs::rename(&orig, &renamed).unwrap();

        let mut stack = UndoStack::new();
        stack.push(UndoAction::Rename {
            pairs: vec![(orig.clone(), renamed.clone())],
        });
        let ok = stack.undo_last().unwrap();
        assert_eq!(ok.undone.len(), 1);
        assert!(ok.skipped.is_empty());
        assert_eq!(fs::read(&orig).unwrap(), b"v1");
        assert!(!renamed.exists());

        // Caso de seguridad: si se crea otro archivo con el nombre original, NO sobrescribirlo.
        fs::rename(&orig, &renamed).unwrap();
        fs::write(&orig, b"archivo-ajeno-nuevo").unwrap();
        stack.push(UndoAction::Rename {
            pairs: vec![(orig.clone(), renamed.clone())],
        });
        let guarded = stack.undo_last().unwrap();
        assert!(guarded.undone.is_empty());
        assert_eq!(guarded.skipped.len(), 1);
        assert_eq!(fs::read(&orig).unwrap(), b"archivo-ajeno-nuevo");
        assert_eq!(fs::read(&renamed).unwrap(), b"v1");
    }

    #[test]
    fn undo_create_dir_only_when_empty() {
        let d = tempfile::tempdir().unwrap();
        let empty_dir = d.path().join("vacia");
        fs::create_dir(&empty_dir).unwrap();

        let mut stack = UndoStack::new();
        stack.push(UndoAction::CreateDir {
            path: empty_dir.clone(),
        });
        let res = stack.undo_last().unwrap();
        assert_eq!(res.undone.len(), 1);
        assert!(!empty_dir.exists());

        // Carpeta con contenido: debe rechazarse por seguridad y permanecer intacta.
        let full_dir = d.path().join("con_datos");
        fs::create_dir(&full_dir).unwrap();
        fs::write(full_dir.join("importante.txt"), b"no-borrar").unwrap();
        stack.push(UndoAction::CreateDir {
            path: full_dir.clone(),
        });
        let res2 = stack.undo_last().unwrap();
        assert!(res2.undone.is_empty());
        assert_eq!(res2.skipped.len(), 1);
        assert!(full_dir.join("importante.txt").exists());
    }

    #[test]
    fn duplicate_files_creates_unique_copy() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("nota.txt");
        fs::write(&f, b"hola").unwrap();
        let res = duplicate_files(&[f.clone()]).unwrap();
        assert_eq!(res.created.len(), 1);
        assert_eq!(res.skipped_cloud, 0);
        assert_eq!(fs::read(&res.created[0]).unwrap(), b"hola");
        assert_ne!(PathBuf::from(&res.created[0]), f);
    }
}
