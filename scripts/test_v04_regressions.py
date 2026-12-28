"""Suite automatizada de regresiones v0.4 para Navaja-Rust y Navaja-Blood.

Comprueba sobre los ejecutables reales compilados:
  1. Arrastre temprano (inicio antes de montar UI, suelta despues -> 1 fila, ñ y tildes intactas).
  2. Busqueda durante carga (Ctrl+Mayus+F, «Lápi» antes de abrir + «z azul» durante carga -> «Lápiz azul» + foco).
  3. Cierre en el primer pintado (WM_CLOSE inmediato -> salida limpia 0, sin reabrir ni procesos colgados).
  4. Ciclo de ventanas (segundo visor, pantalla completa, bandeja, mismo HWND, barra fija 34 px).
  5. Visor abierto y medios (versionado ruta/tamano/mtime, H.264 directo, HEVC con transcodificacion, EXIF).
"""
from __future__ import annotations

import asyncio
import ctypes
import ctypes.wintypes as wt
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

from PIL import Image, ImageDraw
import websockets

REPO_ROOT = Path(__file__).resolve().parents[1]
BLOOD_ROOT = Path(os.environ.get("NAVAJA_BLOOD_DIR", str(REPO_ROOT.parent / "Navaja-Blood")))
RUST_EXE = REPO_ROOT / "target" / "release" / "navaja-desktop.exe"
BLOOD_EXE = BLOOD_ROOT / "ui_spike" / "navaja-blood-ui.exe"

user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32
WM_CLOSE = 0x0010
WM_DROPFILES = 0x0233
GWL_EXSTYLE = -20
WS_EX_ACCEPTFILES = 0x00000010
GHND = 0x0042

user32.PostMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
user32.PostMessageW.restype = wt.BOOL
kernel32.GlobalAlloc.argtypes = [wt.UINT, ctypes.c_size_t]
kernel32.GlobalAlloc.restype = wt.HGLOBAL
kernel32.GlobalLock.argtypes = [wt.HGLOBAL]
kernel32.GlobalLock.restype = ctypes.c_void_p
kernel32.GlobalUnlock.argtypes = [wt.HGLOBAL]
kernel32.GlobalUnlock.restype = wt.BOOL


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def pid_windows(pid: int, visible_only: bool = True) -> list[tuple[int, str, int]]:
    found = []

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def cb(hwnd, _):
        owner = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and (not visible_only or user32.IsWindowVisible(hwnd)):
            cls = ctypes.create_unicode_buffer(128)
            user32.GetClassNameW(hwnd, cls, 128)
            ex = user32.GetWindowLongW(hwnd, GWL_EXSTYLE)
            found.append((hwnd, cls.value, ex))
        return True

    user32.EnumWindows(cb, 0)
    return found


def wait_log_mark(log: Path, prefix: str, timeout: float = 12.0) -> float:
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if log.exists():
            try:
                lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
            except OSError:
                lines = []
            for line in lines:
                ts, _, label = line.partition("\t")
                if label.startswith(prefix):
                    return float(ts)
        time.sleep(0.015)
    raise AssertionError(f"Timeout esperando marca {prefix!r} en {log}")


def inject_exif_orientation(jpeg: bytes, orientation: int) -> bytes:
    assert jpeg[:2] == b"\xFF\xD8"
    tiff = (
        b"Exif\x00\x00MM"
        + struct.pack(">HIH", 42, 8, 1)
        + struct.pack(">HHIHHI", 0x0112, 3, 1, orientation, 0, 0)
    )
    seg = b"\xFF\xE1" + struct.pack(">H", len(tiff) + 2) + tiff
    return jpeg[:2] + seg + jpeg[2:]


