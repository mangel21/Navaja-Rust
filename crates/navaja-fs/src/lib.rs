pub mod agent;
pub mod explorer;
pub use agent::{
    DuplicateGroup, DuplicateReport, FolderMap, KindBucket, MoveStep, TopDir, TopFile, TrashPlan,
    find_duplicates, map_folder, move_entries, safe_rename, safe_trash,
};
pub use explorer::{
    BatchRenameItem, BatchRenamePlan, BatchRenameResult, DuplicateFilesResult, UNDO_STACK_CAP,
    UndoAction, UndoOutcome, UndoStack, batch_rename_apply, batch_rename_plan, duplicate_files,
    execute_rename_pairs,
};

use rayon::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    env,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    },
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub const F_DIR: u8 = 1;
pub const F_HIDDEN: u8 = 2;
pub const F_SYSTEM: u8 = 4;
pub const F_LINK: u8 = 8;
pub const F_CLOUD: u8 = 16;
pub const F_READONLY: u8 = 32;
pub const CLOUD_ONLY: u32 = 0x1000 | 0x40000 | 0x400000;
pub const SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "__pycache__",
    "$recycle.bin",
    "system volume information",
];

const RESERVED_WIN_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn flags_of(attrs: u32, dir: bool) -> u8 {
    let mut flags = if dir { F_DIR } else { 0 };
    if attrs & 2 != 0 {
        flags |= F_HIDDEN;
    }
    if attrs & 4 != 0 {
        flags |= F_SYSTEM;
    }
    if attrs & 0x400 != 0 {
        flags |= F_LINK;
    }
    if attrs & CLOUD_ONLY != 0 {
        flags |= F_CLOUD;
    }
    if attrs & 1 != 0 {
        flags |= F_READONLY;
    }
    flags
}

#[derive(Debug, Clone, Default)]
pub struct SearchFilter {
    /// Extensiones permitidas en minúscula sin punto (vacío = cualquiera).
    pub exts: Vec<String>,
    pub min_bytes: Option<u64>,
    pub max_bytes: Option<u64>,
    /// Timestamp Unix mínimo en segundos (inclusive).
    pub modified_after: Option<i64>,
    /// Omite archivos OneDrive solo-nube (`F_CLOUD`).
    pub only_local: bool,
    /// Devuelve únicamente archivos (nunca carpetas).
    pub only_files: bool,
}

impl SearchFilter {
    pub fn normalized(mut self) -> Self {
        self.exts = self
            .exts
            .into_iter()
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        if !self.exts.is_empty()
            || self.min_bytes.is_some()
            || self.max_bytes.is_some()
            || self.only_local
        {
            self.only_files = true;
        }
        self
    }

