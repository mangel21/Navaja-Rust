(() => {
  "use strict";

  const invoke = window.__TAURI__?.core?.invoke;
  const listen = window.__TAURI__?.event?.listen;

  const ROW_H = 30;
  const OVERSCAN = 10;

  let nextTabId = 1;
  function makeTab(dir = "") {
    return {
      id: nextTabId++,
      path: dir,
      parent: null,
      history: [],
      histIndex: -1,
      sort: "nombre",
      sortDir: 1,
      entries: [],
      filtered: [],
      filterQuery: "",
      searchMode: false,
      searchQuery: "",
      selected: new Set(),
      anchor: -1,
      focus: -1,
      scrollTop: 0,
      elapsedMs: 0,
    };
  }

  const state = {
    view: "files",
    theme: localStorage.getItem("navaja_theme") || "negro",
    collapsed: localStorage.getItem("navaja_rail_collapsed") === "1",
    quickLookOpen: true,
    quickLookReqId: 0,
    system: null,
    boot: null,
    capabilitiesLoaded: false,
    placesLoaded: false,
    trayMode: false,
    muted: false,
    viewerOnly: new URLSearchParams(location.search).get("viewer") === "1",

    // Visor de foto/vídeo (descriptor versionado + ffprobe solapado)
    viewerReqId: 0,
    viewerDesc: null,
    viewerPlan: null,
    viewerFrameVerified: false,
    viewerAudioBytes: null,
    viewerError: null,
    viewerFirstMarkSent: false,

    // Arrastre temprano (deduplicado antes/después del montaje)
    uiMounted: false,
    earlyDragActive: false,
    earlyDropQueue: [],

    // Archivos (tabs + virtualized list)
    tabs: [makeTab("")],
    activeTabId: 1,
    searchDebounce: null,
    dirLoading: false,

    // Convertir
    mode: "image",
    queue: [],
    imageFormat: "jpg",
    videoPreset: "discord",
    videoFormat: "mp4",
    busy: false,

    // PDF
    pdfList: [],      // { path, name, pages, bytes, title, author, producer, encrypted }
    pdfActiveIdx: 0,
    pdfOp: "merge",   // merge | extract | rotate
    pdfDeg: 90,
    pdfBusy: false,
    pdfLastOutput: null,

    // Modal
    modalResolve: null,
  };

  const $ = (id) => document.getElementById(id);
  const activeTab = () => state.tabs.find((t) => t.id === state.activeTabId) || state.tabs[0];

  let toastTimer = null;
  function showToast(message, kind = "") {
    const el = $("toast");
    el.textContent = message;
    el.className = "toast" + (kind ? ` ${kind}` : "");
    el.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { el.hidden = true; }, 3200);
  }

  function formatMs(ms) {
    if (ms == null || Number.isNaN(ms)) return "—";
    return ms < 1000 ? `${ms.toFixed(1)} ms` : `${(ms / 1000).toFixed(2)} s`;
  }

  function formatBytes(bytes) {
    if (bytes == null) return "—";
    let n = bytes;
    const units = ["B", "KB", "MB", "GB", "TB"];
    let i = 0;
    while (n >= 1024 && i < units.length - 1) { n /= 1024; i++; }
    return i === 0 || n >= 100 ? `${Math.round(n)} ${units[i]}` : `${n.toFixed(1).replace(".", ",")} ${units[i]}`;
  }

  function formatDate(unixSec) {
    if (!unixSec) return "—";
    const d = new Date(unixSec * 1000);
    const pad = (x) => String(x).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  function escapeHtml(text) {
    return String(text ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function tabDisplayTitle(path) {
    if (!path) return "Inicio";
    const clean = path.replace(/[\\/]+$/, "");
    if (/^[A-Za-z]:$/.test(clean)) return clean + "\\";
    const parts = clean.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  function iconSvgForEntry(e) {
    if (e.is_dir) {
      return `<svg class="fx-ico k-dir" viewBox="0 0 16 16"><path d="M1.8 4h4.2l1.6 1.6H14.2v7.6H1.8z" fill="none" stroke="currentColor" stroke-width="1.4"/></svg>`;
    }
    const cls = e.kind ? `k-${e.kind}` : "";
    return `<svg class="fx-ico ${cls}" viewBox="0 0 16 16"><path d="M3.5 2h6l3 3v9h-9z" fill="none" stroke="currentColor" stroke-width="1.35"/><path d="M9.5 2v3h3" fill="none" stroke="currentColor" stroke-width="1.35"/></svg>`;
  }

  // ========= TEMA Y RAIL =========
  function applyTheme(name) {
    const valid = ["negro", "grafito", "claro", "crema"].includes(name) ? name : "negro";
    state.theme = valid;
    document.documentElement.setAttribute("data-theme", valid);
    localStorage.setItem("navaja_theme", valid);
    document.querySelectorAll("[data-theme-pick]").forEach((el) => {
      el.classList.toggle("active", el.dataset.themePick === valid);
    });
    if (invoke) {
      invoke("set_window_theme", { theme: valid }).catch(() => {});
    }
  }

  function applyRailState() {
    $("shell").classList.toggle("collapsed", state.collapsed);
    localStorage.setItem("navaja_rail_collapsed", state.collapsed ? "1" : "0");
  }

  function markTiming(label) {
    if (invoke) {
      return invoke("mark_timing_event", { label }).catch(() => {});
    }
  }

  function updateTopbar() {
    const badge = $("topbar-badge");
    const toolsBtn = $("topbar-tools-btn");
    const newViewerBtn = $("topbar-new-viewer-btn");
    const trayBtn = $("topbar-tray-btn");
    trayBtn.setAttribute("aria-pressed", state.trayMode ? "true" : "false");
    if (state.view === "viewer" && state.viewerDesc) {
      $("topbar-title").textContent = state.viewerDesc.name;
      toolsBtn.hidden = !state.viewerOnly;
      newViewerBtn.hidden = false;
      if (state.viewerDesc.cloud_only) {
        badge.textContent = "CLOUD_ONLY";
        badge.hidden = false;
      } else if (state.viewerPlan) {
        const label =
          state.viewerPlan.plan === "transcode_hevc" ? "HEVC → H.264" :
          state.viewerPlan.plan === "remux_audio" ? "Audio → AAC" :
          state.viewerPlan.plan === "direct" ? `Directo · ${state.viewerPlan.video_codec.toUpperCase()}` :
          "Transcodificado";
        badge.textContent = label;
        badge.hidden = false;
      } else {
        badge.textContent = (state.viewerDesc.ext || "VISOR").toUpperCase();
        badge.hidden = false;
      }
    } else {
      $("topbar-title").textContent =
        state.view === "files" ? "Archivos" :
        state.view === "convert" ? "Convertir" :
        state.view === "pdf" ? "PDF" : "Sistema";
      badge.hidden = true;
      toolsBtn.hidden = true;
      newViewerBtn.hidden = true;
    }
  }

  function setView(view) {
    state.view = view;
    if (view !== "viewer" && state.viewerOnly) {
      state.viewerOnly = false;
      $("shell").classList.remove("viewer-only");
    }
    document.querySelectorAll(".nav-item").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.view === view);
    });
    document.querySelectorAll(".view").forEach((sec) => {
      sec.classList.toggle("active", sec.id === `view-${view}`);
    });
    updateTopbar();
    if (view === "files") {
      const tab = activeTab();
      if (!tab.path && tab.entries.length === 0 && !state.dirLoading) {
        loadTabDirectory(tab, state.boot?.default_dir || "");
      } else {
        renderVirtualRows();
      }
      if (!state.placesLoaded) loadPlacesAndDrivesDeferred();
    } else if (view === "system") {
      if (!state.capabilitiesLoaded) loadSystemStatus();
    }
  }

  // ========= MODAL LIGERO =========
  function askInputModal(title, initialValue) {
    return new Promise((resolve) => {
      state.modalResolve = resolve;
      $("modal-title").textContent = title;
      $("modal-input").value = initialValue || "";
      $("modal-backdrop").hidden = false;
      requestAnimationFrame(() => {
        const inp = $("modal-input");
        inp.focus();
        const dot = initialValue ? initialValue.lastIndexOf(".") : -1;
        if (dot > 0) inp.setSelectionRange(0, dot);
        else inp.select();
      });
    });
  }

  function closeModal(value) {
    $("modal-backdrop").hidden = true;
    const fn = state.modalResolve;
    state.modalResolve = null;
    if (fn) fn(value);
  }

  // ========= ARCHIVOS: PESTAÑAS, VIRTUALIZACIÓN Y QUICK LOOK =========
  function renderTabs() {
    const list = $("fx-tab-list");
    list.innerHTML = state.tabs
      .map((t) => {
        const isAct = t.id === state.activeTabId;
        const closeBtn = state.tabs.length > 1
          ? `<button class="fx-tab-close" data-close-tab="${t.id}" type="button" title="Cerrar pestaña (Ctrl+W)">&times;</button>`
          : "";
        return `
          <div class="fx-tab ${isAct ? "active" : ""}" data-tab-id="${t.id}" title="${escapeHtml(t.path || "Inicio")}">
            <span class="fx-tab-title">${escapeHtml(tabDisplayTitle(t.path))}</span>
            ${closeBtn}
          </div>`;
      })
      .join("");
  }

  function renderBreadcrumbs(path) {
    const box = $("fx-breadcrumbs");
    if (!path) {
      box.innerHTML = "";
      return;
    }
    const clean = path.replace(/[\\/]+$/, "");
    const parts = clean.split(/[\\/]/).filter(Boolean);
    const crumbs = [];
    let acc = "";
    parts.forEach((seg, idx) => {
      if (idx === 0 && /^[A-Za-z]:$/.test(seg)) {
        acc = seg + "\\";
      } else {
        acc = acc.endsWith("\\") ? acc + seg : `${acc}\\${seg}`;
      }
      const isLast = idx === parts.length - 1;
      crumbs.push(
        `<button class="fx-crumb ${isLast ? "current" : ""}" data-crumb="${escapeHtml(acc)}" type="button">${escapeHtml(idx === 0 ? seg + "\\" : seg)}</button>`
      );
      if (!isLast) crumbs.push(`<span class="fx-crumb-sep">/</span>`);
    });
    box.innerHTML = crumbs.join("");
  }

  function enterPathEdit() {
    const tab = activeTab();
    $("fx-breadcrumbs").hidden = true;
    $("fx-path-form").hidden = false;
    const inp = $("fx-path-input");
    inp.value = tab.path;
    inp.focus();
    inp.select();
  }

  function exitPathEdit() {
    $("fx-path-form").hidden = true;
    $("fx-breadcrumbs").hidden = false;
  }

  function syncSidebarHighlights(currentPath) {
    const norm = (currentPath || "").replace(/[\\/]+$/, "").toLowerCase();
    document.querySelectorAll(".fx-place-btn").forEach((b) => {
      const target = (b.dataset.goPath || "").replace(/[\\/]+$/, "").toLowerCase();
      b.classList.toggle("active", target && target === norm);
    });
  }

  function applyLocalFilter(tab) {
    const q = tab.filterQuery.trim().toLowerCase();
    if (!q || tab.searchMode) {
      tab.filtered = tab.entries;
    } else {
      const tokens = q.split(/\s+/).filter(Boolean);
      tab.filtered = tab.entries.filter((e) => {
        const lower = e.name.toLowerCase();
        return tokens.every((tk) => lower.includes(tk));
      });
    }
    if (tab.sortDir === -1 && !tab.searchMode) {
      const dirs = tab.filtered.filter((e) => e.is_dir).reverse();
      const files = tab.filtered.filter((e) => !e.is_dir).reverse();
      tab.filtered = dirs.concat(files);
    }
  }

  async function loadTabDirectory(tab, path, opts = {}) {
    if (!invoke) return;
    const pushHistory = opts.pushHistory !== false;
    state.dirLoading = true;
    try {
      const res = await invoke("list_directory", { path, sort: tab.sort });
      const keepSearch = tab.searchMode || document.activeElement === $("fx-filter-input");
      const pendingQuery = tab.searchMode ? ($("fx-filter-input").value || tab.searchQuery) : tab.filterQuery;

      if (pushHistory && tab.path && tab.path !== res.path) {
        tab.history = tab.history.slice(0, tab.histIndex + 1);
        tab.history.push(res.path);
        tab.histIndex = tab.history.length - 1;
      } else if (tab.history.length === 0) {
        tab.history = [res.path];
        tab.histIndex = 0;
      }
      tab.path = res.path;
      tab.parent = res.parent;
      tab.entries = res.entries;
      tab.elapsedMs = res.elapsed_ms;
      tab.selected.clear();
      tab.anchor = -1;
      tab.focus = -1;
      tab.scrollTop = 0;
      if (!keepSearch) {
        tab.searchMode = false;
        tab.searchQuery = "";
        tab.filterQuery = "";
      } else if (tab.searchMode) {
        tab.searchQuery = pendingQuery;
      } else {
        tab.filterQuery = pendingQuery;
      }
      applyLocalFilter(tab);
      if (tab.id === state.activeTabId) {
        syncActiveTabUI({ preserveFilterInput: keepSearch });
        if (tab.searchMode && pendingQuery.trim()) {
          runDeepSearch(tab, pendingQuery);
        }
      } else {
        renderTabs();
      }
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      state.dirLoading = false;
    }
  }

  async function runDeepSearch(tab, pattern) {
    const q = pattern.trim();
    const searchRoot = tab.path || state.boot?.default_dir || "";
    if (!q) {
      loadTabDirectory(tab, searchRoot, { pushHistory: false });
      return;
    }
    const seq = (tab.searchSeq = (tab.searchSeq || 0) + 1);
    tab.searchMode = true;
    tab.searchQuery = q;
    try {
      const res = await invoke("search_directory", {
        root: searchRoot,
        pattern: q,
        limit: 1000,
      });
      if (tab.searchSeq !== seq) return;
      tab.searchMode = true;
      tab.searchQuery = $("fx-filter-input").value.trim() || q;
      tab.elapsedMs = res.elapsed_ms;
      tab.entries = res.results.map((r) => ({
        name: r.name,
        full_path: r.path,
        folder: r.folder,
        is_dir: false,
        size: 0,
        human_size: "—",
        modified: 0,
        ext: r.ext,
        kind: r.kind,
      }));
      tab.filtered = tab.entries;
      tab.selected.clear();
      tab.anchor = -1;
      tab.focus = -1;
      tab.scrollTop = 0;
      if (tab.id === state.activeTabId) {
        syncActiveTabUI({ preserveFilterInput: true });
      }
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  function syncActiveTabUI(opts = {}) {
    const tab = activeTab();
    renderTabs();
    renderBreadcrumbs(tab.path);
    exitPathEdit();
    syncSidebarHighlights(tab.path);

    $("fx-back-btn").disabled = tab.histIndex <= 0;
    $("fx-fwd-btn").disabled = tab.histIndex >= tab.history.length - 1;
    $("fx-up-btn").disabled = !tab.parent;
    $("files-timing").textContent = formatMs(tab.elapsedMs);
    $("files-count").textContent = tab.searchMode
      ? `${tab.filtered.length} coincidencias`
      : `${tab.filtered.length} elementos`;

    const fbox = $("fx-filter-box");
    const finput = $("fx-filter-input");
    const keepFocus = opts.preserveFilterInput || document.activeElement === finput;
    fbox.dataset.mode = tab.searchMode ? "deep" : "filter";
    finput.placeholder = tab.searchMode
      ? "Buscar recursivo (*patron*)"
      : "Filtrar carpeta (Ctrl+F)";
    if (!keepFocus) {
      finput.value = tab.searchMode ? tab.searchQuery : tab.filterQuery;
    }
    $("fx-filter-clear").hidden = !(tab.searchMode || finput.value);

    const head = $("fx-cols-head");
    head.classList.toggle("search-cols", tab.searchMode);
    head.querySelector(".col-folder").hidden = !tab.searchMode;
    head.querySelectorAll(".fx-col-btn").forEach((b) => {
      const active = b.dataset.sort === tab.sort;
      b.classList.toggle("active", active);
      const ind = b.querySelector(".sort-ind");
      if (ind) ind.textContent = active ? (tab.sortDir === 1 ? "↑" : "↓") : "";
    });

    const vp = $("fx-viewport");
    vp.scrollTop = tab.scrollTop;
    renderVirtualRows();
    updateSelectionUI();
  }

  function renderVirtualRows() {
    const tab = activeTab();
    const items = tab.filtered;
    const vp = $("fx-viewport");
    const spacer = $("fx-spacer");
    const rowsEl = $("fx-rows");
    const emptyEl = $("fx-empty");

    if (items.length === 0) {
      spacer.style.height = "0px";
      rowsEl.innerHTML = "";
      emptyEl.hidden = false;
      emptyEl.textContent = tab.searchMode
        ? "Sin coincidencias en subcarpetas."
        : tab.filterQuery
        ? "Ningún archivo coincide con el filtro."
        : "Esta carpeta está vacía.";
      return;
    }

    emptyEl.hidden = true;
    const totalH = items.length * ROW_H;
    spacer.style.height = `${totalH}px`;

    const viewH = vp.clientHeight || 600;
    const scrollTop = vp.scrollTop;
    const startIdx = Math.max(0, Math.floor(scrollTop / ROW_H) - OVERSCAN);
    const endIdx = Math.min(items.length, Math.ceil((scrollTop + viewH) / ROW_H) + OVERSCAN);

    rowsEl.style.transform = `translateY(${startIdx * ROW_H}px)`;
    const searchCls = tab.searchMode ? " search-cols" : "";

    let html = "";
    for (let i = startIdx; i < endIdx; i++) {
      const e = items[i];
      const sel = tab.selected.has(e.full_path) ? " selected" : "";
      const foc = tab.focus === i ? " focused" : "";
      const dirCls = e.is_dir ? " is-dir" : "";
      const typeLabel = e.is_dir ? "CARPETA" : (e.ext || "ARCHIVO").toUpperCase();
      const folderCell = tab.searchMode
        ? `<div class="fx-cell folder-cell mono" title="${escapeHtml(e.folder || "")}">${escapeHtml(e.folder || "")}</div>`
        : "";
      html += `
        <div class="fx-row${searchCls}${sel}${foc}${dirCls}" data-idx="${i}" role="option" aria-selected="${sel ? "true" : "false"}">
          <div class="fx-cell name-cell" title="${escapeHtml(e.full_path)}">
            ${iconSvgForEntry(e)}
            <span class="fx-name-text">${escapeHtml(e.name)}</span>
          </div>
          ${folderCell}
          <div class="fx-cell"><span class="file-ext-tag">${escapeHtml(typeLabel)}</span></div>
          <div class="fx-cell num mono">${escapeHtml(e.human_size)}</div>
          <div class="fx-cell num mono">${e.modified ? escapeHtml(formatDate(e.modified)) : "—"}</div>
        </div>`;
    }
    rowsEl.innerHTML = html;
  }

  function getSelectedEntries(tab) {
    if (tab.selected.size === 0) return [];
    return tab.filtered.filter((e) => tab.selected.has(e.full_path));
  }

  function ensureIndexVisible(idx) {
    const vp = $("fx-viewport");
    const top = idx * ROW_H;
    const bot = top + ROW_H;
    if (top < vp.scrollTop) vp.scrollTop = top;
    else if (bot > vp.scrollTop + vp.clientHeight) vp.scrollTop = bot - vp.clientHeight;
  }

  function updateSelectionUI() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    const n = sel.length;
    const hasOne = n === 1;
    const focused = tab.focus >= 0 && tab.focus < tab.filtered.length ? tab.filtered[tab.focus] : sel[0] || null;

    $("fx-rename-btn").disabled = !hasOne;
    $("fx-trash-btn").disabled = n === 0;

    const totalSize = sel.reduce((acc, e) => acc + (e.is_dir ? 0 : (e.size || 0)), 0);
    $("fx-sel-status").textContent = n === 0
      ? "Sin selección"
      : n === 1
      ? `1 seleccionado · ${sel[0].is_dir ? "carpeta" : formatBytes(sel[0].size)}`
      : `${n} seleccionados · ${formatBytes(totalSize)}`;

    const convFiles = sel.filter((e) => !e.is_dir && (e.kind === "image" || e.kind === "video"));
    const pdfFiles = sel.filter((e) => !e.is_dir && e.kind === "pdf");
    $("fx-send-convert-btn").hidden = convFiles.length === 0;
    $("fx-send-convert-btn").textContent = convFiles.length > 1
      ? `A Convertir (${convFiles.length})`
      : "A Convertir";
    $("fx-send-pdf-btn").hidden = pdfFiles.length === 0;
    $("fx-send-pdf-btn").textContent = pdfFiles.length > 1
      ? `A PDF (${pdfFiles.length})`
      : "A PDF";

    $("detail-open-btn").disabled = !focused;
    $("detail-reveal-btn").disabled = !focused;
    $("detail-copy-btn").disabled = n === 0;
    $("detail-trash-btn").disabled = n === 0;
    $("detail-hash-btn").disabled = !focused || focused.is_dir;
    $("detail-send-convert").disabled = convFiles.length === 0;
    $("detail-send-pdf").disabled = pdfFiles.length === 0;

    renderQuickLook(focused);
  }

  async function renderQuickLook(entry) {
    $("detail-hash-box").hidden = true;
    const reqId = ++state.quickLookReqId;

    if (!entry) {
      $("file-detail-empty").hidden = false;
      $("file-detail-body").hidden = true;
      $("ql-timing").textContent = "";
      return;
    }

    $("file-detail-empty").hidden = true;
    $("file-detail-body").hidden = false;
    $("detail-name").textContent = entry.name;
    $("detail-path").textContent = entry.full_path;
    $("ql-stage").hidden = true;
    $("ql-img-wrap").hidden = true;
    $("ql-text").hidden = true;
    $("ql-pdf-card").hidden = true;

    const baseRows = [
      ["Tipo", entry.is_dir ? "Carpeta" : entry.kind || "archivo"],
      ["Extensión", entry.is_dir ? "—" : (entry.ext || "—").toUpperCase()],
      ["Tamaño", entry.human_size],
    ];
    $("detail-kv").innerHTML = baseRows.map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");

    if (!state.quickLookOpen || entry.is_dir || !invoke) {
      $("ql-timing").textContent = "";
      return;
    }

    try {
      const ql = await invoke("quick_look", { path: entry.full_path });
      if (reqId !== state.quickLookReqId) return;
      $("ql-timing").textContent = formatMs(ql.elapsed_ms);

      const rows = [...baseRows];
      if (ql.media_url && ql.kind === "image") {
        $("ql-img").src = ql.media_url;
        $("ql-img-wrap").hidden = false;
        $("ql-stage").hidden = false;
      }
      if (ql.image) {
        rows.push(["Dimensiones", `${ql.image.width} × ${ql.image.height}`]);
        rows.push(["Canal alfa", ql.image.has_alpha ? "Sí" : "No"]);
      } else if (ql.pdf) {
        $("ql-pdf-pages").textContent = `${ql.pdf.pages} página${ql.pdf.pages === 1 ? "" : "s"}`;
        $("ql-pdf-title").textContent = ql.pdf.title || ql.name;
        $("ql-pdf-card").hidden = false;
        $("ql-stage").hidden = false;
        rows.push(["Páginas", String(ql.pdf.pages)]);
        if (ql.pdf.author) rows.push(["Autor", ql.pdf.author]);
        if (ql.pdf.producer) rows.push(["Productor", ql.pdf.producer]);
        if (ql.pdf.encrypted) rows.push(["Protección", "Cifrado"]);
      } else if (ql.video) {
        rows.push(["Resolución", `${ql.video.width} × ${ql.video.height}`]);
        rows.push(["Duración", `${ql.video.duration_secs.toFixed(1)} s`]);
        rows.push(["FPS", `${ql.video.fps.toFixed(2)}`]);
        rows.push(["Códec", ql.video.video_codec.toUpperCase()]);
        if (ql.video.is_hdr) rows.push(["Rango", "HDR"]);
      } else if (ql.text_preview != null) {
        $("ql-text").textContent = ql.text_preview + (ql.text_truncated ? "\n\n[… truncado a 16 KB]" : "");
        $("ql-text").hidden = false;
        $("ql-stage").hidden = false;
      }
      if (ql.error) rows.push(["Aviso", ql.error]);
      $("detail-kv").innerHTML = rows.map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");
    } catch (_) {}
  }

  function toggleQuickLook() {
    state.quickLookOpen = !state.quickLookOpen;
    $("fx-shell").dataset.preview = state.quickLookOpen ? "true" : "false";
    $("fx-quicklook-btn").setAttribute("aria-pressed", state.quickLookOpen ? "true" : "false");
    updateSelectionUI();
  }

  // ========= OPERACIONES DE ARCHIVOS (Win32) =========
  async function actionRenameSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (sel.length !== 1) return;
    const entry = sel[0];
    const nextName = await askInputModal("Renombrar elemento", entry.name);
    if (!nextName || nextName.trim() === entry.name) return;
    try {
      await invoke("rename_file", { path: entry.full_path, newName: nextName.trim() });
      showToast(`Renombrado a «${nextName.trim()}»`, "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function actionCreateFolder() {
    const tab = activeTab();
    if (!tab.path) return;
    const name = await askInputModal("Nueva carpeta", "Nueva carpeta");
    if (!name || !name.trim()) return;
    try {
      await invoke("create_directory", { parent: tab.path, name: name.trim() });
      showToast(`Carpeta «${name.trim()}» creada`, "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function actionTrashSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (!sel.length) return;
    try {
      const count = await invoke("trash_files", { paths: sel.map((e) => e.full_path) });
      showToast(`${count} elemento${count === 1 ? "" : "s"} enviado${count === 1 ? "" : "s"} a la Papelera`, "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function actionCopySelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (!sel.length) return;
    try {
      await invoke("copy_to_clipboard", { paths: sel.map((e) => e.full_path) });
      showToast(`${sel.length} archivo${sel.length === 1 ? "" : "s"} copiado${sel.length === 1 ? "" : "s"} (CF_HDROP)`, "ok");
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  // ========= VISOR INTEGRADO (FOTO / VIDEO CON DESCRIPTOR VERSIONADO Y FFPROBE SOLAPADO) =========
  function verifyVideoFrameAndMark(videoEl, reqId, desc, onReady = null) {
    const checkFrame = () => {
      if (state.viewerReqId !== reqId) return;
      if (videoEl.readyState >= 2 && videoEl.videoWidth > 0 && videoEl.videoHeight > 0) {
        try {
          const canvas = document.createElement("canvas");
          canvas.width = 4;
          canvas.height = 4;
          const ctx = canvas.getContext("2d");
          ctx.drawImage(videoEl, 0, 0, 4, 4);
          const data = ctx.getImageData(0, 0, 4, 4).data;
          const nonBlank = data.some((x, idx) => idx % 4 !== 3 && x > 20);
          state.viewerFrameVerified = nonBlank;
        } catch (_) {
          state.viewerFrameVerified = true;
        }
        if (typeof videoEl.webkitAudioDecodedByteCount === "number") {
          state.viewerAudioBytes = videoEl.webkitAudioDecodedByteCount;
        }
        $("viewer-info").textContent = `${videoEl.videoWidth}×${videoEl.videoHeight} · ${formatBytes(desc.size)}`;
        if (!state.viewerFirstMarkSent) {
          state.viewerFirstMarkSent = true;
          markTiming(`se ve ${desc.name}`);
        }
        if (onReady) onReady();
      }
    };
    if (typeof videoEl.requestVideoFrameCallback === "function") {
      videoEl.requestVideoFrameCallback(() => checkFrame());
    } else {
      requestAnimationFrame(checkFrame);
    }
  }

  // El segundo callback llega después de la composición del primer frame.
  const painted = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));

  async function openInViewer(pathOrDescriptor, initial = false) {
    const reqId = ++state.viewerReqId;
    state.viewerPlan = null;
    state.viewerFrameVerified = false;
    state.viewerAudioBytes = null;
    state.viewerError = null;
    state.viewerFirstMarkSent = false;

    const imgEl = $("viewer-img");
    const vidEl = $("viewer-video");
    const cloudEl = $("viewer-cloud-notice");
    vidEl.pause();
    vidEl.removeAttribute("src");
    vidEl.load();
    imgEl.hidden = true;
    vidEl.hidden = true;
    cloudEl.hidden = true;

    let desc = typeof pathOrDescriptor === "string"
      ? await invoke("open_media_descriptor", { path: pathOrDescriptor })
      : pathOrDescriptor;
    if (state.viewerReqId !== reqId) return desc;

    state.viewerDesc = desc;
    $("viewer-path").textContent = desc.path;
    $("viewer-info").textContent = `${formatBytes(desc.size)} · v:${desc.size}:${desc.mtime_ms}`;
    setView("viewer");

    if (desc.cloud_only) {
      cloudEl.hidden = false;
      $("viewer-cloud-msg").textContent = `«${desc.name}» está solo en la nube (OneDrive CLOUD_ONLY). Navaja no lo descarga para vista previa.`;
      updateTopbar();
      return desc;
    }

    if (desc.kind === "image" && desc.media_url) {
      imgEl.hidden = false;
      imgEl.src = desc.media_url;
      try {
        await imgEl.decode();
        if (state.viewerReqId !== reqId) return desc;
        $("viewer-info").textContent = `${imgEl.naturalWidth}×${imgEl.naturalHeight} · ${formatBytes(desc.size)}`;
        await painted();
        if (state.viewerReqId !== reqId) return desc;
        state.viewerFrameVerified = imgEl.naturalWidth > 0 && imgEl.naturalHeight > 0;
        if (!initial && state.viewerFrameVerified) {
          state.viewerFirstMarkSent = true;
          await markTiming("foto visible");
          await markTiming("se ve " + desc.name);
        }
      } catch (e) {
        if (state.viewerReqId === reqId) state.viewerError = String(e);
      }
      return desc;
    }

    if (desc.kind === "video" && desc.media_url) {
      vidEl.hidden = false;
      vidEl.muted = state.muted || true;
      vidEl.autoplay = true;
      vidEl.playsInline = true;
      vidEl.preload = "auto";

      const cached = desc.cached_plan;
      if (cached) {
        state.viewerPlan = cached;
        updateTopbar();
      }

      let resolveFirstFrame = null;
      const firstFramePromise = initial
        ? new Promise((resolve) => {
            let done = false;
            resolveFirstFrame = () => {
              if (!done) {
                done = true;
                resolve();
              }
            };
            setTimeout(resolveFirstFrame, 2500);
          })
        : null;

      const startPlayback = (srcUrl) => {
        if (state.viewerReqId !== reqId) return;
        vidEl.src = srcUrl;
        const onFrameTrigger = () => verifyVideoFrameAndMark(vidEl, reqId, desc, resolveFirstFrame);
        vidEl.addEventListener("loadeddata", onFrameTrigger, { once: true });
        vidEl.addEventListener("playing", onFrameTrigger, { once: true });
        vidEl.addEventListener("error", () => { if (resolveFirstFrame) resolveFirstFrame(); }, { once: true });
        vidEl.play().catch(() => {});
      };

      // Solapar ffprobe con la precarga nativa cuando el contenedor lo permite.
      if (cached && cached.needs_transcode && cached.transcode_url) {
        startPlayback(cached.transcode_url);
        if (firstFramePromise) await firstFramePromise;
        return desc;
      }
      if (desc.preload_native_hint) {
        startPlayback(desc.media_url);
      }

      if (!cached) {
        invoke("probe_video_plan", {
          path: desc.path,
          size: desc.size,
          mtimeMs: desc.mtime_ms,
        }).then((plan) => {
          if (state.viewerReqId !== reqId) return;
          state.viewerPlan = plan;
          updateTopbar();
          if (plan.needs_transcode && plan.transcode_url) {
            // Caso separado explicitamente: HEVC con transcodificacion o audio incompatible.
            startPlayback(plan.transcode_url);
          } else if (!desc.preload_native_hint) {
            startPlayback(desc.media_url);
          }
        }).catch((e) => {
          if (state.viewerReqId !== reqId) return;
          state.viewerError = String(e);
          if (resolveFirstFrame) resolveFirstFrame();
        });
      }
      if (firstFramePromise) await firstFramePromise;
      return desc;
    }

    return desc;
  }

  async function actionOpenEntry(entry) {
    if (!entry) return;
    const tab = activeTab();
    if (entry.is_dir) {
      await loadTabDirectory(tab, entry.full_path);
    } else if (entry.kind === "image" || entry.kind === "video") {
      try {
        await openInViewer(entry.full_path);
      } catch (err) {
        showToast(String(err), "err");
      }
    } else {
      try {
        await invoke("open_file_default", { path: entry.full_path });
      } catch (err) {
        showToast(String(err), "err");
      }
    }
  }

  async function actionRevealEntry(entry) {
    if (!entry) return;
    try {
      await invoke("reveal_file", { path: entry.full_path });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function sendSelectedToConvert() {
    const tab = activeTab();
    const paths = getSelectedEntries(tab)
      .filter((e) => !e.is_dir && (e.kind === "image" || e.kind === "video"))
      .map((e) => e.full_path);
    if (!paths.length) return;
    setView("convert");
    await addFilesToQueue(paths);
  }

  async function sendSelectedToPdf() {
    const tab = activeTab();
    const paths = getSelectedEntries(tab)
      .filter((e) => !e.is_dir && e.kind === "pdf")
      .map((e) => e.full_path);
    if (!paths.length) return;
    setView("pdf");
    await addPdfFiles(paths);
  }

  // ========= CONVERTIR =========
  function currentTargetLabel() {
    if (state.mode === "image") return state.imageFormat.toUpperCase();
    const custom = $("vid-custom-mb").value.trim();
    const limitLabel = custom ? `${custom} MB` : state.videoPreset.toUpperCase();
    return state.videoFormat === "gif" ? `GIF · ${limitLabel}` : limitLabel;
  }

  function setMode(mode) {
    state.mode = mode;
    document.querySelectorAll("#mode-segmented .seg").forEach((b) => {
      b.classList.toggle("active", b.dataset.mode === mode);
    });
    $("inspector-image").hidden = mode !== "image";
    $("inspector-video").hidden = mode !== "video";
    $("run-action-btn").textContent = mode === "image" ? "Convertir lote" : "Encoger vídeo";
    if (mode === "video" && !state.capabilitiesLoaded) {
      loadSystemStatus();
    }
    renderQueue();
  }

  async function addFilesToQueue(rawPaths) {
    const cleaned = rawPaths
      .map((p) => String(p).trim().replace(/^"(.*)"$/, "$1"))
      .filter(Boolean);
    if (!cleaned.length) return;

    const existing = new Set(state.queue.map((q) => q.path.toLowerCase()));
    const fresh = cleaned.filter((p) => {
      const key = p.toLowerCase();
      if (existing.has(key)) return false;
      existing.add(key);
      return true;
    });
    if (!fresh.length) {
      showToast("Esos archivos ya están en el lote.");
      return;
    }

    try {
      const probed = await invoke("probe_files", { paths: fresh });
      let sawVideo = false;
      let sawImage = false;
      for (const item of probed) {
        if (state.queue.some(q => q.path.toLowerCase() === item.path.toLowerCase())) continue;
        if (item.kind === "video") sawVideo = true;
        if (item.kind === "image") sawImage = true;
        let meta = item.human_size;
        if (item.image) meta = `${item.image.width}×${item.image.height} · ${item.human_size}`;
        else if (item.video) {
          const v = item.video;
          meta = `${v.width}×${v.height} · ${v.fps.toFixed(0)} fps · ${v.duration_secs.toFixed(1)} s · ${item.human_size}${v.is_hdr ? " · HDR" : ""}`;
        } else if (item.error) meta = item.error;

        state.queue.push({
          path: item.path,
          name: item.name,
          ext: item.ext || "?",
          kind: item.kind,
          size: item.size,
          humanSize: item.human_size,
          meta,
          status: item.error ? "error" : "idle",
          output: null,
          detail: item.error || "",
        });
      }
      if (sawVideo && !sawImage) setMode("video");
      else if (sawImage && !sawVideo) setMode("image");
      renderQueue();
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  function renderQueue() {
    const empty = state.queue.length === 0;
    $("empty-spec").hidden = !empty;
    $("queue-list").hidden = empty;
    $("clear-queue-btn").disabled = empty || state.busy;
    $("run-action-btn").disabled = empty || state.busy;

    const ul = $("queue-list");
    const target = currentTargetLabel();
    ul.innerHTML = state.queue
      .map((item, idx) => {
        const tagClass =
          item.status === "running" ? "tag running" :
          item.status === "done" ? "tag done" :
          item.status === "error" ? "tag err" : "tag";
        const metaClass =
          item.status === "done" ? "row-meta mono ok" :
          item.status === "error" ? "row-meta err" : "row-meta mono";
        const metaText = item.detail || item.meta;
        const outBtns = item.output
          ? `<button class="icon-btn" data-copy-idx="${idx}" type="button">Copiar</button>
             <button class="icon-btn" data-reveal-idx="${idx}" type="button">Ver</button>`
          : "";
        return `
          <li class="queue-row">
            <div class="row-thumb">${escapeHtml(item.ext.toUpperCase())}</div>
            <div class="row-main">
              <div class="row-name" title="${escapeHtml(item.path)}">${escapeHtml(item.name)}</div>
              <div class="${metaClass}" title="${escapeHtml(metaText)}">${escapeHtml(metaText)}</div>
            </div>
            <div class="${tagClass}">
              <span class="tag-text">${escapeHtml(item.ext.toUpperCase())} → ${escapeHtml(target)}</span>
            </div>
            <div class="row-actions">
              ${outBtns}
              <button class="icon-btn" data-remove-idx="${idx}" type="button" ${state.busy ? "disabled" : ""}>Quitar</button>
            </div>
          </li>`;
      })
      .join("");
  }

  async function runActiveBatch() {
    if (state.busy || !state.queue.length) return;
    state.busy = true;
    state.queue.forEach((item) => {
      item.status = "running";
      item.detail = state.mode === "image" ? "Convirtiendo (SIMD)..." : "Ajustando bitrate...";
    });
    $("batch-timing").hidden = true;
    $("batch-summary").hidden = true;
    renderQueue();

    const paths = state.queue.map((q) => q.path);
    try {
      if (state.mode === "image") {
        const res = await invoke("convert_images", {
          paths,
          format: state.imageFormat,
          quality: Number($("img-quality").value) || 85,
          maxSide: Number($("img-max-side").value) || 0,
          background: $("img-bg").value.trim() || "#ffffff",
          outputDir: $("img-outdir").value.trim() || null,
          overwrite: $("img-overwrite").checked,
        });
        res.items.forEach((r, i) => {
          const item = state.queue[i];
          if (!item) return;
          if (r.status === "done") {
            item.status = "done";
            item.output = r.output;
            const pct = r.input_bytes ? Math.round(((r.output_bytes ?? 0) / r.input_bytes) * 100) : 100;
            item.detail = `${formatBytes(r.input_bytes)} → ${formatBytes(r.output_bytes)} (${pct}%)`;
          } else {
            item.status = "error";
            item.detail = r.error || "Error al convertir";
          }
        });
        $("batch-timing").textContent = formatMs(res.elapsed_ms);
        $("batch-timing").hidden = false;
        const okCount = res.items.filter((i) => i.status === "done").length;
        $("batch-summary").textContent = `${okCount}/${res.items.length} listas`;
        $("batch-summary").className = `badge ${res.ok ? "ok" : "err"}`;
        $("batch-summary").hidden = false;
        showToast(res.ok ? `Lote completado en ${formatMs(res.elapsed_ms)}` : "Lote terminado con avisos", res.ok ? "ok" : "err");
      } else {
        const presetOrMb = $("vid-custom-mb").value.trim() || state.videoPreset;
        const res = await invoke("shrink_videos", {
          paths,
          presetOrMb,
          format: state.videoFormat,
          gpu: $("vid-gpu").checked,
          keepFps: $("vid-keep-fps").checked,
          outputDir: $("vid-outdir").value.trim() || null,
          autoCopy: $("vid-autocopy").checked,
        });
        res.items.forEach((r, i) => {
          const item = state.queue[i];
          if (!item) return;
          if (r.status === "done") {
            item.status = "done";
            item.output = r.output;
            const flags = [
              r.fast_remux ? "remux" : r.encoder,
              r.target_fps ? `${r.target_fps} fps` : null,
              r.hdr_to_sdr ? "HDR→SDR" : null,
              `${r.elapsed_ms} ms`,
            ].filter(Boolean).join(" · ");
            item.detail = `${formatBytes(r.input_bytes)} → ${formatBytes(r.output_bytes)} · ${flags}`;
          } else {
            item.status = "error";
            item.detail = r.error || "Error al encoger";
          }
        });
        $("batch-timing").textContent = formatMs(res.elapsed_ms);
        $("batch-timing").hidden = false;
        const okCount = res.items.filter((i) => i.status === "done").length;
        $("batch-summary").textContent = res.copied ? `${okCount}/${res.items.length} · Copiado` : `${okCount}/${res.items.length}`;
        $("batch-summary").className = `badge ${res.ok ? "ok" : "err"}`;
        $("batch-summary").hidden = false;
        showToast(
          res.copied
            ? `Vídeo listo y copiado al portapapeles (${formatMs(res.elapsed_ms)})`
            : res.ok
            ? `Vídeo procesado en ${formatMs(res.elapsed_ms)}`
            : "El lote terminó con errores",
          res.ok ? "ok" : "err"
        );
      }
    } catch (err) {
      state.queue.forEach((item) => {
        if (item.status === "running") { item.status = "error"; item.detail = String(err); }
      });
      showToast(String(err), "err");
    } finally {
      state.busy = false;
      renderQueue();
    }
  }

  // ========= VISTA PDF =========
  async function addPdfFiles(rawPaths) {
    const cleaned = rawPaths
      .map((p) => String(p).trim().replace(/^"(.*)"$/, "$1"))
      .filter((p) => p.toLowerCase().endsWith(".pdf"));
    if (!cleaned.length) {
      showToast("Selecciona archivos con extensión .pdf.", "err");
      return;
    }
    try {
      const infos = await invoke("pdf_probe", { paths: cleaned });
      for (const info of infos) {
        const parts = info.path.split(/[\\/]/);
        state.pdfList.push({
          ...info,
          name: parts[parts.length - 1] || info.path,
        });
      }
      if (state.pdfActiveIdx >= state.pdfList.length) state.pdfActiveIdx = 0;
      renderPdfList();
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  function setPdfOp(op) {
    state.pdfOp = op;
    document.querySelectorAll("#pdf-op-segmented .seg").forEach((b) => {
      b.classList.toggle("active", b.dataset.pdfop === op);
    });
    $("pdf-opt-merge").hidden = op !== "merge";
    $("pdf-opt-extract").hidden = op !== "extract";
    $("pdf-opt-rotate").hidden = op !== "rotate";
    renderPdfList();
  }

  function renderPdfList() {
    const empty = state.pdfList.length === 0;
    $("pdf-empty-spec").hidden = !empty;
    $("pdf-list").hidden = empty;
    $("pdf-clear-btn").disabled = empty || state.pdfBusy;

    const totalPages = state.pdfList.reduce((acc, p) => acc + p.pages, 0);
    $("pdf-total-pages").hidden = empty;
    $("pdf-total-pages").textContent = `${totalPages} pág.`;

    const btn = $("pdf-run-btn");
    if (state.pdfOp === "merge") {
      btn.textContent = "Unir PDFs";
      btn.disabled = state.pdfBusy || state.pdfList.length < 2;
    } else if (state.pdfOp === "extract") {
      btn.textContent = "Extraer páginas";
      btn.disabled = state.pdfBusy || empty;
    } else {
      btn.textContent = `Rotar ${state.pdfDeg}°`;
      btn.disabled = state.pdfBusy || empty;
    }

    $("pdf-list").innerHTML = state.pdfList
      .map((item, idx) => {
        const act = idx === state.pdfActiveIdx ? " active-pdf" : "";
        const meta = `${item.pages} pág. · ${formatBytes(item.bytes)}${item.title ? ` · ${item.title}` : ""}`;
        return `
          <li class="queue-row${act}" data-pdf-idx="${idx}">
            <div class="row-thumb">PDF</div>
            <div class="row-main">
              <div class="row-name" title="${escapeHtml(item.path)}">${escapeHtml(item.name)}</div>
              <div class="row-meta mono">${escapeHtml(meta)}</div>
            </div>
            <div class="tag"><span class="tag-text">${item.pages} PÁG.</span></div>
            <div class="row-actions">
              <button class="icon-btn" data-pdf-up="${idx}" type="button" ${idx === 0 || state.pdfBusy ? "disabled" : ""}>Subir</button>
              <button class="icon-btn" data-pdf-down="${idx}" type="button" ${idx === state.pdfList.length - 1 || state.pdfBusy ? "disabled" : ""}>Bajar</button>
              <button class="icon-btn" data-pdf-rm="${idx}" type="button" ${state.pdfBusy ? "disabled" : ""}>Quitar</button>
            </div>
          </li>`;
      })
      .join("");
  }

  async function runPdfAction() {
    if (state.pdfBusy || state.pdfList.length === 0) return;
    state.pdfBusy = true;
    renderPdfList();

    const explicitOut = $("pdf-output-path").value.trim() || null;
    try {
      let res;
      let label = "PDF";
      if (state.pdfOp === "merge") {
        res = await invoke("pdf_merge_cmd", {
          paths: state.pdfList.map((p) => p.path),
          output: explicitOut,
        });
        label = "UNIDO";
      } else if (state.pdfOp === "extract") {
        const src = state.pdfList[state.pdfActiveIdx] || state.pdfList[0];
        res = await invoke("pdf_extract_cmd", {
          path: src.path,
          pages: $("pdf-extract-pages").value.trim() || "todas",
          output: explicitOut,
        });
        label = "EXTRAÍDO";
      } else {
        const src = state.pdfList[state.pdfActiveIdx] || state.pdfList[0];
        res = await invoke("pdf_rotate_cmd", {
          path: src.path,
          pages: $("pdf-rotate-pages").value.trim() || "todas",
          degrees: state.pdfDeg,
          output: explicitOut,
        });
        label = `ROTADO ${state.pdfDeg}°`;
      }
      state.pdfLastOutput = res.output;
      $("pdf-timing").textContent = formatMs(res.elapsed_ms);
      $("pdf-timing").hidden = false;
      $("pdf-res-tag").textContent = label;
      $("pdf-res-path").textContent = res.output;
      $("pdf-res-meta").textContent = `${res.pages} pág. · ${formatBytes(res.bytes)} · ${res.elapsed_ms} ms`;
      $("pdf-result-bar").hidden = false;
      showToast(`PDF listo en ${res.elapsed_ms} ms`, "ok");
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      state.pdfBusy = false;
      renderPdfList();
    }
  }

  // ========= ARRANQUE RAPIDO + CARGA PEREZOSA =========
  function populateStaticCatalog(b) {
    $("sys-version-badge").textContent = `v${b.app_version}`;
    $("rail-status-text").textContent = `${b.cpu_threads} hilos CPU`;
    $("image-format-chips").innerHTML = b.image_targets
      .map((fmt) => `<button class="chip ${fmt === state.imageFormat ? "active" : ""}" data-ifmt="${fmt}" type="button">${fmt.toUpperCase()}</button>`)
      .join("");
    $("video-preset-chips").innerHTML = b.video_presets
      .map((p) => `<button class="chip ${p.id === state.videoPreset ? "active" : ""}" data-vpreset="${p.id}" type="button">${escapeHtml(p.label)} · ${p.mb} MB</button>`)
      .join("");
    $("sys-env-kv").innerHTML = [
      ["Aplicación", `Navaja Desktop v${b.app_version}`],
      ["Compilador", b.rust_version],
      ["Hilos lógicos", `${b.cpu_threads}`],
      ["Plataforma", `${b.os} / ${b.arch}`],
      ["Carpeta base", b.default_dir],
    ].map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");
    $("sys-formats-kv").innerHTML = [
      ["Imagen", b.image_targets.map((x) => x.toUpperCase()).join(" · ")],
      ["Vídeo", b.video_formats.map((x) => x.toUpperCase()).join(" · ")],
      ["Presets MB", b.video_presets.map((p) => `${p.label} (${p.mb} MB)`).join(" · ")],
    ].map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");
  }

  async function loadPlacesAndDrivesDeferred() {
    if (state.placesLoaded || !invoke) return;
    state.placesLoaded = true;
    try {
      const pd = await invoke("load_places_and_drives");
      $("fx-places").innerHTML = pd.quick_dirs
        .map((q) => `
          <button class="fx-place-btn" data-go-path="${escapeHtml(q.path)}" type="button" title="${escapeHtml(q.path)}">
            <span class="fx-place-name">${escapeHtml(q.label)}</span>
          </button>`)
        .join("");

      $("fx-drives").innerHTML = pd.drives
        .map((d) => {
          const usedPct = d.total_bytes > 0 ? Math.min(100, Math.round(((d.total_bytes - d.free_bytes) / d.total_bytes) * 100)) : 0;
          const tip = d.total_bytes > 0 ? `${d.path} · ${formatBytes(d.free_bytes)} libres de ${formatBytes(d.total_bytes)}` : d.path;
          return `
            <button class="fx-place-btn" data-go-path="${escapeHtml(d.path)}" type="button" title="${escapeHtml(tip)}">
              <span class="fx-drive-letter">${escapeHtml(d.letter)}:</span>
              <span class="fx-place-name">${escapeHtml(d.label)}</span>
              ${d.total_bytes > 0 ? `<span class="fx-drive-bar"><i style="width:${usedPct}%"></i></span>` : ""}
            </button>`;
        })
        .join("");
      syncSidebarHighlights(activeTab().path);
    } catch (_) {}
  }

  async function loadSystemStatus() {
    if (!invoke) return;
    state.capabilitiesLoaded = true;
    try {
      const s = await invoke("system_status");
      state.system = s;
      $("sys-version-badge").textContent = `v${s.app_version}`;
      $("rail-gpu-dot").className = `status-dot ${s.gpu_encoder ? "ok" : ""}`;
      $("rail-status-text").textContent = s.gpu_encoder ? s.gpu_encoder : `${s.cpu_threads} hilos CPU`;

      $("sys-env-kv").innerHTML = [
        ["Aplicación", `Navaja Desktop v${s.app_version}`],
        ["Compilador", s.rust_version],
        ["Hilos lógicos", `${s.cpu_threads}`],
        ["Plataforma", `${s.os} / ${s.arch}`],
        ["Carpeta base", s.default_dir],
      ].map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");

      $("sys-media-kv").innerHTML = [
        ["Imagen", "zune-png + jpeg-encoder SIMD + fast_image_resize (EXIF)"],
        ["PDF", s.pdf_ready ? "lopdf nativo (unir · extraer · rotar)" : "No disponible"],
        ["FFmpeg / FFprobe", `${s.ffmpeg ? "Sí" : "No"} / ${s.ffprobe ? "Sí" : "No"}`],
        ["GPU H.264", s.gpu_label || "CPU (libx264)"],
        ["Windows nativo", "FindFirstFileExW · CLOUD_ONLY · SHFileOperationW · CF_HDROP"],
      ].map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");

      $("sys-formats-kv").innerHTML = [
        ["Imagen", s.image_targets.map((x) => x.toUpperCase()).join(" · ")],
        ["Vídeo", s.video_formats.map((x) => x.toUpperCase()).join(" · ")],
        ["Presets MB", s.video_presets.map((p) => `${p.label} (${p.mb} MB)`).join(" · ")],
      ].map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  function handleIncomingDrop(paths) {
    if (!Array.isArray(paths) || !paths.length) return;
    if (!state.uiMounted) {
      for (const p of paths) {
        if (!state.earlyDropQueue.some((x) => x.toLowerCase() === String(p).toLowerCase())) {
          state.earlyDropQueue.push(String(p));
        }
      }
      return;
    }
    const allPdf = paths.every((p) => String(p).toLowerCase().endsWith(".pdf"));
    if (state.view === "pdf" || allPdf) {
      setView("pdf");
      addPdfFiles(paths);
    } else {
      setView("convert");
      addFilesToQueue(paths);
    }
  }

  async function bootFast() {
    if (!invoke) return;
    const params = new URLSearchParams(location.search);
    if (state.viewerOnly) {
      $("shell").classList.add("viewer-only");
    }
    const b = await invoke("fast_boot_info");
    state.boot = b;
    state.trayMode = !!b.tray_mode;
    state.muted = !!b.muted || params.get("muted") === "1";
    populateStaticCatalog(b);
    updateTopbar();

    if (b.preloaded) {
      await listen("navaja-instance", async ({payload}) => {
        if (payload.open && payload.paths.length) {
          state.viewerOnly = true;
          $("shell").classList.add("viewer-only");
          try {
            await openInViewer(payload.paths[0]);
          } catch (error) {
            showToast(String(error));
          }
        } else if (payload.paths.length) {
          handleIncomingDrop(payload.paths);
        } else {
          setView("files");
        }
      });
    }
    const initial = b.initial_descriptor || params.get("path");
    const directory = initial ? null : loadTabDirectory(activeTab(), b.default_dir);
    const desc = initial ? await openInViewer(initial, true) : null;
    // Una WebView oculta en bandeja no recibe requestAnimationFrame.
    if (!b.preloaded && (!desc || desc.kind !== "image" || !state.viewerFrameVerified)) {
      await painted();
    }
    const early = b.native_panel ? await invoke("finish_startup") : {};
    if (!b.native_panel && !b.preloaded) await markTiming("entrada disponible");
    if (desc?.kind === "image" && state.viewerFrameVerified) {
      state.viewerFirstMarkSent = true;
      if (!early.photo) await markTiming("foto visible");
      await markTiming("se ve " + desc.name);
    }

    state.uiMounted = true;
    const buffered = [...(early.paths || []), ...(b.pending_early_drops || []), ...state.earlyDropQueue];
    state.earlyDropQueue = [];
    if (buffered.length) handleIncomingDrop(buffered);
    if (early.query != null) {
      setView("files");
      const input = $("fx-filter-input");
      activeTab().searchMode = true;
      $("fx-filter-box").dataset.mode = "deep";
      input.placeholder = "Buscar recursivo (*patron*) + Enter";
      input.value = early.query;
      input.focus();
      input.setSelectionRange(early.start, early.end);
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }
    if (b.preloaded) await invoke("resident_ready");
    if (directory) {
      await directory;
      await loadPlacesAndDrivesDeferred();
    }
    await markTiming(b.preloaded ? "precarga completa" : "todo montado");
  }

  // ========= MENÚ CONTEXTUAL =========
  function hideCtx() { $("fx-ctx").hidden = true; }
  function showCtx(x, y) {
    const menu = $("fx-ctx");
    menu.hidden = false;
    const mw = menu.offsetWidth || 210;
    const mh = menu.offsetHeight || 260;
    menu.style.left = `${Math.min(x, window.innerWidth - mw - 8)}px`;
    menu.style.top = `${Math.min(y, window.innerHeight - mh - 8)}px`;
  }

  // ========= EVENTOS =========
  function bindEvents() {
    $("brand-toggle").addEventListener("click", () => {
      state.collapsed = !state.collapsed;
      applyRailState();
    });

    document.querySelectorAll(".nav-item").forEach((btn) => {
      btn.addEventListener("click", () => setView(btn.dataset.view));
    });

    document.querySelectorAll("[data-theme-pick]").forEach((btn) => {
      btn.addEventListener("click", () => applyTheme(btn.dataset.themePick));
    });

    // Modal
    $("modal-cancel").addEventListener("click", () => closeModal(null));
    $("modal-backdrop").addEventListener("click", (e) => {
      if (e.target === $("modal-backdrop")) closeModal(null);
    });
    $("modal-form").addEventListener("submit", (e) => {
      e.preventDefault();
      closeModal($("modal-input").value);
    });

    // Archivos: Lugares y Unidades
    $("fx-places").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-go-path]");
      if (btn) loadTabDirectory(activeTab(), btn.dataset.goPath);
    });
    $("fx-drives").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-go-path]");
      if (btn) loadTabDirectory(activeTab(), btn.dataset.goPath);
    });

    // Archivos: Pestañas
    $("fx-tab-add").addEventListener("click", () => {
      const cur = activeTab();
      const nt = makeTab(cur.path || state.system?.default_dir || "");
      state.tabs.push(nt);
      state.activeTabId = nt.id;
      loadTabDirectory(nt, nt.path);
    });
    $("fx-tab-list").addEventListener("click", (e) => {
      const closeBtn = e.target.closest("[data-close-tab]");
      if (closeBtn) {
        const id = Number(closeBtn.dataset.closeTab);
        if (state.tabs.length <= 1) return;
        const idx = state.tabs.findIndex((t) => t.id === id);
        state.tabs.splice(idx, 1);
        if (state.activeTabId === id) {
          state.activeTabId = state.tabs[Math.max(0, idx - 1)].id;
        }
        syncActiveTabUI();
        return;
      }
      const tabEl = e.target.closest("[data-tab-id]");
      if (tabEl) {
        activeTab().scrollTop = $("fx-viewport").scrollTop;
        state.activeTabId = Number(tabEl.dataset.tabId);
        syncActiveTabUI();
      }
    });

    // Archivos: Navegación y Breadcrumbs
    $("fx-back-btn").addEventListener("click", () => {
      const tab = activeTab();
      if (tab.histIndex > 0) {
        tab.histIndex--;
        loadTabDirectory(tab, tab.history[tab.histIndex], { pushHistory: false });
      }
    });
    $("fx-fwd-btn").addEventListener("click", () => {
      const tab = activeTab();
      if (tab.histIndex < tab.history.length - 1) {
        tab.histIndex++;
        loadTabDirectory(tab, tab.history[tab.histIndex], { pushHistory: false });
      }
    });
    $("fx-up-btn").addEventListener("click", () => {
      const tab = activeTab();
      if (tab.parent) loadTabDirectory(tab, tab.parent);
    });
    $("fx-refresh-btn").addEventListener("click", () => {
      const tab = activeTab();
      loadTabDirectory(tab, tab.path, { pushHistory: false });
    });

    $("fx-breadcrumbs").addEventListener("click", (e) => {
      const cr = e.target.closest("[data-crumb]");
      if (cr) {
        e.stopPropagation();
        loadTabDirectory(activeTab(), cr.dataset.crumb);
      }
    });
    $("fx-path-box").addEventListener("click", (e) => {
      if (!e.target.closest("[data-crumb]") && $("fx-path-form").hidden) {
        enterPathEdit();
      }
    });
    $("fx-path-input").addEventListener("blur", exitPathEdit);
    $("fx-path-form").addEventListener("submit", (e) => {
      e.preventDefault();
      const target = $("fx-path-input").value.trim();
      exitPathEdit();
      if (target) loadTabDirectory(activeTab(), target);
    });

    // Barra superior fija (34 px logicos)
    $("topbar-tools-btn").addEventListener("click", () => {
      state.viewerOnly = false;
      $("shell").classList.remove("viewer-only");
      setView("files");
    });
    $("topbar-new-viewer-btn").addEventListener("click", async () => {
      if (state.viewerDesc?.path && invoke) {
        try {
          await invoke("open_viewer_window", { path: state.viewerDesc.path });
        } catch (err) { showToast(String(err), "err"); }
      }
    });
    $("topbar-fs-btn").addEventListener("click", async () => {
      if (invoke) {
        await invoke("toggle_fullscreen").catch((err) => showToast(String(err), "err"));
      }
    });
    $("topbar-tray-btn").addEventListener("click", async () => {
      if (!invoke) return;
      state.trayMode = await invoke("set_tray_mode", { enabled: !state.trayMode });
      updateTopbar();
      showToast(state.trayMode ? "Bandeja activa (× oculta manteniendo HWND)" : "Bandeja desactivada");
    });

    // Archivos: Filtro instantáneo / Búsqueda recursiva paralela
    $("fx-search-mode-btn").addEventListener("click", () => {
      const tab = activeTab();
      tab.searchMode = !tab.searchMode;
      $("fx-filter-box").dataset.mode = tab.searchMode ? "deep" : "filter";
      $("fx-filter-input").placeholder = tab.searchMode
        ? "Buscar recursivo (*patron*)"
        : "Filtrar carpeta (Ctrl+F)";
      $("fx-filter-input").focus();
      if (!tab.searchMode) {
        loadTabDirectory(tab, tab.path, { pushHistory: false });
      }
    });

    $("fx-filter-input").addEventListener("input", (e) => {
      const tab = activeTab();
      const val = e.target.value;
      $("fx-filter-clear").hidden = !val && !tab.searchMode;
      if (tab.searchMode) {
        tab.searchQuery = val;
        clearTimeout(state.searchDebounce);
        state.searchDebounce = setTimeout(() => {
          if (tab.searchMode && val.trim() && (tab.path || state.boot?.default_dir)) {
            runDeepSearch(tab, val);
          }
        }, 120);
      } else {
        tab.filterQuery = val;
        applyLocalFilter(tab);
        $("files-count").textContent = `${tab.filtered.length} elementos`;
        $("fx-viewport").scrollTop = 0;
        renderVirtualRows();
      }
    });

    $("fx-filter-input").addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        const tab = activeTab();
        if (tab.searchMode) {
          e.preventDefault();
          runDeepSearch(tab, $("fx-filter-input").value);
        }
      } else if (e.key === "Escape") {
        $("fx-filter-clear").click();
        $("fx-viewport").focus();
      }
    });

    $("fx-filter-clear").addEventListener("click", () => {
      const tab = activeTab();
      $("fx-filter-input").value = "";
      if (tab.searchMode) {
        loadTabDirectory(tab, tab.path, { pushHistory: false });
      } else {
        tab.filterQuery = "";
        applyLocalFilter(tab);
        syncActiveTabUI();
      }
    });

    // Archivos: Ordenación por cabecera
    $("fx-cols-head").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-sort]");
      if (!btn) return;
      const sortKey = btn.dataset.sort;
      if (!["nombre", "tamano", "fecha"].includes(sortKey)) return;
      const tab = activeTab();
      if (tab.sort === sortKey) {
        tab.sortDir = tab.sortDir === 1 ? -1 : 1;
        applyLocalFilter(tab);
        syncActiveTabUI();
      } else {
        tab.sort = sortKey;
        tab.sortDir = 1;
        if (!tab.searchMode) loadTabDirectory(tab, tab.path, { pushHistory: false });
      }
    });

    // Archivos: Virtual scroll + selección + doble clic + menú contextual
    $("fx-viewport").addEventListener("scroll", () => {
      activeTab().scrollTop = $("fx-viewport").scrollTop;
      renderVirtualRows();
    });

    $("fx-rows").addEventListener("click", (e) => {
      hideCtx();
      const row = e.target.closest(".fx-row[data-idx]");
      if (!row) return;
      const idx = Number(row.dataset.idx);
      const tab = activeTab();
      const entry = tab.filtered[idx];
      if (!entry) return;

      if (e.shiftKey && tab.anchor >= 0) {
        const [a, b] = idx >= tab.anchor ? [tab.anchor, idx] : [idx, tab.anchor];
        if (!e.ctrlKey) tab.selected.clear();
        for (let i = a; i <= b; i++) tab.selected.add(tab.filtered[i].full_path);
      } else if (e.ctrlKey || e.metaKey) {
        if (tab.selected.has(entry.full_path)) tab.selected.delete(entry.full_path);
        else tab.selected.add(entry.full_path);
        tab.anchor = idx;
      } else {
        tab.selected.clear();
        tab.selected.add(entry.full_path);
        tab.anchor = idx;
      }
      tab.focus = idx;
      renderVirtualRows();
      updateSelectionUI();
    });

    $("fx-rows").addEventListener("dblclick", (e) => {
      const row = e.target.closest(".fx-row[data-idx]");
      if (!row) return;
      const entry = activeTab().filtered[Number(row.dataset.idx)];
      actionOpenEntry(entry);
    });

    $("fx-rows").addEventListener("contextmenu", (e) => {
      e.preventDefault();
      const row = e.target.closest(".fx-row[data-idx]");
      if (!row) return;
      const idx = Number(row.dataset.idx);
      const tab = activeTab();
      const entry = tab.filtered[idx];
      if (!entry) return;
      if (!tab.selected.has(entry.full_path)) {
        tab.selected.clear();
        tab.selected.add(entry.full_path);
        tab.anchor = idx;
      }
      tab.focus = idx;
      renderVirtualRows();
      updateSelectionUI();
      showCtx(e.clientX, e.clientY);
    });

    $("fx-ctx").addEventListener("click", async (e) => {
      const item = e.target.closest("[data-ctx]");
      if (!item) return;
      const act = item.dataset.ctx;
      hideCtx();
      const tab = activeTab();
      const focused = tab.filtered[tab.focus] || getSelectedEntries(tab)[0];
      if (act === "open") actionOpenEntry(focused);
      else if (act === "quicklook") { if (!state.quickLookOpen) toggleQuickLook(); }
      else if (act === "reveal") actionRevealEntry(focused);
      else if (act === "convert") sendSelectedToConvert();
      else if (act === "pdf") sendSelectedToPdf();
      else if (act === "copy") actionCopySelected();
      else if (act === "rename") actionRenameSelected();
      else if (act === "trash") actionTrashSelected();
    });

    document.addEventListener("click", (e) => {
      if (!e.target.closest("#fx-ctx")) hideCtx();
    });

    // Botones de barra y panel de Archivos
    $("fx-new-folder-btn").addEventListener("click", actionCreateFolder);
    $("fx-rename-btn").addEventListener("click", actionRenameSelected);
    $("fx-trash-btn").addEventListener("click", actionTrashSelected);
    $("fx-quicklook-btn").addEventListener("click", toggleQuickLook);
    $("fx-send-convert-btn").addEventListener("click", sendSelectedToConvert);
    $("fx-send-pdf-btn").addEventListener("click", sendSelectedToPdf);

    $("detail-open-btn").addEventListener("click", () => {
      const tab = activeTab();
      actionOpenEntry(tab.filtered[tab.focus] || getSelectedEntries(tab)[0]);
    });
    $("detail-reveal-btn").addEventListener("click", () => {
      const tab = activeTab();
      actionRevealEntry(tab.filtered[tab.focus] || getSelectedEntries(tab)[0]);
    });
    $("detail-send-convert").addEventListener("click", sendSelectedToConvert);
    $("detail-send-pdf").addEventListener("click", sendSelectedToPdf);
    $("detail-copy-btn").addEventListener("click", actionCopySelected);
    $("detail-trash-btn").addEventListener("click", actionTrashSelected);
    $("detail-hash-btn").addEventListener("click", async () => {
      const tab = activeTab();
      const entry = tab.filtered[tab.focus] || getSelectedEntries(tab)[0];
      if (!entry || entry.is_dir) return;
      try {
        const res = await invoke("hash_file", { path: entry.full_path });
        $("detail-hash-val").textContent = res.sha256;
        $("detail-hash-box").hidden = false;
        showToast(`SHA-256 en ${formatMs(res.elapsed_ms)}`, "ok");
      } catch (err) {
        showToast(String(err), "err");
      }
    });

    // Convertir
    document.querySelectorAll("#mode-segmented .seg").forEach((btn) => {
      btn.addEventListener("click", () => setMode(btn.dataset.mode));
    });
    $("image-format-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-ifmt]");
      if (!chip) return;
      state.imageFormat = chip.dataset.ifmt;
      document.querySelectorAll("#image-format-chips .chip").forEach((c) => c.classList.toggle("active", c === chip));
      renderQueue();
    });
    $("video-preset-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-vpreset]");
      if (!chip) return;
      state.videoPreset = chip.dataset.vpreset;
      $("vid-custom-mb").value = "";
      document.querySelectorAll("#video-preset-chips .chip").forEach((c) => c.classList.toggle("active", c === chip));
      renderQueue();
    });
    $("vid-custom-mb").addEventListener("input", () => {
      const hasCustom = $("vid-custom-mb").value.trim().length > 0;
      document.querySelectorAll("#video-preset-chips .chip").forEach((c) => {
        c.classList.toggle("active", !hasCustom && c.dataset.vpreset === state.videoPreset);
      });
      renderQueue();
    });
    document.querySelectorAll("#video-format-segmented .seg").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.videoFormat = btn.dataset.vfmt;
        document.querySelectorAll("#video-format-segmented .seg").forEach((b) => b.classList.toggle("active", b === btn));
        renderQueue();
      });
    });
    $("img-quality").addEventListener("input", (e) => { $("img-quality-val").textContent = e.target.value; });
    $("add-path-form").addEventListener("submit", (e) => {
      e.preventDefault();
      const raw = $("add-path-input").value.trim();
      if (!raw) return;
      $("add-path-input").value = "";
      addFilesToQueue([raw]);
    });
    $("clear-queue-btn").addEventListener("click", () => {
      if (state.busy) return;
      state.queue = [];
      $("batch-timing").hidden = true;
      $("batch-summary").hidden = true;
      renderQueue();
    });
    $("queue-list").addEventListener("click", async (e) => {
      const rm = e.target.closest("[data-remove-idx]");
      if (rm && !state.busy) { state.queue.splice(Number(rm.dataset.removeIdx), 1); renderQueue(); return; }
      const cp = e.target.closest("[data-copy-idx]");
      if (cp) {
        const item = state.queue[Number(cp.dataset.copyIdx)];
        if (item?.output) {
          await invoke("copy_to_clipboard", { paths: [item.output] }).catch((err) => showToast(String(err), "err"));
          showToast("Archivo copiado (CF_HDROP).", "ok");
        }
        return;
      }
      const rv = e.target.closest("[data-reveal-idx]");
      if (rv) {
        const item = state.queue[Number(rv.dataset.revealIdx)];
        if (item?.output) invoke("reveal_file", { path: item.output }).catch((err) => showToast(String(err), "err"));
      }
    });
    $("run-action-btn").addEventListener("click", runActiveBatch);

    // PDF
    $("pdf-add-form").addEventListener("submit", (e) => {
      e.preventDefault();
      const raw = $("pdf-add-input").value.trim();
      if (!raw) return;
      $("pdf-add-input").value = "";
      addPdfFiles([raw]);
    });
    $("pdf-clear-btn").addEventListener("click", () => {
      if (state.pdfBusy) return;
      state.pdfList = [];
      state.pdfActiveIdx = 0;
      $("pdf-result-bar").hidden = true;
      $("pdf-timing").hidden = true;
      renderPdfList();
    });
    document.querySelectorAll("#pdf-op-segmented .seg").forEach((b) => {
      b.addEventListener("click", () => setPdfOp(b.dataset.pdfop));
    });
    document.querySelectorAll("#pdf-deg-segmented .seg").forEach((b) => {
      b.addEventListener("click", () => {
        state.pdfDeg = Number(b.dataset.deg);
        document.querySelectorAll("#pdf-deg-segmented .seg").forEach((x) => x.classList.toggle("active", x === b));
        renderPdfList();
      });
    });
    $("pdf-list").addEventListener("click", (e) => {
      const up = e.target.closest("[data-pdf-up]");
      if (up) {
        const i = Number(up.dataset.pdfUp);
        if (i > 0) { [state.pdfList[i - 1], state.pdfList[i]] = [state.pdfList[i], state.pdfList[i - 1]]; renderPdfList(); }
        return;
      }
      const dn = e.target.closest("[data-pdf-down]");
      if (dn) {
        const i = Number(dn.dataset.pdfDown);
        if (i < state.pdfList.length - 1) { [state.pdfList[i + 1], state.pdfList[i]] = [state.pdfList[i], state.pdfList[i + 1]]; renderPdfList(); }
        return;
      }
      const rm = e.target.closest("[data-pdf-rm]");
      if (rm) {
        state.pdfList.splice(Number(rm.dataset.pdfRm), 1);
        state.pdfActiveIdx = Math.min(state.pdfActiveIdx, Math.max(0, state.pdfList.length - 1));
        renderPdfList();
        return;
      }
      const row = e.target.closest("[data-pdf-idx]");
      if (row) { state.pdfActiveIdx = Number(row.dataset.pdfIdx); renderPdfList(); }
    });
    $("pdf-run-btn").addEventListener("click", runPdfAction);
    $("pdf-res-copy").addEventListener("click", async () => {
      if (!state.pdfLastOutput) return;
      try {
        await invoke("copy_to_clipboard", { paths: [state.pdfLastOutput] });
        showToast("PDF copiado al portapapeles (CF_HDROP).", "ok");
      } catch (err) { showToast(String(err), "err"); }
    });
    $("pdf-res-reveal").addEventListener("click", () => {
      if (state.pdfLastOutput) invoke("reveal_file", { path: state.pdfLastOutput }).catch((err) => showToast(String(err), "err"));
    });

    // Sistema
    $("sys-refresh-btn").addEventListener("click", loadSystemStatus);

    // Atajos globales de teclado
    window.addEventListener("keydown", (e) => {
      if (!$("modal-backdrop").hidden) {
        if (e.key === "Escape") { e.preventDefault(); closeModal(null); }
        return;
      }
      const inInput = ["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName);

      if (e.key === "F11") {
        e.preventDefault();
        if (invoke) invoke("toggle_fullscreen").catch(() => {});
        return;
      }

      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        if (state.view !== "files") setView("files");
        const tab = activeTab();
        tab.searchMode = true;
        $("fx-filter-box").dataset.mode = "deep";
        $("fx-filter-input").placeholder = "Buscar recursivo (*patron*)";
        $("fx-filter-input").focus();
        return;
      }

      if (e.ctrlKey && !e.shiftKey && !e.altKey) {
        if (e.key === "1") { e.preventDefault(); setView("files"); return; }
        if (e.key === "2") { e.preventDefault(); setView("convert"); return; }
        if (e.key === "3") { e.preventDefault(); setView("pdf"); return; }
        if (e.key === "4") { e.preventDefault(); setView("system"); return; }
      }

      if (state.view !== "files") return;

      if (e.ctrlKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        $("fx-tab-add").click();
        return;
      }
      if (e.ctrlKey && e.key.toLowerCase() === "w") {
        e.preventDefault();
        if (state.tabs.length > 1) {
          const curId = state.activeTabId;
          const idx = state.tabs.findIndex((t) => t.id === curId);
          state.tabs.splice(idx, 1);
          state.activeTabId = state.tabs[Math.max(0, idx - 1)].id;
          syncActiveTabUI();
        }
        return;
      }
      if (e.ctrlKey && e.key.toLowerCase() === "l") {
        e.preventDefault();
        enterPathEdit();
        return;
      }
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        const tab = activeTab();
        tab.searchMode = true;
        $("fx-filter-box").dataset.mode = "deep";
        $("fx-filter-input").placeholder = "Buscar recursivo (*patron*) + Enter";
        $("fx-filter-input").focus();
        $("fx-filter-input").select();
        return;
      }
      if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        const tab = activeTab();
        if (tab.searchMode) {
          tab.searchMode = false;
          loadTabDirectory(tab, tab.path, { pushHistory: false });
        }
        $("fx-filter-box").dataset.mode = "filter";
        $("fx-filter-input").placeholder = "Filtrar carpeta (Ctrl+F)";
        $("fx-filter-input").focus();
        $("fx-filter-input").select();
        return;
      }

      if (inInput) return;

      const tab = activeTab();
      if (e.altKey && e.key === "ArrowLeft") { e.preventDefault(); $("fx-back-btn").click(); return; }
      if (e.altKey && e.key === "ArrowRight") { e.preventDefault(); $("fx-fwd-btn").click(); return; }
      if (e.altKey && e.key === "ArrowUp") { e.preventDefault(); $("fx-up-btn").click(); return; }
      if (e.key === "F5") { e.preventDefault(); $("fx-refresh-btn").click(); return; }
      if (e.key === "F2") { e.preventDefault(); actionRenameSelected(); return; }
      if (e.key === "Delete") { e.preventDefault(); actionTrashSelected(); return; }
      if (e.key === " ") { e.preventDefault(); toggleQuickLook(); return; }
      if (e.ctrlKey && e.key.toLowerCase() === "c") { e.preventDefault(); actionCopySelected(); return; }
      if (e.ctrlKey && e.key.toLowerCase() === "a") {
        e.preventDefault();
        tab.selected = new Set(tab.filtered.map((x) => x.full_path));
        renderVirtualRows();
        updateSelectionUI();
        return;
      }
      if (e.key === "Backspace" && tab.parent) { e.preventDefault(); loadTabDirectory(tab, tab.parent); return; }
      if (e.key === "Enter" && tab.focus >= 0 && tab.filtered[tab.focus]) {
        e.preventDefault();
        actionOpenEntry(tab.filtered[tab.focus]);
        return;
      }
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        if (!tab.filtered.length) return;
        e.preventDefault();
        const delta = e.key === "ArrowDown" ? 1 : -1;
        const next = Math.max(0, Math.min(tab.filtered.length - 1, (tab.focus < 0 ? 0 : tab.focus + delta)));
        tab.focus = next;
        if (!e.shiftKey) {
          tab.selected.clear();
          tab.selected.add(tab.filtered[next].full_path);
          tab.anchor = next;
        } else {
          const anc = tab.anchor < 0 ? next : tab.anchor;
          const [a, b] = next >= anc ? [anc, next] : [next, anc];
          tab.selected.clear();
          for (let i = a; i <= b; i++) tab.selected.add(tab.filtered[i].full_path);
        }
        ensureIndexVisible(next);
        renderVirtualRows();
        updateSelectionUI();
      }
    });

    // Redimensionar ventana -> recalcular filas virtualizadas
    window.addEventListener("resize", () => {
      if (state.view === "files") renderVirtualRows();
    });

    // Drag & Drop nativo de Tauri v2 (con soporte de arrastre temprano deduplicado)
    if (listen) {
      listen("tauri://drag-enter", () => {
        state.earlyDragActive = true;
        if (state.view === "convert") $("drop-overlay").hidden = false;
      });
      listen("tauri://drag-leave", () => {
        state.earlyDragActive = false;
        $("drop-overlay").hidden = true;
      });
      listen("navaja-native-drop", (event) => {
        state.earlyDragActive = false;
        $("drop-overlay").hidden = true;
        handleIncomingDrop(event?.payload);
      });
    }
  }

  window.__navaja = {
    state,
    setView,
    openInViewer,
    handleIncomingDrop,
    runDeepSearch: (q) => runDeepSearch(activeTab(), q),
    invoke: (cmd, args) => invoke(cmd, args),
  };

  applyTheme(state.theme);
  applyRailState();
  bindEvents();
  bootFast();
})();