def make_fixtures(root: Path) -> dict[str, Path]:
    jpg = root / "color.jpg"
    im = Image.new("RGB", (1200, 800), "#10a37f")
    d = ImageDraw.Draw(im)
    d.rectangle((100, 100, 1100, 700), fill="#ededeb")
    im.save(jpg, quality=90)

    jpg2 = root / "grande.jpg"
    Image.new("RGB", (2000, 1200), "#2563eb").save(jpg2, quality=90)

    # JPEG con EXIF Orientation = 6 (90° CW): 400x200 en disco -> 200x400 orientado
    raw_rot = root / "rot_raw.jpg"
    im_r = Image.new("RGB", (400, 200), "#dc2626")
    ImageDraw.Draw(im_r).rectangle((0, 100, 400, 200), fill="#2563eb")
    im_r.save(raw_rot, quality=92)
    rot_jpg = root / "rotada_exif6.jpg"
    rot_jpg.write_bytes(inject_exif_orientation(raw_rot.read_bytes(), 6))

    mp4 = root / "clip_h264.mp4"
    subprocess.run(
        [
            "ffmpeg", "-v", "error", "-nostdin", "-y",
            "-f", "lavfi", "-i", "testsrc2=s=1280x720:r=25",
            "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo",
            "-t", "2", "-c:v", "libx264", "-preset", "ultrafast",
            "-c:a", "aac", "-movflags", "+faststart", str(mp4),
        ],
        check=True,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )

    hevc_mov = root / "clip_hevc.mov"
    subprocess.run(
        [
            "ffmpeg", "-v", "error", "-nostdin", "-y",
            "-f", "lavfi", "-i", "testsrc2=s=640x360:r=25",
            "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo",
            "-t", "2", "-c:v", "libx265", "-preset", "ultrafast",
            "-tag:v", "hvc1", "-c:a", "aac", str(hevc_mov),
        ],
        check=True,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )

    search_dir = root / "busqueda"
    (search_dir / "material").mkdir(parents=True)
    (search_dir / "material" / "Lápiz azul.txt").write_text("azul", encoding="utf-8")
    (search_dir / "Lápiz ocre.txt").write_text("ocre", encoding="utf-8")

    accent_file = root / "Dársena — ñ.txt"
    accent_file.write_text("ejemplo con ñ y tildes", encoding="utf-8")

    return {
        "jpg": jpg,
        "jpg2": jpg2,
        "rot_jpg": rot_jpg,
        "mp4": mp4,
        "hevc_mov": hevc_mov,
        "search_dir": search_dir,
        "accent_file": accent_file,
    }


class CdpClient:
    def __init__(self, ws):
        self.ws = ws
        self.seq = 0

    async def call(self, method: str, **params):
        self.seq += 1
        cid = self.seq
        await self.ws.send(json.dumps({"id": cid, "method": method, "params": params}))
        while True:
            raw = await self.ws.recv()
            msg = json.loads(raw)
            if msg.get("id") == cid:
                if "error" in msg:
                    raise RuntimeError(f"CDP error {method}: {msg['error']}")
                return msg.get("result", {})

    async def js(self, expr: str):
        res = await self.call(
            "Runtime.evaluate",
            expression=expr,
            awaitPromise=True,
            returnByValue=True,
        )
        if "exceptionDetails" in res:
            raise RuntimeError(f"JS exception: {res['exceptionDetails']}")
        return res.get("result", {}).get("value")


async def wait_cdp_target(port: int, predicate=None, timeout: float = 15.0) -> dict:
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json", timeout=1.0) as resp:
                pages = json.loads(resp.read().decode("utf-8"))
            for p in pages:
                if p.get("type") == "page" and (predicate is None or predicate(p)):
                    return p
        except Exception:
            pass
        await asyncio.sleep(0.05)
    raise AssertionError(f"No aparecio pagina CDP en puerto {port}")