    pub fn matches_meta(&self, name: &str, is_dir: bool, flags: u8, size: u64, modified: i64) -> bool {
        if is_dir && self.only_files {
            return false;
        }
        if self.only_local && (flags & F_CLOUD) != 0 {
            return false;
        }
        if !self.exts.is_empty() {
            let ext = name
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if !self.exts.iter().any(|allowed| allowed == &ext) {
                return false;
            }
        }
        if let Some(min) = self.min_bytes
            && size < min
        {
            return false;
        }
        if let Some(max) = self.max_bytes
            && size > max
        {
            return false;
        }
        if let Some(after) = self.modified_after
            && modified < after
        {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub path: PathBuf,
    pub size: u64,
    pub modified: i64,
    pub flags: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry(pub String, pub u8, pub u64, pub i64);

#[derive(Debug, Clone, Serialize)]
pub struct DriveInfo {
    pub path: String,
    pub letter: String,
    pub label: String,
    pub drive_type: &'static str,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuickPlace {
    pub id: &'static str,
    pub label: &'static str,
    pub path: String,
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::{ERROR_NO_MORE_FILES, GetLastError, HANDLE, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{
            FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FIND_FIRST_EX_LARGE_FETCH,
            FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW,
            GetDiskFreeSpaceExW, GetDriveTypeW, GetFileAttributesW, GetLogicalDrives,
            GetVolumeInformationW, INVALID_FILE_ATTRIBUTES, WIN32_FIND_DATAW,
        },
        UI::{
            Shell::{
                FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
                SHFILEOPSTRUCTW, SHFileOperationW, ShellExecuteW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };

    const WINDOWS_TICK: u64 = 10_000_000;
    const SEC_TO_UNIX_EPOCH: i64 = 11_644_473_600;

    pub struct FindHandle(HANDLE);
    impl Drop for FindHandle {
        fn drop(&mut self) {
            if self.0 != INVALID_HANDLE_VALUE && !self.0.is_null() {
                unsafe {
                    FindClose(self.0);
                }
            }
        }
    }

    #[inline]
    pub fn filetime_to_unix(hi: u32, lo: u32) -> i64 {
        let ticks = ((hi as u64) << 32) | (lo as u64);
        if ticks == 0 {
            0
        } else {
            (ticks / WINDOWS_TICK) as i64 - SEC_TO_UNIX_EPOCH
        }
    }

    #[inline]
    pub fn c_filename_slice(buf: &[u16]) -> &[u16] {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        &buf[..len]
    }

    #[inline]
    pub fn is_dot_or_dotdot(name: &[u16]) -> bool {
        (name.len() == 1 && name[0] == b'.' as u16)
            || (name.len() == 2 && name[0] == b'.' as u16 && name[1] == b'.' as u16)
    }

    #[inline]
    pub fn utf16_to_string_fast(slice: &[u16]) -> String {
        if slice.iter().all(|&c| c < 0x80) {
            let mut bytes = Vec::with_capacity(slice.len());
            for &c in slice {
                bytes.push(c as u8);
            }
            // SAFETY: todos los bytes son ASCII (< 0x80), por lo que es UTF-8 válido.
            unsafe { String::from_utf8_unchecked(bytes) }
        } else {
            String::from_utf16_lossy(slice)
        }
    }

    pub fn build_search_pattern(dir: &Path) -> Vec<u16> {
        let mut wide: Vec<u16> = dir.as_os_str().encode_wide().collect();
        if !matches!(wide.last().copied(), Some(0x5c) | Some(0x2f)) {
            wide.push(b'\\' as u16);
        }
        wide.push(b'*' as u16);
        wide.push(0);
        wide
    }

    pub fn open_find(dir: &Path) -> io::Result<Option<(FindHandle, WIN32_FIND_DATAW)>> {
        let pattern = build_search_pattern(dir);
        let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
        let handle = unsafe {
            FindFirstFileExW(
                pattern.as_ptr(),
                FindExInfoBasic,
                (&mut data as *mut WIN32_FIND_DATAW).cast(),
                FindExSearchNameMatch,
                null(),
                FIND_FIRST_EX_LARGE_FETCH,
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            let err = io::Error::last_os_error();
            if err.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
                return Ok(None);
            }
            return Err(err);
        }
        Ok(Some((FindHandle(handle), data)))
    }

    pub fn list_dir_win(path: &Path) -> io::Result<Vec<Entry>> {
        let Some((handle, mut data)) = open_find(path)? else {
            return Ok(Vec::new());
        };
        let mut entries = Vec::with_capacity(128);
        loop {
            let raw = c_filename_slice(&data.cFileName);
            if !is_dot_or_dotdot(raw) {
                let attrs = data.dwFileAttributes;
                let dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
                let size = if dir {
                    0
                } else {
                    ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64)
                };
                let modified = filetime_to_unix(
                    data.ftLastWriteTime.dwHighDateTime,
                    data.ftLastWriteTime.dwLowDateTime,
                );
                entries.push(Entry(
                    utf16_to_string_fast(raw),
                    flags_of(attrs, dir),
                    size,
                    modified,
                ));
            }
            let ok = unsafe { FindNextFileW(handle.0, &mut data) };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                if err == ERROR_NO_MORE_FILES {
                    break;
                }
                return Err(io::Error::from_raw_os_error(err as i32));
            }
        }
        Ok(entries)
    }

    pub fn search_dir_win(
        root: &Path,
        terms: &[super::Term],
        all_ascii_terms: bool,
        limit: usize,
    ) -> io::Result<Vec<PathBuf>> {
        // Verificar que la raíz es legible antes de lanzar el recorrido paralelo.
        let _ = open_find(root)?;
        let hits = Mutex::new(Vec::new());
        let count = AtomicUsize::new(0);

        fn visit_dir<'s>(
            scope: &rayon::Scope<'s>,
            dir: PathBuf,
            terms: &'s [super::Term],
            all_ascii_terms: bool,
            limit: usize,
            count: &'s AtomicUsize,
            hits: &'s Mutex<Vec<PathBuf>>,
        ) {
            if count.load(Relaxed) >= limit {
                return;
            }
            let Ok(Some((handle, mut data))) = open_find(&dir) else {
                return;
            };
            let mut local_hits: Vec<PathBuf> = Vec::new();
            let mut subdirs: Vec<PathBuf> = Vec::new();
            let mut ascii_buf = [0u8; 260];

            loop {
                if count.load(Relaxed) >= limit {
                    break;
                }
                let raw = c_filename_slice(&data.cFileName);
                if !is_dot_or_dotdot(raw) {
                    let attrs = data.dwFileAttributes;
                    let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
                    let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;

                    let mut is_ascii = raw.len() <= ascii_buf.len();
                    if is_ascii {
                        for (idx, &ch) in raw.iter().enumerate() {
                            if ch >= 0x80 {
                                is_ascii = false;
                                break;
                            }
                            ascii_buf[idx] = (ch as u8).to_ascii_lowercase();
                        }
                    }

                    let mut skip = false;
                    let matched = if is_ascii {
                        // SAFETY: ascii_buf[..raw.len()] contiene solo ASCII minúscula.
                        let lower = unsafe { std::str::from_utf8_unchecked(&ascii_buf[..raw.len()]) };
                        if is_dir && SKIP_DIRS.contains(&lower) {
                            skip = true;
                            false
                        } else if all_ascii_terms {
                            terms.iter().all(|t| t.matches_ascii(&ascii_buf[..raw.len()]))
                        } else {
                            terms.iter().all(|t| t.matches(lower))
                        }
                    } else {
                        let owned = String::from_utf16_lossy(raw);
                        let folded = super::fold(&owned);
                        if is_dir && SKIP_DIRS.contains(&folded.as_str()) {
                            skip = true;
                            false
                        } else {
                            terms.iter().all(|t| t.matches(&folded))
                        }
                    };

                    if !skip {
                        if matched && count.fetch_add(1, Relaxed) < limit {
                            local_hits.push(dir.join(utf16_to_string_fast(raw)));
                        }
                        if is_dir && !is_reparse && count.load(Relaxed) < limit {
                            subdirs.push(dir.join(utf16_to_string_fast(raw)));
                        }
                    }
                }
                let ok = unsafe { FindNextFileW(handle.0, &mut data) };
                if ok == 0 {
                    break;
                }
            }
            drop(handle);

            if !local_hits.is_empty() {
                hits.lock().unwrap().extend(local_hits);
            }
            if subdirs.is_empty() || count.load(Relaxed) >= limit {
                return;
            }
            let last = subdirs.pop();
            for sub in subdirs {
                scope.spawn(move |s| {
                    visit_dir(s, sub, terms, all_ascii_terms, limit, count, hits);
                });
            }
            if let Some(sub) = last {
                visit_dir(scope, sub, terms, all_ascii_terms, limit, count, hits);
            }
        }

        rayon::scope(|s| {
            visit_dir(
                s,
                root.to_owned(),
                terms,
                all_ascii_terms,
                limit,
                &count,
                &hits,
            );
        });

        let mut result = hits.into_inner().unwrap();
        result.sort_unstable();
        Ok(result)
    }

    pub fn search_dir_filtered_win(
        root: &Path,
        terms: &[super::Term],
        all_ascii_terms: bool,
        limit: usize,
        filter: &super::SearchFilter,
    ) -> io::Result<Vec<super::SearchHit>> {
        let _ = open_find(root)?;
        let hits = Mutex::new(Vec::new());
        let count = AtomicUsize::new(0);

        fn visit_dir<'s>(
            scope: &rayon::Scope<'s>,
            dir: PathBuf,
            terms: &'s [super::Term],
            all_ascii_terms: bool,
            limit: usize,
            filter: &'s super::SearchFilter,
            count: &'s AtomicUsize,
            hits: &'s Mutex<Vec<super::SearchHit>>,
        ) {
            if count.load(Relaxed) >= limit {
                return;
            }
            let Ok(Some((handle, mut data))) = open_find(&dir) else {
                return;
            };
            let mut local_hits: Vec<super::SearchHit> = Vec::new();
            let mut subdirs: Vec<PathBuf> = Vec::new();
            let mut ascii_buf = [0u8; 260];

            loop {
                if count.load(Relaxed) >= limit {
                    break;
                }
                let raw = c_filename_slice(&data.cFileName);
                if !is_dot_or_dotdot(raw) {
                    let attrs = data.dwFileAttributes;
                    let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
                    let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;

                    let mut is_ascii = raw.len() <= ascii_buf.len();
                    if is_ascii {
                        for (idx, &ch) in raw.iter().enumerate() {
                            if ch >= 0x80 {
                                is_ascii = false;
                                break;
                            }
                            ascii_buf[idx] = (ch as u8).to_ascii_lowercase();
                        }
                    }

                    let mut skip = false;
                    let name_matched = if is_ascii {
                        // SAFETY: ascii_buf[..raw.len()] contiene solo ASCII minúscula.
                        let lower =
                            unsafe { std::str::from_utf8_unchecked(&ascii_buf[..raw.len()]) };
                        if is_dir && SKIP_DIRS.contains(&lower) {
                            skip = true;
                            false
                        } else if terms.is_empty() {
                            true
                        } else if all_ascii_terms {
                            terms.iter().all(|t| t.matches_ascii(&ascii_buf[..raw.len()]))
                        } else {
                            terms.iter().all(|t| t.matches(lower))
                        }
                    } else {
                        let owned = String::from_utf16_lossy(raw);
                        let folded = super::fold(&owned);
                        if is_dir && SKIP_DIRS.contains(&folded.as_str()) {
                            skip = true;
                            false
                        } else if terms.is_empty() {
                            true
                        } else {
                            terms.iter().all(|t| t.matches(&folded))
                        }
                    };

                    if !skip {
                        if name_matched {
                            let flags = flags_of(attrs, is_dir);
                            let size = if is_dir {
                                0
                            } else {
                                ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64)
                            };
                            let modified = filetime_to_unix(
                                data.ftLastWriteTime.dwHighDateTime,
                                data.ftLastWriteTime.dwLowDateTime,
                            );
                            let name = utf16_to_string_fast(raw);
                            if filter.matches_meta(&name, is_dir, flags, size, modified)
                                && count.fetch_add(1, Relaxed) < limit
                            {
                                local_hits.push(super::SearchHit {
                                    path: dir.join(&name),
                                    size,
                                    modified,
                                    flags,
                                });
                            }
                        }
                        if is_dir && !is_reparse && count.load(Relaxed) < limit {
                            subdirs.push(dir.join(utf16_to_string_fast(raw)));
                        }
                    }
                }
                if unsafe { FindNextFileW(handle.0, &mut data) } == 0 {
                    break;
                }
            }
            drop(handle);

            if !local_hits.is_empty() {
                hits.lock().unwrap().extend(local_hits);
            }
            if subdirs.is_empty() || count.load(Relaxed) >= limit {
                return;
            }
            let last = subdirs.pop();
            for sub in subdirs {
                scope.spawn(move |s| {
                    visit_dir(s, sub, terms, all_ascii_terms, limit, filter, count, hits);
                });
            }
            if let Some(sub) = last {
                visit_dir(scope, sub, terms, all_ascii_terms, limit, filter, count, hits);
            }
        }

        rayon::scope(|s| {
            visit_dir(
                s,
                root.to_owned(),
                terms,
                all_ascii_terms,
                limit,
                filter,
                &count,
                &hits,
            );
        });

        let mut result = hits.into_inner().unwrap();
        result.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        Ok(result)
    }

