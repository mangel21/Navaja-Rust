//! Panel temporal del HWND principal. Wry bombea mensajes Win32 durante
//! CreateCoreWebView2Environment, antes de que Tauri pueda repartir eventos.
use crate::{EarlyInput, mark_timing};
use std::{
    cell::{Cell, RefCell},
    io,
    path::Path,
    ptr::null_mut,
    sync::{Arc, OnceLock},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        UI::{
            Controls::{EM_GETSEL, EM_SETSEL},
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_SHIFT},
            Shell::{
                DefSubclassProc, DragAcceptFiles, DragFinish, DragQueryFileW, RemoveWindowSubclass,
                SetWindowSubclass,
            },
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const PHOTO: u32 = WM_APP + 107;
const PANEL: usize = 1;
const ROOT: usize = 2;
const SEARCH: usize = 3;
const BROWSER: usize = 4;
const BG: u32 = 0x0c0b0b;
const BAR: u32 = 0x0f0e0e;

// Solo el hilo de la ventana toca estos controles. Nunca se pasan referencias
// a Rust en mensajes que también podría enviar otro proceso.
thread_local! {
    static PANEL_HWND: Cell<HWND> = const { Cell::new(null_mut()) };
    static EDIT: Cell<HWND> = const { Cell::new(null_mut()) };
    static INPUT: RefCell<EarlyInput> = RefCell::new(EarlyInput::default());
    static PHOTO_DATA: RefCell<Arc<OnceLock<image::RgbaImage>>> = RefCell::new(Arc::default());
    static PAINTED: Cell<bool> = const { Cell::new(false) };
    static SEARCHING: Cell<bool> = const { Cell::new(false) };
}

fn decode(path: &Path) -> Option<image::RgbaImage> {
    if !matches!(
        navaja_core::ext_of(path).as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "bmp"
    ) || navaja_fs::is_cloud_only(path)
    {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let mut image = navaja_image::decode_oriented(io::BufReader::new(file))
        .ok()?
        .into_rgba8();
    for px in image.pixels_mut() {
        let [r, g, b, a] = px.0;
        let mix =
            |v: u8, bg: u16| ((v as u16 * a as u16 + bg * (255 - a as u16) + 127) / 255) as u8;
        px.0 = [mix(b, 12), mix(g, 11), mix(r, 11), 255];
    }
    Some(image)
}

fn client(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut rect);
    }
    rect
}
fn scale(hwnd: HWND) -> f64 {
    unsafe { GetDpiForWindow(hwnd) as f64 / 96. }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let rc = client(hwnd);
        let dpi = scale(hwnd);
        let px = |n: i32| (dpi * n as f64).round() as i32;
        let top = px(34);
        let bottom = rc.bottom - px(28);
        let fill = |area: RECT, color| {
            SetDCBrushColor(dc, color);
            FillRect(dc, &area, GetStockObject(DC_BRUSH));
        };
        fill(rc, BG);
        fill(RECT { bottom: top, ..rc }, BAR);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0xebeded);
        SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
        let text = |s: &str, mut area: RECT, align| {
            let buf: Vec<_> = s.encode_utf16().collect();
            DrawTextW(
                dc,
                buf.as_ptr(),
                buf.len() as i32,
                &mut area,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | align,
            );
        };
        text(
            "Navaja",
            RECT {
                left: px(12),
                bottom: top,
                ..rc
            },
            DT_LEFT,
        );
        let photo = PHOTO_DATA.with_borrow(Arc::clone);
        let mut shown = false;
        if let Some(img) = photo
            .get()
            .filter(|_| !SEARCHING.get() && bottom > top && rc.right > 0)
        {
            fill(RECT { top: bottom, ..rc }, BAR);
            let (w, h) = (img.width() as i32, img.height() as i32);
            let ratio = dpi
                .min(rc.right as f64 / w as f64)
                .min((bottom - top) as f64 / h as f64);
            let (dw, dh) = (
                (w as f64 * ratio).round() as i32,
                (h as f64 * ratio).round() as i32,
            );
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            SetStretchBltMode(dc, HALFTONE);
            let rows = StretchDIBits(
                dc,
                (rc.right - dw) / 2,
                top + (bottom - top - dh) / 2,
                dw,
                dh,
                0,
                0,
                w,
                h,
                img.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            shown = rows != 0 && rows != -1;
        } else {
            let count = INPUT.with_borrow(|i| i.paths.len());
            let status = if count == 0 {
                "Arrastra archivos aquí para convertirlos".to_string()
            } else {
                format!("Archivos en la cola · {count}")
            };
            text(&status, rc, DT_CENTER);
            SetTextColor(dc, 0xa4a8a8);
            text(
                "Buscar en subcarpetas    Ctrl + Mayús + F",
                RECT {
                    top: px(65),
                    bottom: px(94),
                    ..rc
                },
                DT_CENTER,
            );
        }
        EndPaint(hwnd, &ps);
        if shown && IsWindowVisible(hwnd) != 0 && !PAINTED.replace(true) {
            GdiFlush();
            mark_timing("foto visible");
        }
    }
}