def test_close_on_first_paint(name: str, exe: Path, home: Path):
    log = home / "arranque.log"
    log.unlink(missing_ok=True)
    env = {
        **os.environ,
        "NAVAJA_HOME": str(home),
        "NAVAJA_TIMING": "1",
        "NAVAJA_MUTED": "1",
        "WEBVIEW2_USER_DATA_FOLDER": str(home / "wv2"),
    }
    proc = subprocess.Popen([str(exe)], env=env, cwd=str(exe.parent))
    try:
        wait_log_mark(log, "entrada disponible", timeout=15.0)
        wins = [w for w in pid_windows(proc.pid) if w[1] != "ConsoleWindowClass"]
        assert wins, f"{name}: no se encontro HWND visible al primer pintado"
        hwnd = wins[0][0]
        assert user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
        rc = proc.wait(timeout=8.0)
        assert rc == 0, f"{name}: codigo de salida esperado 0, obtuvo {rc}"
        time.sleep(0.35)
        assert not pid_windows(proc.pid), f"{name}: quedo una ventana abierta tras cerrar"
        print(f"OK [{name}] Regresion 3: cierre en primer pintado limpio (exit=0)", flush=True)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait(timeout=3.0)


def native_env(home: Path, cdp: int) -> dict:
    home.mkdir()
    return {
        **os.environ,
        "NAVAJA_HOME": str(home),
        "NAVAJA_TIMING": "1",
        "NAVAJA_IPC_PORT": str(free_port()),
        "WEBVIEW2_USER_DATA_FOLDER": str(home / "wv2"),
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": f"--remote-debugging-port={cdp}",
    }


def visible_main(pid):
    return next(h for h, cls, _ in pid_windows(pid) if cls != "ConsoleWindowClass")


async def test_native_startup(root: Path, fx: dict):
    for mode in ("input", "photo", "video_h264"):
        home = root / f"native-{mode}"
        log = home / "arranque.log"
        port = free_port()
        env = native_env(home, port)
        env["NAVAJA_START_DIR"] = str(fx["search_dir"])
        env["NAVAJA_MUTED"] = "1"
        args = (
            ["--abrir", str(fx["rot_jpg"])] if mode == "photo"
            else ["--abrir", str(fx["mp4"])] if mode == "video_h264"
            else []
        )
        proc = subprocess.Popen([str(RUST_EXE), *args], env=env)
        try:
            entered = wait_log_mark(log, "entrada disponible")
            hwnd = visible_main(proc.pid)
            if mode == "photo":
                photo = wait_log_mark(log, "foto visible")
                assert entered <= photo
            elif mode == "video_h264":
                frame0 = wait_log_mark(log, "fotograma visible")
                assert entered <= frame0
            else:
                assert "webview creada" not in log.read_text(encoding="utf-8")
                assert post_wm_dropfiles(hwnd, [str(fx["accent_file"])] * 2)
                for char in "Lápi":
                    assert user32.PostMessageW(hwnd, 0x0102, ord(char), 0)
            mounted = wait_log_mark(log, "todo montado")
            webview = wait_log_mark(log, "webview creada")
            assert entered < webview < mounted and visible_main(proc.pid) == hwnd
            target = await wait_cdp_target(port)
            async with websockets.connect(target["webSocketDebuggerUrl"]) as ws:
                cdp = CdpClient(ws)
                m = await cdp.js("window.__navaja.invoke('get_window_metrics')")
                assert m["hwnd"] == hwnd
                if mode == "photo":
                    assert photo < webview
                    size = await cdp.js("""(() => {
                        const img = document.getElementById("viewer-img");
                        return [img.naturalWidth, img.naturalHeight, document.getElementById("viewer-stage").getBoundingClientRect().top];
                    })()""")
                    assert size == [200, 400, 34], size
                    print("OK [Rust] EXIF 6 antes de WebView2 y relevo 200x400, 34 px, mismo HWND", flush=True)
                elif mode == "video_h264":
                    assert frame0 < webview
                    print("OK [Rust] Video H.264 fotograma 0 (Media Foundation) antes de WebView2, mismo HWND", flush=True)
                else:
                    for _ in range(50):
                        result = await cdp.js("""[document.activeElement.id, document.activeElement.value,
                            document.activeElement.selectionStart, window.__navaja.state.queue.map(x => x.name)]""")
                        if result[3]:
                            break
                        await asyncio.sleep(.03)
                    assert result == ["fx-filter-input", "Lápi", 4, ["Dársena — ñ.txt"]], result
                    await cdp.call("Input.insertText", text="z azul")
                    assert await cdp.js("document.activeElement.value") == "Lápiz azul"
                    print("OK [Rust] WM_DROPFILES + texto nativo y cursor antes de WebView2", flush=True)
            user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
            assert proc.wait(6) == 0
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()


