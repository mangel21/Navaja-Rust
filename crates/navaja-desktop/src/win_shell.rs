//! Integración Win32 nativa (cero dependencias externas, sobre `windows` 0.62):
//! - Iconos reales del Shell (`IShellItemImageFactory`) a PNG en memoria con caché LRU y guardia `CLOUD_ONLY`.
//! - Arrastre nativo hacia fuera (`SHCreateShellItemArrayFromIDLists` + `BHID_DataObject` + `DoDragDrop`).
//! - Fijar ventana siempre delante (`SetWindowPos` `HWND_TOPMOST` / `HWND_NOTOPMOST` manteniendo el mismo `HWND`).
//! - Color de barra de título Windows 11 (`DWMWA_USE_IMMERSIVE_DARK_MODE` + `DWMWA_CAPTION_COLOR`).

use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

#[cfg(windows)]
use image::ImageEncoder;

const ICON_CACHE_CAP: usize = 256;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WindowsIntegrationStatus {
    pub context_menu: bool,
    pub desktop_shortcut: bool,
    pub start_menu_shortcut: bool,
    pub quick_start: bool,
    pub exe_path: String,
}

pub fn windows_integration_status() -> WindowsIntegrationStatus {
    #[cfg(windows)]
    if let Ok(status) = run_integration(None) {
        return status;
    }
    WindowsIntegrationStatus {
        exe_path: std::env::current_exe()
            .map(|p| clean_win_path(&p))
            .unwrap_or_default(),
        ..Default::default()
    }
}

#[cfg(windows)]
pub fn windows_integration_apply(
    context_menu: bool,
    desktop_shortcut: bool,
    quick_start: bool,
    lang: &str,
) -> Result<WindowsIntegrationStatus, String> {
    run_integration(Some((context_menu, desktop_shortcut, quick_start, lang)))
}

#[cfg(not(windows))]
pub fn windows_integration_apply(
    _: bool,
    _: bool,
    _: bool,
    _: &str,
) -> Result<WindowsIntegrationStatus, String> {
    Err("La integración con Windows solo está disponible en Windows.".into())
}

