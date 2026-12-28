use std::{
    io,
    path::{Path, PathBuf},
};

/// Normaliza una ruta de Windows eliminando el prefijo verbatim `\\?\` cuando es posible,
/// ya que aplicaciones como Discord, WhatsApp o el Explorador esperan rutas estándar en `CF_HDROP`.
pub fn clean_windows_path(path: &Path) -> io::Result<PathBuf> {
    let abs = std::path::absolute(path)?;
    let text = abs.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return Ok(PathBuf::from(format!(r"\\{rest}")));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return Ok(PathBuf::from(rest));
    }
    Ok(abs)
}

/// Construye el bloque binario `DROPFILES` + lista UTF-16LE terminada en doble nulo (`\0\0`).
///
/// Layout de `DROPFILES` (20 bytes):
/// - `pFiles: u32` = 20
/// - `pt.x: i32` = 0
/// - `pt.y: i32` = 0
/// - `fNC: i32` = 0
/// - `fWide: i32` = 1
pub fn build_dropfiles_buffer(paths: &[PathBuf]) -> io::Result<Vec<u8>> {
    if paths.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "No hay archivos para copiar al portapapeles.",
        ));
    }
    const HEADER_LEN: usize = 20;
    let mut wide_units: Vec<u16> = Vec::new();
    for path in paths {
        let cleaned = clean_windows_path(path)?;
        wide_units.extend(cleaned.as_os_str().to_string_lossy().encode_utf16());
        wide_units.push(0);
    }
    // Doble terminador nulo final de la lista CF_HDROP.
    wide_units.push(0);

    let mut bytes = Vec::with_capacity(HEADER_LEN + wide_units.len() * 2);
    bytes.extend_from_slice(&(HEADER_LEN as u32).to_ne_bytes()); // pFiles
    bytes.extend_from_slice(&0i32.to_ne_bytes()); // pt.x
    bytes.extend_from_slice(&0i32.to_ne_bytes()); // pt.y
    bytes.extend_from_slice(&0i32.to_ne_bytes()); // fNC
    bytes.extend_from_slice(&1i32.to_ne_bytes()); // fWide = TRUE
    for unit in wide_units {
        bytes.extend_from_slice(&unit.to_ne_bytes());
    }
    Ok(bytes)
}

/// Copia una o varias rutas de archivo al portapapeles de Windows en formato `CF_HDROP`,
/// permitiendo pegarlos directamente en Explorador, Discord, WhatsApp o correo.
#[cfg(windows)]
pub fn copy_files_to_clipboard(paths: &[PathBuf]) -> io::Result<()> {
    use std::{ptr, thread, time::Duration};
    use windows_sys::Win32::{
        Foundation::GlobalFree,
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::CF_HDROP,
        },
        UI::Shell::DROPFILES,
    };

    const {
        assert!(std::mem::size_of::<DROPFILES>() == 20);
    }

    let payload = build_dropfiles_buffer(paths)?;

    // Reintenta brevemente si otro proceso mantiene el portapapeles abierto.
    let mut opened = false;
    for _ in 0..5 {
        // SAFETY: HWND nulo asocia el portapapeles a la tarea actual según Win32 API.
        if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
            opened = true;
            break;
        }
        thread::sleep(Duration::from_millis(12));
    }
    if !opened {
        return Err(io::Error::last_os_error());
    }

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            // SAFETY: solo se crea cuando OpenClipboard ha tenido éxito.
            unsafe {
                CloseClipboard();
            }
        }
    }
    let _guard = ClipboardGuard;

    // SAFETY: el portapapeles está abierto por este hilo.
    if unsafe { EmptyClipboard() } == 0 {
        return Err(io::Error::last_os_error());
    }

    // SAFETY: solicita un bloque global movible del tamaño exacto del payload DROPFILES.
    let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, payload.len()) };
    if hmem.is_null() {
        return Err(io::Error::last_os_error());
    }

    // SAFETY: hmem es válido y no nulo; copiamos exactamente payload.len() bytes.
    let locked = unsafe { GlobalLock(hmem) };
    if locked.is_null() {
        let err = io::Error::last_os_error();
        unsafe {
            GlobalFree(hmem);
        }
        return Err(err);
    }
    unsafe {
        ptr::copy_nonoverlapping(payload.as_ptr(), locked.cast::<u8>(), payload.len());
        GlobalUnlock(hmem);
    }

    // SAFETY: transferimos la propiedad de hmem al sistema si SetClipboardData tiene éxito.
    let handle = unsafe { SetClipboardData(CF_HDROP as u32, hmem) };
    if handle.is_null() {
        let err = io::Error::last_os_error();
        unsafe {
            GlobalFree(hmem);
        }
        return Err(err);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn copy_files_to_clipboard(_paths: &[PathBuf]) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "La copia de archivos CF_HDROP al portapapeles solo está disponible en Windows.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropfiles_layout_is_valid_utf16_double_null() {
        let a = PathBuf::from(r"C:\Temp\clip_a.mp4");
        let b = PathBuf::from(r"C:\Temp\clip_b.mp4");
        let buf = build_dropfiles_buffer(&[a, b]).unwrap();
        // Cabecera de 20 bytes: pFiles=20, pt=(0,0), fNC=0, fWide=1
        assert_eq!(u32::from_ne_bytes(buf[0..4].try_into().unwrap()), 20);
        assert_eq!(i32::from_ne_bytes(buf[16..20].try_into().unwrap()), 1);

        let units: Vec<u16> = buf[20..]
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        // Termina en doble cero UTF-16
        assert!(units.len() >= 4);
        assert_eq!(units[units.len() - 1], 0);
        assert_eq!(units[units.len() - 2], 0);

        let parts: Vec<String> = units[..units.len() - 1]
            .split(|&u| u == 0)
            .filter(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect();
        assert_eq!(parts.len(), 2);
        assert!(parts[0].ends_with("clip_a.mp4"));
        assert!(parts[1].ends_with("clip_b.mp4"));
    }

    #[test]
    fn rejects_empty_list() {
        assert!(build_dropfiles_buffer(&[]).is_err());
    }
}