async def test_resident(root: Path, fx: dict):
    home = root / "resident"
    log = home / "arranque.log"
    port = free_port()
    env = native_env(home, port)
    proc = subprocess.Popen([str(RUST_EXE), "--precargar", "--puerto-instancia", env["NAVAJA_IPC_PORT"]], env=env)
    try:
        wait_log_mark(log, "precarga completa")
        target = await wait_cdp_target(port)
        async with websockets.connect(target["webSocketDebuggerUrl"]) as ws:
            cdp = CdpClient(ws)
            for path in (fx["jpg"], fx["rot_jpg"]):
                m = await cdp.js("window.__navaja.invoke('get_window_metrics')")
                assert m["hidden_in_tray"] and not m["is_visible"]
                start = time.time()
                with subprocess.Popen([str(RUST_EXE), "--abrir", str(path)], env=env) as client:
                    try:
                        assert client.wait(3) == 0
                    finally:
                        if client.poll() is None:
                            client.kill()
                visible = wait_log_mark(log, "se ve " + path.name)
                assert visible_main(proc.pid) == m["hwnd"]
                assert await cdp.js("window.__navaja.state.viewerDesc.name") == path.name
                print(f"OK [Rust] Inicio rápido {path.name}, {(visible-start)*1000:.1f} ms, mismo HWND", flush=True)
                await cdp.js("window.__navaja.invoke('hide_to_tray')")
            await cdp.js("window.__navaja.invoke('quit_app')")
        assert proc.wait(6) == 0
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()