    pub fn folder_size_win(root: &Path) -> io::Result<u64> {
        let _ = open_find(root)?;
        let total = AtomicU64::new(0);

        fn visit_size<'s>(scope: &rayon::Scope<'s>, dir: PathBuf, total: &'s AtomicU64) {
            let Ok(Some((handle, mut data))) = open_find(&dir) else {
                return;
            };
            let mut local_bytes = 0u64;
            let mut subdirs = Vec::new();
            loop {
                let raw = c_filename_slice(&data.cFileName);
                if !is_dot_or_dotdot(raw) {
                    let attrs = data.dwFileAttributes;
                    let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
                    let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
                    if is_dir {
                        if !is_reparse {
                            subdirs.push(dir.join(utf16_to_string_fast(raw)));
                        }
                    } else {
                        local_bytes +=
                            ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64);
                    }
                }
                if unsafe { FindNextFileW(handle.0, &mut data) } == 0 {
                    break;
                }
            }
            drop(handle);
            if local_bytes > 0 {
                total.fetch_add(local_bytes, Relaxed);
            }
            let last = subdirs.pop();
            for sub in subdirs {
                scope.spawn(move |s| visit_size(s, sub, total));
            }
            if let Some(sub) = last {
                visit_size(scope, sub, total);
            }
        }

        rayon::scope(|s| visit_size(s, root.to_owned(), &total));
        Ok(total.into_inner())
    }

    fn clean_win_path(p: &Path) -> String {
        let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_owned());
        let s = abs.to_string_lossy();
        s.strip_prefix(r"\\?\").unwrap_or(&s).to_owned()
    }

    pub fn trash_paths_win(paths: &[PathBuf]) -> io::Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut wide: Vec<u16> = Vec::new();
        for p in paths {
            if !p.exists() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("No existe «{}».", p.display()),
                ));
            }
            let clean = clean_win_path(p);
            wide.extend(clean.encode_utf16());
            wide.push(0);
        }
        wide.push(0);

        let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
        op.wFunc = FO_DELETE;
        op.pFrom = wide.as_ptr();
        op.fFlags = (FOF_ALLOWUNDO | FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI) as u16;
        let rc = unsafe { SHFileOperationW(&mut op) };
        if rc != 0 || op.fAnyOperationsAborted != 0 {
            return Err(io::Error::other(format!(
                "No se pudo enviar a la Papelera (código {rc})."
            )));
        }
        Ok(())
    }

    pub fn list_drives_win() -> Vec<DriveInfo> {
        let mask = unsafe { GetLogicalDrives() };
        let mut out = Vec::new();
        for i in 0..26u32 {
            if (mask & (1 << i)) == 0 {
                continue;
            }
            let letter = ((b'A' + i as u8) as char).to_string();
            let root = format!("{letter}:\\");
            let root_w: Vec<u16> = root.encode_utf16().chain([0]).collect();

            let dtype = unsafe { GetDriveTypeW(root_w.as_ptr()) };
            let drive_type = match dtype {
                2 => "extraíble",
                3 => "local",
                4 => "red",
                5 => "óptica",
                6 => "ram",
                _ => "unidad",
            };

            let mut vol_name = [0u16; 261];
            let label = unsafe {
                if GetVolumeInformationW(
                    root_w.as_ptr(),
                    vol_name.as_mut_ptr(),
                    vol_name.len() as u32,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    0,
                ) != 0
                {
                    utf16_to_string_fast(c_filename_slice(&vol_name))
                } else {
                    String::new()
                }
            };

            let mut free_avail = 0u64;
            let mut total_bytes = 0u64;
            let mut total_free = 0u64;
            unsafe {
                let _ = GetDiskFreeSpaceExW(
                    root_w.as_ptr(),
                    &mut free_avail,
                    &mut total_bytes,
                    &mut total_free,
                );
            }

            out.push(DriveInfo {
                path: root,
                letter,
                label: if label.is_empty() {
                    "Disco local".to_owned()
                } else {
                    label
                },
                drive_type,
                total_bytes,
                free_bytes: free_avail,
            });
        }
        out
    }

    pub fn is_cloud_only_win(path: &Path) -> bool {
        let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let raw = abs.to_string_lossy();
        let extended = if raw.starts_with(r"\\?\") {
            raw.into_owned()
        } else if let Some(rest) = raw.strip_prefix(r"\\") {
            format!(r"\\?\UNC\{}", rest.replace('/', r"\"))
        } else {
            format!(r"\\?\{}", raw.replace('/', r"\"))
        };
        let wide: Vec<u16> = extended.encode_utf16().chain([0]).collect();
        let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
        if attrs == INVALID_FILE_ATTRIBUTES {
            let err = unsafe { GetLastError() };
            // 2 = ERROR_FILE_NOT_FOUND, 3 = ERROR_PATH_NOT_FOUND, 123 = ERROR_INVALID_NAME
            if err == 2 || err == 3 || err == 123 {
                return false;
            }
            // Fallar cerrado ante errores inesperados de atributos para no disparar descargas OneDrive.
            return true;
        }
        (attrs & CLOUD_ONLY) != 0
    }

    pub fn open_default_win(path: &Path) -> io::Result<()> {
        if !path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("No existe «{}».", path.display()),
            ));
        }
        let op: Vec<u16> = "open".encode_utf16().chain([0]).collect();
        let target: Vec<u16> = clean_win_path(path).encode_utf16().chain([0]).collect();
        let rc = unsafe {
            ShellExecuteW(
                null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        };
        if (rc as isize) <= 32 {
            return Err(io::Error::other(format!(
                "No se pudo abrir «{}» (código {}).",
                path.display(),
                rc as isize
            )));
        }
        Ok(())
    }

    pub fn reveal_in_explorer_win(path: &Path) -> io::Result<()> {
        if !path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("No existe «{}».", path.display()),
            ));
        }
        let clean = clean_win_path(path);
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{clean}\""))
            .spawn()?;
        Ok(())
    }
}