#[cfg(windows)]
fn run_integration(
    changes: Option<(bool, bool, bool, &str)>,
) -> Result<WindowsIntegrationStatus, String> {
    use std::{env, os::windows::process::CommandExt, process::Command};

    // Las rutas se pasan como datos. Registry.CurrentUser trata el asterisco como clave literal.
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$exe = $env:NAVAJA_EXE
$quoted = [char]34 + $exe + [char]34
$command = $quoted + ' --abrir ' + [char]34 + '%1' + [char]34
$keys = @('Software\Classes\*\shell\NavajaRustOpen', 'Software\Classes\Directory\shell\NavajaRustOpen')
$hkcu = [Microsoft.Win32.Registry]::CurrentUser
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory', 'DoNotVerify')) 'Navaja (Rust).lnk'
$programs = Join-Path ([Environment]::GetFolderPath('Programs', 'DoNotVerify')) 'Navaja (Rust).lnk'
$startup = Join-Path ([Environment]::GetFolderPath('Startup', 'DoNotVerify')) 'Navaja (Rust) - Inicio rapido.lnk'
function Set-NavajaShortcut($path, $enabled, $arguments) {
    if ($enabled -ne 'true') {
        if ([IO.File]::Exists($path)) { [IO.File]::Delete($path) }
        return
    }
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path))
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($path)
    $link.TargetPath = $exe
    $link.WorkingDirectory = [IO.Path]::GetDirectoryName($exe)
    $link.Arguments = $arguments
    $link.IconLocation = $exe + ',0'
    $link.Save()
}
if ($env:NAVAJA_APPLY -eq 'true') {
    foreach ($path in $keys) {
        if ($env:NAVAJA_MENU -eq 'true') {
            $key = $hkcu.CreateSubKey($path)
            try {
                $key.SetValue('', $env:NAVAJA_LABEL)
                $key.SetValue('Icon', $quoted + ',0')
                $cmd = $key.CreateSubKey('command')
                try { $cmd.SetValue('', $command) } finally { $cmd.Close() }
            } finally { $key.Close() }
        } else {
            $hkcu.DeleteSubKeyTree($path, $false)
        }
    }
    Set-NavajaShortcut $desktop $env:NAVAJA_DESKTOP ''
    Set-NavajaShortcut $startup $env:NAVAJA_STARTUP '--precargar'
}
$menu = $true
foreach ($path in $keys) {
    $value = [Microsoft.Win32.Registry]::GetValue('HKEY_CURRENT_USER\' + $path + '\command', '', $null)
    if ($value -ne $command) { $menu = $false }
}
@{
    context_menu = $menu
    desktop_shortcut = [IO.File]::Exists($desktop)
    start_menu_shortcut = [IO.File]::Exists($programs)
    quick_start = [IO.File]::Exists($startup)
    exe_path = $exe
} | ConvertTo-Json -Compress
"#;
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let powershell = PathBuf::from(env::var_os("SystemRoot").ok_or("Falta SystemRoot")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut cmd = Command::new(powershell);
    cmd.creation_flags(0x0800_0000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            SCRIPT,
        ])
        .env("NAVAJA_EXE", clean_win_path(&exe))
        .env("NAVAJA_APPLY", changes.is_some().to_string());
    if let Some((menu, desktop, startup, lang)) = changes {
        let label = if lang == "en" {
            "Open with Navaja"
        } else {
            "Abrir con Navaja (Rust)"
        };
        cmd.env("NAVAJA_MENU", menu.to_string())
            .env("NAVAJA_DESKTOP", desktop.to_string())
            .env("NAVAJA_STARTUP", startup.to_string())
            .env("NAVAJA_LABEL", label);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

#[derive(Default)]
struct IconCacheInner {
    map: HashMap<(String, i32), Arc<Vec<u8>>>,
    order: VecDeque<(String, i32)>,
}

static ICON_CACHE: OnceLock<Mutex<IconCacheInner>> = OnceLock::new();

fn icon_cache() -> &'static Mutex<IconCacheInner> {
    ICON_CACHE.get_or_init(|| Mutex::new(IconCacheInner::default()))
}

fn clean_win_path(p: &Path) -> String {
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let s = abs.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_owned()
}

/// Extrae el icono real de Windows a PNG (p. ej. 32×32) con caché LRU.
/// Nunca hidrata archivos OneDrive `CLOUD_ONLY`.
pub fn get_shell_icon_png(path: &Path, size_px: i32) -> Option<Arc<Vec<u8>>> {
    let size = size_px.clamp(16, 128);
    if navaja_fs::is_cloud_only(path) {
        return None;
    }
    let clean = clean_win_path(path);
    let key = (clean.to_ascii_lowercase(), size);
    if let Some(hit) = icon_cache().lock().unwrap().map.get(&key).cloned() {
        return Some(hit);
    }

    let png = extract_shell_icon_png_uncached(&clean, size)?;
    let arc = Arc::new(png);
    let mut cache = icon_cache().lock().unwrap();
    if !cache.map.contains_key(&key) {
        if cache.order.len() >= ICON_CACHE_CAP
            && let Some(old) = cache.order.pop_front()
        {
            cache.map.remove(&old);
        }
        cache.map.insert(key.clone(), Arc::clone(&arc));
        cache.order.push_back(key);
    }
    Some(arc)
}

#[cfg(windows)]
fn extract_shell_icon_png_uncached(clean_path: &str, size_px: i32) -> Option<Vec<u8>> {
    use windows::{
        Win32::{
            Foundation::SIZE,
            Graphics::Gdi::{
                BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC,
                GetDIBits, GetObjectW, ReleaseDC,
            },
            System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            UI::Shell::{
                IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
                SIIGBF_ICONONLY,
            },
        },
        core::HSTRING,
    };

    unsafe {
        let co = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> Option<Vec<u8>> {
            let hpath = HSTRING::from(clean_path);
            let factory: IShellItemImageFactory =
                SHCreateItemFromParsingName(&hpath, None).ok()?;
            let hbmp = factory
                .GetImage(
                    SIZE {
                        cx: size_px,
                        cy: size_px,
                    },
                    SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
                )
                .ok()?;

            let mut bm = BITMAP::default();
            let got = GetObjectW(
                hbmp.into(),
                size_of::<BITMAP>() as i32,
                Some((&mut bm as *mut BITMAP).cast()),
            );
            let mut png_bytes = None;
            if got > 0 && bm.bmWidth > 0 && bm.bmHeight > 0 {
                let w = bm.bmWidth as u32;
                let h = bm.bmHeight as u32;
                let needed = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
                let mut rgba = vec![0u8; needed];
                let mut bi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w as i32,
                        biHeight: -(h as i32), // top-down
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let hdc = GetDC(None);
                if !hdc.is_invalid() {
                    let scanlines = GetDIBits(
                        hdc,
                        hbmp,
                        0,
                        h,
                        Some(rgba.as_mut_ptr().cast()),
                        &mut bi,
                        DIB_RGB_COLORS,
                    );
                    let _ = ReleaseDC(None, hdc);
                    if scanlines > 0 {
                        // BGRA -> RGBA
                        for px in rgba.chunks_exact_mut(4) {
                            px.swap(0, 2);
                        }
                        let mut encoded = Vec::with_capacity(2048);
                        let encoder = image::codecs::png::PngEncoder::new(&mut encoded);
                        if encoder
                            .write_image(&rgba, w, h, image::ExtendedColorType::Rgba8)
                            .is_ok()
                        {
                            png_bytes = Some(encoded);
                        }
                    }
                }
            }
            let _ = DeleteObject(hbmp.into());
            png_bytes
        })();
        if co.is_ok() {
            CoUninitialize();
        }
        res
    }
}