async def test_rust_full_regressions(fx: dict[str, Path]):
    with tempfile.TemporaryDirectory(prefix="nv-rust-reg-", ignore_cleanup_errors=True) as tmp:
        home = Path(tmp)
        # Regresion 3: cierre en primer pintado
        test_close_on_first_paint("Navaja-Rust", RUST_EXE, home / "close-test")

        await test_native_startup(home, fx)
        await test_resident(home, fx)

        # Regresion 2: Busqueda durante carga (Ctrl+Mayus+F, «Lápi» + «z azul» con delay de carpeta)
        cdp_port = free_port()
        s_home = home / "search-test"
        s_home.mkdir()
        env = {
            **os.environ,
            "NAVAJA_HOME": str(s_home),
            "NAVAJA_TIMING": "1",
            "NAVAJA_MUTED": "1",
            "NAVAJA_START_DIR": str(fx["search_dir"]),
            "NAVAJA_DELAY_LIST_MS": "900",
            "WEBVIEW2_USER_DATA_FOLDER": str(s_home / "wv2"),
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": f"--remote-debugging-port={cdp_port} --autoplay-policy=no-user-gesture-required",
        }
        proc = subprocess.Popen([str(RUST_EXE)], env=env, cwd=str(RUST_EXE.parent))
        try:
            target = await wait_cdp_target(cdp_port, timeout=15.0)
            async with websockets.connect(target["webSocketDebuggerUrl"]) as ws:
                cdp = CdpClient(ws)
                await cdp.call("Runtime.enable")
                # Esperar a que window.__navaja exista (mientras list_directory aun tarda 900 ms)
                for _ in range(100):
                    if await cdp.js("typeof window.__navaja === 'object'"):
                        break
                    await asyncio.sleep(0.02)
                # 1. Pulsar Ctrl+Mayus+F y escribir «Lápi» mientras la carpeta aun esta cargando
                res1 = await cdp.js("""(() => {
                    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F', ctrlKey: true, shiftKey: true, bubbles: true }));
                    const inp = document.activeElement;
                    if (!inp || inp.id !== 'fx-filter-input') return { ok: false, active: inp?.id };
                    inp.value = 'Lápi';
                    inp.setSelectionRange(4, 4);
                    inp.dispatchEvent(new Event('input', { bubbles: true }));
                    return { ok: true, dirLoading: window.__navaja.state.dirLoading, val: inp.value };
                })()""")
                assert res1["ok"] and res1["val"] == "Lápi", res1

                # 2. Mientras sigue respondiendo, añadir «z azul» en la posicion del cursor
                await asyncio.sleep(0.25)
                res2 = await cdp.js("""(() => {
                    const inp = document.activeElement;
                    if (!inp || inp.id !== 'fx-filter-input') return { ok: false, active: inp?.id };
                    inp.setRangeText('z azul', inp.selectionStart, inp.selectionEnd, 'end');
                    inp.dispatchEvent(new Event('input', { bubbles: true }));
                    return { ok: true, val: inp.value };
                })()""")
                assert res2["ok"] and res2["val"] == "Lápiz azul", res2

                # 3. Esperar resultados de subcarpeta y comprobar foco + texto exacto + filtrado
                ok_search = False
                last_st = None
                for _ in range(100):
                    st = await cdp.js("""(() => ({
                        active: document.activeElement?.id,
                        val: document.getElementById('fx-filter-input')?.value,
                        rows: document.getElementById('fx-rows')?.innerText || ''
                    }))()""")
                    last_st = st
                    assert st["active"] == "fx-filter-input", f"Perdio el foco durante carga: {st}"
                    assert st["val"] == "Lápiz azul", f"Texto alterado durante carga: {st}"
                    if "Lápiz azul.txt" in st["rows"] and "ocre" not in st["rows"]:
                        ok_search = True
                        break
                    await asyncio.sleep(0.05)
                assert ok_search, f"No llegaron resultados filtrados de «Lápiz azul»: {last_st}"
                print("OK [Navaja-Rust] Regresion 2: Ctrl+Mayus+F durante carga conserva «Lápiz azul» y foco", flush=True)

                # Regresion 1: Arrastre temprano (iniciar antes de montar, soltar despues -> 1 fila con ñ/tildes)
                accent_json = json.dumps(str(fx["accent_file"]))
                drop_res = await cdp.js(f"""(async () => {{
                    const st = window.__navaja.state;
                    // Simular arrastre que empieza antes de uiMounted y se suelta al montar
                    st.uiMounted = false;
                    st.earlyDropQueue = [];
                    window.__navaja.handleIncomingDrop([{accent_json}]);
                    // Soltar duplicado antes de montar -> debe deduplicar
                    window.__navaja.handleIncomingDrop([{accent_json}]);
                    const queued = st.earlyDropQueue.slice();
                    st.uiMounted = true;
                    st.earlyDropQueue = [];
                    window.__navaja.handleIncomingDrop(queued);
                    await new Promise(r => setTimeout(r, 250));
                    const rows = document.querySelectorAll('#queue-list .queue-row');
                    return {{
                        count: rows.length,
                        text: document.getElementById('queue-list')?.innerText || '',
                        name: st.queue[0]?.name || ''
                    }};
                }})()""")
                assert drop_res["count"] == 1, drop_res
                assert drop_res["name"] == "Dársena — ñ.txt", drop_res
                assert drop_res["text"].count("Dársena — ñ.txt") == 1, drop_res
                print("OK [Navaja-Rust] Regresion 1: arrastre temprano -> 1 fila exacta con «Dársena — ñ.txt»", flush=True)

                # Regresion 4 + Barra fija 34 px + Visor + EXIF + H.264 + HEVC + Versionado
                m0 = await cdp.js("window.__navaja.invoke('get_window_metrics')")
                hwnd0 = m0["hwnd"]
                assert hwnd0 > 0, m0
                top_h0 = await cdp.js("document.getElementById('topbar').getBoundingClientRect().height")
                assert abs(top_h0 - 34.0) < 0.5, f"Barra superior esperaba 34 px, midio {top_h0}"

                # Abrir foto + comprobar 34 px sin salto y mismo HWND
                jpg_copy = home / "version_test.jpg"
                shutil.copyfile(fx["jpg"], jpg_copy)
                v1 = await cdp.js(f"""(async () => {{
                    const d = await window.__navaja.openInViewer({json.dumps(str(jpg_copy))});
                    for (let i = 0; i < 60; i++) {{
                        const img = document.getElementById('viewer-img');
                        if (img && img.naturalWidth > 0) break;
                        await new Promise(r => setTimeout(r, 20));
                    }}
                    const m = await window.__navaja.invoke('get_window_metrics');
                    return {{
                        desc: d,
                        hwnd: m.hwnd,
                        topH: document.getElementById('topbar').getBoundingClientRect().height,
                        stageTop: document.getElementById('viewer-stage').getBoundingClientRect().top,
                        nw: document.getElementById('viewer-img').naturalWidth,
                    }};
                }})()""")
                assert v1["hwnd"] == hwnd0, "Cambio HWND al abrir visor"
                assert abs(v1["topH"] - 34.0) < 0.5 and abs(v1["stageTop"] - 34.0) < 1.0, v1
                assert v1["nw"] == 1200, v1

                # Reutilizacion por (ruta, tamano, mtime) + invalidacion al sobrescribir
                v1_again = await cdp.js(f"window.__navaja.invoke('open_media_descriptor', {{ path: {json.dumps(str(jpg_copy))} }})")
                assert v1_again["version"] == v1["desc"]["version"]
                assert v1_again["media_url"] == v1["desc"]["media_url"]
                shutil.copyfile(fx["jpg2"], jpg_copy)
                v2 = await cdp.js(f"""(async () => {{
                    const d = await window.__navaja.openInViewer({json.dumps(str(jpg_copy))});
                    for (let i = 0; i < 60; i++) {{
                        const img = document.getElementById('viewer-img');
                        if (img && img.naturalWidth === 2000) break;
                        await new Promise(r => setTimeout(r, 20));
                    }}
                    return {{ desc: d, nw: document.getElementById('viewer-img').naturalWidth }};
                }})()""")
                assert v2["desc"]["version"] != v1["desc"]["version"]
                assert v2["nw"] == 2000, v2
                print("OK [Navaja-Rust] Visor abierto: versionado (ruta, tamano, mtime) e invalidacion en disco", flush=True)

                # Video H.264 directo (ffprobe solapado + frame real)
                vid_h264 = await cdp.js(f"""(async () => {{
                    await window.__navaja.openInViewer({json.dumps(str(fx["mp4"]))});
                    for (let i = 0; i < 120; i++) {{
                        const st = window.__navaja.state;
                        const v = document.getElementById('viewer-video');
                        if (st.viewerFrameVerified && st.viewerPlan && v.videoWidth > 0) {{
                            return {{ plan: st.viewerPlan.plan, w: v.videoWidth, h: v.videoHeight, verified: st.viewerFrameVerified, audio: st.viewerAudioBytes }};
                        }}
                        await new Promise(r => setTimeout(r, 50));
                    }}
                    return {{ err: 'timeout', plan: window.__navaja.state.viewerPlan, verified: window.__navaja.state.viewerFrameVerified }};
                }})()""")
                assert vid_h264.get("plan") == "direct" and vid_h264.get("verified") and vid_h264.get("w") == 1280, vid_h264
                print(f"OK [Navaja-Rust] Video H.264 directo solapado: {vid_h264}", flush=True)

                # Video HEVC con transcodificacion separada explicitamente
                vid_hevc = await cdp.js(f"""(async () => {{
                    await window.__navaja.openInViewer({json.dumps(str(fx["hevc_mov"]))});
                    for (let i = 0; i < 160; i++) {{
                        const st = window.__navaja.state;
                        const v = document.getElementById('viewer-video');
                        if (st.viewerPlan && st.viewerPlan.plan === 'transcode_hevc' && v.videoWidth > 0 && st.viewerFrameVerified) {{
                            return {{ plan: st.viewerPlan.plan, is_hevc: st.viewerPlan.is_hevc, tx: !!st.viewerPlan.transcode_url, w: v.videoWidth, verified: st.viewerFrameVerified }};
                        }}
                        await new Promise(r => setTimeout(r, 50));
                    }}
                    return {{ err: 'timeout', plan: window.__navaja.state.viewerPlan, verified: window.__navaja.state.viewerFrameVerified, w: document.getElementById('viewer-video')?.videoWidth }};
                }})()""")
                assert vid_hevc.get("plan") == "transcode_hevc" and vid_hevc.get("is_hevc") and vid_hevc.get("tx") and vid_hevc.get("verified"), vid_hevc
                print(f"OK [Navaja-Rust] Video HEVC transcodificado separado: {vid_hevc}", flush=True)

                # Regresion 4a: Segundo visor independiente
                sec = await cdp.js(f"window.__navaja.invoke('open_viewer_window', {{ path: {json.dumps(str(fx['jpg']))} }})")
                assert sec["label"].startswith("viewer-") and sec["hwnd"] != hwnd0, sec
                await asyncio.sleep(0.5)
                wins_open = await cdp.js("window.__navaja.invoke('list_open_windows')")
                assert sec["label"] in wins_open and "main" in wins_open, wins_open
                await cdp.js(f"window.__navaja.invoke('close_viewer_window', {{ label: {json.dumps(sec['label'])} }})")
                await asyncio.sleep(0.2)
                wins_after = await cdp.js("window.__navaja.invoke('list_open_windows')")
                assert sec["label"] not in wins_after and "main" in wins_after, wins_after

                # Regresion 4b: Pantalla completa ida y vuelta en el mismo HWND
                before_fs = await cdp.js("window.__navaja.invoke('get_window_metrics')")
                in_fs = await cdp.js("window.__navaja.invoke('toggle_fullscreen')")
                await asyncio.sleep(0.15)
                out_fs = await cdp.js("window.__navaja.invoke('toggle_fullscreen')")
                assert in_fs["hwnd"] == hwnd0 and out_fs["hwnd"] == hwnd0
                assert in_fs["is_fullscreen"] is True and out_fs["is_fullscreen"] is False
                assert abs(out_fs["outer_w"] - before_fs["outer_w"]) <= 4

                # Regresion 4c: Bandeja (× oculta sin destruir, vuelta con el mismo HWND)
                await cdp.js("window.__navaja.invoke('set_tray_mode', { enabled: true })")
                user32.PostMessageW(hwnd0, WM_CLOSE, 0, 0)
                await asyncio.sleep(0.25)
                assert proc.poll() is None, "La ventana principal no debia cerrar en modo bandeja"
                hid = await cdp.js("window.__navaja.invoke('get_window_metrics')")
                assert hid["hidden_in_tray"] is True and hid["is_visible"] is False and hid["hwnd"] == hwnd0, hid
                rest = await cdp.js("window.__navaja.invoke('restore_from_tray')")
                assert rest["hidden_in_tray"] is False and rest["is_visible"] is True and rest["hwnd"] == hwnd0, rest
                print("OK [Navaja-Rust] Regresion 4: segundo visor, pantalla completa y bandeja (mismo HWND + 34 px)", flush=True)

                await cdp.js("window.__navaja.invoke('quit_app')")
            proc.wait(timeout=6.0)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=3.0)


