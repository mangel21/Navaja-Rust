"""Mide los 4 hitos reales de arranque grafico (mediana y picos/maximos) en Navaja-Rust v0.4 y Navaja-Blood v0.4.

Hitos medidos desde t0 (creacion del proceso):
  1. Creacion del proceso (`proceso`)
  2. Primer control que acepta acciones y las conserva (`entrada disponible`)
  3. Primera imagen o fotograma real pintado (`foto visible` / `se ve <archivo>`)
  4. Todas las herramientas listas (`todo montado`)

Metodologia:
  - Perfil nuevo por separado (vuelta 0).
  - Alternancia estricta A/B y B/A en perfiles independientes, procesos cerrados, sin precarga.
  - Tambien mide lanzamiento real via ShellExecuteW (sin CREATE_NO_WINDOW) y mapa 10k.
"""
from __future__ import annotations

import argparse
import ctypes
import ctypes.wintypes as wt
import json
import os
import statistics
import socket
import subprocess
import tempfile
import time
from pathlib import Path
from PIL import Image, ImageDraw

RUST_EXE = Path(r"C:\Users\migue\OneDrive\Escritorio\Navaja-Rust\target\release\navaja-desktop.exe")
BLOOD_EXE = Path(r"C:\Users\migue\OneDrive\Escritorio\Navaja-Blood\ui_spike\navaja-blood-ui.exe")
RUST_CLI = Path(r"C:\Users\migue\OneDrive\Escritorio\Navaja-Rust\target\release\navaja.exe")
BLOOD_CLI = Path(r"C:\Users\migue\OneDrive\Escritorio\Navaja-Blood\navaja-blood.exe")

user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32
shell32 = ctypes.windll.shell32
WM_CLOSE = 0x0010
SEE_MASK_NOCLOSEPROCESS = 0x00000040
SW_SHOWNORMAL = 1


class SHELLEXECUTEINFOW(ctypes.Structure):
    _fields_ = [
        ("cbSize", wt.DWORD),
        ("fMask", ctypes.c_ulong),
        ("hwnd", wt.HWND),
        ("lpVerb", wt.LPCWSTR),
        ("lpFile", wt.LPCWSTR),
        ("lpParameters", wt.LPCWSTR),
        ("lpDirectory", wt.LPCWSTR),
        ("nShow", ctypes.c_int),
        ("hInstApp", wt.HINSTANCE),
        ("lpIDList", ctypes.c_void_p),
        ("lpClass", wt.LPCWSTR),
        ("hkeyClass", wt.HKEY),
        ("dwHotKey", wt.DWORD),
        ("hIconOrMonitor", wt.HANDLE),
        ("hProcess", wt.HANDLE),
    ]


shell32.ShellExecuteExW.argtypes = [ctypes.POINTER(SHELLEXECUTEINFOW)]
shell32.ShellExecuteExW.restype = wt.BOOL
kernel32.GetProcessId.argtypes = [wt.HANDLE]
kernel32.GetProcessId.restype = wt.DWORD
kernel32.WaitForSingleObject.argtypes = [wt.HANDLE, wt.DWORD]
kernel32.WaitForSingleObject.restype = wt.DWORD
kernel32.TerminateProcess.argtypes = [wt.HANDLE, wt.UINT]
kernel32.TerminateProcess.restype = wt.BOOL
kernel32.CloseHandle.argtypes = [wt.HANDLE]
kernel32.CloseHandle.restype = wt.BOOL
user32.PostMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
user32.PostMessageW.restype = wt.BOOL


def window_of(pid: int) -> int:
    found = []

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def each(hwnd, _):
        owner = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            cls = ctypes.create_unicode_buffer(128)
            user32.GetClassNameW(hwnd, cls, 128)
            if cls.value != "ConsoleWindowClass":
                found.append(hwnd)
        return True

    user32.EnumWindows(each, 0)
    return found[0] if found else 0


