"""Uso diario de la interfaz: explorador, Convertir y PDF.

Carga la interfaz real en Edge sin ventana con un backend simulado en memoria: no compila
Rust, no abre puertos ni ventanas y no toca archivos del usuario.

    python scripts/test_ui_diario.py [--ui CARPETA] [--capturas CARPETA]
"""

import argparse
import mimetypes
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent.parent
ORIGIN = "http://navaja.test"

MOCK = r"""
(() => {
  const kinds = { jpg:'image', png:'image', heic:'image', mp4:'video', mov:'video', mp3:'audio',
                  pdf:'pdf', csv:'data', md:'document', zip:null, txt:'document' };
  const ext = (n) => (n.includes('.') ? n.split('.').pop().toLowerCase() : '');
  const fs = new Map();
  const add = (dir, name, isDir = false, size = 1000) => {
    if (!fs.has(dir)) fs.set(dir, []);
    fs.get(dir).push({ name, full_path: `${dir}\\${name}`, is_dir: isDir, size, human_size: `${size} B`,
      modified: 1766000000, ext: isDir ? '' : ext(name), kind: isDir ? null : (kinds[ext(name)] ?? null) });
    if (isDir) fs.set(`${dir}\\${name}`, []);
  };
  const A = 'C:\\A';
  fs.set('C:\\A', []);
  add(A, 'Docs', true); add(A, 'Lenta', true);
  for (const n of ['alfa.jpg', 'beta.mp4', 'camión.jpg', 'delta.pdf', 'eco.csv', 'foto.png']) add(A, n);
  for (let i = 0; i < 60; i++) add(A, `x${String(i).padStart(2, '0')}.txt`);
  add('C:\\A\\Docs', 'alfa.jpg');
  const clean = (p) => p.replace(/[\\]+$/, '');
  const split = (p) => { const i = p.lastIndexOf('\\'); return [p.slice(0, i), p.slice(i + 1)]; };
  const drop = (p) => { const [d, n] = split(p); const l = fs.get(d) || []; const i = l.findIndex((e) => e.name === n); if (i < 0) throw `No existe «${p}».`; return l.splice(i, 1)[0]; };
  // Cambia rutas a la vez, con todo lo que cuelga de ellas
  const relocate = (pairs) => {
    const items = pairs.map(([from]) => drop(from));
    const trees = pairs.map(([from]) => [...fs].filter(([d]) => d === from || d.startsWith(`${from}\\`)));
    trees.flat().forEach(([d]) => fs.delete(d));
    pairs.forEach(([from, to], i) => {
      const [dir, name] = split(to);
      for (const [d, list] of trees[i]) {
        const at = to + d.slice(from.length);
        fs.set(at, list.map((e) => ({ ...e, full_path: `${at}\\${e.name}` })));
      }
      fs.get(dir).push({ ...items[i], name, full_path: to, ext: items[i].is_dir ? '' : ext(name) });
    });
  };
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const T = window.__t = { undo: [], batch: [], calls: [], fail: new Set(), delay: {}, fs, add, count: (c) => T.calls.filter((x) => x[0] === c).length,
                           last: (c) => T.calls.filter((x) => x[0] === c).pop()?.[1] };
  const boot = { app_version: '1.1.0', cpu_threads: 8, default_dir: A, window_label: 'main',
    image_targets: ['jpg', 'png', 'webp'], audio_targets: ['mp3', 'wav'], video_formats: ['mp4', 'webm', 'gif'],
    video_presets: [{ id: 'discord', label: 'Discord', mb: 10 }, { id: 'correo', label: 'Correo', mb: 20 }],
    data_targets: ['csv', 'json'], doc_targets: ['html', 'md'], quick_dirs: [], drives: [], ffmpeg: true, ffprobe: true };
  const one = (p, target) => T.fail.has(p) ? { input: p, status: 'error', error: 'Archivo dañado', input_bytes: 1000 }
    : { input: p, output: p.replace(/\.[^.]+$/, `.${target}`), input_bytes: 1000, output_bytes: 400, status: 'done', encoder: 'nvenc', elapsed_ms: 5 };
  const batch = (paths, target) => { const items = paths.map((p) => one(p, target)); return { ok: items.every((i) => i.status === 'done'), items, elapsed_ms: 5 }; };
  const H = {
    fast_boot_info: () => boot,
    system_status: () => boot,
    async list_directory({ path, sort, dirsFirst }) {
      const p = clean(path || A);
      if (T.delay[p]) await wait(T.delay[p]);
      if (!fs.has(p)) throw 'No se pudo leer la carpeta: no existe';
      const entries = fs.get(p).map((e) => ({ ...e })).sort((a, b) => (dirsFirst ? b.is_dir - a.is_dir : 0)
        || (sort === 'tamano' ? b.size - a.size : 0) || a.name.localeCompare(b.name));
      return { path: p, parent: p.includes('\\') ? split(p)[0] : null, entries, elapsed_ms: 1 };
    },
    search_directory: () => ({ elapsed_ms: 1, results: [{ name: 'alfa.jpg', path: 'C:\\A\\Docs\\alfa.jpg', folder: 'Docs', ext: 'jpg', kind: 'image' }] }),
    quick_look: ({ path }) => ({ kind: 'file', name: path, elapsed_ms: 1 }),
    record_recent_dir: () => [],
    trash_files({ paths }) { paths.forEach(drop); return paths.length; },
    rename_file({ path, newName }) { const to = `${split(path)[0]}\\${newName}`; T.undo.push([[path, to]]); relocate([[path, to]]); return to; },
    batch_rename_plan: ({ paths, template }) => ({ ok: true, has_changes: true, errors: [], items: paths.map((p) => ({ old_name: p, new_name: template, changed: true })) }),
    batch_rename_apply() { T.undo.push(T.batch); relocate(T.batch); return { renamed: T.batch, count: T.batch.length }; },
    undo_last_action() {
      const pairs = T.undo.pop();
      const restored = pairs.map(([a, b]) => [b, a]);
      relocate(restored);
      return { action_kind: 'rename', restored, undone: pairs.map((p) => p[0]), skipped: [], summary: 'Deshecho', remaining: T.undo.length };
    },
    move_files({ paths, destDir }) {
      const steps = [];
      const done = [];
      T.undo.push(done);
      for (const p of paths) {
        if (T.fail.has(p)) return { steps, error: 'Acceso denegado' };
        let name = split(p)[1]; const taken = fs.get(destDir).some((x) => x.name === name);
        if (taken) name = name.replace('.', ' (1).');
        const to = `${destDir}\\${name}`;
        relocate([[p, to]]);
        done.push([p, to]);
        steps.push({ from: p, to, collision_renamed: taken, dry_run: false });
      }
      return { steps, error: null };
    },
    probe_files: ({ paths }) => paths.map((p) => { const n = split(p)[1]; const pdf = ext(n) === 'pdf' && !T.fail.has(p) ? {path: p, pages: 3, bytes: 1000} : null;
      return { path: p, name: n, ext: ext(n), kind: kinds[ext(n)] ?? null, size: 1000, human_size: '1000 B', pdf, error: ext(n) === 'pdf' && !pdf ? 'PDF dañado' : null }; }),
    convert_images: ({ paths, format }) => batch(paths, format),
    async shrink_videos({ paths, format }) { await wait(400); return batch(paths, format); },
    copy_to_clipboard: ({ paths }) => { if (T.fail.has('clipboard')) throw 'Portapapeles ocupado'; return { copied: paths.length }; },
    pdf_extract_cmd: ({ path }) => ({ output: path, pages: 1, bytes: 1, elapsed_ms: 1 }),
  };
  window.__TAURI__ = {
    core: { invoke: async (cmd, args = {}) => { T.calls.push([cmd, JSON.parse(JSON.stringify(args))]); return H[cmd] ? H[cmd](args) : {}; } },
    event: { listen: async () => () => {} },
  };
})();
"""