#[cfg(not(windows))]
fn extract_shell_icon_png_uncached(_clean_path: &str, _size_px: i32) -> Option<Vec<u8>> {
    None
}

/// Inicia un arrastre nativo de Windows (`DoDragDrop`) hacia fuera con 1 o N rutas reales.
/// Debe ejecutarse en un hilo STA (preferiblemente el hilo principal de la ventana).
#[cfg(windows)]
pub fn start_drag_out_files(paths: &[PathBuf]) -> bool {
    use windows::{
        Win32::{
            Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK},
            System::{
                Com::{CoTaskMemFree, IDataObject},
                Ole::{
                    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DoDragDrop,
                    IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize,
                },
                SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS},
            },
            UI::Shell::{
                BHID_DataObject, Common::ITEMIDLIST, SHCreateShellItemArrayFromIDLists,
                SHParseDisplayName,
            },
        },
        core::{BOOL, HRESULT, HSTRING, implement},
    };

    #[implement(IDropSource)]
    struct SimpleDropSource;

    impl IDropSource_Impl for SimpleDropSource_Impl {
        fn QueryContinueDrag(
            &self,
            fescapepressed: BOOL,
            grfkeystate: MODIFIERKEYS_FLAGS,
        ) -> HRESULT {
            if fescapepressed.as_bool() {
                return DRAGDROP_S_CANCEL;
            }
            if (grfkeystate.0 & (MK_LBUTTON.0 | MK_RBUTTON.0)) == 0 {
                return DRAGDROP_S_DROP;
            }
            S_OK
        }

        fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }

    if paths.is_empty() || paths.len() > 512 {
        return false;
    }

    unsafe {
        let ole = OleInitialize(None);
        let mut pidls: Vec<*const ITEMIDLIST> = Vec::with_capacity(paths.len());
        for p in paths {
            let clean = clean_win_path(p);
            let h = HSTRING::from(clean);
            let mut pidl = std::ptr::null_mut();
            if SHParseDisplayName(&h, None, &mut pidl, 0, None).is_ok() && !pidl.is_null() {
                pidls.push(pidl as *const ITEMIDLIST);
            }
        }

        let mut dropped = false;
        if !pidls.is_empty()
            && let Ok(sia) = SHCreateShellItemArrayFromIDLists(&pidls)
            && let Ok(data_obj) = sia.BindToHandler::<_, IDataObject>(None, &BHID_DataObject)
        {
            let drop_source: IDropSource = SimpleDropSource.into();
            let mut effect = DROPEFFECT(0);
            let hr = DoDragDrop(
                &data_obj,
                &drop_source,
                DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK,
                &mut effect,
            );
            dropped = hr == DRAGDROP_S_DROP;
        }

        for pidl in pidls {
            CoTaskMemFree(Some(pidl.cast()));
        }
        if ole.is_ok() {
            OleUninitialize();
        }
        dropped
    }
}