/// Comprueba sin abrir ni descargar el archivo si está solo en la nube (OneDrive `CLOUD_ONLY`).
pub fn is_cloud_only(path: &Path) -> bool {
    #[cfg(windows)]
    {
        win::is_cloud_only_win(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

pub fn list_dir(path: &Path) -> io::Result<Vec<Entry>> {
    #[cfg(windows)]
    {
        win::list_dir_win(path)
    }
    #[cfg(not(windows))]
    {
        use std::time::UNIX_EPOCH;
        fs::read_dir(path)?
            .map(|e| {
                let e = e?;
                let name = e.file_name().to_string_lossy().into_owned();
                let Ok(m) = e.metadata() else {
                    return Ok(Entry(name, 0, 0, 0));
                };
                let attrs =
                    u32::from(m.permissions().readonly()) | if m.is_symlink() { 0x400 } else { 0 };
                let dir = m.is_dir();
                let modified = m
                    .modified()
                    .map(|t| {
                        t.duration_since(UNIX_EPOCH).map_or_else(
                            |e| -(e.duration().as_secs() as i64),
                            |d| d.as_secs() as i64,
                        )
                    })
                    .unwrap_or_default();
                Ok(Entry(
                    name,
                    flags_of(attrs, dir),
                    if dir { 0 } else { m.len() },
                    modified,
                ))
            })
            .collect()
    }
}

/// Comparación natural ASCII sin asignaciones en heap.
#[inline]
fn cmp_ascii_natural(a: &[u8], b: &[u8]) -> Ordering {
    let (mut i, mut j) = (0, 0);
    let mut tie_break = Ordering::Equal;

    while i < a.len() && j < b.len() {
        let ca = a[i];
        let cb = b[j];
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let ia0 = i;
            while i < a.len() && a[i] == b'0' {
                i += 1;
            }
            let ia_sig = i;
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }

            let jb0 = j;
            while j < b.len() && b[j] == b'0' {
                j += 1;
            }
            let jb_sig = j;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }

            let len_a = i - ia_sig;
            let len_b = j - jb_sig;
            if len_a != len_b {
                return len_a.cmp(&len_b);
            }
            match a[ia_sig..i].cmp(&b[jb_sig..j]) {
                Ordering::Equal => {}
                ord => return ord,
            }
            if tie_break == Ordering::Equal {
                tie_break = (ia_sig - ia0).cmp(&(jb_sig - jb0));
            }
        } else {
            let la = ca.to_ascii_lowercase();
            let lb = cb.to_ascii_lowercase();
            if la != lb {
                return la.cmp(&lb);
            }
            i += 1;
            j += 1;
        }
    }

    match (a.len() - i).cmp(&(b.len() - j)) {
        Ordering::Equal => tie_break,
        ord => ord,
    }
}

