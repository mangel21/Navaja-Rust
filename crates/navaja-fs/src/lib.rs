use rayon::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    fs::{self, DirEntry, File, Metadata},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::UNIX_EPOCH,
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

pub fn flags_of(attrs: u32, dir: bool) -> u8 {
    let mut flags = if dir { F_DIR } else { 0 };
    for (mask, flag) in [
        (2, F_HIDDEN),
        (4, F_SYSTEM),
        (0x400, F_LINK),
        (CLOUD_ONLY, F_CLOUD),
        (1, F_READONLY),
    ] {
        if attrs & mask != 0 {
            flags |= flag
        }
    }
    flags
}

#[cfg(windows)]
fn attributes(m: &Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes()
}
#[cfg(not(windows))]
fn attributes(m: &Metadata) -> u32 {
    u32::from(m.permissions().readonly()) | if m.is_symlink() { 0x400 } else { 0 }
}

#[derive(Debug, Serialize)]
pub struct Entry(pub String, pub u8, pub u64, pub i64);

pub fn list_dir(path: &Path) -> io::Result<Vec<Entry>> {
    fs::read_dir(path)?
        .map(|e| {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            // DirEntry::metadata reutiliza WIN32_FIND_DATA en Windows.
            let Ok(m) = e.metadata() else {
                return Ok(Entry(name, 0, 0, 0));
            };
            let attrs = attributes(&m);
            let dir = m.is_dir() || attrs & 0x10 != 0;
            let modified = m
                .modified()
                .map(|t| {
                    t.duration_since(UNIX_EPOCH)
                        .map_or_else(|e| -(e.duration().as_secs() as i64), |d| d.as_secs() as i64)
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

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[cfg(windows)]
fn logical(a: &[u16], b: &[u16]) -> Ordering {
    use windows_sys::Win32::UI::Shell::StrCmpLogicalW;
    // SAFETY: wide añade el terminador y ambos vectores viven durante la llamada.
    unsafe { StrCmpLogicalW(a.as_ptr(), b.as_ptr()).cmp(&0) }
}
#[cfg(windows)]
pub fn cmp_natural(a: &str, b: &str) -> Ordering {
    logical(&wide(a), &wide(b))
}
#[cfg(not(windows))]
pub fn cmp_natural(a: &str, b: &str) -> Ordering {
    natord::compare_ignore_case(a, b)
}

#[derive(Clone, Copy)]
pub enum Sort {
    Name,
    Size,
    Date,
}
pub fn sort_entries(entries: &mut Vec<Entry>, order: Sort) {
    // Una sola conversión UTF-16 por nombre en todo el ordenamiento.
    #[cfg(windows)]
    let mut keyed: Vec<_> = entries.drain(..).map(|e| (wide(&e.0), e)).collect();
    #[cfg(not(windows))]
    let mut keyed: Vec<_> = entries.drain(..).map(|e| ((), e)).collect();
    keyed.par_sort_unstable_by(|(ka, a), (kb, b)| {
        (b.1 & F_DIR)
            .cmp(&(a.1 & F_DIR))
            .then_with(|| match order {
                Sort::Name => Ordering::Equal,
                Sort::Size => b.2.cmp(&a.2),
                Sort::Date => b.3.cmp(&a.3),
            })
            .then_with(|| {
                #[cfg(windows)]
                {
                    logical(ka, kb)
                }
                #[cfg(not(windows))]
                {
                    let _ = (ka, kb);
                    cmp_natural(&a.0, &b.0)
                }
            })
    });
    entries.extend(keyed.into_iter().map(|(_, e)| e));
}

fn fold(s: &str) -> String {
    if s.is_ascii() {
        s.to_ascii_lowercase()
    } else {
        s.to_lowercase()
            .nfd()
            .filter(|c| !is_combining_mark(*c))
            .collect()
    }
}
enum Term {
    Contains(String),
    Glob(Vec<char>),
}
impl Term {
    fn matches(&self, name: &str) -> bool {
        let Self::Glob(pattern) = self else {
            let Self::Contains(s) = self else {
                unreachable!()
            };
            return name.contains(s);
        };
        let mut rest = name;
        let mut i = 0;
        let mut star = None;
        while let Some(c) = rest.chars().next() {
            match pattern.get(i) {
                Some('*') => {
                    i += 1;
                    star = Some((i, rest))
                }
                Some(p) if *p == '?' || *p == c => {
                    i += 1;
                    rest = &rest[c.len_utf8()..]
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
}

// Recorrido por niveles para evitar desbordar la pila en árboles profundos.
fn walk(
    root: &Path,
    stop: impl Fn() -> bool + Sync,
    visit: impl Fn(&DirEntry, &Metadata) -> bool + Sync,
) -> io::Result<()> {
    let mut dirs = vec![root.to_owned()];
    while !dirs.is_empty() && !stop() {
        dirs = dirs
            .into_par_iter()
            .try_fold(Vec::new, |mut children, dir| -> io::Result<_> {
                if !stop() {
                    for entry in fs::read_dir(dir)? {
                        if stop() {
                            break;
                        }
                        let entry = entry?;
                        let m = entry.metadata()?;
                        if visit(&entry, &m) && m.is_dir() && !m.is_symlink() {
                            children.push(entry.path())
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
    Ok(())
}

pub fn search_dir(root: &Path, pattern: &str, limit: usize) -> io::Result<Vec<PathBuf>> {
    let terms: Vec<_> = fold(pattern)
        .split_whitespace()
        .map(|s| {
            if s.contains(['*', '?']) {
                Term::Glob(s.chars().collect())
            } else {
                Term::Contains(s.to_owned())
            }
        })
        .collect();
    let hits = std::sync::Mutex::new(Vec::new());
    let count = AtomicUsize::new(0);
    walk(
        root,
        || count.load(Relaxed) >= limit,
        |e, m| {
            let name = fold(&e.file_name().to_string_lossy());
            if m.is_dir() && SKIP_DIRS.contains(&name.as_str()) {
                return false;
            }
            if terms.iter().all(|t| t.matches(&name)) && count.fetch_add(1, Relaxed) < limit {
                hits.lock().unwrap().push(e.path());
            }
            true
        },
    )?;
    let mut result = hits.into_inner().unwrap();
    result.sort_unstable();
    Ok(result)
}

pub fn folder_size(root: &Path) -> io::Result<u64> {
    let bytes = std::sync::atomic::AtomicU64::new(0);
    walk(
        root,
        || false,
        |_, m| {
            if m.is_file() {
                bytes.fetch_add(m.len(), Relaxed);
            }
            true
        },
    )?;
    Ok(bytes.into_inner())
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn natural() {
        assert_eq!(cmp_natural("A2.png", "a10.png"), Ordering::Less);
        assert_eq!(cmp_natural("a", "A"), Ordering::Equal);
        assert_eq!(cmp_natural("a9b12", "a9b3"), Ordering::Greater);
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
}