#[cfg(not(windows))]
pub fn start_drag_out_files(_paths: &[PathBuf]) -> bool {
    false
}

/// Fija o desfija la ventana siempre delante manteniendo el mismo `HWND`.
#[cfg(windows)]
pub fn set_always_on_top_hwnd(hwnd_raw: isize, pinned: bool) -> bool {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            HWND_NOTOPMOST, HWND_TOPMOST, IsWindow, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SetWindowPos,
        },
    };
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return false;
        }
        SetWindowPos(
            hwnd,
            Some(if pinned { HWND_TOPMOST } else { HWND_NOTOPMOST }),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .is_ok()
    }
}

#[cfg(not(windows))]
pub fn set_always_on_top_hwnd(_hwnd_raw: isize, _pinned: bool) -> bool {
    false
}

/// Devuelve `(is_dark, COLORREF_BGR)` para los 4 temas oficiales de `DESIGN.md`.
pub fn theme_dwm_colors(theme: &str) -> (bool, u32) {
    match theme.trim().to_ascii_lowercase().as_str() {
        // Grafito: #1c2128 -> BGR 0x0028211c
        "grafito" => (true, 0x0028_211c),
        // Claro: #ffffff -> BGR 0x00ffffff
        "claro" => (false, 0x00ff_ffff),
        // Crema: #fffcf0 -> BGR 0x00f0fcff
        "crema" => (false, 0x00f0_fcff),
        // Negro (por defecto): #0b0b0c -> BGR 0x000c0b0b
        _ => (true, 0x000c_0b0b),
    }
}

/// Aplica `DWMWA_USE_IMMERSIVE_DARK_MODE` (20) y `DWMWA_CAPTION_COLOR` (35) en Windows 11.
#[cfg(windows)]
pub fn apply_dwm_theme_hwnd(hwnd_raw: isize, theme: &str) {
    use windows::Win32::{
        Foundation::HWND,
        Graphics::Dwm::{
            DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
        },
        UI::WindowsAndMessaging::IsWindow,
    };
    let hwnd = HWND(hwnd_raw as *mut _);
    let (is_dark, colorref) = theme_dwm_colors(theme);
    let dark_val: i32 = if is_dark { 1 } else { 0 };
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_val).cast(),
            size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            (&raw const colorref).cast(),
            size_of::<u32>() as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn apply_dwm_theme_hwnd(_hwnd_raw: isize, _theme: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn integration_status_reads_windows_without_applying_changes() {
        let status = run_integration(None).unwrap();
        assert_eq!(
            status.exe_path,
            clean_win_path(&std::env::current_exe().unwrap())
        );
    }

    #[cfg(windows)]
    #[test]
    fn shell_icon_extracts_valid_png_from_notepad() {
        let notepad = Path::new(r"C:\Windows\notepad.exe");
        assert!(notepad.exists(), "C:\\Windows\\notepad.exe debe existir");
        let png = get_shell_icon_png(notepad, 32).expect("debe extraer icono PNG de notepad.exe");
        assert!(
            png.len() > 100,
            "PNG demasiado pequeño: {} bytes",
            png.len()
        );
        assert!(
            png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "cabecera PNG inválida"
        );
        // Segunda llamada debe devolver hit de caché idéntico
        let cached = get_shell_icon_png(notepad, 32).expect("caché LRU");
        assert_eq!(png.as_slice(), cached.as_slice());
    }

    #[test]
    fn dwm_theme_colors_match_design_md() {
        assert_eq!(theme_dwm_colors("negro"), (true, 0x000c_0b0b));
        assert_eq!(theme_dwm_colors("grafito"), (true, 0x0028_211c));
        assert_eq!(theme_dwm_colors("claro"), (false, 0x00ff_ffff));
        assert_eq!(theme_dwm_colors("crema"), (false, 0x00f0_fcff));
    }
}