/// Respaldo Unicode (NFD sin marcas diacríticas) solo cuando alguna cadena tiene bytes no ASCII.
fn cmp_unicode_natural(a: &str, b: &str) -> Ordering {
    let fa = fold(a);
    let fb = fold(b);
    let mut ca = fa.chars().peekable();
    let mut cb = fb.chars().peekable();
    let mut tie_break = Ordering::Equal;

    while let (Some(&xa), Some(&xb)) = (ca.peek(), cb.peek()) {
        if xa.is_ascii_digit() && xb.is_ascii_digit() {
            let mut za = 0usize;
            while ca.peek() == Some(&'0') {
                ca.next();
                za += 1;
            }
            let mut da = Vec::new();
            while let Some(&d) = ca.peek() {
                if d.is_ascii_digit() {
                    da.push(d as u8);
                    ca.next();
                } else {
                    break;
                }
            }
            let mut zb = 0usize;
            while cb.peek() == Some(&'0') {
                cb.next();
                zb += 1;
            }
            let mut db = Vec::new();
            while let Some(&d) = cb.peek() {
                if d.is_ascii_digit() {
                    db.push(d as u8);
                    cb.next();
                } else {
                    break;
                }
            }
            if da.len() != db.len() {
                return da.len().cmp(&db.len());
            }
            match da.cmp(&db) {
                Ordering::Equal => {}
                ord => return ord,
            }
            if tie_break == Ordering::Equal {
                tie_break = za.cmp(&zb);
            }
        } else {
            if xa != xb {
                return xa.cmp(&xb);
            }
            ca.next();
            cb.next();
        }
    }
    match (ca.next().is_some(), cb.next().is_some()) {
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => tie_break,
    }
}

#[inline]
pub fn cmp_natural(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() {
        cmp_ascii_natural(a.as_bytes(), b.as_bytes())
    } else {
        cmp_unicode_natural(a, b)
    }
}

#[derive(Clone, Copy)]
pub enum Sort {
    Name,
    Size,
    Date,
}

pub fn sort_entries(entries: &mut [Entry], order: Sort) {
    sort_entries_with_options(entries, order, true);
}

pub fn sort_entries_with_options(entries: &mut [Entry], order: Sort, dirs_first: bool) {
    let cmp = |a: &Entry, b: &Entry| {
        let dir_ord = if dirs_first {
            (b.1 & F_DIR).cmp(&(a.1 & F_DIR))
        } else {
            Ordering::Equal
        };
        dir_ord
            .then_with(|| match order {
                Sort::Name => Ordering::Equal,
                Sort::Size => b.2.cmp(&a.2),
                Sort::Date => b.3.cmp(&a.3),
            })
            .then_with(|| cmp_natural(&a.0, &b.0))
    };
    if entries.len() >= 2048 {
        entries.par_sort_unstable_by(cmp);
    } else {
        entries.sort_unstable_by(cmp);
    }
}

pub(crate) fn fold(s: &str) -> String {
    if s.is_ascii() {
        s.to_ascii_lowercase()
    } else {
        s.to_lowercase()
            .nfd()
            .filter(|c| !is_combining_mark(*c))
            .collect()
    }
}

pub(crate) enum Term {
    ContainsAscii(Vec<u8>),
    GlobAscii(Vec<u8>),
    Contains(String),
    Glob(Vec<char>),
}

impl Term {
    fn from_token(s: &str) -> Self {
        let is_glob = s.contains(['*', '?']);
        if s.is_ascii() {
            if is_glob {
                Self::GlobAscii(s.as_bytes().to_vec())
            } else {
                Self::ContainsAscii(s.as_bytes().to_vec())
            }
        } else if is_glob {
            Self::Glob(s.chars().collect())
        } else {
            Self::Contains(s.to_owned())
        }
    }

