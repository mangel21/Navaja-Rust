"""Integración con el .exe real de Tauri. Usa el WebView y directorios de la prueba.

Requiere Pillow, websockets y el paquete de Python playwright. No necesita instalar
navegadores. Ejecutar después de cargo build --release --workspace.
"""
import asyncio
import json
from pathlib import Path
import subprocess
import tempfile

from PIL import Image
from playwright.async_api import async_playwright

from test_v04_regressions import RUST_EXE, free_port, native_env, wait_cdp_target


async def wait_state(page, expression, arg=None):
    # La política del WebView de producción bloquea el eval interno de wait_for_function.
    try:
        async with asyncio.timeout(18):
            while not await page.evaluate(expression, arg):
                await asyncio.sleep(0.06)
    except TimeoutError as error:
        raise AssertionError(f"No se alcanzó el estado esperado en {page.url}: {expression}") from error


async def go(page, path):
    await page.keyboard.press("Control+l")
    await page.locator("#fx-path-input").fill(str(path))
    await page.keyboard.press("Enter")
    await wait_state(page, "d => __navaja.state.tabs[0].path === d && !__navaja.state.dirLoading", str(path))


async def check_lock(page, work, dest, row):
    folder = work / "Descargas"
    nested = folder / "Día"
    nested.mkdir(parents=True)
    (folder / "texto.txt").write_text("contenido", encoding="utf-8")
    await go(page, folder)
    lock = page.locator("#fx-lock-btn")
    await lock.click()
    await page.locator('#fx-cols-head [data-sort="tamano"]').click()
    await wait_state(page, "__navaja.state.tabs[0].sort === 'tamano' && !__navaja.state.dirLoading")
    await page.locator("#fx-dirs-first-btn").click()
    await wait_state(page, "!__navaja.state.tabs[0].dirsFirst && !__navaja.state.dirLoading")
    await go(page, nested)
    assert await lock.get_attribute("aria-pressed") == "false"
    assert await page.evaluate("__navaja.state.tabs[0].sort") == "nombre"
    await lock.click()
    await go(page, work)
    await row("Descargas").click()
    await page.keyboard.press("F2")
    await page.keyboard.press("Control+a")
    await page.keyboard.type("Bajadas")
    await page.keyboard.press("Enter")
    await row("Bajadas").wait_for()
    renamed = work / "Bajadas"
    assert (renamed / nested.name).is_dir() and not folder.exists()
    await wait_state(page, "d => __navaja.state.views.locked.has(d)", str(renamed / nested.name).lower())
    await page.locator("#fx-viewport").focus()
    await page.keyboard.press("Control+z")
    await row("Descargas").wait_for()
    assert nested.is_dir() and not renamed.exists()
    print("OK: renombrar y deshacer con una subcarpeta fijada", flush=True)
    await row("Descargas").click()
    await page.keyboard.press("Control+x")
    await go(page, dest)
    await page.locator("#fx-viewport").focus()
    await page.keyboard.press("Control+v")
    await row("Descargas").wait_for()
    moved = dest / folder.name
    assert (moved / nested.name).is_dir() and not folder.exists()
    moved_keys = sorted(str(p).lower() for p in (moved, moved / nested.name))
    keys = "wanted => JSON.stringify([...__navaja.state.views.locked.keys()].sort()) === JSON.stringify(wanted)"
    await wait_state(page, keys, moved_keys)

    # La pila de deshacer pertenece al proceso. El segundo WebView no ha visto el movimiento.
    photo = work / "prueba.png"
    Image.new("RGB", (36, 36), "green").save(photo)
    async with page.context.expect_page(timeout=15000) as opened:
        window = await page.evaluate("path => __navaja.invoke('open_viewer_window', {path})", str(photo))
    other = await opened.value
    await other.wait_for_url("**/*viewer=1*", wait_until="domcontentloaded")
    await wait_state(other, "window.__navaja?.state.uiMounted")
    await wait_state(other, keys, moved_keys)
    await other.evaluate("__navaja.setView('files')")
    await other.locator("#fx-viewport").focus()
    await other.keyboard.press("Control+z")
    original_keys = sorted(str(p).lower() for p in (folder, nested))
    await wait_state(other, keys, original_keys)
    await wait_state(page, keys, original_keys)
    assert nested.is_dir() and not moved.exists()
    await page.evaluate("label => __navaja.invoke('close_viewer_window', {label})", window["label"])
    print("OK: el candado de la carpeta y el de su hija vuelven al deshacer en otra ventana", flush=True)


async def check_restart(env, folder):
    port = free_port()
    env.update(NAVAJA_START_DIR=str(folder), NAVAJA_IPC_PORT=str(free_port()),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port}")
    proc = subprocess.Popen([str(RUST_EXE)], env=env)
    try:
        await wait_cdp_target(port)
        async with async_playwright() as pw:
            app = await pw.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
            page = app.contexts[0].pages[0]
            await wait_state(page, "window.__navaja?.state.uiMounted")
            await page.evaluate("__navaja.setView('files')")
            await wait_state(page, "d => __navaja.state.tabs[0].path === d", str(folder))
            assert await page.locator("#fx-lock-btn").get_attribute("aria-pressed") == "true"
            assert await page.evaluate("() => { const t = __navaja.state.tabs[0]; return [t.sort, t.sortDir, t.dirsFirst] }") == ["tamano", 1, False]
            await page.locator("#fx-lock-btn").click()
            await wait_state(page, "__navaja.state.tabs[0].sort === 'nombre' && __navaja.state.tabs[0].dirsFirst")
            print("OK: reinicio con el orden fijado y vuelta a la vista general", flush=True)
            await page.evaluate("() => { void __navaja.invoke('quit_app'); }")
        assert proc.wait(8) == 0
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(5)


