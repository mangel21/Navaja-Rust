//! El único proceso que abre un servidor es el lanzado con --precargar.
use crate::{AppState, mark_timing};
use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::RandomState,
    env, fs,
    hash::{BuildHasher, Hasher},
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Mutex, OnceLock, atomic::Ordering},
    time::Duration,
};
use tauri::{Emitter, Manager};

const DEFAULT_PORT: u16 = 47629;
const LIMIT: u64 = 256 * 1024;

#[cfg(windows)]
static RESIDENT_MUTEX: OnceLock<usize> = OnceLock::new();

#[cfg(windows)]
fn mutex_name_wide(port: u16) -> Vec<u16> {
    format!("Local\\NavajaRustResident-{port}\0")
        .encode_utf16()
        .collect()
}

#[cfg(windows)]
unsafe extern "system" {
    fn CreateMutexW(
        attrs: *const std::ffi::c_void,
        initial_owner: i32,
        name: *const u16,
    ) -> *mut std::ffi::c_void;
    fn OpenMutexW(
        desired_access: u32,
        inherit_handle: i32,
        name: *const u16,
    ) -> *mut std::ffi::c_void;
}

/// Comprueba en <0,05 ms si existe una instancia residente viva en este puerto,
/// evitando esperar 15-30 ms en `TcpStream::connect_timeout` en arranques fríos.
pub fn has_resident(port: u16) -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        const SYNCHRONIZE: u32 = 0x0010_0000;
        let name = mutex_name_wide(port);
        let h = OpenMutexW(SYNCHRONIZE, 0, name.as_ptr());
        if h.is_null() {
            return false;
        }
        CloseHandle(h);
        true
    }
    #[cfg(not(windows))]
    {
        let _ = port;
        true
    }
}

fn hold_resident_mutex(port: u16) {
    #[cfg(windows)]
    {
        let _ = RESIDENT_MUTEX.get_or_init(|| unsafe {
            let name = mutex_name_wide(port);
            CreateMutexW(std::ptr::null(), 0, name.as_ptr()) as usize
        });
    }
    #[cfg(not(windows))]
    let _ = port;
}

fn generate_token() -> String {
    let a = RandomState::new().build_hasher().finish();
    let b = RandomState::new().build_hasher().finish();
    format!("{a:016x}{b:016x}")
}

fn token_path(port: u16) -> PathBuf {
    if let Some(home) = env::var_os("NAVAJA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join(format!("ipc-{port}.token"));
    }
    if let Some(local) = env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return PathBuf::from(local)
            .join("Navaja")
            .join(format!("ipc-{port}.token"));
    }
    env::temp_dir().join(format!("navaja-ipc-{port}.token"))
}

fn write_token(port: u16, token: &str) {
    let p = token_path(port);
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&p, token);
}

fn read_token(port: u16) -> Option<String> {
    fs::read_to_string(token_path(port))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| s.len() >= 16)
}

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
    let mut args = env::args_os().skip(1);
    let mut cli_port = None;
    while let Some(arg) = args.next() {
        if arg == "--puerto-instancia" {
            cli_port = args.next().and_then(|v| v.to_str().map(str::to_owned));
            break;
        }
    }
    let port = cli_port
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

fn forward_with_token(
    addr: SocketAddr,
    request: &Request,
    expected_token: Option<&str>,
) -> io::Result<()> {
    let mut peer = stream(TcpStream::connect_timeout(
        &addr,
        Duration::from_millis(150),
    )?)?;
    // Verificar servicio y secreto por usuario para no entregar rutas a procesos ajenos.
    let mut banner = String::new();
    peer.by_ref().take(128).read_line(&mut banner)?;
    let rest = banner
        .trim()
        .strip_prefix("Navaja-Rust/2 ")
        .ok_or_else(|| io::Error::other("Servicio desconocido"))?;
    let mut parts = rest.split_whitespace();
    let pid = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&id| id > 0 && id < u32::MAX)
        .ok_or_else(|| io::Error::other("PID no válido"))?;
    let remote_token = parts
        .next()
        .ok_or_else(|| io::Error::other("Falta token"))?;
    if let Some(expected) = expected_token
        && remote_token != expected
    {
        return Err(io::Error::other("Token de sesión no coincide"));
    }
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pid);
    }
    writeln!(
        peer.get_mut(),
        "{}\t{}",
        remote_token,
        serde_json::to_string(request)?
    )?;
    let mut ack = [0; 3];
    peer.read_exact(&mut ack)?;
    if &ack != b"OK\n" {
        return Err(io::Error::other("Entrega rechazada"));
    }
    Ok(())
}

pub fn forward(addr: SocketAddr, request: &Request) -> io::Result<()> {
    if !has_resident(addr.port()) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Sin instancia residente",
        ));
    }
    let token = read_token(addr.port())
        .ok_or_else(|| io::Error::new(io::ErrorKind::PermissionDenied, "Token ausente"))?;
    forward_with_token(addr, request, Some(&token))
}

fn receive(
    socket: TcpStream,
    token: &str,
    deliver: impl FnOnce(Request) -> io::Result<()>,
) -> io::Result<()> {
    let mut peer = stream(socket)?;
    writeln!(
        peer.get_mut(),
        "Navaja-Rust/2 {} {token}",
        std::process::id()
    )?;
    let mut line = String::new();
    peer.by_ref().take(LIMIT).read_line(&mut line)?;
    if !line.ends_with('\n') {
        return Err(io::Error::other("Mensaje incompleto"));
    }
    let (client_token, payload) = line
        .trim_end_matches(&['\r', '\n'][..])
        .split_once('\t')
        .ok_or_else(|| io::Error::other("Formato de entrega no válido"))?;
    if client_token != token {
        return Err(io::Error::other("Token rechazado"));
    }
    let req: Request = serde_json::from_str(payload)?;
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
    let port = listener
        .local_addr()
        .map(|a| a.port())
        .unwrap_or(DEFAULT_PORT);
    let token = generate_token();
    write_token(port, &token);
    hold_resident_mutex(port);
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let _ = receive(socket, &token, |request| {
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
        let token = generate_token();
        let srv_token = token.clone();
        let server = std::thread::spawn(move || {
            receive(listener.accept().unwrap().0, &srv_token, |msg| {
                assert!(msg.open);
                assert_eq!(msg.paths, expected);
                Ok(())
            })
            .unwrap()
        });
        forward_with_token(addr, &req, Some(&token)).unwrap();
        server.join().unwrap();
    }
}