    fn is_ascii(&self) -> bool {
        matches!(self, Self::ContainsAscii(_) | Self::GlobAscii(_))
    }

    #[inline]
    pub(crate) fn matches_ascii(&self, name: &[u8]) -> bool {
        match self {
            Self::ContainsAscii(needle) => {
                if needle.is_empty() {
                    return true;
                }
                if needle.len() > name.len() {
                    return false;
                }
                let first = needle[0];
                let end = name.len() - needle.len();
                let mut i = 0;
                while i <= end {
                    if name[i] == first && &name[i..i + needle.len()] == needle.as_slice() {
                        return true;
                    }
                    i += 1;
                }
                false
            }
            Self::GlobAscii(pat) => {
                let (mut pi, mut ni) = (0usize, 0usize);
                let mut star: Option<(usize, usize)> = None;
                while ni < name.len() {
                    if pi < pat.len() && pat[pi] == b'*' {
                        pi += 1;
                        star = Some((pi, ni));
                    } else if pi < pat.len() && (pat[pi] == b'?' || pat[pi] == name[ni]) {
                        pi += 1;
                        ni += 1;
                    } else if let Some((spi, sni)) = star {
                        let next_ni = sni + 1;
                        star = Some((spi, next_ni));
                        pi = spi;
                        ni = next_ni;
                    } else {
                        return false;
                    }
                }
                pat[pi..].iter().all(|&b| b == b'*')
            }
            _ => false,
        }
    }

    pub(crate) fn matches(&self, name: &str) -> bool {
        match self {
            Self::ContainsAscii(bytes) => {
                // SAFETY: ContainsAscii solo contiene bytes ASCII.
                let s = unsafe { std::str::from_utf8_unchecked(bytes) };
                name.contains(s)
            }
            Self::GlobAscii(bytes) => {
                let pat: Vec<char> = bytes.iter().map(|&b| b as char).collect();
                match_glob_chars(&pat, name)
            }
            Self::Contains(s) => name.contains(s),
            Self::Glob(pat) => match_glob_chars(pat, name),
        }
    }
}

fn match_glob_chars(pattern: &[char], name: &str) -> bool {
    let mut rest = name;
    let mut i = 0;
    let mut star = None;
    while let Some(c) = rest.chars().next() {
        match pattern.get(i) {
            Some('*') => {
                i += 1;
                star = Some((i, rest));
            }
            Some(p) if *p == '?' || *p == c => {
                i += 1;
                rest = &rest[c.len_utf8()..];
            }
            _ => {
                let Some((pos, tail)) = star else {
                    return false;
                };
                let Some(next) = tail.chars().next() else {
                    return false;
                };
                rest = &tail[next.len_utf8()..];
                star = Some((pos, rest));
                i = pos;
            }
        }
    }
    pattern[i..].iter().all(|c| *c == '*')
}

pub fn search_dir(root: &Path, pattern: &str, limit: usize) -> io::Result<Vec<PathBuf>> {
    let folded = fold(pattern);
    let terms: Vec<_> = folded.split_whitespace().map(Term::from_token).collect();
    let all_ascii_terms = terms.iter().all(Term::is_ascii);

    #[cfg(windows)]
    {
        win::search_dir_win(root, &terms, all_ascii_terms, limit)
    }

    #[cfg(not(windows))]
    {
        let _ = all_ascii_terms;
        let hits = Mutex::new(Vec::new());
        let count = AtomicUsize::new(0);
        let mut dirs = vec![root.to_owned()];
        while !dirs.is_empty() && count.load(Relaxed) < limit {
            dirs = dirs
                .into_par_iter()
                .try_fold(Vec::new, |mut children, dir| -> io::Result<_> {
                    if count.load(Relaxed) < limit {
                        for entry in fs::read_dir(dir)? {
                            if count.load(Relaxed) >= limit {
                                break;
                            }
                            let entry = entry?;
                            let m = entry.metadata()?;
                            let name = fold(&entry.file_name().to_string_lossy());
                            if m.is_dir() && SKIP_DIRS.contains(&name.as_str()) {
                                continue;
                            }
                            if terms.iter().all(|t| t.matches(&name))
                                && count.fetch_add(1, Relaxed) < limit
                            {
                                hits.lock().unwrap().push(entry.path());
                            }
                            if m.is_dir() && !m.is_symlink() {
                                children.push(entry.path());
                            }
                        }
                    }
                    Ok(children)
                })
                .try_reduce(Vec::new, |mut a, b| {
                    a.extend(b);
                    Ok(a)
                })?;
        }
        let mut result = hits.into_inner().unwrap();
        result.sort_unstable();
        Ok(result)
    }
}

