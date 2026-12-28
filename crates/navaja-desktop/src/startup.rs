//! Panel temporal del HWND principal con:
//! - Presentacion sin bloqueo DWM (`DWMWA_CLOAK` -> pintar -> descloackear)
//! - Foto EXIF decodificada en paralelo antes de WebView2 (`StretchDIBits`)
//! - Fotograma 0 de video en paralelo via Windows Media Foundation (`IMFSourceReader`
//!   con `MF_LOW_LATENCY`, cero subprocesos para H.264) y fallback automatico a `ffmpeg` BMP
//!   para HEVC/MKV/WebM.
use crate::{EarlyInput, mark_timing};
use std::{
    cell::{Cell, RefCell},
    io,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    ptr::null_mut,
    sync::{Arc, OnceLock},
};
use windows::{
    Win32::{
        Foundation::HWND as WinHwnd,
        Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute},
        Media::MediaFoundation::{
            IMFAttributes, IMFMediaType, IMFSourceReader, MF_LOW_LATENCY, MF_MT_DEFAULT_STRIDE,
            MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_MT_VIDEO_ROTATION,
            MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
            MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED, MF_SOURCE_READERF_ENDOFSTREAM, MF_VERSION,
            MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video,
            MFSTARTUP_NOSOCKET, MFShutdown, MFStartup, MFVideoFormat_HEVC, MFVideoFormat_HEVC_ES,
            MFVideoFormat_RGB32,
        },
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
    },
    core::HSTRING,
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
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct PreviewMedia {
    image: image::RgbaImage,
    is_video: bool,
}

// Solo el hilo de la ventana toca estos controles. Nunca se pasan referencias
// a Rust en mensajes que también podría enviar otro proceso.
thread_local! {
    static PANEL_HWND: Cell<HWND> = const { Cell::new(null_mut()) };
    static EDIT: Cell<HWND> = const { Cell::new(null_mut()) };
    static INPUT: RefCell<EarlyInput> = RefCell::new(EarlyInput::default());
    static PHOTO_DATA: RefCell<Arc<OnceLock<PreviewMedia>>> = RefCell::new(Arc::default());
    static PAINTED: Cell<bool> = const { Cell::new(false) };
    static PAINTED_VIDEO: Cell<bool> = const { Cell::new(false) };
    static CLOAKED: Cell<bool> = const { Cell::new(false) };
    static SEARCHING: Cell<bool> = const { Cell::new(false) };
}

fn rgba_to_bgra_premul(mut image: image::RgbaImage) -> image::RgbaImage {
    if image.width() > 1920 || image.height() > 1080 {
        let scale = (1920.0 / image.width() as f64).min(1080.0 / image.height() as f64);
        let nw = ((image.width() as f64 * scale).round() as u32).max(1);
        let nh = ((image.height() as f64 * scale).round() as u32).max(1);
        image = image::imageops::resize(&image, nw, nh, image::imageops::FilterType::Triangle);
    }
    for px in image.pixels_mut() {
        let [r, g, b, a] = px.0;
        if a == 255 {
            px.0 = [b, g, r, 255];
        } else {
            let mix =
                |v: u8, bg: u16| ((v as u16 * a as u16 + bg * (255 - a as u16) + 127) / 255) as u8;
            px.0 = [mix(b, 12), mix(g, 11), mix(r, 11), 255];
        }
    }
    image
}

fn apply_rotation(img: image::RgbaImage, degrees: u32) -> image::RgbaImage {
    match degrees % 360 {
        90 => image::imageops::rotate90(&img),
        180 => image::imageops::rotate180(&img),
        270 => image::imageops::rotate270(&img),
        _ => img,
    }
}