fn layout(panel: HWND) {
    let rc = client(panel);
    let scale = scale(panel);
    let w = (420. * scale) as i32;
    unsafe {
        MoveWindow(
            EDIT.get(),
            (rc.right - w) / 2,
            (96. * scale) as i32,
            w,
            (26. * scale) as i32,
            1,
        );
    }
}

fn search() {
    unsafe {
        SEARCHING.set(true);
        ShowWindow(EDIT.get(), SW_SHOW);
        SetFocus(EDIT.get());
        InvalidateRect(PANEL_HWND.get(), null_mut(), 0);
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        let panel = PANEL_HWND.get();
        if id == BROWSER {
            if panel.is_null() || msg == WM_NCDESTROY {
                RemoveWindowSubclass(hwnd, Some(procedure), id);
            } else if msg == WM_WINDOWPOSCHANGING && lp != 0 {
                // Wry eleva su HWND al crearlo. Conservar el panel encima hasta
                // que el primer frame HTML (incluida la foto) esté compuesto.
                let pos = &mut *(lp as *mut WINDOWPOS);
                pos.hwndInsertAfter = HWND_BOTTOM;
            }
        } else if !panel.is_null() {
            match msg {
                WM_PARENTNOTIFY if id == ROOT && wp as u16 == WM_CREATE as u16 => {
                    SetWindowSubclass(lp as HWND, Some(procedure), BROWSER, 0);
                }
                WM_SIZE if id == ROOT => {
                    let r = client(hwnd);
                    MoveWindow(panel, 0, 0, r.right, r.bottom, 1);
                }
                WM_SIZE if id == PANEL => layout(panel),
                WM_PAINT if id == PANEL => {
                    paint(hwnd);
                    return 0;
                }
                WM_ERASEBKGND if id == PANEL => return 1,
                PHOTO if id == PANEL => {
                    if !SEARCHING.get() {
                        ShowWindow(EDIT.get(), SW_HIDE);
                    }
                    InvalidateRect(panel, null_mut(), 0);
                    UpdateWindow(panel);
                    return 0;
                }
                WM_CTLCOLOREDIT if id == PANEL => {
                    let dc = wp as HDC;
                    SetTextColor(dc, 0xebeded);
                    SetBkColor(dc, 0x232020);
                    SetDCBrushColor(dc, 0x232020);
                    return GetStockObject(DC_BRUSH) as isize;
                }
                WM_LBUTTONDOWN if id == PANEL => {
                    search();
                    return 0;
                }
                WM_SETFOCUS if id == SEARCH => SEARCHING.set(true),
                WM_KEYDOWN
                    if wp == 0x46
                        && GetKeyState(VK_CONTROL as i32) < 0
                        && GetKeyState(VK_SHIFT as i32) < 0 =>
                {
                    search();
                    SendMessageW(EDIT.get(), EM_SETSEL, 0, -1);
                    return 0;
                }
                WM_CHAR if id != SEARCH && wp >= 32 => {
                    search();
                    SendMessageW(EDIT.get(), msg, wp, lp);
                    return 0;
                }
                WM_DROPFILES => {
                    let drop = wp as *mut _;
                    for i in 0..DragQueryFileW(drop, u32::MAX, null_mut(), 0) {
                        let len = DragQueryFileW(drop, i, null_mut(), 0);
                        let mut buf = vec![0; len as usize + 1];
                        let n = DragQueryFileW(drop, i, buf.as_mut_ptr(), len + 1);
                        if n > 0 {
                            INPUT.with_borrow_mut(|q| {
                                q.paths.push(String::from_utf16_lossy(&buf[..n as usize]))
                            });
                        }
                    }
                    DragFinish(drop);
                    InvalidateRect(panel, null_mut(), 0);
                    return 0;
                }
                _ => {}
            }
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

type Preview = std::thread::JoinHandle<Option<image::RgbaImage>>;

pub fn prepare(path: String) -> Preview {
    std::thread::spawn(move || decode(Path::new(&path)))
}

pub fn install(hwnd: HWND, preview: Option<Preview>) -> io::Result<()> {
    unsafe {
        let r = client(hwnd);
        let panel = CreateWindowExW(
            0,
            w!("STATIC"),
            null_mut(),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            r.right,
            r.bottom,
            hwnd,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if panel.is_null() {
            return Err(io::Error::last_os_error());
        }
        let edit = CreateWindowExW(
            0,
            w!("EDIT"),
            null_mut(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            0,
            0,
            0,
            0,
            panel,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if edit.is_null() {
            return Err(io::Error::last_os_error());
        }
        PANEL_HWND.set(panel);
        EDIT.set(edit);
        for (h, id) in [(hwnd, ROOT), (panel, PANEL), (edit, SEARCH)] {
            if SetWindowSubclass(h, Some(procedure), id, 0) == 0 {
                return Err(io::Error::last_os_error());
            }
            DragAcceptFiles(h, 1);
        }
        SendMessageW(
            edit,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            0,
        );
        layout(panel);
        ShowWindow(panel, SW_SHOWNA);
        SetForegroundWindow(hwnd);
        RedrawWindow(
            panel,
            null_mut(),
            null_mut(),
            RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN,
        );
        GdiFlush();
        mark_timing("entrada disponible");
        if let Some(preview) = preview {
            let data = PHOTO_DATA.with_borrow(Arc::clone);
            let target = panel as usize;
            let done = preview.is_finished();
            let deliver = move || {
                if let Ok(Some(img)) = preview.join() {
                    let _ = data.set(img);
                    if Arc::strong_count(&data) > 1 {
                        PostMessageW(target as HWND, PHOTO, 0, 0);
                    }
                }
            };
            if done {
                deliver();
            } else {
                std::thread::spawn(deliver);
            }
        }
    }
    Ok(())
}

pub fn finish(hwnd: HWND) -> EarlyInput {
    let panel = PANEL_HWND.replace(null_mut());
    let mut input = INPUT.take();
    if panel.is_null() {
        return input;
    }
    unsafe {
        let edit = EDIT.replace(null_mut());
        if SEARCHING.get() {
            let mut buf = vec![0; GetWindowTextLengthW(edit) as usize + 1];
            let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
            input.query = Some(String::from_utf16_lossy(&buf[..n as usize]));
            SendMessageW(
                edit,
                EM_GETSEL,
                &mut input.start as *mut u32 as usize,
                &mut input.end as *mut u32 as isize,
            );
        }
        DragAcceptFiles(hwnd, 0);
        RemoveWindowSubclass(hwnd, Some(procedure), ROOT);
        DestroyWindow(panel);
        PHOTO_DATA.take();
    }
    input.photo = PAINTED.get();
    input
}
