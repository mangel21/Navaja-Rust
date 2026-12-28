//! El único proceso que abre un servidor es el lanzado con --precargar.
use crate::{AppState, mark_timing};
use serde::{Deserialize, Serialize};
use std::{
    env,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{Mutex, atomic::Ordering},
    time::Duration,
};
use tauri::{Emitter, Manager};

const DEFAULT_PORT: u16 = 47629;
const LIMIT: u64 = 256 * 1024;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Request {
    paths: Vec<String>,
    open: bool,
}

impl Request {
    pub fn new(path: Option<&str>) -> Self {
        Self {
            paths: path
                .into_iter()
                .map(|p| {
                    std::path::absolute(p)
                        .unwrap_or_else(|_| p.into())
                        .to_string_lossy()
                        .into_owned()
                })
                .collect(),
            open: path.is_some(),
        }
    }
}

pub fn address() -> io::Result<SocketAddr> {
    let port = env::args()
        .skip_while(|a| a != "--puerto-instancia")
        .nth(1)
        .or_else(|| env::var("NAVAJA_IPC_PORT").ok())
        .or_else(|| env::var("NAVAJA_PORT").ok())
        .map_or(Some(DEFAULT_PORT), |s| s.parse().ok())
        .filter(|&p| p != 0 && p != 47613)
        .ok_or_else(|| io::Error::other("Puerto de instancia no válido o reservado"))?;
    Ok((Ipv4Addr::LOCALHOST, port).into())
}

fn stream(socket: TcpStream) -> io::Result<BufReader<TcpStream>> {
    let timeout = Some(Duration::from_millis(300));
    socket.set_read_timeout(timeout)?;
    socket.set_write_timeout(timeout)?;
    socket.set_nodelay(true)?;
    Ok(BufReader::new(socket))
}

pub fn forward(addr: SocketAddr, request: &Request) -> io::Result<()> {
    let mut peer = stream(TcpStream::connect_timeout(
        &addr,
        Duration::from_millis(15),
    )?)?;
    // No transmitir rutas a otros servicios que puedan ocupar el puerto.
    let mut banner = String::new();
    peer.by_ref().take(64).read_line(&mut banner)?;
    let pid = banner
        .trim()
        .strip_prefix("Navaja-Rust/1 ")
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&id| id > 0 && id < u32::MAX)
        .ok_or_else(|| io::Error::other("Servicio desconocido"))?;
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pid);
    }
    writeln!(peer.get_mut(), "{}", serde_json::to_string(request)?)?;
    let mut ack = [0; 3];
    peer.read_exact(&mut ack)?;
    if &ack != b"OK\n" {
        return Err(io::Error::other("Entrega rechazada"));
    }
    Ok(())
}

fn receive(socket: TcpStream, deliver: impl FnOnce(Request) -> io::Result<()>) -> io::Result<()> {
    let mut peer = stream(socket)?;
    writeln!(peer.get_mut(), "Navaja-Rust/1 {}", std::process::id())?;
    let mut line = String::new();
    peer.by_ref().take(LIMIT).read_line(&mut line)?;
    if !line.ends_with('\n') {
        return Err(io::Error::other("Mensaje incompleto"));
    }
    let req: Request = serde_json::from_str(&line)?;
    if req
        .paths
        .iter()
        .any(|p| !std::path::Path::new(p).is_absolute() || p.contains('\0'))
    {
        return Err(io::Error::other("Se requieren rutas absolutas"));
    }
    deliver(req)?;
    peer.get_mut().write_all(b"OK\n")
}

// Some hasta que JS haya instalado el listener. La transición y el vaciado
// son atómicos incluso si se abre un archivo durante la propia precarga.
#[derive(Default)]
pub struct Inbox(pub Mutex<Option<Vec<Request>>>);

pub fn serve(listener: TcpListener, app: tauri::AppHandle) {
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let _ = receive(socket, |request| {
                let inbox = app.state::<Inbox>();
                let mut queue = inbox.0.lock().unwrap();
                if let Some(q) = queue.as_mut() {
                    q.push(request);
                } else {
                    drop(queue);
                    let handle = app.clone();
                    app.run_on_main_thread(move || show(&handle, Some(request)))
                        .map_err(io::Error::other)?;
                }
                Ok(())
            });
        }
    });
}

// Al reactivar con SW_SHOWNOACTIVATE, Tao puede seguir considerando
// oculta la ventana. Comprobar el estado real al volver a la bandeja.
pub fn hide(win: &tauri::Window) -> tauri::Result<()> {
    win.hide()?;
    #[cfg(windows)]
    if win.is_visible()? {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            ShowWindow(win.hwnd()?.0.cast(), SW_HIDE);
        }
    }
    Ok(())
}

pub fn show(app: &tauri::AppHandle, request: Option<Request>) {
    if let Some(win) = app.get_window("main") {
        app.state::<AppState>()
            .hidden_in_tray
            .store(false, Ordering::Release);
        #[cfg(windows)]
        if let Ok(hwnd) = win.hwnd() {
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::*;
                ShowWindow(hwnd.0.cast(), SW_SHOWNOACTIVATE);
                SetForegroundWindow(hwnd.0.cast());
            }
        }
        #[cfg(not(windows))]
        let _ = win.show();
        if win.is_minimized().unwrap_or(false) {
            let _ = win.unminimize();
        }
        let _ = win.set_focus();
        if let Some(req) = request {
            let _ = win.emit_to("main", "navaja-instance", req);
        }
        mark_timing("vuelta desde bandeja");
    }
}

#[tauri::command]
pub fn resident_ready(app: tauri::AppHandle, window: tauri::Window) {
    if window.label() != "main" {
        return;
    }
    let requests = app
        .state::<Inbox>()
        .0
        .lock()
        .unwrap()
        .take()
        .unwrap_or_default();
    mark_timing("residente lista");
    for req in requests {
        show(&app, Some(req));
    }
}

pub fn tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let menu = tauri::menu::MenuBuilder::new(app)
        .text("show", "Abrir Navaja")
        .text("quit", "Salir")
        .build()?;
    let mut builder = TrayIconBuilder::new()
        .tooltip("Navaja")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show(app, None),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|icon, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                show(icon.app_handle(), None);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loopback_confirms_unicode_delivery() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let req = Request::new(Some("Dársena — ñ.txt"));
        let expected = req.paths.clone();
        let server = std::thread::spawn(move || {
            receive(listener.accept().unwrap().0, |msg| {
                assert!(msg.open);
                assert_eq!(msg.paths, expected);
                Ok(())
            })
            .unwrap()
        });
        forward(addr, &req).unwrap();
        server.join().unwrap();
    }
}