def run_once(exe: Path, home: Path, open_file: Path | None, wait_labels: list[str], timeout_s: float = 15.0) -> dict[str, float]:
    log = home / "arranque.log"
    log.unlink(missing_ok=True)
    args = [str(exe)]
    if open_file is not None:
        args.extend(["--abrir", str(open_file)])
    env = {
        **os.environ,
        "NAVAJA_HOME": str(home),
        "NAVAJA_TIMING": "1",
        "NAVAJA_MUTED": "1",
        "WEBVIEW2_USER_DATA_FOLDER": str(home / "wv2"),
    }
    t0_epoch = time.time()
    t0_mono = time.monotonic()
    proc = subprocess.Popen(args, env=env, cwd=str(exe.parent))
    marks: dict[str, float] = {}
    try:
        deadline = t0_mono + timeout_s
        while proc.poll() is None and time.monotonic() < deadline:
            if log.exists():
                try:
                    lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
                except OSError:
                    lines = []
                for line in lines:
                    stamp, _, name = line.partition("\t")
                    if name and name not in marks:
                        ms = round(max(0.0, (float(stamp) - t0_epoch) * 1000.0), 1)
                        marks[name] = ms
            if all(any(k.startswith(lbl) for k in marks) for lbl in wait_labels):
                break
            time.sleep(0.01)
        hwnd = window_of(proc.pid)
        if hwnd:
            user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
        try:
            proc.wait(timeout=6.0)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=3.0)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait(timeout=2.0)
    return marks


def summarize(samples: list[dict[str, float]]) -> dict[str, dict[str, float]]:
    keys = list(dict.fromkeys(k for s in samples for k in s))
    out = {}
    for k in keys:
        vals = [s[k] for s in samples if k in s]
        if vals:
            out[k] = {
                "median": round(statistics.median(vals), 1),
                "min": min(vals),
                "max": max(vals),
                "n": len(vals),
            }
    return out


def run_via_launcher(exe: Path, home: Path, wait_labels: list[str], timeout_s: float = 15.0) -> dict[str, float]:
    log = home / "arranque.log"
    log.unlink(missing_ok=True)
    saved = {k: os.environ.get(k) for k in ("NAVAJA_HOME", "NAVAJA_TIMING", "NAVAJA_MUTED", "WEBVIEW2_USER_DATA_FOLDER")}
    os.environ["NAVAJA_HOME"] = str(home)
    os.environ["NAVAJA_TIMING"] = "1"
    os.environ["NAVAJA_MUTED"] = "1"
    os.environ["WEBVIEW2_USER_DATA_FOLDER"] = str(home / "wv2")
    sei = SHELLEXECUTEINFOW()
    sei.cbSize = ctypes.sizeof(SHELLEXECUTEINFOW)
    sei.fMask = SEE_MASK_NOCLOSEPROCESS
    sei.lpVerb = "open"
    sei.lpFile = str(exe)
    sei.lpDirectory = str(exe.parent)
    sei.nShow = SW_SHOWNORMAL
    marks: dict[str, float] = {}
    t0_epoch = time.time()
    t0_mono = time.monotonic()
    ok = shell32.ShellExecuteExW(ctypes.byref(sei))
    for k, v in saved.items():
        if v is None:
            os.environ.pop(k, None)
        else:
            os.environ[k] = v
    if not ok or not sei.hProcess:
        raise RuntimeError(f"ShellExecuteExW fallo para {exe}")
    pid = int(kernel32.GetProcessId(sei.hProcess))
    try:
        deadline = t0_mono + timeout_s
        while time.monotonic() < deadline:
            if log.exists():
                try:
                    lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
                except OSError:
                    lines = []
                for line in lines:
                    stamp, _, name = line.partition("\t")
                    if name and name not in marks:
                        marks[name] = round(max(0.0, (float(stamp) - t0_epoch) * 1000.0), 1)
            if all(any(k.startswith(lbl) for k in marks) for lbl in wait_labels):
                break
            time.sleep(0.01)
        hwnd = window_of(pid)
        if hwnd:
            user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
        if kernel32.WaitForSingleObject(sei.hProcess, 6000) != 0:
            kernel32.TerminateProcess(sei.hProcess, 1)
            kernel32.WaitForSingleObject(sei.hProcess, 2000)
    finally:
        kernel32.CloseHandle(sei.hProcess)
    return marks