fn decode_video_frame0_mf(path: &Path) -> Option<image::RgbaImage> {
    unsafe {
        let co_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        if MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).is_err() {
            if co_ok {
                CoUninitialize();
            }
            return None;
        }
        let result = (|| -> Option<image::RgbaImage> {
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 2).ok()?;
            let attrs = attrs?;
            // MF_LOW_LATENCY=1 sin HARDWARE_TRANSFORMS acelera ~85 ms en 1080p y ~170 ms en 4K
            // al decodificar un unico fotograma 0 y reduce el tiempo de cierre MFShutdown.
            let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
            let _ = attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);

            let hpath = HSTRING::from(path);
            let reader: IMFSourceReader = MFCreateSourceReaderFromURL(&hpath, &attrs).ok()?;

            let mut rotation = 0u32;
            let mut is_hevc = false;
            if let Ok(native_mt) =
                reader.GetNativeMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0)
            {
                if let Ok(rot) = native_mt.GetUINT32(&MF_MT_VIDEO_ROTATION) {
                    rotation = rot;
                }
                if let Ok(subtype) = native_mt.GetGUID(&MF_MT_SUBTYPE) {
                    is_hevc = subtype == MFVideoFormat_HEVC || subtype == MFVideoFormat_HEVC_ES;
                }
            }

            let mt: IMFMediaType = MFCreateMediaType().ok()?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).ok()?;
            if reader
                .SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &mt)
                .is_err()
            {
                // Si el subtipo nativo es HEVC y SetCurrentMediaType(RGB32) falla (sin extensión
                // HEVC de Microsoft), salir al instante sin iterar ReadSample para pasar a ffmpeg.
                let _ = is_hevc;
                return None;
            }

            let read_media_dims = |r: &IMFSourceReader| -> Option<(u32, u32, bool, usize, u32)> {
                let cur = r
                    .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
                    .ok()?;
                let packed = cur.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
                let w = (packed >> 32) as u32;
                let h = (packed & 0xFFFF_FFFF) as u32;
                if w == 0 || h == 0 || (w as u64 * h as u64) > 24_000_000 {
                    return None;
                }
                let default_stride = cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(w * 4) as i32;
                let bottom_up = default_stride < 0;
                let abs_stride = default_stride.unsigned_abs().max(w * 4) as usize;
                let rot = cur.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0);
                Some((w, h, bottom_up, abs_stride, rot))
            };

            let (vis_w, vis_h, mut bottom_up, mut abs_stride, cur_rot) = read_media_dims(&reader)?;
            if rotation == 0 && cur_rot != 0 {
                rotation = cur_rot;
            }
            let (mut buf_w, mut buf_h) = (vis_w, vis_h);

            for _ in 0..10 {
                let mut flags = 0u32;
                let mut sample = None;
                reader
                    .ReadSample(
                        MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                        0,
                        None,
                        Some(&mut flags),
                        None,
                        Some(&mut sample),
                    )
                    .ok()?;
                if (flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32) != 0
                    && let Some((nw, nh, nbu, nas, nrot)) = read_media_dims(&reader)
                {
                    buf_w = nw;
                    buf_h = nh;
                    bottom_up = nbu;
                    abs_stride = nas;
                    if rotation == 0 && nrot != 0 {
                        rotation = nrot;
                    }
                }
                if (flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                    break;
                }
                let Some(sample) = sample else { continue };
                let buf = sample.ConvertToContiguousBuffer().ok()?;
                let mut ptr = null_mut();
                let mut cur_len = 0u32;
                buf.Lock(&mut ptr, None, Some(&mut cur_len)).ok()?;
                let bytes = std::slice::from_raw_parts(ptr, cur_len as usize);
                let out_w = vis_w.min(buf_w);
                let out_h = vis_h.min(buf_h);
                let row_bytes = (out_w as usize) * 4;
                let needed = abs_stride * (buf_h as usize - 1) + row_bytes;
                let mut out = if out_w > 0 && out_h > 0 && bytes.len() >= needed {
                    let mut bgra = vec![0u8; row_bytes * (out_h as usize)];
                    for y in 0..(out_h as usize) {
                        let sy = if bottom_up {
                            (buf_h as usize) - 1 - y
                        } else {
                            y
                        };
                        let src = &bytes[sy * abs_stride..sy * abs_stride + row_bytes];
                        let dst = &mut bgra[y * row_bytes..(y + 1) * row_bytes];
                        dst.copy_from_slice(src);
                    }
                    Some(bgra)
                } else {
                    None
                };
                let _ = buf.Unlock();
                if let Some(bgra) = out.take() {
                    let non_blank = bgra
                        .chunks_exact(4)
                        .step_by(64)
                        .any(|p| p[0] > 18 || p[1] > 18 || p[2] > 18);
                    if non_blank {
                        let img = image::RgbaImage::from_raw(out_w, out_h, bgra)?;
                        return Some(apply_rotation(img, rotation));
                    }
                }
            }
            None
        })();
        let _ = MFShutdown();
        if co_ok {
            CoUninitialize();
        }
        result
    }
}