async def check(root: Path):
    work = root / "archivos"
    dest = work / "destino"
    dest.mkdir(parents=True)
    (work / "a.txt").write_text("original", encoding="utf-8")
    (work / "b.txt").write_text("ausente", encoding="utf-8")
    (dest / "a.txt").write_text("anterior", encoding="utf-8")
    table = work / "altas.csv"
    table.write_text("sep=;\nCódigo;Ciudad\n007;Málaga\n", encoding="utf-16")
    records = work / "log.jsonl"
    records.write_text('{"n":1}\n{"n":', encoding="utf-8")

    pdfs = [work / name for name in ("uno.pdf", "roto.pdf", "dos.pdf")]
    for index in (0, 2):
        Image.new("RGB", (36, 36), "white").save(pdfs[index])
    pdfs[1].write_bytes(b"PDF incompleto")

    port = free_port()
    env = native_env(root / "perfil", port)
    env.update(NAVAJA_START_DIR=str(work), NAVAJA_MUTED="1", NAVAJA_TRAY="0")
    proc = subprocess.Popen([str(RUST_EXE)], env=env)
    try:
        await wait_cdp_target(port)
        async with async_playwright() as pw:
            app = await pw.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
            page = app.contexts[0].pages[0]
            page.set_default_timeout(10000)
            await wait_state(page, "window.__navaja?.state.uiMounted")
            await page.evaluate("__navaja.setView('files')")

            def row(name):
                return page.locator(".fx-row", has=page.get_by_text(name, exact=True)).locator(".fx-name-text")

            await row("a.txt").click()
            await row("b.txt").click(modifiers=["Control"])
            await page.keyboard.press("Control+x")
            await row("destino").dblclick()
            await wait_state(page, "d => __navaja.state.tabs[0].path === d", arg=str(dest))
            (work / "b.txt").unlink()
            await page.keyboard.press("Control+v")
            await wait_state(page, "!__navaja.state.moving && __navaja.state.cutPaths.size === 1")
            assert await page.evaluate("[...__navaja.state.cutPaths]") == [str(work / "b.txt")]
            assert (dest / "a (1).txt").read_bytes() == b"original"
            assert (dest / "a.txt").read_bytes() == b"anterior"
            await row("a (1).txt").wait_for()
            await page.keyboard.press("Control+z")
            await wait_state(page, "!__navaja.state.tabs[0].entries.some(e => e.name === 'a (1).txt')")
            assert (work / "a.txt").read_bytes() == b"original"
            assert not (dest / "a (1).txt").exists()
            print("OK: doble clic, movimiento parcial y Ctrl+Z con colisión", flush=True)

            await check_lock(page, work, dest, row)
            await page.evaluate("paths => __navaja.handleIncomingDrop(paths)", [str(table), str(records)])
            await wait_state(page, "__navaja.state.queue.length === 2")
            await page.locator("#run-action-btn").click()
            await wait_state(page, "!__navaja.state.busy && __navaja.state.queue[0].status === 'done'")
            saved = work / "altas.json"
            assert json.loads(saved.read_bytes()) == [{"Código": "007", "Ciudad": "Málaga"}]
            assert not (work / "log.json").exists()
            records.write_text('{"n":1}\n{"n":2}\n', encoding="utf-8")
            await page.locator("#conv-retry-btn").click()
            await wait_state(page, "!__navaja.state.busy && __navaja.state.queue.every(q => q.status === 'done')")
            assert not (work / "altas (1).json").exists()
            assert len(json.loads((work / "log.json").read_bytes())) == 2
            print("OK: CSV de Excel, JSONL y reintento sin repetir aciertos", flush=True)

            await page.evaluate("paths => __navaja.handleIncomingDrop(paths)", list(map(str, pdfs)))
            await wait_state(page, "__navaja.state.pdfList.length === 2")
            docs = await page.evaluate("__navaja.state.pdfList.map(p => [p.path, p.pages])")
            assert docs == [[str(pdfs[i]), 1] for i in (0, 2)], docs
            await page.locator('[data-pdf-up="1"]').click()
            assert await page.evaluate("__navaja.state.pdfActiveIdx") == 1
            await page.locator('[data-pdf-rm="0"]').click()
            assert await page.evaluate("__navaja.state.pdfList[__navaja.state.pdfActiveIdx].name") == "uno.pdf"
            print("OK: PDF dañado entre dos válidos y selección al reordenar", flush=True)
            await page.evaluate("() => { void __navaja.invoke('quit_app'); }")
        assert proc.wait(8) == 0
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(5)

    await check_restart(env, work / "Descargas")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="nv-diario-", ignore_cleanup_errors=True) as tmp:
        asyncio.run(check(Path(tmp)))