/// Búsqueda recursiva paralela con filtros de extensión, tamaño, fecha y OneDrive local en un solo pase.
pub fn search_dir_filtered(
    root: &Path,
    pattern: &str,
    limit: usize,
    filter: SearchFilter,
) -> io::Result<Vec<SearchHit>> {
    let filter = filter.normalized();
    let folded = fold(pattern);
    let terms: Vec<_> = folded
        .split_whitespace()
        .filter(|t| *t != "*")
        .map(Term::from_token)
        .collect();
    let all_ascii_terms = terms.iter().all(Term::is_ascii);

    #[cfg(windows)]
    {
        win::search_dir_filtered_win(root, &terms, all_ascii_terms, limit, &filter)
    }

    #[cfg(not(windows))]
    {
        use std::time::UNIX_EPOCH;
        let _ = all_ascii_terms;
        let hits = Mutex::new(Vec::new());
        let count = AtomicUsize::new(0);
        let mut dirs = vec![root.to_owned()];
        while !dirs.is_empty() && count.load(Relaxed) < limit {
            dirs = dirs
                .into_par_iter()
                .try_fold(Vec::new, |mut children, dir| -> io::Result<_> {
                    if count.load(Relaxed) < limit {
                        for entry in fs::read_dir(dir)? {
                            if count.load(Relaxed) >= limit {
                                break;
                            }
                            let entry = entry?;
                            let m = entry.metadata()?;
                            let is_dir = m.is_dir();
                            let raw_name = entry.file_name().to_string_lossy().into_owned();
                            let name_folded = fold(&raw_name);
                            if is_dir && SKIP_DIRS.contains(&name_folded.as_str()) {
                                continue;
                            }
                            let name_ok =
                                terms.is_empty() || terms.iter().all(|t| t.matches(&name_folded));
                            if name_ok {
                                let size = if is_dir { 0 } else { m.len() };
                                let modified = m
                                    .modified()
                                    .ok()
                                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                    .map(|d| d.as_secs() as i64)
                                    .unwrap_or(0);
                                let flags = flags_of(
                                    u32::from(m.permissions().readonly())
                                        | if m.is_symlink() { 0x400 } else { 0 },
                                    is_dir,
                                );
                                if filter.matches_meta(&raw_name, is_dir, flags, size, modified)
                                    && count.fetch_add(1, Relaxed) < limit
                                {
                                    hits.lock().unwrap().push(SearchHit {
                                        path: entry.path(),
                                        size,
                                        modified,
                                        flags,
                                    });
                                }
                            }
                            if is_dir && !m.is_symlink() {
                                children.push(entry.path());
                            }
                        }
                    }
                    Ok(children)
                })
                .try_reduce(Vec::new, |mut a, b| {
                    a.extend(b);
                    Ok(a)
                })?;
        }
        let mut result = hits.into_inner().unwrap();
        result.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        Ok(result)
    }
}

pub fn folder_size(root: &Path) -> io::Result<u64> {
    #[cfg(windows)]
    {
        win::folder_size_win(root)
    }
    #[cfg(not(windows))]
    {
        let bytes = AtomicU64::new(0);
        let mut dirs = vec![root.to_owned()];
        while !dirs.is_empty() {
            dirs = dirs
                .into_par_iter()
                .try_fold(Vec::new, |mut children, dir| -> io::Result<_> {
                    for entry in fs::read_dir(dir)? {
                        let entry = entry?;
                        let m = entry.metadata()?;
                        if m.is_file() {
                            bytes.fetch_add(m.len(), Relaxed);
                        } else if m.is_dir() && !m.is_symlink() {
                            children.push(entry.path());
                        }
                    }
                    Ok(children)
                })
                .try_reduce(Vec::new, |mut a, b| {
                    a.extend(b);
                    Ok(a)
                })?;
        }
        Ok(bytes.into_inner())
    }
}

pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut buf = vec![0; 256 * 1024];
    let mut digest = Sha256::new();
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

pub fn validate_windows_name(name: &str) -> io::Result<&str> {
    if name.is_empty() || name == "." || name == ".." {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "El nombre no puede estar vacío ni ser «.» o «..».",
        ));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "El nombre no puede terminar en punto ni en espacio.",
        ));
    }
    if name
        .chars()
        .any(|c| c < '\x20' || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "El nombre contiene caracteres no permitidos en Windows.",
        ));
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    if RESERVED_WIN_NAMES.contains(&stem.as_str()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("«{name}» es un nombre reservado del sistema."),
        ));
    }
    Ok(name)
}

pub fn rename_entry(path: &Path, new_name: &str) -> io::Result<PathBuf> {
    let clean = validate_windows_name(new_name)?;
    if !path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("No existe «{}».", path.display()),
        ));
    }
    let target = path.with_file_name(clean);
    let same_case_insensitive = path
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case(clean))
        .unwrap_or(false);
    if target.exists() && !same_case_insensitive {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("Ya existe «{clean}» en esta carpeta."),
        ));
    }
    if path != target {
        if same_case_insensitive {
            explorer::execute_rename_pairs(&[(path.to_owned(), target.clone())], true)?;
        } else {
            agent::rename_new(path, &target)?;
        }
    }
    Ok(target)
}

pub fn create_folder(parent: &Path, name: &str) -> io::Result<PathBuf> {
    let clean = validate_windows_name(name)?;
    let target = parent.join(clean);
    fs::create_dir(&target)?;
    Ok(target)
}

pub fn trash_paths(paths: &[PathBuf]) -> io::Result<()> {
    #[cfg(windows)]
    {
        win::trash_paths_win(paths)
    }
    #[cfg(not(windows))]
    {
        for p in paths {
            if p.is_dir() {
                fs::remove_dir_all(p)?;
            } else {
                fs::remove_file(p)?;
            }
        }
        Ok(())
    }
}

pub fn list_drives() -> Vec<DriveInfo> {
    #[cfg(windows)]
    {
        win::list_drives_win()
    }
    #[cfg(not(windows))]
    {
        vec![DriveInfo {
            path: "/".to_owned(),
            letter: "/".to_owned(),
            label: "Raíz".to_owned(),
            drive_type: "local",
            total_bytes: 0,
            free_bytes: 0,
        }]
    }
}