class Checks:
    def __init__(self):
        self.done = 0
        self.failed = []

    def __call__(self, name, ok, info=""):
        self.done += 1
        print(f"{'ok  ' if ok else 'FALLO'} {name}{'' if ok else f'  -> {info}'}")
        if not ok:
            self.failed.append(name)


def server(ui):
    """Sirve la carpeta de la interfaz sin abrir ningún puerto."""

    def serve(route):
        path = ui / (route.request.url.split("?")[0].removeprefix(ORIGIN).lstrip("/") or "index.html")
        if path.is_file():
            route.fulfill(body=path.read_bytes(), content_type=mimetypes.guess_type(path.name)[0] or "application/octet-stream")
        else:
            route.fulfill(status=404)

    return serve


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ui", type=Path, default=ROOT / "crates/navaja-desktop/ui")
    ap.add_argument("--capturas", type=Path)
    args = ap.parse_args()
    check = Checks()

    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True)
        ctx = browser.new_context(viewport={"width": 960, "height": 600})
        ctx.route("**/*", server(args.ui))
        ctx.add_init_script(MOCK)
        errors = []

        def new_page():
            page = ctx.new_page()
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.goto(ORIGIN + "/")
            page.wait_for_selector(".fx-row")
            page.wait_for_function("__navaja.state.uiMounted")
            return page

        page = new_page()
        js = page.evaluate
        tab = "__navaja.state.tabs.find(t => t.id === __navaja.state.activeTabId)"
        focus = lambda: js(f"{tab}.filtered[{tab}.focus]?.name ?? null")
        selected = lambda: js(f"[...{tab}.selected].map(p => p.split('\\\\').pop()).sort()")
        row = lambda name: page.locator(".fx-row", has=page.get_by_text(name, exact=True)).locator(".fx-name-text")
        idle = lambda ms=80: page.wait_for_timeout(ms)
        toast = lambda: page.locator("#toast").inner_text()

        # ---- Explorador ----
        fits = """() => { const m = document.querySelector('.fx-main').getBoundingClientRect();
          return [...document.querySelectorAll('.fx-main .fx-bar *, .fx-cols-head > *, .fx-row > *')]
            .filter(e => !e.closest('.fx-path') && e.getBoundingClientRect().width && e.getBoundingClientRect().right > m.right + 1).map(e => e.id || e.className); }"""
        for w, h in ((1280, 800), (960, 600)):
            page.set_viewport_size({"width": w, "height": h}); idle()
            check(f"barra y columnas caben a {w}×{h}", js(fits) == [], js(fits)[:4])
            if args.capturas:
                args.capturas.mkdir(parents=True, exist_ok=True)
                page.screenshot(path=args.capturas / f"archivos-{w}.png")
        page.set_viewport_size({"width": 960, "height": 600}); idle()
        row("delta.pdf").click()
        page.keyboard.press("F5"); idle()
        check("F5 conserva la selección", selected() == ["delta.pdf"], selected())
        page.keyboard.press("Control+f"); page.keyboard.type("camion"); idle()
        check("el filtro no distingue tildes", js(f"{tab}.filtered.map(e => e.name)") == ["camión.jpg"])
        check("al filtrar, el foco no salta a otro archivo", focus() is None, focus())
        check("el pie no cuenta lo que el filtro oculta", "Sin selección" in page.locator("#fx-sel-status").inner_text())
        page.keyboard.press("Enter"); idle()
        check("Intro pasa del filtro a la lista", selected() == ["camión.jpg"], selected())
        page.keyboard.press("Control+f"); page.keyboard.press("Escape"); idle()
        check("Esc limpia el filtro", js(f"{tab}.filtered.length") == 68)

        row("beta.mp4").click()
        page.locator('[data-sort="nombre"]').click(); idle()
        check("el foco sigue al archivo al invertir el orden", focus() == "beta.mp4", focus())
        page.locator('[data-sort="nombre"]').click()
        page.locator('[data-sort="tipo"]').click(); idle()
        order = js(f"{tab}.filtered.filter(e => !e.is_dir).map(e => e.ext)")
        check("la columna Tipo ordena", order == sorted(order), order[:8])
        page.locator('[data-sort="nombre"]').click(); idle()

        page.locator("#fx-viewport").focus()
        page.keyboard.press("Home"); check("Inicio", focus() == "Docs", focus())
        page.keyboard.press("End"); check("Fin", focus() == "x59.txt", focus())
        check("la fila enfocada queda a la vista", page.locator(".fx-row.focused").is_visible())
        page.keyboard.press("PageUp"); check("RePág", focus() not in ("x59.txt", None), focus())
        idle(950)
        page.keyboard.type("fo"); check("escribir salta al nombre", focus() == "foto.png", focus())
        page.keyboard.press("Escape"); check("Esc quita la selección", selected() == [], selected())

        js("__navaja.state.tabs[0].scrollTop = 0; document.getElementById('fx-viewport').scrollTop = 0"); idle()
        row("Docs").dblclick(); idle()
        check("doble clic real abre la carpeta", js(f"{tab}.path") == "C:\\A\\Docs", js(f"{tab}.path"))
        page.keyboard.press("Alt+ArrowLeft"); idle()
        js("__t.fs.delete('C:\\\\A\\\\Docs')")
        page.keyboard.press("Alt+ArrowRight"); idle()
        check("un Adelante fallido no descoloca el historial", js(f"[{tab}.path, {tab}.histIndex]") == ["C:\\A", 0])
        js("__t.fs.set('C:\\\\A\\\\Docs', []); __t.add('C:\\\\A\\\\Docs', 'alfa.jpg')")

        js("__t.delay['C:\\\\A\\\\Lenta'] = 250")
        row("Lenta").dblclick(); idle(20)
        page.locator("#fx-breadcrumbs [data-crumb]").last.click(); idle(400)
        check("una carpeta lenta no pisa a la última pedida", js(f"{tab}.path") == "C:\\A", js(f"{tab}.path"))

        page.keyboard.press("Control+Shift+f"); page.keyboard.type("alfa"); idle(250)
        check("búsqueda recursiva", js(f"{tab}.filtered.length") == 1)
        page.locator("#fx-filter-clear").click(); idle(250)
        check("× sale de la búsqueda", js(f"[{tab}.searchMode, {tab}.filtered.length]") == [False, 68], js(f"[{tab}.searchMode, {tab}.filtered.length]"))

        row("alfa.jpg").click(); row("eco.csv").click(modifiers=["Control"])
        page.keyboard.press("Control+x"); idle()
        check("lo cortado se atenúa", page.locator(".fx-row.cut").count() == 2)
        row("Docs").dblclick(); idle()
        page.keyboard.press("Control+v"); idle(150)
        check("Ctrl+V mueve sin pisar", js("__t.fs.get('C:\\\\A\\\\Docs').map(e => e.name)") == ["alfa.jpg", "alfa (1).jpg", "eco.csv"])
        check("lo movido queda seleccionado", selected() == ["alfa (1).jpg", "eco.csv"], selected())
        check("avisa del cambio de nombre y de Ctrl+Z", "otro nombre" in toast() and "Ctrl+Z" in toast(), toast())
        page.keyboard.press("Backspace"); idle()
        js("__t.fail.add('C:\\\\A\\\\foto.png')")
        row("beta.mp4").click(); row("foto.png").click(modifiers=["Control"])
        page.keyboard.press("Control+x"); row("Docs").dblclick(); idle()
        page.keyboard.press("Control+v"); idle(200)
        check("mover a medias lo cuenta y guarda el resto", "1 de 2" in toast() and js("[...__navaja.state.cutPaths]") == ["C:\\A\\foto.png"], toast())
        js("__t.fail.clear()"); page.keyboard.press("Control+v"); idle(200)
        check("se puede reintentar lo que faltó", js("__navaja.state.cutPaths.size") == 0 and "foto.png" in selected(), selected())
        page.keyboard.press("Backspace"); idle()

        row("Docs").click(); page.keyboard.press("Control+x"); row("Docs").dblclick(); idle()
        moves = js("__t.count('move_files')"); page.keyboard.press("Control+v"); idle()
        check("una carpeta no se mueve dentro de sí misma", js("__t.count('move_files')") == moves)
        page.keyboard.press("Backspace"); idle(); page.keyboard.press("Escape"); page.keyboard.press("Escape")

        row("x03.txt").click(); page.keyboard.press("Delete"); idle(150)
        check("tras la Papelera el foco queda en el siguiente, sin seleccionar", (focus(), selected()) == ("x04.txt", []), (focus(), selected()))
        row("x05.txt").click(); page.keyboard.press("F2"); idle(); page.keyboard.press("Control+a")
        page.keyboard.type("nuevo.txt"); page.keyboard.press("Enter"); idle(150)
        check("lo renombrado queda seleccionado", selected() == ["nuevo.txt"], selected())
        js("__t.add('C:\\\\A', 'fuera.txt'); window.dispatchEvent(new Event('focus'))"); idle(150)
        check("al volver a la ventana aparece lo nuevo", js(f"{tab}.filtered.some(e => e.name === 'fuera.txt')") and selected() == ["nuevo.txt"])

        page.locator("#fx-refresh-btn").focus(); page.keyboard.press("Tab"); page.keyboard.press("Shift+Tab")
        calls = js("__t.count('open_file_default')"); page.keyboard.press("Enter"); idle()
        check("Intro en un botón lo pulsa y no abre el archivo", js("__t.count('open_file_default')") == calls)
        row("nuevo.txt").click(button="right")
        box = page.locator("#fx-ctx").bounding_box()
        check("el menú cabe en 960×600", box["y"] >= 0 and box["y"] + box["height"] <= 600, box)
        check("el menú oculta lo que no se aplica", not page.locator('[data-ctx="pdf"]').is_visible())
        page.keyboard.press("Escape")
        check("Esc cierra el menú y deja la selección", not page.locator("#fx-ctx").is_visible() and selected() == ["nuevo.txt"])
        tabs = js("__navaja.state.tabs.length"); js("document.getElementById('fx-viewport').scrollTop = 0"); idle()
        row("Docs").click(button="middle"); idle()
        check("botón central abre otra pestaña", js("__navaja.state.tabs.length") == tabs + 1)

        # ---- Convertir ----
        page.keyboard.press("Control+2")
        run = page.locator("#run-action-btn")
        paths = '"C:\\A\\1.png" "C:\\A\\2.png" "C:\\A\\3.png" "C:\\A\\v.mp4"'
        page.locator("#add-path-input").fill(paths); page.keyboard.press("Enter"); idle()
        check("pegar varias rutas entre comillas", js("__navaja.state.queue.length") == 4)
        check("lote mezclado: el botón cuenta lo que hará", "(3)" in run.inner_text(), run.inner_text())
        js("__t.fail.add('C:\\\\A\\\\2.png')")
        page.keyboard.press("Control+Enter"); idle(150)
        check("Ctrl+Intro convierte solo lo compatible", js("__t.last('convert_images').paths.length") == 3)
        check("el vídeo no sale como error", js("__navaja.state.queue[3].status") == "idle")
        if args.capturas:
            args.capturas.mkdir(parents=True, exist_ok=True)
            for theme in ("negro", "grafito", "claro", "crema"):
                page.locator(f'[data-theme-pick="{theme}"]').first.evaluate("b => b.click()")
                page.screenshot(path=args.capturas / f"convertir-{theme}.png")
            page.locator('[data-theme-pick="negro"]').first.evaluate("b => b.click()")
        check("ofrece reintentar el que falló", page.locator("#conv-retry-btn").inner_text() == "Reintentar 1")
        js("__t.fail.clear()"); page.locator("#conv-retry-btn").click(); idle(150)
        check("reintentar no rehace los buenos", js("__t.last('convert_images').paths") == ["C:\\A\\2.png"])
        page.locator("#conv-copy-all-btn").click(); idle()
        check("«Copiar resultados» incluye los de antes", js("__t.last('copy_to_clipboard').paths.length") == 3)
        page.locator('[data-ifmt="webp"]').click()
        check("otro formato vuelve a dejar los 3 pendientes", "(3)" in run.inner_text(), run.inner_text())

        page.locator("#add-path-input").fill("C:\\A\\3.jpg"); page.keyboard.press("Enter"); idle()
        page.locator("#img-overwrite").check(); run.click(); idle(150)
        page.locator("#add-path-input").fill("C:\\A\\3.heic"); page.keyboard.press("Enter"); idle()
        run.click(); idle(150)
        check("«Sobrescribir» parcial no pisa a otro del lote", js("[__t.last('convert_images').paths, __t.last('convert_images').overwrite]") == [["C:\\A\\3.heic"], False])
        js("__t.fail.add('clipboard')"); page.locator("[data-copy-idx]").first.click(); idle()
        check("copiar fallido no dice «copiado»", "ocupado" in toast(), toast()); js("__t.fail.clear()")

        page.locator("#clear-queue-btn").click()
        page.locator("#add-path-input").fill('"C:\\A\\a.mp4" "C:\\A\\b.mp4" "C:\\A\\c.mp4"'); page.keyboard.press("Enter"); idle()
        copies = js("__t.count('copy_to_clipboard')"); run.click(); idle(40)
        check("el lote de vídeo dice por dónde va", "1/3" in page.locator("#conv-prog-text").inner_text(), page.locator("#conv-prog-text").inner_text())
        page.locator("#conv-stop-btn").click(); page.wait_for_function("!__navaja.state.busy")
        check("Parar conserva lo hecho y deja el resto", js("__navaja.state.queue.map(q => q.status)") == ["done", "idle", "idle"], js("__navaja.state.queue.map(q => q.status)"))
        check("el resto sigue pendiente", "(2)" in run.inner_text(), run.inner_text())
        run.click(); page.wait_for_function("!__navaja.state.busy")
        check("continuar no repite el primero", js("__t.count('shrink_videos')") == 3)
        check("una sola copia al portapapeles por lote", js("__t.count('copy_to_clipboard')") == copies + 2)

        # ---- PDF ----
        page.keyboard.press("Control+3"); js("__t.fail.add('C:\\\\A\\\\roto.pdf')")
        page.locator("#pdf-add-input").fill('"C:\\A\\p1.pdf" "C:\\A\\roto.pdf" "C:\\A\\p2.pdf"'); page.keyboard.press("Enter"); idle()
        check("un PDF dañado no deja fuera a los demás", js("__navaja.state.pdfList.map(p => p.name)") == ["p1.pdf", "p2.pdf"] and "roto.pdf" in toast(), toast())
        page.locator('[data-pdf-up="1"]').click()
        check("el documento elegido sigue siéndolo al reordenar", js("__navaja.state.pdfList[__navaja.state.pdfActiveIdx].name") == "p1.pdf")
        page.locator('[data-pdf-rm="0"]').click()
        check("y al quitar otro", js("__navaja.state.pdfList[__navaja.state.pdfActiveIdx].name") == "p1.pdf")

        # ---- Memoria, idioma y ventana pequeña ----
        page.close(); page = new_page(); js = page.evaluate
        page.keyboard.press("Control+2")
        check("recuerda el formato", page.locator("#image-format-chips .active").inner_text() == "WEBP")
        check("no recuerda «Sobrescribir»", not page.locator("#img-overwrite").is_checked())
        js("__navaja.setLanguage('en')")
        page.locator("#add-path-input").fill('"C:\\A\\1.png" "C:\\A\\v.mp4"'); page.keyboard.press("Enter"); page.wait_for_timeout(80)
        check("inglés", "Not converted in this mode" in page.locator("#queue-list").inner_text())
        for w, h in ((1280, 800), (960, 600)):
            page.set_viewport_size({"width": w, "height": h})
            check(f"sin desborde horizontal a {w}×{h}", js("document.documentElement.scrollWidth <= innerWidth"))
            if args.capturas:
                page.screenshot(path=args.capturas / f"en-{w}.png")
        check("sin errores de JavaScript", not errors, errors)
        browser.close()

    print(f"\n{check.done - len(check.failed)}/{check.done} comprobaciones")
    raise SystemExit(1 if check.failed else 0)


if __name__ == "__main__":
    main()