fn decode_video_frame0_ffmpeg(path: &Path) -> Option<image::RgbaImage> {
    let out = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-probesize",
            "131072",
            "-analyzeduration",
            "100000",
            "-i",
        ])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale='min(960,iw)':'min(540,ih)':force_original_aspect_ratio=decrease:flags=fast_bilinear",
            "-f",
            "image2pipe",
            "-vcodec",
            "bmp",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.len() < 54 {
        return None;
    }
    let dyn_img = image::load_from_memory_with_format(&out.stdout, image::ImageFormat::Bmp).ok()?;
    Some(rgba_to_bgra_premul(dyn_img.into_rgba8()))
}

fn decode(path: &Path) -> Option<PreviewMedia> {
    if navaja_fs::is_cloud_only(path) {
        return None;
    }
    let ext = navaja_core::ext_of(path);
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "bmp" => {
            let file = std::fs::File::open(path).ok()?;
            let img = navaja_image::decode_oriented(io::BufReader::new(file))
                .ok()?
                .into_rgba8();
            Some(PreviewMedia {
                image: rgba_to_bgra_premul(img),
                is_video: false,
            })
        }
        "mp4" | "mov" | "mkv" | "webm" | "m4v" | "avi" | "wmv" | "ts" => {
            let img = decode_video_frame0_mf(path).or_else(|| decode_video_frame0_ffmpeg(path))?;
            Some(PreviewMedia {
                image: img,
                is_video: true,
            })
        }
        _ => None,
    }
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

fn set_cloaked(hwnd: HWND, cloaked: bool) {
    let val: u32 = if cloaked { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            WinHwnd(hwnd.cast()),
            DWMWA_CLOAK,
            (&raw const val).cast(),
            size_of::<u32>() as u32,
        );
    }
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
        let media = PHOTO_DATA.with_borrow(Arc::clone);
        let mut shown_video = false;
        let mut shown = false;
        if let Some(pm) = media
            .get()
            .filter(|_| !SEARCHING.get() && bottom > top && rc.right > 0)
        {
            let img = &pm.image;
            shown_video = pm.is_video;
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
        if shown && IsWindowVisible(hwnd) != 0 {
            PAINTED_VIDEO.set(shown_video);
            if CLOAKED.get() {
                PAINTED.set(true);
            } else if !PAINTED.replace(true) {
                GdiFlush();
                mark_timing(if shown_video {
                    "fotograma visible"
                } else {
                    "foto visible"
                });
            }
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
                // que el primer frame HTML (incluida la foto/video) esté compuesto.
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

type Preview = std::thread::JoinHandle<Option<PreviewMedia>>;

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
        // Si la foto o fotograma 0 ya terminó de decodificarse durante WindowBuilder,
        // cargarlo antes del primer RedrawWindow para pintarlo directamente en el fotograma 1.
        let mut pending_preview = preview;
        if let Some(p) = pending_preview.take() {
            if p.is_finished() {
                if let Ok(Some(img)) = p.join() {
                    let data = PHOTO_DATA.with_borrow(Arc::clone);
                    let _ = data.set(img);
                }
            } else {
                pending_preview = Some(p);
            }
        }
        // Pintar con DWMWA_CLOAK antes de desvelar el HWND para evitar parpadeo y bloqueo DWM.
        CLOAKED.set(true);
        set_cloaked(hwnd, true);
        ShowWindow(panel, SW_SHOWNA);
        ShowWindow(hwnd, SW_SHOWNA);
        RedrawWindow(
            panel,
            null_mut(),
            null_mut(),
            RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN,
        );
        GdiFlush();
        set_cloaked(hwnd, false);
        CLOAKED.set(false);
        SetForegroundWindow(hwnd);
        mark_timing("entrada disponible");
        if PAINTED.get() {
            mark_timing(if PAINTED_VIDEO.get() {
                "fotograma visible"
            } else {
                "foto visible"
            });
        }
        if let Some(preview) = pending_preview {
            let data = PHOTO_DATA.with_borrow(Arc::clone);
            let target = panel as usize;
            std::thread::spawn(move || {
                if let Ok(Some(img)) = preview.join() {
                    let _ = data.set(img);
                    if Arc::strong_count(&data) > 1 {
                        PostMessageW(target as HWND, PHOTO, 0, 0);
                    }
                }
            });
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