def bench_mapa_10k() -> dict[str, dict[str, float]]:
    with tempfile.TemporaryDirectory(prefix="nv-mapa10k-", ignore_cleanup_errors=True) as tmp:
        root = Path(tmp)
        for d in range(20):
            sub = root / f"dir_{d:02d}"
            sub.mkdir()
            for f in range(500):
                (sub / f"item_{f:04d}.jpg").write_bytes(b"x" * ((f % 17) + 8))
        out = {}
        for name, cmd in [
            ("rust", [str(RUST_CLI), "mapa", str(root), "--json"]),
            ("blood", [str(BLOOD_CLI), "mapa", str(root), "--json"]),
        ]:
            times = []
            for _ in range(5):
                t0 = time.perf_counter()
                r = subprocess.run(cmd, capture_output=True, text=True, check=True, creationflags=subprocess.CREATE_NO_WINDOW)
                dt = (time.perf_counter() - t0) * 1000.0
                data = json.loads(r.stdout)
                assert data["files"] == 10000, data
                times.append(round(dt, 1))
            out[name] = {"median": round(statistics.median(times), 1), "min": min(times), "max": max(times), "samples": times}
        return out


def resident(root: Path, runs: int):
    home = root / "resident"
    home.mkdir()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = {**os.environ, "NAVAJA_IPC_PORT": str(port), "NAVAJA_HOME": str(home),
           "NAVAJA_TIMING": "1", "WEBVIEW2_USER_DATA_FOLDER": str(home / "wv2")}
    log = home / "arranque.log"

    def wait_mark(label):
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            if log.exists():
                try:
                    lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
                except OSError:
                    lines = []
                for line in lines:
                    stamp, _, name = line.partition("\t")
                    if name == label:
                        return float(stamp)
            time.sleep(.005)
        raise TimeoutError(label)

    proc = subprocess.Popen([str(RUST_EXE), "--precargar"], env=env)
    try:
        wait_mark("precarga completa")
        samples = []
        hwnd = None
        for i in range(runs + 1):
            # Una URL y una imagen nuevas en cada apertura.
            photo = home / f"photo-{i}.jpg"
            im = Image.new("RGB", (1200, 800), "#10a37f")
            ImageDraw.Draw(im).rectangle((80, 80, 1120, 720), fill="#f2f2ef")
            im.save(photo, quality=90)
            log.unlink(missing_ok=True)
            start = time.time()
            with subprocess.Popen([str(RUST_EXE), "--abrir", str(photo)], env=env) as client:
                try:
                    if kernel32.WaitForSingleObject(int(client._handle), 3000) != 0:
                        raise TimeoutError("cliente")
                    elapsed = time.time() - start
                    assert client.wait() == 0
                finally:
                    if client.poll() is None:
                        client.kill()
            shown = wait_mark("se ve " + photo.name)
            actual = window_of(proc.pid)
            assert actual and (hwnd is None or hwnd == actual)
            hwnd = actual
            samples.append({"cliente": round(elapsed * 1000, 1),
                            "ventana": round((wait_mark("vuelta desde bandeja")-start)*1000, 1),
                            "foto": round((shown-start)*1000, 1)})
            user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
            wait_mark("oculta en bandeja")
            time.sleep(.2)
        return {"fresh": samples[0], "warm": summarize(samples[1:])}
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()