pub fn quick_places() -> Vec<QuickPlace> {
    let base = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let candidates: &[(&'static str, &'static str, Vec<PathBuf>)] = &[
        (
            "desktop",
            "Escritorio",
            vec![
                base.join("OneDrive").join("Escritorio"),
                base.join("OneDrive").join("Desktop"),
                base.join("Desktop"),
            ],
        ),
        (
            "downloads",
            "Descargas",
            vec![base.join("Downloads"), base.join("Descargas")],
        ),
        (
            "documents",
            "Documentos",
            vec![
                base.join("OneDrive").join("Documentos"),
                base.join("OneDrive").join("Documents"),
                base.join("Documents"),
            ],
        ),
        (
            "pictures",
            "Imágenes",
            vec![
                base.join("OneDrive").join("Imágenes"),
                base.join("OneDrive").join("Pictures"),
                base.join("Pictures"),
            ],
        ),
        (
            "videos",
            "Vídeos",
            vec![base.join("Videos"), base.join("Vídeos")],
        ),
        (
            "music",
            "Música",
            vec![base.join("Music"), base.join("Música")],
        ),
        ("home", "Inicio", vec![base.clone()]),
    ];

    let mut out = Vec::new();
    for (id, label, paths) in candidates {
        if let Some(found) = paths.iter().find(|p| p.is_dir()) {
            out.push(QuickPlace {
                id,
                label,
                path: found.to_string_lossy().into_owned(),
            });
        }
    }
    out
}

pub fn open_default(path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        win::open_default_win(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(io::Error::other("No soportado en esta plataforma."))
    }
}

pub fn reveal_in_explorer(path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        win::reveal_in_explorer_win(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(io::Error::other("No soportado en esta plataforma."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural() {
        assert_eq!(cmp_natural("A2.png", "a10.png"), Ordering::Less);
        assert_eq!(cmp_natural("a", "A"), Ordering::Equal);
        assert_eq!(cmp_natural("a9b12", "a9b3"), Ordering::Greater);
        assert_eq!(cmp_natural("file01.txt", "file1.txt"), Ordering::Greater);
        assert_eq!(cmp_natural("árbol2.txt", "arbol10.txt"), Ordering::Less);
        assert_eq!(cmp_natural("Canción", "cancion"), Ordering::Equal);
    }

    #[test]
    fn flags() {
        for flag in [0x1000, 0x40000, 0x400000] {
            assert_eq!(flags_of(flag | 0x407, true), 63);
        }
        assert_eq!(flags_of(0, false), 0);
    }

    #[test]
    fn listing_and_hash() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.txt");
        fs::write(&p, b"abc").unwrap();
        fs::create_dir(d.path().join("z")).unwrap();
        let mut items = list_dir(d.path()).unwrap();
        sort_entries(&mut items, Sort::Name);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].1 & F_DIR, F_DIR);
        assert_eq!(items[1].2, 3);
        assert!(items[1].3 > 0);
        assert_eq!(
            sha256_file(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parallel_tree() {
        let d = tempfile::tempdir().unwrap();
        for name in (0..20)
            .map(|i| i.to_string())
            .chain(SKIP_DIRS.iter().map(|s| s.to_uppercase()))
        {
            let dir = d.path().join(name);
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("Canción五.TXT"), b"abc").unwrap();
        }
        for (q, n) in [
            ("can*on?.txt", 20),
            ("cancion txt", 20),
            ("*.jpg", 0),
            ("can*???.txt", 20),
        ] {
            assert_eq!(search_dir(d.path(), q, 500).unwrap().len(), n);
        }
        assert_eq!(search_dir(d.path(), "*.txt", 3).unwrap().len(), 3);
        assert_eq!(folder_size(d.path()).unwrap(), 75);
    }

    #[test]
    fn rename_and_folder_ops() {
        let d = tempfile::tempdir().unwrap();
        let folder = create_folder(d.path(), "Nueva").unwrap();
        assert!(folder.is_dir());
        assert!(create_folder(d.path(), "mal:nombre").is_err());
        assert!(create_folder(d.path(), "CON").is_err());
        assert!(create_folder(d.path(), "punto.").is_err());

        let f = folder.join("uno.txt");
        fs::write(&f, b"hola").unwrap();
        let renamed = rename_entry(&f, "dos.txt").unwrap();
        assert!(renamed.is_file());
        assert!(!f.exists());
        assert!(rename_entry(&renamed, "a/b").is_err());

        let other = folder.join("tres.txt");
        fs::write(&other, b"x").unwrap();
        assert!(rename_entry(&renamed, "tres.txt").is_err());
    }

    #[test]
    fn drives_and_places() {
        let drives = list_drives();
        assert!(!drives.is_empty());
        let places = quick_places();
        assert!(!places.is_empty());
    }

    #[test]
    fn cloud_only_detection() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("local.txt");
        fs::write(&f, b"ok").unwrap();
        assert!(!is_cloud_only(&f));
        assert_ne!(flags_of(0x0040_0000, false) & F_CLOUD, 0);
        assert_ne!(flags_of(0x0004_0000, false) & F_CLOUD, 0);
        assert_ne!(flags_of(0x0000_1000, false) & F_CLOUD, 0);
    }

    #[test]
    fn filtered_search_exts_and_size() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("sub");
        fs::create_dir(&sub).unwrap();
        fs::write(d.path().join("peque.pdf"), vec![b'a'; 100]).unwrap();
        fs::write(sub.join("grande.PDF"), vec![b'b'; 5000]).unwrap();
        fs::write(sub.join("nota.txt"), vec![b'c'; 4000]).unwrap();

        let only_pdf = search_dir_filtered(
            d.path(),
            "*",
            100,
            SearchFilter {
                exts: vec![".pdf".into()],
                min_bytes: Some(1000),
                only_local: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(only_pdf.len(), 1);
        assert!(only_pdf[0].path.ends_with("grande.PDF"));
        assert_eq!(only_pdf[0].size, 5000);

        let small = search_dir_filtered(
            d.path(),
            "",
            100,
            SearchFilter {
                max_bytes: Some(500),
                only_files: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(small.len(), 1);
        assert!(small[0].path.ends_with("peque.pdf"));
    }
}
