"""Candado de la vista en el explorador: cada carpeta fijada recuerda su último orden.

Mismo montaje que test_ui_diario.py (Edge sin ventana, backend simulado, sin puertos).

    python scripts/test_ui_candado.py [--ui CARPETA] [--capturas CARPETA]
"""

import argparse
from pathlib import Path

from playwright.sync_api import sync_playwright

from test_ui_diario import MOCK, ORIGIN, ROOT, Checks, server

# Descargas (con una subcarpeta) y Docs, con tamaños distintos para distinguir los órdenes
FILES = r"""
(() => {
  const { add } = window.__t;
  add('C:\\A', 'Descargas', true);
  add('C:\\A\\Descargas', 'Dentro', true);
  for (const [dir, big] of [['C:\\A\\Descargas', 'm.txt'], ['C:\\A\\Docs', 'z.txt'], ['C:\\A\\Descargas\\Dentro', 'k.txt']]) {
    add(dir, 'a.txt', false, 10); add(dir, big, false, 9000); add(dir, 'y.txt', false, 500);
  }
  // Windows no distingue mayúsculas
  window.__t.fs.set('C:\\A\\DESCARGAS', window.__t.fs.get('C:\\A\\Descargas'));
})();
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ui", type=Path, default=ROOT / "crates/navaja-desktop/ui")
    ap.add_argument("--capturas", type=Path)
    args = ap.parse_args()
    check = Checks()

    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True)
        ctx = browser.new_context(viewport={"width": 1280, "height": 800})
        ctx.set_default_timeout(5000)
        ctx.route("**/*", server(args.ui))
        ctx.add_init_script(MOCK + FILES)
        errors = []

        def new_page():
            page = ctx.new_page()
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.goto(ORIGIN + "/")
            page.wait_for_function("__navaja.state.uiMounted")
            return page

        page = new_page()
        tab = "__navaja.state.tabs.find(t => t.id === __navaja.state.activeTabId)"
        idle = lambda p=None: (p or page).wait_for_timeout(80)

        def go(path, p=None):
            p = p or page
            p.keyboard.press("Control+l")
            p.locator("#fx-path-input").fill(path)
            p.keyboard.press("Enter")
            idle(p)

        def view(p=None):
            return (p or page).evaluate(f"(() => {{ const t = {tab}; return [t.sort, t.sortDir, t.dirsFirst]; }})()")

        def order(p=None):
            return (p or page).evaluate(f"{tab}.filtered.map(e => e.name)")

        def sort(key):
            page.locator(f'#fx-cols-head [data-sort="{key}"]').click()
            idle()

        lock = page.locator("#fx-lock-btn")
        pressed = lambda: lock.get_attribute("aria-pressed")
        toast = lambda: page.locator("#toast").inner_text()
        NAME, SIZE = ["nombre", 1, True], ["tamano", 1, True]
        DL, DOCS, IN = "C:\\A\\Descargas", "C:\\A\\Docs", "C:\\A\\Descargas\\Dentro"

        go(DL)
        check("el candado empieza abierto", pressed() == "false")
        sort("tamano")
        check("ordena por tamaño, los grandes primero", order() == ["Dentro", "m.txt", "y.txt", "a.txt"], order())
        check("la flecha de «grande primero» baja", "↓" in page.locator('#fx-cols-head [data-sort="tamano"]').inner_text())
        go(DOCS)
        check("abierto: la vista general sigue a la última usada", view() == SIZE, view())

        go(DL)
        lock.click()
        check("cerrar el candado lo dice y no abre la ruta", pressed() == "true" and "recordará" in toast() and page.locator("#fx-path-form").is_hidden(), toast())
        go(DOCS); sort("nombre")
        go(DL)
        check("cambiar el orden fuera no afecta a la carpeta fijada", view() == SIZE, view())
        go(IN)
        check("la subcarpeta usa la general, no la hereda", (view(), pressed()) == (NAME, "false"), view())
        sort("tipo"); go(DL)
        check("cambiar el orden dentro tampoco la afecta", view() == SIZE, view())

        sort("tamano")
        page.locator("#fx-dirs-first-btn").click(); idle()
        check("con el candado cerrado los cambios se ven al momento", (view(), order()) == (["tamano", -1, False], ["a.txt", "y.txt", "Dentro", "m.txt"]), order())
        go(DOCS)
        check("y no contagian a la general", view() == ["tipo", 1, True], view())
        go(DL)
        check("la fijada guarda el último cambio sin abrir y cerrar", view() == ["tamano", -1, False], view())
        go(DOCS); go("C:\\A\\DESCARGAS\\")
        check("abre la ruta en mayúsculas", page.evaluate(f"{tab}.path") == "C:\\A\\DESCARGAS")
        check("da igual cómo se escriba la ruta", (pressed(), view()) == ("true", ["tamano", -1, False]), view())
        go(DL)

        page.locator(".fx-row", has=page.get_by_text("y.txt", exact=True)).locator(".fx-name-text").click()
        sort("nombre")
        check("reordenar conserva la selección", page.evaluate(f"[...{tab}.selected]") == [DL + "\\y.txt"])
        sort("tamano")

        # Otra pestaña y otra ventana en la misma carpeta
        page.locator("#fx-tab-add").click(); idle()
        check("otra pestaña abre la carpeta con su vista", view() == ["tamano", 1, False], view())
        sort("nombre")
        page.locator("#fx-tab-list [data-tab-id]").first.click(); idle()
        check("la primera pestaña se pone al día al volver", view() == ["nombre", 1, False], view())
        other = new_page()
        go(DL, other)
        check("al reiniciar conserva la vista fijada", (view(other), other.locator("#fx-lock-btn").get_attribute("aria-pressed")) == (["nombre", 1, False], "true"), view(other))
        go(DOCS, other)
        check("al reiniciar conserva la general", view(other) == ["tipo", 1, True], view(other))
        go(DL, other)
        other.locator('#fx-cols-head [data-sort="tamano"]').click(); idle(other); idle()
        check("otra ventana actualiza esta", view() == ["tamano", 1, False], view())
        other.close()

        if args.capturas:
            args.capturas.mkdir(parents=True, exist_ok=True)
            for theme in ("negro", "grafito", "claro", "crema"):
                page.locator(f'[data-theme-pick="{theme}"]').first.evaluate("b => b.click()")
                page.locator(".fx-main").screenshot(path=args.capturas / f"candado-{theme}.png")
        page.set_viewport_size({"width": 960, "height": 600}); idle()
        box, path = lock.bounding_box(), page.locator("#fx-path-box").bounding_box()
        check("a 960×600 el candado sigue a la vista", box["x"] + box["width"] <= path["x"] + path["width"] + 1 and box["width"] == 24, box)
        name = page.locator("#fx-breadcrumbs .current").bounding_box()
        check("y no tapa el nombre de la carpeta", name["x"] + name["width"] <= box["x"] + 1, (name, box))
        page.keyboard.press("Control+l")
        check("se puede editar la ruta con el candado al lado", page.locator("#fx-path-input").bounding_box()["width"] > 100)
        page.keyboard.press("Escape"); idle()

        page.keyboard.press("Control+Shift+f"); page.keyboard.type("alfa"); page.wait_for_timeout(250)
        before = view(); sort("nombre")
        check("en los resultados de búsqueda no se toca la vista", view() == before, view())
        page.locator("#fx-filter-clear").click(); page.wait_for_timeout(100)

        # La vista fijada acompaña a la carpeta y a las de dentro
        locked = lambda: sorted(page.evaluate("[...__navaja.state.views.locked.keys()]"))
        saved = lambda: sorted(page.evaluate("Object.keys(JSON.parse(localStorage.getItem('navaja_views')).locked)"))
        item = lambda name: page.locator(".fx-row", has=page.get_by_text(name, exact=True)).locator(".fx-name-text")
        page.evaluate("__t.fs.delete('C:\\\\A\\\\DESCARGAS')")
        go(DL)
        pinned = view()
        go(IN); lock.click(); idle(); inner = view()
        go("C:\\A")
        item("Descargas").click(); page.keyboard.press("F2"); idle()
        page.keyboard.press("Control+a"); page.keyboard.type("Bajadas"); page.keyboard.press("Enter"); idle()
        check("renombrar lleva la vista fijada, y la de la subcarpeta", locked() == ["c:\\a\\bajadas", "c:\\a\\bajadas\\dentro"], locked())
        check("y queda guardado", saved() == locked(), saved())
        go("C:\\A\\Bajadas")
        check("la carpeta renombrada se abre con su vista y su candado", (view(), pressed()) == (pinned, "true"), view())
        go("C:\\A\\Bajadas\\Dentro")
        check("la de dentro también", (view(), pressed()) == (inner, "true"), view())
        go("C:\\A")
        # La segunda ventana comparte el disco y la pila del motor, pero no la memoria de la UI.
        other = new_page()
        def copy_backend(src, dst):
            snapshot = src.evaluate("({entries: [...__t.fs], undo: __t.undo})")
            dst.evaluate("""({entries, undo}) => {
              __t.fs.clear();
              for (const [k,v] of entries) __t.fs.set(k, v);
              __t.undo = undo;
            }""", snapshot)
        copy_backend(page, other)
        other.locator("#fx-viewport").focus(); other.keyboard.press("Control+z"); idle(other)
        copy_backend(other, page)
        other.close()
        page.keyboard.press("F5"); idle()
        check("deshacer desde otra ventana restaura ambos candados", locked() == ["c:\\a\\descargas", "c:\\a\\descargas\\dentro"], locked())
        check("la ruta restaurada también persiste", saved() == locked(), saved())

        item("Descargas").click(); page.keyboard.press("Control+x"); go(DOCS)
        page.locator("#fx-viewport").focus(); page.keyboard.press("Control+v"); idle(); idle()
        check("mover la carpeta lleva sus vistas", locked() == ["c:\\a\\docs\\descargas", "c:\\a\\docs\\descargas\\dentro"], locked())
        page.keyboard.press("Control+z"); idle()
        check("y deshacer el movimiento las devuelve", locked() == ["c:\\a\\descargas", "c:\\a\\descargas\\dentro"], locked())

        go(DOCS); lock.click(); idle(); sort("nombre"); docs = view()
        page.evaluate(r"""() => { __t.batch = [['C:\\A\\Descargas', 'C:\\A\\Docs'], ['C:\\A\\Docs', 'C:\\A\\Descargas']];
          __navaja.openBatchRenameModal(['C:\\A\\Descargas', 'C:\\A\\Docs']); }"""); idle()
        page.evaluate("__navaja.applyBatchRename()"); idle()
        go(DOCS); a = view(); go(DL)
        check("un lote que cruza dos nombres cruza sus vistas", (a, view()) == (pinned, docs), (a, view()))
        page.locator("#fx-viewport").focus(); page.keyboard.press("Control+z"); idle()
        go(DL)
        check("y al deshacerlo cada una recupera la suya", view() == pinned, view())
        go(DOCS); lock.click(); idle(); go(IN); lock.click(); idle(); go(DL)

        # «Descargas 2» no cuelga de «Descargas»
        page.evaluate("__t.add('C:\\\\A', 'Descargas 2', true)")
        go("C:\\A\\Descargas 2"); lock.click(); idle(); go("C:\\A")
        item("Descargas").click(); page.keyboard.press("F2"); idle()
        page.keyboard.press("Control+a"); page.keyboard.type("Otra"); page.keyboard.press("Enter"); idle()
        check("no arrastra a otra carpeta de nombre parecido", locked() == ["c:\\a\\descargas 2", "c:\\a\\otra"], locked())
        page.locator("#fx-viewport").focus(); page.keyboard.press("Control+z"); idle()
        go("C:\\A\\Descargas 2"); lock.click(); idle(); go(DL)

        lock.click(); idle()
        check("abrir el candado vuelve a la general", (pressed(), view()) == ("false", ["tipo", 1, True]) and "general" in toast(), view())
        page.evaluate("__navaja.setLanguage('en')")
        check("inglés", lock.get_attribute("aria-label") == "Always remember this folder's order", lock.get_attribute("aria-label"))

        for bad in ("{", '{"general":{"sort":"x"},"locked":{"c:\\\\a":7}}'):
            page.evaluate("v => localStorage.setItem('navaja_views', v)", bad)
            again = new_page()
            check("una vista guardada ilegible no rompe nada", view(again) == NAME and len(order(again)) > 0, view(again))
            again.close()
        check("sin errores de JavaScript", not errors, errors)
        browser.close()

    print(f"\n{check.done - len(check.failed)}/{check.done} comprobaciones")
    raise SystemExit(1 if check.failed else 0)


if __name__ == "__main__":
    main()