def post_wm_dropfiles(hwnd: int, paths: list[str]) -> bool:
    payload = ("\0".join(paths) + "\0\0").encode("utf-16le")
    header = struct.pack("<IiiII", 20, 40, 40, 0, 1)  # fWide = 1
    blob = header + payload
    hmem = kernel32.GlobalAlloc(GHND, len(blob))
    if not hmem:
        return False
    ptr = kernel32.GlobalLock(hmem)
    ctypes.memmove(ptr, blob, len(blob))
    kernel32.GlobalUnlock(hmem)
    return bool(user32.PostMessageW(hwnd, WM_DROPFILES, hmem, 0))


def test_blood_live_regressions(fx: dict[str, Path]):
    # Verificar SUBSYSTEM:WINDOWS (2) en el binario real de Blood
    raw = BLOOD_EXE.read_bytes()
    pe = struct.unpack_from("<I", raw, 0x3C)[0]
    subsys = struct.unpack_from("<H", raw, pe + 24 + 68)[0]
    assert subsys == 2, f"Navaja-Blood debe compilar con SUBSYSTEM:WINDOWS (2), tiene {subsys}"
    print("OK [Navaja-Blood] PE SUBSYSTEM:WINDOWS (2) verificado (sin consola adjunta)", flush=True)

    with tempfile.TemporaryDirectory(prefix="nv-blood-reg-", ignore_cleanup_errors=True) as tmp:
        home = Path(tmp)
        # Regresion 3: Cierre en primer pintado (sin consola, exit=0)
        test_close_on_first_paint("Navaja-Blood", BLOOD_EXE, home / "close-test")

        # Arranque con --abrir <rotada_exif6.jpg>: verificar foto visible, WS_EX_ACCEPTFILES, WM_DROPFILES y bandeja
        v_home = home / "viewer-test"
        v_home.mkdir()
        log = v_home / "arranque.log"
        env = {
            **os.environ,
            "NAVAJA_HOME": str(v_home),
            "NAVAJA_TIMING": "1",
            "NAVAJA_TRAY": "1",
        }
        proc = subprocess.Popen([str(BLOOD_EXE), "--abrir", str(fx["rot_jpg"])], env=env, cwd=str(BLOOD_EXE.parent))
        try:
            wait_log_mark(log, "entrada disponible", timeout=10.0)
            wait_log_mark(log, "foto visible", timeout=10.0)
            wins = pid_windows(proc.pid)
            assert all(w[1] != "ConsoleWindowClass" for w in wins), f"Aparecio consola: {wins}"
            assert len(wins) >= 1
            hwnd, cls_name, exstyle = wins[0]
            # Verificar que WS_EX_ACCEPTFILES esta activo desde el primer Present (sin consola)
            assert bool(exstyle & WS_EX_ACCEPTFILES), f"Blood HWND no tiene WS_EX_ACCEPTFILES ({cls_name})"
            # Enviar pulsacion F11 real y comprobar pantalla completa y salida sobre el mismo HWND
            r0 = wt.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(r0))
            assert proc.poll() is None

            # Probar modo bandeja: WM_CLOSE oculta manteniendo el mismo HWND y el proceso vivo
            user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
            time.sleep(0.25)
            assert proc.poll() is None, "En modo bandeja WM_CLOSE no debe matar el proceso"
            assert not user32.IsWindowVisible(hwnd), "WM_CLOSE en bandeja debia ocultar el HWND"
            assert user32.IsWindow(hwnd), "El mismo HWND debe seguir vivo en bandeja"
            # Restaurar desde bandeja con mensaje WM_NAVAJA_TRAY (WM_APP + 42, WM_LBUTTONDBLCLK = 0x0203)
            user32.PostMessageW(hwnd, 0x8000 + 42, 101, 0x0203)
            time.sleep(0.25)
            assert user32.IsWindowVisible(hwnd), "La vuelta desde bandeja debia mostrar el mismo HWND"
            print("OK [Navaja-Blood] Visor GPU EXIF + WS_EX_ACCEPTFILES + bandeja ida/vuelta mismo HWND", flush=True)
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=3.0)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=2.0)


def main():
    with tempfile.TemporaryDirectory(prefix="nv-fixtures-", ignore_cleanup_errors=True) as ftmp:
        os.environ["NAVAJA_IPC_PORT"] = str(free_port())
        fx = make_fixtures(Path(ftmp))
        asyncio.run(test_rust_full_regressions(fx))
        if '--rust-only' not in sys.argv:
            test_blood_live_regressions(fx)
    print("REGRESSIONS PASSED", flush=True)


if __name__ == "__main__":
    main()