def resident_blood(root: Path, runs: int):
    home = root / "resident_blood"
    home.mkdir()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = {**os.environ, "NAVAJA_IPC_PORT": str(port), "NAVAJA_HOME": str(home),
           "NAVAJA_TIMING": "1", "NAVAJA_MUTED": "1"}
    log = home / "arranque.log"

    def wait_mark(label):
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            if log.exists():
                try:
                    lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
                except OSError:
                    lines = []
                for line in lines:
                    stamp, _, name = line.partition("\t")
                    if name == label:
                        return float(stamp)
            time.sleep(.005)
        raise TimeoutError(label)

    proc = subprocess.Popen([str(BLOOD_EXE), "--precargar"], env=env, cwd=str(BLOOD_EXE.parent))
    try:
        wait_mark("residente listo")
        samples = []
        hwnd = None
        for i in range(runs + 1):
            photo = home / f"bphoto-{i}.jpg"
            im = Image.new("RGB", (1200, 800), "#10a37f")
            ImageDraw.Draw(im).rectangle((80, 80, 1120, 720), fill="#f2f2ef")
            im.save(photo, quality=90)
            log.unlink(missing_ok=True)
            start = time.time()
            r = subprocess.run([str(BLOOD_EXE), "--abrir", str(photo)], env=env, cwd=str(BLOOD_EXE.parent), timeout=5.0)
            elapsed = time.time() - start
            assert r.returncode == 0
            shown = wait_mark("foto visible")
            actual = window_of(proc.pid)
            assert actual and (hwnd is None or hwnd == actual)
            hwnd = actual
            samples.append({"cliente": round(elapsed * 1000, 1),
                            "foto": round((shown - start) * 1000, 1)})
            user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
            time.sleep(.2)
        warm = summarize(samples[1:])
        return {"fresh": samples[0], "warm": warm, "jpg_median": warm["foto"]["median"], "jpg_max": warm["foto"]["max"]}
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=3.0)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=2.0)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--runs", type=int, default=4)
    parser.add_argument("--out", type=Path, default=None)
    parser.add_argument("--only", choices=["all", "main", "jpeg", "video", "blood_video", "launcher", "mapa", "resident"], default="all")
    parser.add_argument("--rust-only", action="store_true", help="Solo Navaja-Rust, sin mapa ni otros ejecutables")
    args = parser.parse_args()
    engines = ("rust",) if args.rust_only else ("rust", "blood")

    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        os.environ["NAVAJA_IPC_PORT"] = str(sock.getsockname()[1])
    report: dict = {}
    if args.out and args.out.exists() and args.only != "all":
        report = json.loads(args.out.read_text(encoding="utf-8"))

    with tempfile.TemporaryDirectory(prefix="nv-v04-bench-", ignore_cleanup_errors=True) as tmp:
        root = Path(tmp)
        exes = {"rust": RUST_EXE, "blood": BLOOD_EXE}

        if args.only in ("all", "main"):
            homes_main = {"rust": root / "h_main_rust", "blood": root / "h_main_blood"}
            for h in homes_main.values():
                h.mkdir()
            fresh_main = {}
            warm_main = {"rust": [], "blood": []}
            for k in engines:
                fresh_main[k] = run_once(exes[k], homes_main[k], None, ["entrada disponible", "todo montado"])
                time.sleep(0.2)
            for i in range(1, args.runs + 1):
                order = engines[::-1] if i % 2 == 0 else engines
                for k in order:
                    warm_main[k].append(run_once(exes[k], homes_main[k], None, ["entrada disponible", "todo montado"]))
                    time.sleep(0.15)
            report["main_window"] = {
                "fresh": fresh_main,
                "warm": {k: summarize(v) for k, v in warm_main.items() if k in engines},
            }
            print("MAIN:", json.dumps(report["main_window"]), flush=True)

        if args.only in ("all", "jpeg"):
            jpg = root / "color.jpg"
            im = Image.new("RGB", (1200, 800), "#10a37f")
            ImageDraw.Draw(im).rectangle((80, 80, 1120, 720), fill="#f2f2ef")
            im.save(jpg, quality=90)
            homes_jpg = {"rust": root / "h_jpg_rust", "blood": root / "h_jpg_blood"}
            for h in homes_jpg.values():
                h.mkdir()
            fresh_jpg = {}
            warm_jpg = {"rust": [], "blood": []}
            for k in engines:
                fresh_jpg[k] = run_once(exes[k], homes_jpg[k], jpg, ["entrada disponible", "foto visible", "todo montado"])
                time.sleep(0.2)
            for i in range(1, args.runs + 1):
                order = engines[::-1] if i % 2 == 0 else engines
                for k in order:
                    warm_jpg[k].append(run_once(exes[k], homes_jpg[k], jpg, ["entrada disponible", "foto visible", "todo montado"]))
                    time.sleep(0.15)
            report["jpeg_1200x800"] = {
                "fresh": fresh_jpg,
                "warm": {k: summarize(v) for k, v in warm_jpg.items() if k in engines},
            }
            print("JPEG:", json.dumps(report["jpeg_1200x800"]), flush=True)

        if args.only in ("all", "video"):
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
            hevc = root / "clip_hevc.mov"
            subprocess.run(
                [
                    "ffmpeg", "-v", "error", "-nostdin", "-y",
                    "-f", "lavfi", "-i", "testsrc2=s=640x360:r=25",
                    "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo",
                    "-t", "2", "-c:v", "libx265", "-preset", "ultrafast",
                    "-tag:v", "hvc1", "-c:a", "aac", str(hevc),
                ],
                check=True,
                creationflags=subprocess.CREATE_NO_WINDOW,
            )
            h_vid = root / "h_vid_rust"
            h_vid.mkdir()
            fresh_vid = run_once(RUST_EXE, h_vid, mp4, ["entrada disponible", f"se ve {mp4.name}"])
            warm_vid = []
            for _ in range(args.runs):
                warm_vid.append(run_once(RUST_EXE, h_vid, mp4, ["entrada disponible", f"se ve {mp4.name}"]))
                time.sleep(0.15)
            report["video_h264_720p"] = {"fresh": fresh_vid, "warm": summarize(warm_vid)}
            print("H264:", json.dumps(report["video_h264_720p"]), flush=True)

            h_hevc = root / "h_hevc_rust"
            h_hevc.mkdir()
            fresh_hevc = run_once(RUST_EXE, h_hevc, hevc, ["entrada disponible", f"se ve {hevc.name}"], timeout_s=20.0)
            warm_hevc = []
            for _ in range(min(3, args.runs)):
                warm_hevc.append(run_once(RUST_EXE, h_hevc, hevc, ["entrada disponible", f"se ve {hevc.name}"], timeout_s=20.0))
                time.sleep(0.15)
            report["video_hevc_transcode"] = {"fresh": fresh_hevc, "warm": summarize(warm_hevc)}
            print("HEVC:", json.dumps(report["video_hevc_transcode"]), flush=True)

        if args.only in ("all", "launcher"):
            homes_launch = {"rust": root / "h_launch_rust", "blood": root / "h_launch_blood"}
            for h in homes_launch.values():
                h.mkdir()
            fresh_launch = {}
            warm_launch = {"rust": [], "blood": []}
            for k in engines:
                fresh_launch[k] = run_via_launcher(exes[k], homes_launch[k], ["entrada disponible", "todo montado"])
                time.sleep(0.2)
            for i in range(1, args.runs + 1):
                order = engines[::-1] if i % 2 == 0 else engines
                for k in order:
                    warm_launch[k].append(run_via_launcher(exes[k], homes_launch[k], ["entrada disponible", "todo montado"]))
                    time.sleep(0.15)
            report["launcher_real"] = {
                "fresh": fresh_launch,
                "warm": {k: summarize(v) for k, v in warm_launch.items() if k in engines},
            }
            print("LAUNCHER:", json.dumps(report["launcher_real"]), flush=True)

        if args.only in ("all", "blood_video") and not args.rust_only:
            mp4 = root / "b_clip_h264.mp4"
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
            hevc = root / "b_clip_hevc.mov"
            subprocess.run(
                [
                    "ffmpeg", "-v", "error", "-nostdin", "-y",
                    "-f", "lavfi", "-i", "testsrc2=s=640x360:r=25",
                    "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo",
                    "-t", "2", "-c:v", "libx265", "-preset", "ultrafast",
                    "-tag:v", "hvc1", "-c:a", "aac", str(hevc),
                ],
                check=True,
                creationflags=subprocess.CREATE_NO_WINDOW,
            )
            bh = root / "h_bvid"
            bh.mkdir()
            b_h264 = []
            for _ in range(args.runs):
                b_h264.append(run_once(BLOOD_EXE, bh, mp4, ["entrada disponible", f"se ve {mp4.name}"]))
                time.sleep(0.15)
            b_hevc = []
            for _ in range(min(3, args.runs)):
                b_hevc.append(run_once(BLOOD_EXE, bh, hevc, ["entrada disponible", f"se ve {hevc.name}"]))
                time.sleep(0.15)
            s_h264 = summarize(b_h264)
            s_hevc = summarize(b_hevc)
            report["blood_h264_720p"] = s_h264.get(f"se ve {mp4.name}", {})
            report["blood_hevc_mov"] = s_hevc.get(f"se ve {hevc.name}", {})
            print("BLOOD_H264:", json.dumps(s_h264), flush=True)
            print("BLOOD_HEVC:", json.dumps(s_hevc), flush=True)

        if args.only == "resident" or args.only == "all":
            report["resident_rust"] = resident(root, args.runs)
            print("RESIDENT_RUST:", json.dumps(report["resident_rust"]), flush=True)
            if not args.rust_only:
                report["resident_blood"] = resident_blood(root, args.runs)
                print("RESIDENT_BLOOD:", json.dumps(report["resident_blood"]), flush=True)

        if not args.rust_only and args.only in ("all", "mapa"):
            report["mapa_10k"] = bench_mapa_10k()
            print("MAPA10K:", json.dumps(report["mapa_10k"]), flush=True)

        if args.out:
            args.out.write_text(json.dumps(report, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
