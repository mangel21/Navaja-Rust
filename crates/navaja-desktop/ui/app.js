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
      displayItems: [],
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
    dirsFirst: localStorage.getItem("navaja_dirs_first") !== "0",
    colorIcons: localStorage.getItem("navaja_color_icons") === "1",
    shellIconBaseUrl: null,
    alwaysOnTop: false,
    quickPlaces: [],
    drives: [],
    recentDirs: (() => {
      try { return JSON.parse(localStorage.getItem("navaja_recent_dirs") || "[]") || []; }
      catch (_) { return []; }
    })(),
    closedTabs: [],
    gotoOpen: false,
    gotoItems: [],
    gotoIdx: 0,
    batchRenamePaths: [],
    batchRenamePlan: null,
    batchRenameTimer: null,
    shortcutsOpen: false,
    rubberBand: null,
    dragOutPending: null,
    suppressNextRowClick: false,
    system: null,
    boot: null,
    capabilitiesLoaded: false,
    placesLoaded: false,
    trayMode: false,
    muted: false,
    viewerOnly: new URLSearchParams(location.search).get("viewer") === "1",

    // Visor de foto/audio/vídeo (descriptor versionado + ffprobe solapado + vecinos)
    viewerReqId: 0,
    viewerDesc: null,
    viewerPlan: null,
    viewerFrameVerified: false,
    viewerAudioBytes: null,
    viewerError: null,
    viewerFirstMarkSent: false,
    viewerFocus: false,
    viewerQueueOpen: false,
    viewerSiblings: { kind: null, index: 0, items: [] },
    viewerPreloadCache: new Map(),
    viewerPhoto: {
      scale: 1,
      panX: 0,
      panY: 0,
      rot: 0,
      fitMode: true,
      panning: false,
      panStartX: 0,
      panStartY: 0,
      panOriginX: 0,
      panOriginY: 0,
      eyedropper: false,
      offscreen: null,
      offscreenCtx: null,
      offscreenSrc: null,
      lastColor: null,
      hoverPixel: null,
      lastMouseX: null,
      lastMouseY: null,
    },
    viewerAudio: {
      speeds: [0.5, 0.75, 1, 1.25, 1.5, 2],
      speedIdx: 2,
      repeat: "off", // off | all | one
      shuffle: false,
      peaks: [],
      peaksReal: false,
      decodeAbort: null,
      decodeCtx: null,
      rafId: 0,
      dragging: false,
      dragMoved: false,
      dragStartX: 0,
      dragStartTime: 0,
    },
    viewerVideo: {
      speeds: [0.5, 0.75, 1, 1.25, 1.5, 2],
      speedIdx: 2,
      repeat: false,
      holdTimer: null,
      holding2x: false,
      preHoldRate: 1,
      scrubbing: false,
      scrubStartX: 0,
      scrubStartY: 0,
      scrubStartTime: 0,
      suppressClick: false,
    },
    viewerPdf: {
      page: 1,
      pageCount: 1,
      scale: 1.25,
      renderedScale: 0,
      fitMode: true,
      darkPaper: false,
      thumbsOpen: false,
      thumbsRenderedPath: null,
      searchOpen: false,
      searchQuery: "",
      searchHits: [],
      searchIdx: -1,
      renderTimer: null,
      baseUrl: null,
      path: null,
      baseW: 0,
      baseH: 0,
    },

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
    dataFormat: "json",
    docFormat: "html",
    zipOp: "create",
    lastOutputs: [],
    batchTimerId: 0,
    batchStartedAt: 0,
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

  function formatClock(sec) {
    if (!Number.isFinite(sec) || sec < 0) return "00:00";
    const total = Math.floor(sec);
    const h = Math.floor(total / 3600);
    const m = Math.floor((total % 3600) / 60);
    const s = total % 60;
    const pad = (x) => String(x).padStart(2, "0");
    return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
  }

  function clamp(v, lo, hi) {
    return Math.min(hi, Math.max(lo, v));
  }

  let viewerHudTimer = null;
  function showViewerHud(text, persist = false) {
    const hud = $("viewer-hud");
    if (!hud) return;
    hud.textContent = text;
    hud.hidden = false;
    clearTimeout(viewerHudTimer);
    if (!persist) {
      viewerHudTimer = setTimeout(() => { hud.hidden = true; }, 1150);
    }
  }

  function hideViewerHud() {
    clearTimeout(viewerHudTimer);
    const hud = $("viewer-hud");
    if (hud) hud.hidden = true;
  }

  async function copyPlainText(text) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch (_) {}
    try {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand("copy");
      ta.remove();
      return ok;
    } catch (_) {
      return false;
    }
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

  function isShellIconCandidate(e) {
    if (!e || e.is_dir || !state.shellIconBaseUrl) return false;
    if ((e.flags || 0) & 16) return false; // F_CLOUD: nunca hidratar OneDrive
    return ["exe", "lnk", "msi", "url", "ico"].includes((e.ext || "").toLowerCase());
  }

  function iconSvgForEntry(e) {
    if (e.is_dir) {
      return `<svg class="fx-ico k-dir" viewBox="0 0 16 16"><path d="M1.8 4h4.2l1.6 1.6H14.2v7.6H1.8z" fill="none" stroke="currentColor" stroke-width="1.4"/></svg>`;
    }
    const cls = e.kind ? `k-${e.kind}` : "";
    const fallbackSvg = `<svg class="fx-ico ${cls}" viewBox="0 0 16 16"><path d="M3.5 2h6l3 3v9h-9z" fill="none" stroke="currentColor" stroke-width="1.35"/><path d="M9.5 2v3h3" fill="none" stroke="currentColor" stroke-width="1.35"/></svg>`;
    if (isShellIconCandidate(e)) {
      const url = `${state.shellIconBaseUrl}?path=${encodeURIComponent(e.full_path)}&size=32`;
      const hiddenSvg = `<svg class="fx-ico ${cls}" viewBox="0 0 16 16" hidden><path d="M3.5 2h6l3 3v9h-9z" fill="none" stroke="currentColor" stroke-width="1.35"/><path d="M9.5 2v3h3" fill="none" stroke="currentColor" stroke-width="1.35"/></svg>`;
      return `<img class="fx-ico fx-ico-real" src="${escapeHtml(url)}" width="16" height="16" alt="" loading="lazy" decoding="async" onerror="this.hidden=true;if(this.nextElementSibling)this.nextElementSibling.hidden=false;" />${hiddenSvg}`;
    }
    return fallbackSvg;
  }

  function applyExplorerPrefs() {
    const shell = $("fx-shell");
    if (shell) shell.dataset.colorIcons = state.colorIcons ? "true" : "false";
    const dfBtn = $("fx-dirs-first-btn");
    if (dfBtn) dfBtn.setAttribute("aria-pressed", state.dirsFirst ? "true" : "false");
    const ciBtn = $("fx-color-icons-btn");
    if (ciBtn) ciBtn.setAttribute("aria-pressed", state.colorIcons ? "true" : "false");
  }

  function toggleDirsFirst() {
    state.dirsFirst = !state.dirsFirst;
    localStorage.setItem("navaja_dirs_first", state.dirsFirst ? "1" : "0");
    applyExplorerPrefs();
    const tab = activeTab();
    if (tab && tab.path && !tab.searchMode) {
      loadTabDirectory(tab, tab.path, { pushHistory: false });
    }
  }

  function toggleColorIcons() {
    state.colorIcons = !state.colorIcons;
    localStorage.setItem("navaja_color_icons", state.colorIcons ? "1" : "0");
    applyExplorerPrefs();
  }

  async function toggleAlwaysOnTop(force = null) {
    if (!invoke) return null;
    const next = force == null ? !state.alwaysOnTop : !!force;
    try {
      const metrics = await invoke("set_always_on_top", { pinned: next });
      state.alwaysOnTop = !!metrics.is_always_on_top;
      updateTopbar();
      if (state.view === "viewer") {
        showViewerHud(state.alwaysOnTop ? "Ventana fijada delante" : "Ventana desenfijada");
      } else {
        showToast(state.alwaysOnTop ? "Ventana fijada siempre delante" : "Ventana desenfijada");
      }
      return metrics;
    } catch (err) {
      showToast(String(err), "err");
      return null;
    }
  }

  function foldSearchText(s) {
    return String(s || "")
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase();
  }

  function recordRecentDir(path) {
    const clean = String(path || "").trim();
    if (!clean) return;
    const now = Math.floor(Date.now() / 1000);
    const list = state.recentDirs.slice();
    const hit = list.find((r) => r.path.toLowerCase() === clean.toLowerCase());
    if (hit) {
      hit.visits = (hit.visits || 0) + 1;
      hit.last_ts = now;
      hit.path = clean;
    } else {
      list.push({ path: clean, visits: 1, last_ts: now });
    }
    list.sort((a, b) => (b.last_ts || 0) - (a.last_ts || 0) || (b.visits || 0) - (a.visits || 0));
    state.recentDirs = list.slice(0, 40);
    try {
      localStorage.setItem("navaja_recent_dirs", JSON.stringify(state.recentDirs));
    } catch (_) {}
    if (invoke) {
      invoke("record_recent_dir", { path: clean })
        .then((diskList) => {
          if (Array.isArray(diskList) && diskList.length) state.recentDirs = diskList;
        })
        .catch(() => {});
    }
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
    if (state.view === "viewer" && state.viewerDesc?.kind === "audio") {
      requestAnimationFrame(drawAudioWaveform);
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
    const showFolderBtn = $("topbar-show-folder-btn");
    const toolsBtn = $("topbar-tools-btn");
    const newViewerBtn = $("topbar-new-viewer-btn");
    const pinBtn = $("topbar-pin-btn");
    const trayBtn = $("topbar-tray-btn");
    trayBtn.setAttribute("aria-pressed", state.trayMode ? "true" : "false");
    if (pinBtn) {
      pinBtn.setAttribute("aria-pressed", state.alwaysOnTop ? "true" : "false");
      pinBtn.textContent = state.alwaysOnTop ? "Fijada" : "Fijar";
    }
    if (state.view === "viewer" && state.viewerDesc) {
      $("topbar-title").textContent = state.viewerDesc.name;
      if (showFolderBtn) showFolderBtn.hidden = !state.viewerDesc.path;
      toolsBtn.hidden = !state.viewerOnly;
      newViewerBtn.hidden = false;
      if (state.viewerDesc.cloud_only) {
        badge.textContent = "CLOUD_ONLY";
        badge.hidden = false;
      } else if (state.viewerDesc.kind === "pdf") {
        badge.textContent = `PDF · ${state.viewerPdf.page}/${state.viewerPdf.pageCount}`;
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
      if (showFolderBtn) showFolderBtn.hidden = true;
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

  function dateBucketLabel(unixSec) {
    if (!unixSec) return "Anterior";
    const now = new Date();
    const todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() / 1000;
    const yesterdayStart = todayStart - 86400;
    const weekStart = todayStart - 6 * 86400;
    const monthStart = new Date(now.getFullYear(), now.getMonth(), 1).getTime() / 1000;
    if (unixSec >= todayStart) return "Hoy";
    if (unixSec >= yesterdayStart) return "Ayer";
    if (unixSec >= weekStart) return "Esta semana";
    if (unixSec >= monthStart) return "Este mes";
    return "Anterior";
  }

  function buildDisplayItems(tab) {
    const items = tab.filtered;
    if (tab.sort !== "fecha" || tab.searchMode || items.length === 0) {
      tab.displayItems = items.map((entry, entryIdx) => ({ isGroup: false, entry, entryIdx }));
      return;
    }
    const out = [];
    let currentHeader = null;
    for (let i = 0; i < items.length; i++) {
      const e = items[i];
      const bucket = state.dirsFirst && e.is_dir ? "Carpetas" : dateBucketLabel(e.modified);
      if (!currentHeader || currentHeader.label !== bucket) {
        currentHeader = { isGroup: true, label: bucket, count: 0 };
        out.push(currentHeader);
      }
      currentHeader.count++;
      out.push({ isGroup: false, entry: e, entryIdx: i });
    }
    tab.displayItems = out;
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
      if (state.dirsFirst) {
        const dirs = tab.filtered.filter((e) => e.is_dir).reverse();
        const files = tab.filtered.filter((e) => !e.is_dir).reverse();
        tab.filtered = dirs.concat(files);
      } else {
        tab.filtered = tab.filtered.slice().reverse();
      }
    }
    buildDisplayItems(tab);
  }

  async function loadTabDirectory(tab, path, opts = {}) {
    if (!invoke) return;
    const pushHistory = opts.pushHistory !== false;
    state.dirLoading = true;
    try {
      const res = await invoke("list_directory", { path, sort: tab.sort, dirsFirst: state.dirsFirst });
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
      recordRecentDir(res.path);
      if (opts.selectPath) {
        const want = String(opts.selectPath).toLowerCase();
        const foundIdx = tab.filtered.findIndex((e) => e.full_path.toLowerCase() === want);
        if (foundIdx >= 0) {
          tab.selected.add(tab.filtered[foundIdx].full_path);
          tab.focus = foundIdx;
          tab.anchor = foundIdx;
        }
      }
      if (tab.id === state.activeTabId) {
        syncActiveTabUI({ preserveFilterInput: keepSearch });
        if (opts.selectPath && tab.focus >= 0) ensureIndexVisible(tab.focus);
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
      buildDisplayItems(tab);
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
    const display = tab.displayItems && tab.displayItems.length
      ? tab.displayItems
      : tab.filtered.map((entry, entryIdx) => ({ isGroup: false, entry, entryIdx }));
    const vp = $("fx-viewport");
    const spacer = $("fx-spacer");
    const rowsEl = $("fx-rows");
    const emptyEl = $("fx-empty");

    if (tab.filtered.length === 0) {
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
    const totalH = display.length * ROW_H;
    spacer.style.height = `${totalH}px`;

    const viewH = vp.clientHeight || 600;
    const scrollTop = vp.scrollTop;
    const startIdx = Math.max(0, Math.floor(scrollTop / ROW_H) - OVERSCAN);
    const endIdx = Math.min(display.length, Math.ceil((scrollTop + viewH) / ROW_H) + OVERSCAN);

    rowsEl.style.transform = `translateY(${startIdx * ROW_H}px)`;
    const searchCls = tab.searchMode ? " search-cols" : "";

    let html = "";
    for (let vis = startIdx; vis < endIdx; vis++) {
      const item = display[vis];
      if (item.isGroup) {
        html += `<div class="fx-group-row" role="presentation"><span>${escapeHtml(item.label)}</span><span class="fx-group-count">${item.count}</span></div>`;
        continue;
      }
      const i = item.entryIdx;
      const e = item.entry;
      const sel = tab.selected.has(e.full_path) ? " selected" : "";
      const foc = tab.focus === i ? " focused" : "";
      const dirCls = e.is_dir ? " is-dir" : "";
      const typeLabel = e.is_dir ? "CARPETA" : (e.ext || "ARCHIVO").toUpperCase();
      const folderCell = tab.searchMode
        ? `<div class="fx-cell folder-cell mono" title="${escapeHtml(e.folder || "")}">${escapeHtml(e.folder || "")}</div>`
        : "";
      html += `
        <div class="fx-row${searchCls}${sel}${foc}${dirCls}" data-idx="${i}" data-vis="${vis}" role="option" aria-selected="${sel ? "true" : "false"}">
          <div class="fx-cell name-cell" title="${escapeHtml(e.full_path)}">
            <span class="fx-drag-handle" data-drag-idx="${i}">
              ${iconSvgForEntry(e)}
              <span class="fx-name-text">${escapeHtml(e.name)}</span>
            </span>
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
    const tab = activeTab();
    const vp = $("fx-viewport");
    const vis = tab.displayItems?.length
      ? tab.displayItems.findIndex((it) => !it.isGroup && it.entryIdx === idx)
      : idx;
    const rowIdx = vis >= 0 ? vis : idx;
    const top = rowIdx * ROW_H;
    const bot = top + ROW_H;
    if (top < vp.scrollTop) vp.scrollTop = top;
    else if (bot > vp.scrollTop + vp.clientHeight) vp.scrollTop = bot - vp.clientHeight;
  }

  function updateSelectionUI() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    const n = sel.length;
    const focused = tab.focus >= 0 && tab.focus < tab.filtered.length ? tab.filtered[tab.focus] : sel[0] || null;

    $("fx-rename-btn").disabled = n === 0;
    $("fx-rename-btn").title = n > 1 ? `Renombrar en lote (${n} elementos, F2)` : "Renombrar (F2)";
    $("fx-trash-btn").disabled = n === 0;

    const totalSize = sel.reduce((acc, e) => acc + (e.is_dir ? 0 : (e.size || 0)), 0);
    $("fx-sel-status").textContent = n === 0
      ? "Sin selección"
      : n === 1
      ? `1 seleccionado · ${sel[0].is_dir ? "carpeta" : formatBytes(sel[0].size)}`
      : `${n} seleccionados · ${formatBytes(totalSize)}`;

    const convFiles = sel.filter((e) =>
      !e.is_dir && (
        e.kind === "image" ||
        e.kind === "video" ||
        ["csv", "tsv", "json", "md", "markdown", "html", "htm", "txt", "zip"].includes(e.ext)
      )
    );
    const pdfFiles = sel.filter((e) => !e.is_dir && e.kind === "pdf");
    const isSingleZip = sel.length === 1 && !sel[0].is_dir && sel[0].ext === "zip";
    $("fx-zip-create-btn").hidden = sel.length === 0;
    $("fx-zip-extract-btn").hidden = !isSingleZip;
    if ($("ctx-zip-extract")) $("ctx-zip-extract").hidden = !isSingleZip;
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
        const thumb = $("ql-pdf-thumb");
        if (thumb) {
          if (ql.media_url) {
            thumb.src = ql.media_url;
            thumb.hidden = false;
          } else {
            thumb.hidden = true;
          }
        }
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
      if (ql.table) {
        rows.push(["Tabla", `${ql.table.rows} filas × ${ql.table.columns} col.`]);
        if (ql.table.headers?.length) {
          rows.push(["Columnas", ql.table.headers.slice(0, 6).join(", ")]);
        }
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
    if (sel.length === 0) return;
    if (sel.length > 1) {
      openBatchRenameModal(sel.map((e) => e.full_path));
      return;
    }
    const entry = sel[0];
    const nextName = await askInputModal("Renombrar elemento", entry.name);
    if (!nextName || nextName.trim() === entry.name) return;
    try {
      await invoke("rename_file", { path: entry.full_path, newName: nextName.trim() });
      showToast(`Renombrado a «${nextName.trim()}» · Ctrl+Z para deshacer`, "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  function closeBatchRenameModal() {
    clearTimeout(state.batchRenameTimer);
    state.batchRenamePaths = [];
    state.batchRenamePlan = null;
    $("batch-rename-backdrop").hidden = true;
  }

  async function refreshBatchRenamePreview() {
    if (!invoke || !state.batchRenamePaths.length) return;
    const tpl = $("br-template").value;
    try {
      const plan = await invoke("batch_rename_plan", {
        paths: state.batchRenamePaths,
        template: tpl,
      });
      state.batchRenamePlan = plan;
      const badge = $("br-badge");
      if (plan.needs_two_phase) {
        badge.textContent = "2 fases atómico";
        badge.hidden = false;
      } else {
        badge.textContent = `${plan.items.length} elementos`;
        badge.hidden = false;
      }
      const errBox = $("br-errors");
      if (plan.errors && plan.errors.length) {
        errBox.textContent = plan.errors.join(" · ");
        errBox.hidden = false;
      } else {
        errBox.textContent = "";
        errBox.hidden = true;
      }
      $("br-preview-body").innerHTML = plan.items
        .map((it) => {
          const cls = it.error ? "br-row-err" : !it.changed ? "br-row-same" : "";
          const right = it.error ? `${it.new_name} (${it.error})` : it.new_name;
          return `<tr class="${cls}"><td class="mono">${escapeHtml(it.old_name)}</td><td class="br-arrow">→</td><td class="mono">${escapeHtml(right)}</td></tr>`;
        })
        .join("");
      $("br-apply").disabled = !(plan.ok && plan.has_changes);
    } catch (err) {
      $("br-errors").textContent = String(err);
      $("br-errors").hidden = false;
      $("br-apply").disabled = true;
    }
  }

  function openBatchRenameModal(paths, initialTemplate = "{nombre}_{n:03}") {
    if (!paths || paths.length < 2) return;
    state.batchRenamePaths = paths.slice();
    state.batchRenamePlan = null;
    $("br-title").textContent = `Renombrar en lote (${paths.length} elementos)`;
    $("br-template").value = initialTemplate;
    $("br-errors").hidden = true;
    $("br-apply").disabled = true;
    $("batch-rename-backdrop").hidden = false;
    refreshBatchRenamePreview();
    requestAnimationFrame(() => {
      $("br-template").focus();
      $("br-template").select();
    });
  }

  async function applyBatchRename() {
    if (!invoke || !state.batchRenamePaths.length) return;
    const tpl = $("br-template").value;
    try {
      const res = await invoke("batch_rename_apply", {
        paths: state.batchRenamePaths,
        template: tpl,
      });
      closeBatchRenameModal();
      const phaseNote = res.two_phase ? " (atómico 2 fases)" : "";
      showToast(`${res.count} elemento${res.count === 1 ? "" : "s"} renombrado${res.count === 1 ? "" : "s"}${phaseNote} · Ctrl+Z para deshacer`, "ok");
      const tab = activeTab();
      await loadTabDirectory(tab, tab.path, { pushHistory: false });
      return res;
    } catch (err) {
      $("br-errors").textContent = String(err);
      $("br-errors").hidden = false;
      showToast(String(err), "err");
      return null;
    }
  }

  async function actionDuplicateSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (!sel.length || !invoke) return;
    try {
      const res = await invoke("duplicate_files", { paths: sel.map((e) => e.full_path) });
      const skip = res.skipped_cloud ? ` (${res.skipped_cloud} solo-nube omitidos)` : "";
      showToast(`${res.created.length} copia${res.created.length === 1 ? "" : "s"} creada${res.created.length === 1 ? "" : "s"}${skip}`, "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false, selectPath: res.created[0] || null });
      return res;
    } catch (err) {
      showToast(String(err), "err");
      return null;
    }
  }

  async function actionUndoLast() {
    if (!invoke) return null;
    try {
      const res = await invoke("undo_last_action");
      const kind = res.undone.length === 0 && res.skipped.length > 0 ? "err" : "ok";
      showToast(res.summary, kind);
      const tab = activeTab();
      if (state.view === "files" && tab.path) {
        await loadTabDirectory(tab, tab.path, { pushHistory: false });
      }
      return res;
    } catch (err) {
      showToast(String(err), "err");
      return null;
    }
  }

  function closeTabById(id) {
    if (state.tabs.length <= 1) return;
    const idx = state.tabs.findIndex((t) => t.id === id);
    if (idx < 0) return;
    const removed = state.tabs[idx];
    if (removed.path) {
      state.closedTabs.push(removed.path);
      if (state.closedTabs.length > 20) state.closedTabs.shift();
    }
    state.tabs.splice(idx, 1);
    if (state.activeTabId === id) {
      state.activeTabId = state.tabs[Math.max(0, idx - 1)].id;
    }
    syncActiveTabUI();
  }

  function reopenClosedTab() {
    const path = state.closedTabs.pop();
    if (!path) {
      showToast("No hay pestañas cerradas para reabrir.");
      return false;
    }
    const nt = makeTab(path);
    state.tabs.push(nt);
    state.activeTabId = nt.id;
    loadTabDirectory(nt, path);
    return true;
  }

  async function revealFileInExplorerTab(filePath) {
    const clean = String(filePath || "").trim();
    state.viewerOnly = false;
    $("shell").classList.remove("viewer-only");
    setView("files");
    if (!clean) return;
    const sepIdx = Math.max(clean.lastIndexOf("\\"), clean.lastIndexOf("/"));
    const dir = sepIdx > 0 ? clean.slice(0, sepIdx) : (state.boot?.default_dir || "");
    const targetDir = /^[A-Za-z]:$/.test(dir) ? `${dir}\\` : dir;
    const tab = activeTab();
    await loadTabDirectory(tab, targetDir, { selectPath: clean });
  }

  // ========= PALETA «IR A CARPETA» (Ctrl+P) Y ATAJOS (F1) =========
  function resolveDirectGoToPath(raw) {
    const q = raw.trim();
    if (!q) return null;
    const tab = activeTab();
    const home = state.boot?.default_dir || "";
    if (q === "..") {
      return tab.parent || null;
    }
    if (q === "~" || q.startsWith("~/") || q.startsWith("~\\")) {
      if (!home) return null;
      const tail = q.slice(1).replace(/^[\\/]+/, "");
      return tail ? `${home.replace(/[\\/]+$/, "")}\\${tail.replace(/\//g, "\\")}` : home;
    }
    if (/^[A-Za-z]:[\\/]/.test(q) || /^\\\\/.test(q)) {
      return q;
    }
    if (/^[A-Za-z]:$/.test(q)) {
      return `${q}\\`;
    }
    if (q.startsWith("..\\") || q.startsWith("../")) {
      let base = (tab.path || home).replace(/[\\/]+$/, "");
      const parts = q.split(/[\\/]/);
      for (const seg of parts) {
        if (!seg || seg === ".") continue;
        if (seg === "..") {
          const i = Math.max(base.lastIndexOf("\\"), base.lastIndexOf("/"));
          if (i > 1) base = base.slice(0, i);
        } else {
          base = `${base}\\${seg}`;
        }
      }
      return /^[A-Za-z]:$/.test(base) ? `${base}\\` : base;
    }
    if (q.includes("\\") || q.includes("/")) {
      const base = (tab.path || home).replace(/[\\/]+$/, "");
      return `${base}\\${q.replace(/\//g, "\\")}`;
    }
    return null;
  }

  function buildGoToCandidates(query) {
    const raw = String(query || "").trim();
    const folded = foldSearchText(raw);
    const tokens = folded.split(/\s+/).filter(Boolean);
    const items = [];
    const seen = new Set();

    const direct = resolveDirectGoToPath(raw);
    if (direct) {
      const key = direct.replace(/[\\/]+$/, "").toLowerCase();
      seen.add(key);
      items.push({
        label: raw === ".." ? "Carpeta superior (..)" : `Ir a «${raw}»`,
        path: direct,
        kind: "Ruta",
        score: 1000,
      });
    }

    const pushCandidate = (label, path, kind, baseScore) => {
      if (!path) return;
      const key = path.replace(/[\\/]+$/, "").toLowerCase();
      if (seen.has(key)) return;
      const hay = foldSearchText(`${label} ${path}`);
      if (tokens.length > 0 && !tokens.every((tk) => hay.includes(tk))) return;
      seen.add(key);
      let score = baseScore;
      if (folded && foldSearchText(label).startsWith(folded)) score += 40;
      items.push({ label, path, kind, score });
    };

    const tab = activeTab();
    if (tab?.parent) {
      pushCandidate("Carpeta superior (..)", tab.parent, "Subir", 160);
    }
    for (const q of state.quickPlaces) {
      pushCandidate(q.label, q.path, "Lugar", 140);
    }
    for (const d of state.drives) {
      pushCandidate(`${d.letter}: ${d.label}`, d.path, "Unidad", 120);
    }
    for (const r of state.recentDirs) {
      pushCandidate(tabDisplayTitle(r.path), r.path, "Reciente", 100 + Math.min(20, r.visits || 0));
    }

    items.sort((a, b) => b.score - a.score);
    return items.slice(0, 40);
  }

  function renderGoToList() {
    const ul = $("goto-list");
    const items = state.gotoItems;
    if (!items.length) {
      ul.innerHTML = `<li class="meta" style="padding:14px 10px">Sin carpetas coincidentes. Escribe una ruta absoluta, «..» o «~».</li>`;
      $("goto-count").textContent = "0";
      return;
    }
    state.gotoIdx = clamp(state.gotoIdx, 0, items.length - 1);
    $("goto-count").textContent = `${state.gotoIdx + 1}/${items.length}`;
    ul.innerHTML = items
      .map((it, idx) => `
        <li>
          <button class="palette-item${idx === state.gotoIdx ? " active" : ""}" data-goto-idx="${idx}" type="button">
            <span class="palette-item-main">
              <span class="palette-item-title">${escapeHtml(it.label)}</span>
              <span class="palette-item-path mono">${escapeHtml(it.path)}</span>
            </span>
            <span class="palette-kind mono">${escapeHtml(it.kind)}</span>
          </button>
        </li>`)
      .join("");
    const act = ul.querySelector(".palette-item.active");
    if (act) act.scrollIntoView({ block: "nearest" });
  }

  async function openGoToPalette() {
    if (!state.placesLoaded) await loadPlacesAndDrivesDeferred();
    state.gotoOpen = true;
    $("goto-backdrop").hidden = false;
    $("goto-input").value = "";
    state.gotoIdx = 0;
    state.gotoItems = buildGoToCandidates("");
    renderGoToList();
    requestAnimationFrame(() => {
      $("goto-input").focus();
      $("goto-input").select();
    });
  }

  function closeGoToPalette() {
    state.gotoOpen = false;
    $("goto-backdrop").hidden = true;
  }

  async function confirmGoTo(newTab = false, explicitIdx = null) {
    const idx = explicitIdx != null ? explicitIdx : state.gotoIdx;
    const item = state.gotoItems[idx];
    if (!item) return;
    closeGoToPalette();
    if (state.view !== "files") setView("files");
    if (newTab) {
      const nt = makeTab(item.path);
      state.tabs.push(nt);
      state.activeTabId = nt.id;
      await loadTabDirectory(nt, item.path);
    } else {
      await loadTabDirectory(activeTab(), item.path);
    }
  }

  function openShortcutsModal(force = null) {
    const next = force == null ? !state.shortcutsOpen : !!force;
    state.shortcutsOpen = next;
    $("shortcuts-backdrop").hidden = !next;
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

  async function actionZipCreateSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (!sel.length) return;
    try {
      const res = await invoke("zip_create_cmd", {
        paths: sel.map((e) => e.full_path),
        output: null,
      });
      const skip = res.skipped_cloud ? ` (${res.skipped_cloud} solo-nube omitidos)` : "";
      showToast(`ZIP creado (${res.files} archivo${res.files === 1 ? "" : "s"}, ${formatBytes(res.output_bytes)})${skip}`, "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function actionZipExtractSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (sel.length !== 1 || sel[0].is_dir || sel[0].ext !== "zip") return;
    try {
      const res = await invoke("zip_extract_cmd", {
        path: sel[0].full_path,
        outputDir: null,
      });
      showToast(`Extraídos ${res.files} archivo${res.files === 1 ? "" : "s"} en «${tabDisplayTitle(res.output_dir)}»`, "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  // ========= VISOR INTEGRADO (FOTO NIVEL ZEIGER / AUDIO ESTILO UNTITLED / VIDEO MEJORADO) =========
  function stopAudioRaf() {
    if (state.viewerAudio.rafId) {
      cancelAnimationFrame(state.viewerAudio.rafId);
      state.viewerAudio.rafId = 0;
    }
  }

  function setViewerFocus(on) {
    state.viewerFocus = !!on;
    $("view-viewer").classList.toggle("viewer-focus", state.viewerFocus);
    $("vt-focus").setAttribute("aria-pressed", state.viewerFocus ? "true" : "false");
    if (state.viewerDesc?.kind === "image") {
      requestAnimationFrame(() => {
        if (state.viewerPhoto.fitMode) resetPhotoTransform(false);
        else applyPhotoTransform();
      });
    } else if (state.viewerDesc?.kind === "audio") {
      requestAnimationFrame(drawAudioWaveform);
    }
  }

  function updateViewerToolbar() {
    const desc = state.viewerDesc;
    const kind = desc && !desc.cloud_only ? desc.kind : null;
    const sibs = state.viewerSiblings;
    const hasSibs = sibs.items.length > 1;
    $("vt-nav-group").hidden = !kind || kind === "pdf" || sibs.items.length === 0;
    $("vt-prev").disabled = !hasSibs;
    $("vt-next").disabled = !hasSibs;
    $("vt-counter").textContent = sibs.items.length
      ? `${sibs.index + 1} / ${sibs.items.length}`
      : "";
    $("vt-photo-group").hidden = kind !== "image";
    $("vt-pdf-group").hidden = kind !== "pdf";
    $("vt-video-group").hidden = kind !== "video";
    $("vt-common-group").hidden = !desc;
    $("vt-focus").setAttribute("aria-pressed", state.viewerFocus ? "true" : "false");
    $("vt-eyedropper").setAttribute("aria-pressed", state.viewerPhoto.eyedropper ? "true" : "false");
    $("vt-vid-queue").setAttribute("aria-pressed", state.viewerQueueOpen ? "true" : "false");
    $("audio-queue-btn").setAttribute("aria-pressed", state.viewerQueueOpen ? "true" : "false");
    $("vt-vid-repeat").setAttribute("aria-pressed", state.viewerVideo.repeat ? "true" : "false");
    const vs = state.viewerVideo.speeds[state.viewerVideo.speedIdx];
    $("vt-vid-speed").textContent = `${String(vs).replace(".", ",")}×`;

    if (kind === "pdf") {
      const pdf = state.viewerPdf;
      $("vt-pdf-prev").disabled = pdf.page <= 1;
      $("vt-pdf-next").disabled = pdf.page >= pdf.pageCount;
      $("vt-pdf-page-input").max = String(pdf.pageCount);
      if (document.activeElement !== $("vt-pdf-page-input")) {
        $("vt-pdf-page-input").value = String(pdf.page);
      }
      $("vt-pdf-page-total").textContent = `/ ${pdf.pageCount}`;
      $("vt-pdf-zoom-label").textContent = `${Math.round(pdf.scale * 100)}%`;
      $("vt-pdf-theme").setAttribute("aria-pressed", pdf.darkPaper ? "true" : "false");
      $("vt-pdf-theme").textContent = pdf.darkPaper ? "Oscuro" : "Papel";
      $("vt-pdf-search").setAttribute("aria-pressed", pdf.searchOpen ? "true" : "false");
      $("vt-pdf-thumbs").setAttribute("aria-pressed", pdf.thumbsOpen ? "true" : "false");
    }
  }

  function renderViewerQueue() {
    const drawer = $("viewer-queue-drawer");
    const list = $("viewer-queue-list");
    const sibs = state.viewerSiblings;
    const kind = state.viewerDesc?.kind;
    if (!kind || (kind !== "audio" && kind !== "video")) {
      drawer.hidden = true;
      return;
    }
    drawer.hidden = !state.viewerQueueOpen;
    $("viewer-queue-title").textContent = kind === "audio" ? "Cola de audio" : "Cola de vídeo";
    $("viewer-queue-count").textContent = String(sibs.items.length);
    if (!state.viewerQueueOpen) return;
    list.innerHTML = sibs.items
      .map((item, idx) => {
        const active = idx === sibs.index ? " active" : "";
        return `<li><button class="vq-item${active}" data-vq-idx="${idx}" type="button" title="${escapeHtml(item.path)}"><span class="vq-idx mono">${idx + 1}</span><span class="vq-name">${escapeHtml(item.name)}</span></button></li>`;
      })
      .join("");
    const activeBtn = list.querySelector(".vq-item.active");
    if (activeBtn) activeBtn.scrollIntoView({ block: "nearest" });
  }

  function toggleViewerQueue(force = null) {
    const kind = state.viewerDesc?.kind;
    if (kind !== "audio" && kind !== "video") return;
    state.viewerQueueOpen = force == null ? !state.viewerQueueOpen : !!force;
    updateViewerToolbar();
    renderViewerQueue();
  }

  function preloadImageNeighbors() {
    const sibs = state.viewerSiblings;
    if (sibs.kind !== "image" || !sibs.items.length) return;
    const cache = state.viewerPreloadCache;
    let missingNearbyUrl = false;
    const offsets = [-1, 1, -2, 2, -3, 3, -4, 4];
    for (const off of offsets) {
      const idx = sibs.index + off;
      if (idx < 0 || idx >= sibs.items.length) continue;
      const item = sibs.items[idx];
      if (!item.media_url) {
        missingNearbyUrl = true;
        continue;
      }
      if (!cache.has(item.media_url)) {
        const pre = new Image();
        pre.crossOrigin = "anonymous";
        pre.decoding = "async";
        pre.src = item.media_url;
        cache.set(item.media_url, pre);
        if (cache.size > 16) {
          const oldest = cache.keys().next().value;
          cache.delete(oldest);
        }
      }
    }
    if (missingNearbyUrl && state.viewerDesc?.path && invoke) {
      const reqId = state.viewerReqId;
      invoke("list_media_siblings", { path: state.viewerDesc.path, kind: "image" })
        .then((res) => {
          if (state.viewerReqId !== reqId) return;
          state.viewerSiblings = { kind: "image", index: res.index, items: res.items };
          updateViewerToolbar();
          for (const off of offsets) {
            const idx = res.index + off;
            const url = res.items[idx]?.media_url;
            if (url && !cache.has(url)) {
              const pre = new Image();
              pre.crossOrigin = "anonymous";
              pre.decoding = "async";
              pre.src = url;
              cache.set(url, pre);
              if (cache.size > 16) {
                const oldest = cache.keys().next().value;
                cache.delete(oldest);
              }
            }
          }
        })
        .catch(() => {});
    }
  }

  function loadViewerSiblings(desc, reqId) {
    if (!invoke || !desc || desc.cloud_only || !["image", "audio", "video"].includes(desc.kind)) {
      state.viewerSiblings = { kind: null, index: 0, items: [] };
      updateViewerToolbar();
      renderViewerQueue();
      return;
    }
    const prev = state.viewerSiblings;
    if (prev.kind === desc.kind && prev.items.length) {
      const hit = prev.items.findIndex((it) => it.path.toLowerCase() === desc.path.toLowerCase());
      if (hit >= 0) {
        prev.index = hit;
        if (desc.media_url) prev.items[hit].media_url = desc.media_url;
        updateViewerToolbar();
        renderViewerQueue();
        if (desc.kind === "image") preloadImageNeighbors();
        if (desc.kind === "audio") updateAudioTrackMeta();
        return;
      }
    }
    invoke("list_media_siblings", { path: desc.path, kind: desc.kind })
      .then((res) => {
        if (state.viewerReqId !== reqId) return;
        state.viewerSiblings = { kind: desc.kind, index: res.index, items: res.items };
        updateViewerToolbar();
        renderViewerQueue();
        if (desc.kind === "image") preloadImageNeighbors();
        if (desc.kind === "audio") updateAudioTrackMeta();
      })
      .catch(() => {});
  }

  async function navigateViewerSibling(delta, opts = {}) {
    const sibs = state.viewerSiblings;
    if (!sibs.items.length) return;
    const len = sibs.items.length;
    if (len <= 1) {
      if (opts.fromEnded && state.viewerDesc?.kind === "audio" && state.viewerAudio.repeat !== "off") {
        const aud = $("viewer-audio");
        aud.currentTime = 0;
        aud.play().catch(() => {});
      }
      return;
    }
    let nextIdx;
    if (state.viewerDesc?.kind === "audio" && state.viewerAudio.shuffle && delta > 0) {
      do {
        nextIdx = Math.floor(Math.random() * len);
      } while (nextIdx === sibs.index);
    } else {
      const raw = sibs.index + delta;
      if (raw < 0 || raw >= len) {
        if (opts.wrap || (state.viewerDesc?.kind === "audio" && state.viewerAudio.repeat === "all")) {
          nextIdx = ((raw % len) + len) % len;
        } else {
          showViewerHud(raw < 0 ? "Primer elemento" : "Último elemento");
          return;
        }
      } else {
        nextIdx = raw;
      }
    }
    sibs.index = nextIdx;
    const target = sibs.items[nextIdx];
    if (!target) return;
    try {
      await openInViewer(target.path);
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function trashCurrentViewerItem() {
    const desc = state.viewerDesc;
    if (!desc || !invoke) return;
    try {
      await invoke("trash_files", { paths: [desc.path] });
      showToast(`«${desc.name}» enviado a la Papelera`, "ok");
      const sibs = state.viewerSiblings;
      const idx = sibs.items.findIndex((it) => it.path.toLowerCase() === desc.path.toLowerCase());
      if (idx >= 0) sibs.items.splice(idx, 1);
      if (sibs.items.length > 0) {
        const nextIdx = Math.min(idx >= 0 ? idx : sibs.index, sibs.items.length - 1);
        sibs.index = nextIdx;
        await openInViewer(sibs.items[nextIdx].path);
      } else {
        const imgEl = $("viewer-img");
        const vidEl = $("viewer-video");
        const audEl = $("viewer-audio");
        vidEl.pause();
        vidEl.removeAttribute("src");
        audEl.pause();
        audEl.removeAttribute("src");
        stopAudioRaf();
        imgEl.hidden = true;
        vidEl.hidden = true;
        $("viewer-audio-wrap").hidden = true;
        $("viewer-grid").hidden = true;
        state.viewerDesc = null;
        $("viewer-path").textContent = "";
        $("viewer-info").textContent = "Carpeta sin más archivos de este tipo";
        updateTopbar();
        updateViewerToolbar();
        renderViewerQueue();
      }
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  // ----- Visor de fotos nivel Zeiger (zoom hacia cursor 128×, rejilla >=12×, pan, cuentagotas C, rotar R) -----
  function resetPhotoTransform(fillViewport = false) {
    const imgEl = $("viewer-img");
    const stage = $("viewer-stage");
    const p = state.viewerPhoto;
    const nw = imgEl.naturalWidth;
    const nh = imgEl.naturalHeight;
    if (!nw || !nh) return;
    const rect = stage.getBoundingClientRect();
    const sw = Math.max(rect.width, 1);
    const sh = Math.max(rect.height, 1);
    const rw = p.rot % 180 === 0 ? nw : nh;
    const rh = p.rot % 180 === 0 ? nh : nw;
    const rawFit = Math.min(sw / rw, sh / rh);
    p.scale = clamp(fillViewport ? rawFit : Math.min(1, rawFit), 0.02, 128);
    p.panX = 0;
    p.panY = 0;
    p.fitMode = true;
    applyPhotoTransform();
  }

  function applyPhotoTransform() {
    const imgEl = $("viewer-img");
    const stage = $("viewer-stage");
    const p = state.viewerPhoto;
    const nw = imgEl.naturalWidth;
    const nh = imgEl.naturalHeight;
    if (!nw || !nh || imgEl.hidden) return;
    imgEl.classList.add("transformed");
    imgEl.classList.toggle("pixelated", p.scale >= 12);
    imgEl.style.width = `${nw}px`;
    imgEl.style.height = `${nh}px`;
    imgEl.style.transform = `translate(calc(-50% + ${p.panX}px), calc(-50% + ${p.panY}px)) scale(${p.scale}) rotate(${p.rot}deg)`;

    stage.classList.toggle("eyedropper-active", p.eyedropper);
    stage.classList.toggle("panning", p.panning);
    stage.classList.toggle("pan-ready", !p.eyedropper && !p.panning);

    const pct = p.scale >= 10 ? `${Math.round(p.scale * 100)}%` : `${Math.round(p.scale * 100)}%`;
    $("vt-zoom-label").textContent = pct;
    if (state.viewerDesc) {
      const rotTxt = p.rot ? ` · ${p.rot}°` : "";
      $("viewer-info").textContent = `${nw}×${nh} · ${pct}${rotTxt} · ${formatBytes(state.viewerDesc.size)}`;
    }
    drawPixelGrid();
  }

  function zoomPhotoAt(newScale, clientX = null, clientY = null) {
    const stage = $("viewer-stage");
    const p = state.viewerPhoto;
    const next = clamp(newScale, 0.02, 128);
    const rect = stage.getBoundingClientRect();
    const cx = rect.width / 2;
    const cy = rect.height / 2;
    const mx = clientX == null ? cx : clientX - rect.left;
    const my = clientY == null ? cy : clientY - rect.top;
    const ratio = next / (p.scale || 1);
    p.panX = mx - cx - (mx - cx - p.panX) * ratio;
    p.panY = my - cy - (my - cy - p.panY) * ratio;
    p.scale = next;
    p.fitMode = false;
    applyPhotoTransform();
  }

  function screenToImagePixel(clientX, clientY) {
    const imgEl = $("viewer-img");
    const stage = $("viewer-stage");
    const p = state.viewerPhoto;
    const nw = imgEl.naturalWidth;
    const nh = imgEl.naturalHeight;
    if (!nw || !nh || imgEl.hidden) return null;
    const rect = stage.getBoundingClientRect();
    const cx = rect.width / 2;
    const cy = rect.height / 2;
    const mx = clientX - rect.left;
    const my = clientY - rect.top;
    const rx = (mx - cx - p.panX) / p.scale;
    const ry = (my - cy - p.panY) / p.scale;
    let dx, dy;
    if (p.rot === 90) { dx = ry; dy = -rx; }
    else if (p.rot === 180) { dx = -rx; dy = -ry; }
    else if (p.rot === 270) { dx = -ry; dy = rx; }
    else { dx = rx; dy = ry; }
    const ix = dx + nw / 2;
    const iy = dy + nh / 2;
    const px = Math.floor(ix);
    const py = Math.floor(iy);
    if (px < 0 || py < 0 || px >= nw || py >= nh) return null;
    return { px, py };
  }

  function drawPixelGrid() {
    const canvas = $("viewer-grid");
    const imgEl = $("viewer-img");
    const stage = $("viewer-stage");
    const p = state.viewerPhoto;
    if (state.viewerDesc?.kind !== "image" || imgEl.hidden || p.scale < 12) {
      canvas.hidden = true;
      return;
    }
    const nw = imgEl.naturalWidth;
    const nh = imgEl.naturalHeight;
    if (!nw || !nh) { canvas.hidden = true; return; }
    canvas.hidden = false;
    const rect = stage.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const cw = Math.max(1, Math.round(rect.width * dpr));
    const ch = Math.max(1, Math.round(rect.height * dpr));
    if (canvas.width !== cw || canvas.height !== ch) {
      canvas.width = cw;
      canvas.height = ch;
    }
    const ctx = canvas.getContext("2d");
    ctx.clearRect(0, 0, cw, ch);

    const rw = p.rot % 180 === 0 ? nw : nh;
    const rh = p.rot % 180 === 0 ? nh : nw;
    const cx = rect.width / 2;
    const cy = rect.height / 2;
    const left = cx + p.panX - (rw / 2) * p.scale;
    const top = cy + p.panY - (rh / 2) * p.scale;
    const right = left + rw * p.scale;
    const bottom = top + rh * p.scale;

    const cStart = Math.max(0, Math.ceil((0 - left) / p.scale));
    const cEnd = Math.min(rw, Math.floor((rect.width - left) / p.scale));
    const rStart = Math.max(0, Math.ceil((0 - top) / p.scale));
    const rEnd = Math.min(rh, Math.floor((rect.height - top) / p.scale));

    const y0 = Math.max(0, Math.round(top * dpr));
    const y1 = Math.min(ch, Math.round(bottom * dpr));
    const x0 = Math.max(0, Math.round(left * dpr));
    const x1 = Math.min(cw, Math.round(right * dpr));

    ctx.lineWidth = 1;
    ctx.strokeStyle = "rgba(130, 130, 136, 0.34)";
    ctx.beginPath();
    for (let c = cStart; c <= cEnd; c++) {
      const gx = Math.round((left + c * p.scale) * dpr) + 0.5;
      ctx.moveTo(gx, y0);
      ctx.lineTo(gx, y1);
    }
    for (let r = rStart; r <= rEnd; r++) {
      const gy = Math.round((top + r * p.scale) * dpr) + 0.5;
      ctx.moveTo(x0, gy);
      ctx.lineTo(x1, gy);
    }
    ctx.stroke();

    if (p.eyedropper && p.hoverPixel) {
      const { px, py } = p.hoverPixel;
      let col, row;
      if (p.rot === 90) { col = nh - 1 - py; row = px; }
      else if (p.rot === 180) { col = nw - 1 - px; row = nh - 1 - py; }
      else if (p.rot === 270) { col = py; row = nw - 1 - px; }
      else { col = px; row = py; }
      const hx = Math.round((left + col * p.scale) * dpr) + 0.5;
      const hy = Math.round((top + row * p.scale) * dpr) + 0.5;
      const hs = Math.round(p.scale * dpr);
      ctx.strokeStyle = "#f2f2ef";
      ctx.lineWidth = Math.max(1.5, dpr);
      ctx.strokeRect(hx, hy, hs, hs);
    }
  }

  function ensurePhotoOffscreen() {
    const imgEl = $("viewer-img");
    const p = state.viewerPhoto;
    if (!imgEl.naturalWidth || !imgEl.naturalHeight) return null;
    if (p.offscreen && p.offscreenSrc === imgEl.src) return p.offscreenCtx;
    const c = document.createElement("canvas");
    c.width = imgEl.naturalWidth;
    c.height = imgEl.naturalHeight;
    const ctx = c.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(imgEl, 0, 0, c.width, c.height);
    p.offscreen = c;
    p.offscreenCtx = ctx;
    p.offscreenSrc = imgEl.src;
    return ctx;
  }

  function samplePhotoPixel(px, py) {
    try {
      const ctx = ensurePhotoOffscreen();
      if (!ctx) return null;
      const data = ctx.getImageData(px, py, 1, 1).data;
      const toHex = (n) => n.toString(16).padStart(2, "0").toUpperCase();
      const hex = `#${toHex(data[0])}${toHex(data[1])}${toHex(data[2])}`;
      state.viewerPhoto.lastColor = hex;
      const sw = $("vt-color-swatch");
      sw.style.background = hex;
      sw.hidden = false;
      $("vt-color-label").textContent = hex;
      return { hex, r: data[0], g: data[1], b: data[2], px, py };
    } catch (_) {
      return null;
    }
  }

  async function pickAndCopyColorAt(clientX, clientY) {
    const hit = screenToImagePixel(clientX, clientY);
    if (!hit) return null;
    const res = samplePhotoPixel(hit.px, hit.py);
    if (!res) return null;
    await copyPlainText(res.hex);
    showViewerHud(`${res.hex} · (${res.px}, ${res.py}) copiado`);
    showToast(`Color ${res.hex} copiado al portapapeles`, "ok");
    return res;
  }

  async function toggleEyedropper(fromKey = false) {
    if (state.viewerDesc?.kind !== "image") return;
    const p = state.viewerPhoto;
    p.eyedropper = !p.eyedropper;
    updateViewerToolbar();
    applyPhotoTransform();
    if (p.eyedropper && fromKey && p.lastMouseX != null && p.lastMouseY != null) {
      await pickAndCopyColorAt(p.lastMouseX, p.lastMouseY);
    } else if (p.eyedropper) {
      showViewerHud("Cuentagotas activo · clic para copiar #RRGGBB");
    } else {
      p.hoverPixel = null;
      drawPixelGrid();
    }
  }

  function rotatePhotoView() {
    if (state.viewerDesc?.kind !== "image") return;
    state.viewerPhoto.rot = (state.viewerPhoto.rot + 90) % 360;
    resetPhotoTransform(false);
    showViewerHud(`Rotación ${state.viewerPhoto.rot}°`);
  }

  // ----- Reproductor de audio nativo estilo Untitled -----
  function generateFallbackWaveform(seedStr, barCount = 320) {
    let h = 2166136261 >>> 0;
    for (let i = 0; i < seedStr.length; i++) {
      h ^= seedStr.charCodeAt(i);
      h = Math.imul(h, 16777619) >>> 0;
    }
    const nextRand = () => {
      h = (h + 0x6D2B79F5) >>> 0;
      let t = Math.imul(h ^ (h >>> 15), 1 | h);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    const raw = new Float32Array(barCount);
    for (let i = 0; i < barCount; i++) {
      const pos = i / barCount;
      const env = Math.sin(Math.min(1, pos * 10) * Math.PI * 0.5)
        * Math.sin(Math.min(1, (1 - pos) * 10) * Math.PI * 0.5);
      const wave = 0.45 + 0.35 * Math.sin(pos * Math.PI * 7 + (h % 7)) * Math.cos(pos * Math.PI * 19);
      raw[i] = clamp((0.18 + 0.72 * nextRand() * (0.65 + 0.35 * wave)) * (0.35 + 0.65 * env), 0.08, 0.96);
    }
    const smooth = new Array(barCount);
    for (let i = 0; i < barCount; i++) {
      const a = raw[Math.max(0, i - 1)];
      const b = raw[i];
      const c = raw[Math.min(barCount - 1, i + 1)];
      smooth[i] = a * 0.22 + b * 0.56 + c * 0.22;
    }
    return smooth;
  }

  async function decodeRealWaveform(desc, reqId) {
    const a = state.viewerAudio;
    if (a.decodeAbort) {
      a.decodeAbort.abort();
      a.decodeAbort = null;
    }
    a.peaks = generateFallbackWaveform(`${desc.name}|${desc.size}`, 320);
    a.peaksReal = false;
    $("audio-wave-status").textContent = desc.size > 25 * 1024 * 1024 ? "Onda estimada (>25 MB)" : "";
    drawAudioWaveform();

    if (!desc.media_url || desc.size > 25 * 1024 * 1024) return;
    const ctrl = new AbortController();
    a.decodeAbort = ctrl;
    try {
      const resp = await fetch(desc.media_url, { signal: ctrl.signal });
      if (!resp.ok) return;
      const buf = await resp.arrayBuffer();
      if (state.viewerReqId !== reqId || ctrl.signal.aborted) return;
      if (buf.byteLength === 0 || buf.byteLength > 25 * 1024 * 1024) return;

      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      if (!a.decodeCtx) a.decodeCtx = new AudioCtx();
      const decoded = await a.decodeCtx.decodeAudioData(buf.slice(0));
      if (state.viewerReqId !== reqId || ctrl.signal.aborted) return;

      const channels = decoded.numberOfChannels;
      const len = decoded.length;
      if (!channels || !len) return;
      const barCount = clamp(Math.round(decoded.duration * 12), 180, 640);
      const block = Math.max(1, Math.floor(len / barCount));
      const ch0 = decoded.getChannelData(0);
      const ch1 = channels > 1 ? decoded.getChannelData(1) : null;
      const stride = Math.max(1, Math.floor(block / 64));
      const peaks = new Array(barCount);
      let maxVal = 0.001;
      for (let i = 0; i < barCount; i++) {
        const start = i * block;
        const end = Math.min(len, start + block);
        let peak = 0;
        for (let s = start; s < end; s += stride) {
          let v = Math.abs(ch0[s]);
          if (ch1) v = Math.max(v, Math.abs(ch1[s]));
          if (v > peak) peak = v;
        }
        peaks[i] = peak;
        if (peak > maxVal) maxVal = peak;
      }
      for (let i = 0; i < barCount; i++) {
        peaks[i] = clamp((peaks[i] / maxVal) * 0.94, 0.06, 0.98);
      }
      a.peaks = peaks;
      a.peaksReal = true;
      $("audio-wave-status").textContent = `${decoded.sampleRate / 1000} kHz · ${channels === 1 ? "Mono" : "Estéreo"}`;
      drawAudioWaveform();
    } catch (_) {
      // Fallback determinista ya está dibujado.
    }
  }

  function audioTapeMetrics() {
    const a = state.viewerAudio;
    const barStep = 4;
    const totalW = Math.max(1, a.peaks.length * barStep);
    return { barStep, totalW };
  }

  function drawAudioWaveform() {
    const wrap = $("viewer-audio-wrap");
    const canvas = $("audio-waveform");
    if (!wrap || wrap.hidden || !canvas) return;
    const rect = canvas.getBoundingClientRect();
    if (rect.width < 4 || rect.height < 4) return;
    const dpr = window.devicePixelRatio || 1;
    const cw = Math.round(rect.width * dpr);
    const ch = Math.round(rect.height * dpr);
    if (canvas.width !== cw || canvas.height !== ch) {
      canvas.width = cw;
      canvas.height = ch;
    }
    const ctx = canvas.getContext("2d");
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const w = rect.width;
    const h = rect.height;
    ctx.clearRect(0, 0, w, h);

    const styles = getComputedStyle(document.documentElement);
    const colPlayed = styles.getPropertyValue("--paper").trim() || "#f2f2ef";
    const colRest = styles.getPropertyValue("--line-3").trim() || "#4a4a4f";
    const colLine = styles.getPropertyValue("--line").trim() || "#222225";

    const midX = w / 2;
    const midY = h / 2;
    ctx.fillStyle = colLine;
    ctx.fillRect(0, Math.round(midY), w, 1);

    const aud = $("viewer-audio");
    const dur = Number.isFinite(aud.duration) && aud.duration > 0 ? aud.duration : 0;
    const cur = aud.currentTime || 0;
    const progress = dur > 0 ? clamp(cur / dur, 0, 1) : 0;

    const peaks = state.viewerAudio.peaks;
    const { barStep, totalW } = audioTapeMetrics();
    const barW = 2;
    const tapeStart = midX - progress * totalW;
    const maxBarH = h - 18;

    const first = Math.max(0, Math.floor((-tapeStart - barStep) / barStep));
    const last = Math.min(peaks.length - 1, Math.ceil((w - tapeStart + barStep) / barStep));

    for (let i = first; i <= last; i++) {
      const x = tapeStart + i * barStep;
      const amp = peaks[i] || 0.1;
      const bh = Math.max(3, amp * maxBarH);
      ctx.fillStyle = x <= midX ? colPlayed : colRest;
      ctx.fillRect(Math.round(x), Math.round(midY - bh / 2), barW, Math.round(bh));
    }
  }

  function updateAudioTrackMeta() {
    const desc = state.viewerDesc;
    if (!desc || desc.kind !== "audio") return;
    const stem = desc.name.replace(/\.[^.]+$/, "");
    const folder = desc.path.split(/[\\/]/).slice(-2, -1)[0] || "";
    const sibs = state.viewerSiblings;
    const idxTxt = sibs.items.length > 1 ? ` · ${sibs.index + 1}/${sibs.items.length}` : "";
    $("audio-track-title").textContent = stem || desc.name;
    $("audio-track-sub").textContent = `${(desc.ext || "AUDIO").toUpperCase()} · ${formatBytes(desc.size)}${folder ? ` · ${folder}` : ""}${idxTxt}`;
    $("audio-vinyl-fmt").textContent = (desc.ext || "AUDIO").toUpperCase();
  }

  function updateAudioUi() {
    const aud = $("viewer-audio");
    const playing = !aud.paused && !aud.ended;
    const dur = Number.isFinite(aud.duration) && aud.duration > 0 ? aud.duration : 0;
    const cur = aud.currentTime || 0;
    const progress = dur > 0 ? clamp(cur / dur, 0, 1) : 0;

    // Rotación acoplada directamente a audio.currentTime (33 1/3 RPM = 200°/s), sombra fija
    const deg = (cur * 200) % 360;
    $("audio-vinyl").style.transform = `rotate(${deg.toFixed(2)}deg)`;

    const arm = $("audio-tonearm");
    arm.classList.toggle("playing", playing);
    arm.style.transform = playing
      ? `rotate(${(2 + progress * 12).toFixed(2)}deg)`
      : "rotate(-22deg)";

    $("audio-ico-play").hidden = playing;
    $("audio-ico-pause").hidden = !playing;
    $("audio-time-cur").textContent = formatClock(cur);
    $("audio-time-dur").textContent = dur > 0 ? formatClock(dur) : "00:00";

    const sp = state.viewerAudio.speeds[state.viewerAudio.speedIdx];
    $("audio-speed-btn").textContent = `${String(sp).replace(".", ",")}×`;
    $("audio-shuffle-btn").setAttribute("aria-pressed", state.viewerAudio.shuffle ? "true" : "false");
    $("audio-repeat-btn").setAttribute("aria-pressed", state.viewerAudio.repeat !== "off" ? "true" : "false");
    $("audio-repeat-one").hidden = state.viewerAudio.repeat !== "one";

    drawAudioWaveform();
    updateMediaSessionPosition(aud);
  }

  function startAudioRaf() {
    if (state.viewerAudio.rafId) return;
    const tick = () => {
      state.viewerAudio.rafId = 0;
      const aud = $("viewer-audio");
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "audio") return;
      updateAudioUi();
      if (!aud.paused && !aud.ended) {
        state.viewerAudio.rafId = requestAnimationFrame(tick);
      }
    };
    state.viewerAudio.rafId = requestAnimationFrame(tick);
  }

  function setupMediaSession(desc, mediaEl) {
    if (!("mediaSession" in navigator) || !desc) return;
    try {
      const stem = desc.name.replace(/\.[^.]+$/, "");
      const folder = desc.path.split(/[\\/]/).slice(-2, -1)[0] || "Navaja";
      navigator.mediaSession.metadata = new MediaMetadata({
        title: stem || desc.name,
        artist: folder,
        album: (desc.ext || desc.kind || "Navaja").toUpperCase(),
      });
      const safe = (action, fn) => {
        try { navigator.mediaSession.setActionHandler(action, fn); } catch (_) {}
      };
      safe("play", () => mediaEl.play().catch(() => {}));
      safe("pause", () => mediaEl.pause());
      safe("stop", () => { mediaEl.pause(); mediaEl.currentTime = 0; });
      safe("previoustrack", () => navigateViewerSibling(-1, { wrap: true }));
      safe("nexttrack", () => navigateViewerSibling(1, { wrap: true }));
      safe("seekbackward", (d) => {
        mediaEl.currentTime = Math.max(0, (mediaEl.currentTime || 0) - (d?.seekOffset || 5));
      });
      safe("seekforward", (d) => {
        const dur = Number.isFinite(mediaEl.duration) ? mediaEl.duration : Infinity;
        mediaEl.currentTime = Math.min(dur, (mediaEl.currentTime || 0) + (d?.seekOffset || 5));
      });
      safe("seekto", (d) => {
        if (d && Number.isFinite(d.seekTime)) {
          mediaEl.currentTime = clamp(d.seekTime, 0, mediaEl.duration || Infinity);
        }
      });
      navigator.mediaSession.playbackState = mediaEl.paused ? "paused" : "playing";
    } catch (_) {}
  }

  function updateMediaSessionPosition(mediaEl) {
    if (!("mediaSession" in navigator)) return;
    try {
      navigator.mediaSession.playbackState = mediaEl.paused ? "paused" : "playing";
      if (
        typeof navigator.mediaSession.setPositionState === "function"
        && Number.isFinite(mediaEl.duration)
        && mediaEl.duration > 0
      ) {
        navigator.mediaSession.setPositionState({
          duration: mediaEl.duration,
          playbackRate: mediaEl.playbackRate || 1,
          position: clamp(mediaEl.currentTime || 0, 0, mediaEl.duration),
        });
      }
    } catch (_) {}
  }

  function stepVideoFrame(dir) {
    const vidEl = $("viewer-video");
    if (state.viewerDesc?.kind !== "video" || vidEl.hidden) return;
    vidEl.pause();
    const fps = state.viewerPlan?.fps > 1 ? state.viewerPlan.fps : 30;
    const step = 1 / fps;
    const dur = Number.isFinite(vidEl.duration) ? vidEl.duration : Infinity;
    vidEl.currentTime = clamp((vidEl.currentTime || 0) + dir * step, 0, dur);
    showViewerHud(`${dir > 0 ? "+1" : "−1"} fotograma · ${formatClock(vidEl.currentTime)}`);
  }

  // ----- Lector de PDF integrado 100 % Rust puro (hayro) -----
  function pdfPageUrl(page, scale) {
    const base = state.viewerPdf.baseUrl;
    if (!base) return "";
    const s = clamp(scale, 0.2, 5.0).toFixed(2);
    return `${base}?page=${page}&scale=${s}`;
  }

  function applyPdfDisplaySize() {
    const pdf = state.viewerPdf;
    const img = $("viewer-pdf-img");
    const wrap = $("pdf-canvas-wrap");
    if (!pdf.baseW || !pdf.baseH || !img) return;
    if (pdf.fitMode && wrap) {
      const availW = Math.max(wrap.clientWidth - 52, 240);
      const availH = Math.max(wrap.clientHeight - 44, 240);
      pdf.scale = clamp(Math.min(availW / pdf.baseW, availH / pdf.baseH), 0.25, 4.0);
    }
    img.style.width = `${Math.round(pdf.baseW * pdf.scale)}px`;
    img.style.height = `${Math.round(pdf.baseH * pdf.scale)}px`;
    updateViewerToolbar();
    if (state.viewerDesc) {
      $("viewer-info").textContent = `Pág. ${pdf.page}/${pdf.pageCount} · ${Math.round(pdf.scale * 100)}% · ${formatBytes(state.viewerDesc.size)}`;
    }
  }

  function schedulePdfSharpRerender() {
    const pdf = state.viewerPdf;
    clearTimeout(pdf.renderTimer);
    const dpr = window.devicePixelRatio || 1;
    const desired = clamp(pdf.scale * dpr, 0.35, 5.0);
    if (pdf.renderedScale > 0 && Math.abs(desired - pdf.renderedScale) / pdf.renderedScale < 0.14) {
      return;
    }
    const reqId = state.viewerReqId;
    const page = pdf.page;
    pdf.renderTimer = setTimeout(() => {
      if (state.viewerReqId !== reqId || state.viewerDesc?.kind !== "pdf" || state.viewerPdf.page !== page) return;
      renderPdfPage(page, { keepFit: state.viewerPdf.fitMode, silent: true });
    }, 150);
  }

  async function renderPdfPage(page, opts = {}) {
    const pdf = state.viewerPdf;
    const desc = state.viewerDesc;
    if (!desc || desc.kind !== "pdf" || !pdf.baseUrl) return;
    const reqId = state.viewerReqId;
    const targetPage = clamp(Math.floor(Number(page) || 1), 1, Math.max(1, pdf.pageCount));
    pdf.page = targetPage;
    if (!opts.keepFit && opts.fitMode != null) pdf.fitMode = !!opts.fitMode;

    const dpr = window.devicePixelRatio || 1;
    const renderScale = clamp((pdf.fitMode ? Math.max(pdf.scale, 1.35) : pdf.scale) * dpr, 0.4, 5.0);
    const url = pdfPageUrl(targetPage, renderScale);
    const img = $("viewer-pdf-img");

    updateTopbar();
    updateViewerToolbar();
    highlightActivePdfThumb();

    img.src = url;
    try {
      await img.decode();
    } catch (_) {
      await new Promise((resolve) => {
        if (img.complete) return resolve();
        img.addEventListener("load", resolve, { once: true });
        img.addEventListener("error", resolve, { once: true });
      });
    }
    if (state.viewerReqId !== reqId) return;
    if (img.naturalWidth > 0 && img.naturalHeight > 0) {
      pdf.renderedScale = renderScale;
      pdf.baseW = img.naturalWidth / renderScale;
      pdf.baseH = img.naturalHeight / renderScale;
      applyPdfDisplaySize();
      state.viewerFrameVerified = true;
      if (!opts.silent && !state.viewerFirstMarkSent) {
        state.viewerFirstMarkSent = true;
        await painted();
        if (state.viewerReqId === reqId) {
          await markTiming("se ve " + desc.name);
        }
      }
      // Precargar página siguiente y anterior en caché LRU del servidor local
      for (const nextP of [targetPage + 1, targetPage - 1]) {
        if (nextP >= 1 && nextP <= pdf.pageCount) {
          const pre = new Image();
          pre.decoding = "async";
          pre.src = pdfPageUrl(nextP, renderScale);
        }
      }
    }
  }

  function setPdfZoom(nextScale, clientX = null, clientY = null) {
    const pdf = state.viewerPdf;
    if (state.viewerDesc?.kind !== "pdf") return;
    const wrap = $("pdf-canvas-wrap");
    const prevScale = pdf.scale || 1;
    const clamped = clamp(nextScale, 0.25, 4.5);
    const ratio = clamped / prevScale;

    let relX = 0.5;
    let relY = 0.5;
    let cx = 0;
    let cy = 0;
    if (wrap && clientX != null && clientY != null) {
      const rect = wrap.getBoundingClientRect();
      cx = clientX - rect.left;
      cy = clientY - rect.top;
      relX = (wrap.scrollLeft + cx) / Math.max(wrap.scrollWidth, 1);
      relY = (wrap.scrollTop + cy) / Math.max(wrap.scrollHeight, 1);
    }

    pdf.fitMode = false;
    pdf.scale = clamped;
    applyPdfDisplaySize();

    if (wrap && clientX != null && clientY != null) {
      wrap.scrollLeft = Math.max(0, relX * wrap.scrollWidth - cx);
      wrap.scrollTop = Math.max(0, relY * wrap.scrollHeight - cy);
    } else if (wrap && Number.isFinite(ratio)) {
      wrap.scrollLeft = Math.max(0, wrap.scrollLeft * ratio);
      wrap.scrollTop = Math.max(0, wrap.scrollTop * ratio);
    }
    schedulePdfSharpRerender();
  }

  function togglePdfTheme() {
    if (state.viewerDesc?.kind !== "pdf") return;
    state.viewerPdf.darkPaper = !state.viewerPdf.darkPaper;
    $("viewer-pdf-wrap").classList.toggle("pdf-dark", state.viewerPdf.darkPaper);
    updateViewerToolbar();
    showViewerHud(state.viewerPdf.darkPaper ? "PDF: oscuro invertido" : "PDF: papel claro");
  }

  function highlightActivePdfThumb() {
    const list = $("pdf-thumbs-list");
    if (!list) return;
    const cur = state.viewerPdf.page;
    list.querySelectorAll(".pdf-thumb-item").forEach((el) => {
      const active = Number(el.dataset.pdfThumb) === cur;
      el.classList.toggle("active", active);
      if (active && state.viewerPdf.thumbsOpen) {
        el.scrollIntoView({ block: "nearest" });
      }
    });
  }

  function renderPdfThumbs() {
    const pdf = state.viewerPdf;
    const drawer = $("pdf-thumbs-drawer");
    const list = $("pdf-thumbs-list");
    drawer.hidden = !pdf.thumbsOpen;
    $("pdf-thumbs-count").textContent = String(pdf.pageCount);
    if (!pdf.thumbsOpen || !pdf.baseUrl) return;
    if (pdf.thumbsRenderedPath === pdf.path && list.children.length === pdf.pageCount) {
      highlightActivePdfThumb();
      return;
    }
    pdf.thumbsRenderedPath = pdf.path;
    let html = "";
    for (let i = 1; i <= pdf.pageCount; i++) {
      const act = i === pdf.page ? " active" : "";
      const thumbUrl = pdfPageUrl(i, 0.32);
      html += `
        <button class="pdf-thumb-item${act}" data-pdf-thumb="${i}" type="button" title="Ir a página ${i}">
          <img class="pdf-thumb-img" loading="lazy" decoding="async" src="${escapeHtml(thumbUrl)}" alt="Página ${i}" />
          <span class="pdf-thumb-num mono">${i}</span>
        </button>`;
    }
    list.innerHTML = html;
  }

  function togglePdfThumbs(force = null) {
    if (state.viewerDesc?.kind !== "pdf") return;
    state.viewerPdf.thumbsOpen = force == null ? !state.viewerPdf.thumbsOpen : !!force;
    updateViewerToolbar();
    renderPdfThumbs();
    if (state.viewerPdf.fitMode) {
      requestAnimationFrame(() => applyPdfDisplaySize());
    }
  }

  function togglePdfSearch(force = null) {
    if (state.viewerDesc?.kind !== "pdf") return;
    state.viewerPdf.searchOpen = force == null ? !state.viewerPdf.searchOpen : !!force;
    $("pdf-search-bar").hidden = !state.viewerPdf.searchOpen;
    updateViewerToolbar();
    if (state.viewerPdf.searchOpen) {
      requestAnimationFrame(() => {
        $("pdf-search-input").focus();
        $("pdf-search-input").select();
      });
    }
  }

  function renderPdfSearchResults() {
    const pdf = state.viewerPdf;
    const ul = $("pdf-search-results");
    const cnt = $("pdf-search-count");
    if (!pdf.searchQuery) {
      cnt.textContent = "";
      ul.hidden = true;
      ul.innerHTML = "";
      return;
    }
    const totalMatches = pdf.searchHits.reduce((acc, h) => acc + (h.count || 1), 0);
    cnt.textContent = pdf.searchHits.length
      ? `${pdf.searchIdx + 1}/${pdf.searchHits.length} (${totalMatches})`
      : "0";
    ul.hidden = pdf.searchHits.length === 0;
    ul.innerHTML = pdf.searchHits
      .map((h, i) => `
        <li>
          <button class="pdf-search-hit${i === pdf.searchIdx ? " active" : ""}" data-pdf-hit="${i}" type="button">
            <span class="pdf-search-hit-page mono">Pág. ${h.page} · ${h.count} coinc.</span>
            <span class="pdf-search-hit-snip">${escapeHtml(h.snippet)}</span>
          </button>
        </li>`)
      .join("");
  }

  async function runPdfSearch(query) {
    const pdf = state.viewerPdf;
    if (!pdf.path || !invoke) return [];
    const q = String(query || "").trim();
    pdf.searchQuery = q;
    if (!q) {
      pdf.searchHits = [];
      pdf.searchIdx = -1;
      renderPdfSearchResults();
      return [];
    }
    try {
      const hits = await invoke("search_pdf_text", { path: pdf.path, query: q });
      pdf.searchHits = hits || [];
      pdf.searchIdx = pdf.searchHits.length ? 0 : -1;
      renderPdfSearchResults();
      if (pdf.searchHits.length) {
        await renderPdfPage(pdf.searchHits[0].page);
      } else {
        showViewerHud("Sin coincidencias en el PDF");
      }
      return pdf.searchHits;
    } catch (err) {
      showToast(String(err), "err");
      return [];
    }
  }

  async function pdfSearchStep(delta) {
    const pdf = state.viewerPdf;
    if (!pdf.searchHits.length) return;
    pdf.searchIdx = (pdf.searchIdx + delta + pdf.searchHits.length) % pdf.searchHits.length;
    renderPdfSearchResults();
    await renderPdfPage(pdf.searchHits[pdf.searchIdx].page);
  }

  async function exportCurrentPdfPage() {
    const pdf = state.viewerPdf;
    if (!pdf.path || !invoke) return;
    try {
      const out = await invoke("export_pdf_page_png", {
        path: pdf.path,
        page: pdf.page,
        scale: 2.0,
        output: null,
      });
      showToast(`Página ${pdf.page} exportada a PNG`, "ok");
      showViewerHud(`PNG guardado: ${tabDisplayTitle(out)}`);
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function editCurrentPdfInTool() {
    const pdf = state.viewerPdf;
    if (!pdf.path) return;
    const p = pdf.path;
    setView("pdf");
    if (!state.pdfList.some((x) => x.path.toLowerCase() === p.toLowerCase())) {
      await addPdfFiles([p]);
    }
  }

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
    hideViewerHud();

    const imgEl = $("viewer-img");
    const gridEl = $("viewer-grid");
    const vidEl = $("viewer-video");
    const audWrap = $("viewer-audio-wrap");
    const audEl = $("viewer-audio");
    const pdfWrap = $("viewer-pdf-wrap");
    const cloudEl = $("viewer-cloud-notice");

    // Pausa mutua y limpieza limpia del medio previo
    stopAudioRaf();
    clearTimeout(state.viewerPdf.renderTimer);
    if (state.viewerAudio.decodeAbort) {
      state.viewerAudio.decodeAbort.abort();
      state.viewerAudio.decodeAbort = null;
    }
    vidEl.pause();
    vidEl.removeAttribute("src");
    vidEl.load();
    audEl.pause();
    audEl.removeAttribute("src");
    audEl.load();

    imgEl.hidden = true;
    imgEl.classList.remove("transformed", "pixelated");
    imgEl.style.width = "";
    imgEl.style.height = "";
    imgEl.style.transform = "";
    gridEl.hidden = true;
    vidEl.hidden = true;
    audWrap.hidden = true;
    if (pdfWrap) pdfWrap.hidden = true;
    $("pdf-search-bar").hidden = true;
    $("pdf-thumbs-drawer").hidden = true;
    cloudEl.hidden = true;

    const p = state.viewerPhoto;
    p.scale = 1;
    p.panX = 0;
    p.panY = 0;
    p.rot = 0;
    p.fitMode = true;
    p.panning = false;
    p.hoverPixel = null;
    p.offscreen = null;
    p.offscreenCtx = null;
    p.offscreenSrc = null;
    $("viewer-stage").classList.remove("pan-ready", "panning", "eyedropper-active");

    let desc = typeof pathOrDescriptor === "string"
      ? await invoke("open_media_descriptor", { path: pathOrDescriptor })
      : pathOrDescriptor;
    if (state.viewerReqId !== reqId) return desc;

    state.viewerDesc = desc;
    $("viewer-path").textContent = desc.path;
    $("viewer-info").textContent = `${formatBytes(desc.size)} · v:${desc.size}:${desc.mtime_ms}`;
    setView("viewer");
    if (desc.kind !== "audio" && desc.kind !== "video") {
      state.viewerQueueOpen = false;
    }
    updateViewerToolbar();
    renderViewerQueue();

    if (desc.cloud_only) {
      cloudEl.hidden = false;
      $("viewer-cloud-msg").textContent = `«${desc.name}» está solo en la nube (OneDrive CLOUD_ONLY). Navaja no lo descarga para vista previa.`;
      updateTopbar();
      return desc;
    }

    if (desc.kind === "pdf" && desc.pdf_page_base_url) {
      const pdf = state.viewerPdf;
      pdf.page = 1;
      pdf.pageCount = Math.max(1, desc.page_count || 1);
      pdf.scale = 1.25;
      pdf.renderedScale = 0;
      pdf.fitMode = true;
      pdf.darkPaper = false;
      pdf.thumbsOpen = false;
      pdf.thumbsRenderedPath = null;
      pdf.searchOpen = false;
      pdf.searchQuery = "";
      pdf.searchHits = [];
      pdf.searchIdx = -1;
      pdf.baseUrl = desc.pdf_page_base_url;
      pdf.path = desc.path;
      pdf.baseW = 0;
      pdf.baseH = 0;
      $("pdf-search-input").value = "";
      $("pdf-search-results").hidden = true;
      $("pdf-search-results").innerHTML = "";
      $("pdf-search-count").textContent = "";
      pdfWrap.classList.remove("pdf-dark");
      pdfWrap.hidden = false;
      updateTopbar();
      updateViewerToolbar();
      await renderPdfPage(1, { initial, fitMode: true });
      if (state.viewerReqId === reqId) {
        await painted();
      }
      return desc;
    }

    if (desc.kind === "image" && desc.media_url) {
      imgEl.hidden = false;
      imgEl.src = desc.media_url;
      loadViewerSiblings(desc, reqId);
      try {
        await imgEl.decode();
        if (state.viewerReqId !== reqId) return desc;
        resetPhotoTransform(false);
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

    if (desc.kind === "audio" && desc.media_url) {
      audWrap.hidden = false;
      audEl.muted = state.muted;
      audEl.volume = Number($("audio-vol-slider").value) || 1;
      audEl.playbackRate = state.viewerAudio.speeds[state.viewerAudio.speedIdx];
      audEl.src = desc.media_url;
      updateAudioTrackMeta();
      updateAudioUi();
      loadViewerSiblings(desc, reqId);
      decodeRealWaveform(desc, reqId);
      setupMediaSession(desc, audEl);

      let resolveReady = null;
      const readyPromise = initial
        ? new Promise((resolve) => {
            let done = false;
            resolveReady = () => { if (!done) { done = true; resolve(); } };
            setTimeout(resolveReady, 2000);
          })
        : null;

      const onAudioReady = async () => {
        if (state.viewerReqId !== reqId) return;
        state.viewerFrameVerified = true;
        updateAudioUi();
        const durTxt = Number.isFinite(audEl.duration) ? ` · ${formatClock(audEl.duration)}` : "";
        $("viewer-info").textContent = `${(desc.ext || "AUDIO").toUpperCase()}${durTxt} · ${formatBytes(desc.size)}`;
        if (!state.viewerFirstMarkSent) {
          state.viewerFirstMarkSent = true;
          await painted();
          if (state.viewerReqId === reqId) {
            await markTiming(`se ve ${desc.name}`);
          }
        }
        if (resolveReady) resolveReady();
      };

      audEl.addEventListener("loadedmetadata", onAudioReady, { once: true });
      audEl.addEventListener("canplay", onAudioReady, { once: true });
      audEl.addEventListener("error", () => {
        if (state.viewerReqId === reqId) state.viewerError = "Error al cargar el audio";
        if (resolveReady) resolveReady();
      }, { once: true });

      audEl.play().then(() => {
        if (state.viewerReqId === reqId) startAudioRaf();
      }).catch(() => {});

      if (readyPromise) await readyPromise;
      return desc;
    }

    if (desc.kind === "video" && desc.media_url) {
      vidEl.hidden = false;
      vidEl.muted = state.muted || true;
      vidEl.autoplay = true;
      vidEl.playsInline = true;
      vidEl.preload = "auto";
      vidEl.loop = state.viewerVideo.repeat;
      vidEl.playbackRate = state.viewerVideo.speeds[state.viewerVideo.speedIdx];
      loadViewerSiblings(desc, reqId);
      setupMediaSession(desc, vidEl);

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
        vidEl.playbackRate = state.viewerVideo.speeds[state.viewerVideo.speedIdx];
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
    } else if (entry.kind === "image" || entry.kind === "video" || entry.kind === "audio" || entry.kind === "pdf") {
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
      .filter((e) => !e.is_dir && (
        e.kind === "image" ||
        e.kind === "video" ||
        ["csv", "tsv", "json", "md", "markdown", "html", "htm", "txt", "zip"].includes(e.ext)
      ))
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
    if (state.mode === "data") return state.dataFormat.toUpperCase();
    if (state.mode === "doc") return state.docFormat.toUpperCase();
    if (state.mode === "zip") return state.zipOp === "extract" ? "EXTRAER" : "ZIP";
    const custom = $("vid-custom-mb").value.trim();
    const limitLabel = custom ? `${custom} MB` : state.videoPreset.toUpperCase();
    return state.videoFormat === "mp4"
      ? limitLabel
      : `${state.videoFormat.toUpperCase()} · ${limitLabel}`;
  }

  function setMode(mode) {
    state.mode = mode;
    document.querySelectorAll("#mode-segmented .seg").forEach((b) => {
      b.classList.toggle("active", b.dataset.mode === mode);
    });
    $("inspector-image").hidden = mode !== "image";
    $("inspector-video").hidden = mode !== "video";
    $("inspector-data").hidden = mode !== "data";
    $("inspector-doc").hidden = mode !== "doc";
    $("inspector-zip").hidden = mode !== "zip";
    $("run-action-btn").textContent =
      mode === "image" ? "Convertir lote" :
      mode === "video" ? "Encoger vídeo" :
      mode === "data" ? "Convertir datos" :
      mode === "doc" ? "Convertir documentos" :
      state.zipOp === "extract" ? "Extraer ZIP" : "Crear ZIP";
    if (mode === "video" && !state.capabilitiesLoaded) {
      loadSystemStatus();
    }
    if (mode === "video" && state.system) {
      $("ffmpeg-missing-banner").hidden = !!state.system.ffmpeg;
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
      let sawData = false;
      let sawDoc = false;
      let sawZip = false;
      for (const item of probed) {
        if (state.queue.some(q => q.path.toLowerCase() === item.path.toLowerCase())) continue;
        const ext = (item.ext || "").toLowerCase();
        if (item.kind === "video") sawVideo = true;
        else if (item.kind === "image") sawImage = true;
        else if (["csv", "tsv", "json"].includes(ext)) sawData = true;
        else if (["md", "markdown", "html", "htm", "txt"].includes(ext)) sawDoc = true;
        else if (ext === "zip") sawZip = true;

        let meta = item.human_size;
        if (item.image) meta = `${item.image.width}×${item.image.height} · ${item.human_size}`;
        else if (item.video) {
          const v = item.video;
          meta = `${v.width}×${v.height} · ${v.fps.toFixed(0)} fps · ${v.duration_secs.toFixed(1)} s · ${item.human_size}${v.is_hdr ? " · HDR" : ""}`;
        } else if (item.table) {
          meta = `${item.table.rows} filas × ${item.table.columns} col. · ${item.human_size}`;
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
      if (sawVideo && !sawImage && !sawData && !sawDoc && !sawZip) setMode("video");
      else if (sawImage && !sawVideo && !sawData && !sawDoc && !sawZip) setMode("image");
      else if (sawData && !sawImage && !sawVideo && !sawDoc && !sawZip) setMode("data");
      else if (sawDoc && !sawImage && !sawVideo && !sawData && !sawZip) setMode("doc");
      else if (sawZip && !sawImage && !sawVideo && !sawData && !sawDoc) {
        state.zipOp = "extract";
        document.querySelectorAll("#zip-op-segmented .seg").forEach((b) => {
          b.classList.toggle("active", b.dataset.zipop === state.zipOp);
        });
        setMode("zip");
      }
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

  function startBatchProgress(label) {
    clearInterval(state.batchTimerId);
    state.batchStartedAt = performance.now();
    state.lastOutputs = [];
    $("convert-progress-bar").hidden = false;
    $("conv-prog-fill").style.width = "18%";
    $("conv-copy-all-btn").hidden = true;
    $("conv-prog-text").textContent = `${label} · 0,0 s`;
    state.batchTimerId = setInterval(() => {
      const sec = ((performance.now() - state.batchStartedAt) / 1000).toFixed(1).replace(".", ",");
      const curW = parseFloat($("conv-prog-fill").style.width) || 18;
      $("conv-prog-fill").style.width = `${Math.min(92, curW + 4)}%`;
      $("conv-prog-text").textContent = `${label} · ${sec} s`;
    }, 180);
  }

  function finishBatchProgress(totalIn, totalOut, outputs, elapsedMs) {
    clearInterval(state.batchTimerId);
    state.batchTimerId = 0;
    state.lastOutputs = outputs;
    $("conv-prog-fill").style.width = "100%";
    let savings = "";
    if (totalIn > 0 && totalOut > 0) {
      const diff = totalIn - totalOut;
      const pct = Math.round((Math.abs(diff) / totalIn) * 100);
      savings = diff >= 0
        ? ` · ${formatBytes(totalIn)} → ${formatBytes(totalOut)} (−${pct}%)`
        : ` · ${formatBytes(totalIn)} → ${formatBytes(totalOut)} (+${pct}%)`;
    }
    $("conv-prog-text").textContent = `Completado en ${formatMs(elapsedMs)}${savings}`;
    $("conv-copy-all-btn").hidden = outputs.length === 0;
  }

  async function runActiveBatch() {
    if (state.busy || !state.queue.length) return;
    state.busy = true;
    const runningLabel =
      state.mode === "image" ? "Convirtiendo imágenes (SIMD)" :
      state.mode === "video" ? "Encogiendo vídeo" :
      state.mode === "data" ? "Convirtiendo datos" :
      state.mode === "doc" ? "Convirtiendo documentos" :
      state.zipOp === "extract" ? "Extrayendo ZIP" : "Creando ZIP";
    state.queue.forEach((item) => {
      item.status = "running";
      item.detail = `${runningLabel}...`;
    });
    $("batch-timing").hidden = true;
    $("batch-summary").hidden = true;
    startBatchProgress(runningLabel);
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
        let totalIn = 0;
        let totalOut = 0;
        const outputs = [];
        res.items.forEach((r, i) => {
          const item = state.queue[i];
          if (!item) return;
          if (r.status === "done") {
            item.status = "done";
            item.output = r.output;
            if (r.output) outputs.push(r.output);
            totalIn += r.input_bytes || 0;
            totalOut += r.output_bytes || 0;
            const pct = r.input_bytes ? Math.round(((r.output_bytes ?? 0) / r.input_bytes) * 100) : 100;
            item.detail = `${formatBytes(r.input_bytes)} → ${formatBytes(r.output_bytes)} (${pct}%)`;
          } else {
            item.status = "error";
            item.detail = r.error || "Error al convertir";
          }
        });
        finishBatchProgress(totalIn, totalOut, outputs, res.elapsed_ms);
        $("batch-timing").textContent = formatMs(res.elapsed_ms);
        $("batch-timing").hidden = false;
        const okCount = res.items.filter((i) => i.status === "done").length;
        $("batch-summary").textContent = `${okCount}/${res.items.length} listas`;
        $("batch-summary").className = `badge ${res.ok ? "ok" : "err"}`;
        $("batch-summary").hidden = false;
        showToast(res.ok ? `Lote completado en ${formatMs(res.elapsed_ms)}` : "Lote terminado con avisos", res.ok ? "ok" : "err");
      } else if (state.mode === "video") {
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
        let totalIn = 0;
        let totalOut = 0;
        const outputs = [];
        res.items.forEach((r, i) => {
          const item = state.queue[i];
          if (!item) return;
          if (r.status === "done") {
            item.status = "done";
            item.output = r.output;
            if (r.output) outputs.push(r.output);
            totalIn += r.input_bytes || 0;
            totalOut += r.output_bytes || 0;
            const flags = [
              r.fast_remux ? "remux" : r.encoder,
              r.target_fps ? `${r.target_fps} fps` : null,
              r.hdr_to_sdr ? "HDR→SDR" : null,
              `${r.elapsed_ms} ms`,
            ].filter(Boolean).join(" · ");
            const pct = r.input_bytes ? Math.round(((r.output_bytes ?? 0) / r.input_bytes) * 100) : 100;
            item.detail = `${formatBytes(r.input_bytes)} → ${formatBytes(r.output_bytes)} (${pct}%) · ${flags}`;
          } else {
            item.status = "error";
            item.detail = r.error || "Error al encoger";
          }
        });
        finishBatchProgress(totalIn, totalOut, outputs, res.elapsed_ms);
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
      } else if (state.mode === "data" || state.mode === "doc") {
        const isDoc = state.mode === "doc";
        const res = await invoke("convert_data_files", {
          paths,
          format: isDoc ? state.docFormat : state.dataFormat,
          kind: state.mode,
          outputDir: $(isDoc ? "doc-outdir" : "data-outdir").value.trim() || null,
          overwrite: $(isDoc ? "doc-overwrite" : "data-overwrite").checked,
        });
        let totalIn = 0;
        let totalOut = 0;
        const outputs = [];
        res.items.forEach((r, i) => {
          const item = state.queue[i];
          if (!item) return;
          if (r.status === "done") {
            item.status = "done";
            item.output = r.output;
            if (r.output) outputs.push(r.output);
            totalIn += r.input_bytes || 0;
            totalOut += r.output_bytes || 0;
            item.detail = `${formatBytes(r.input_bytes)} → ${formatBytes(r.output_bytes)}`;
          } else {
            item.status = "error";
            item.detail = r.error || "Error al convertir";
          }
        });
        finishBatchProgress(totalIn, totalOut, outputs, res.elapsed_ms);
        $("batch-timing").textContent = formatMs(res.elapsed_ms);
        $("batch-timing").hidden = false;
        const okCount = res.items.filter((i) => i.status === "done").length;
        $("batch-summary").textContent = `${okCount}/${res.items.length} listas`;
        $("batch-summary").className = `badge ${res.ok ? "ok" : "err"}`;
        $("batch-summary").hidden = false;
        showToast(res.ok ? `Conversión completada en ${formatMs(res.elapsed_ms)}` : "Lote terminado con avisos", res.ok ? "ok" : "err");
      } else if (state.mode === "zip") {
        const explicitOut = $("zip-output-path").value.trim() || null;
        if (state.zipOp === "create") {
          const res = await invoke("zip_create_cmd", { paths, output: explicitOut });
          state.queue.forEach((item) => {
            item.status = "done";
            item.output = res.output;
            item.detail = `Empaquetado en ${tabDisplayTitle(res.output)} (${formatBytes(res.output_bytes)})`;
          });
          finishBatchProgress(res.input_bytes, res.output_bytes, [res.output], res.elapsed_ms);
          $("batch-timing").textContent = formatMs(res.elapsed_ms);
          $("batch-timing").hidden = false;
          $("batch-summary").textContent = `${res.files} archivo(s) → ZIP`;
          $("batch-summary").className = "badge ok";
          $("batch-summary").hidden = false;
          showToast(`ZIP creado (${formatBytes(res.output_bytes)}) en ${res.elapsed_ms} ms`, "ok");
        } else {
          const outputs = [];
          let totalMs = 0;
          let okCount = 0;
          for (const item of state.queue) {
            try {
              const res = await invoke("zip_extract_cmd", { path: item.path, outputDir: explicitOut });
              item.status = "done";
              item.output = res.output_dir;
              outputs.push(res.output_dir);
              totalMs += res.elapsed_ms;
              okCount++;
              item.detail = `${res.files} archivo(s) extraídos (${formatBytes(res.bytes)})`;
            } catch (e) {
              item.status = "error";
              item.detail = String(e);
            }
          }
          finishBatchProgress(0, 0, outputs, totalMs);
          $("batch-timing").textContent = formatMs(totalMs);
          $("batch-timing").hidden = false;
          $("batch-summary").textContent = `${okCount}/${state.queue.length} extraídos`;
          $("batch-summary").className = `badge ${okCount === state.queue.length ? "ok" : "err"}`;
          $("batch-summary").hidden = false;
          showToast(`Extracción ZIP completada (${okCount}/${state.queue.length})`, okCount === state.queue.length ? "ok" : "err");
        }
      }
    } catch (err) {
      clearInterval(state.batchTimerId);
      state.batchTimerId = 0;
      state.queue.forEach((item) => {
        if (item.status === "running") { item.status = "error"; item.detail = String(err); }
      });
      $("conv-prog-text").textContent = String(err);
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
    const dataTargets = b.data_targets || ["csv", "json", "tsv", "md", "html"];
    $("data-format-chips").innerHTML = dataTargets
      .map((fmt) => `<button class="chip ${fmt === state.dataFormat ? "active" : ""}" data-dfmt="${fmt}" type="button">${fmt.toUpperCase()}</button>`)
      .join("");
    const docTargets = b.doc_targets || ["html", "md", "txt"];
    $("doc-format-chips").innerHTML = docTargets
      .map((fmt) => `<button class="chip ${fmt === state.docFormat ? "active" : ""}" data-docfmt="${fmt}" type="button">${fmt.toUpperCase()}</button>`)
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
      const [pd, recent] = await Promise.all([
        invoke("load_places_and_drives"),
        invoke("load_recent_dirs").catch(() => []),
      ]);
      state.quickPlaces = pd.quick_dirs || [];
      state.drives = pd.drives || [];
      if (Array.isArray(recent) && recent.length) {
        state.recentDirs = recent;
      }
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
      if ($("ffmpeg-missing-banner")) {
        $("ffmpeg-missing-banner").hidden = !!s.ffmpeg;
      }

      $("sys-env-kv").innerHTML = [
        ["Aplicación", `Navaja Desktop v${s.app_version}`],
        ["Compilador", s.rust_version],
        ["Hilos lógicos", `${s.cpu_threads}`],
        ["Plataforma", `${s.os} / ${s.arch}`],
        ["Carpeta base", s.default_dir],
      ].map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");

      $("sys-media-kv").innerHTML = [
        ["Imagen", "zune-png + jpeg-encoder SIMD + fast_image_resize (EXIF)"],
        ["PDF", s.pdf_ready ? "hayro (lector puro Rust) + lopdf (unir · extraer · rotar · buscar)" : "No disponible"],
        ["Datos / Doc / ZIP", "RFC-4180 · Markdown/HTML · zip DEFLATE puro Rust (sin zip-slip)"],
        ["FFmpeg / FFprobe", `${s.ffmpeg ? "Sí" : "No (opcional, solo encoger vídeo)"} / ${s.ffprobe ? "Sí" : "No"}`],
        ["GPU H.264", s.gpu_label || "CPU (libx264)"],
        ["Windows nativo", "FindFirstFileExW · CLOUD_ONLY · SHFileOperationW · CF_HDROP"],
      ].map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");

      $("sys-formats-kv").innerHTML = [
        ["Imagen", s.image_targets.map((x) => x.toUpperCase()).join(" · ")],
        ["Vídeo", s.video_formats.map((x) => x.toUpperCase()).join(" · ")],
        ["Datos", (s.data_targets || []).map((x) => x.toUpperCase()).join(" · ")],
        ["Documentos", (s.doc_targets || []).map((x) => x.toUpperCase()).join(" · ")],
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
    state.shellIconBaseUrl = b.shell_icon_base_url || null;
    state.trayMode = !!b.tray_mode;
    state.muted = !!b.muted || params.get("muted") === "1";
    populateStaticCatalog(b);
    applyExplorerPrefs();
    updateTopbar();

    if (listen && b.window_label === "main") {
      listen("navaja-reveal-in-explorer", async ({ payload }) => {
        await revealFileInExplorerTab(payload || "");
      });
    }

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
        closeTabById(Number(closeBtn.dataset.closeTab));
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
    $("topbar-show-folder-btn").addEventListener("click", async () => {
      const filePath = state.viewerDesc?.path;
      if (!filePath) return;
      if (state.boot?.window_label && state.boot.window_label !== "main" && invoke) {
        await invoke("show_in_main_explorer", { path: filePath }).catch((err) => showToast(String(err), "err"));
      } else {
        await revealFileInExplorerTab(filePath);
      }
    });
    $("topbar-tools-btn").addEventListener("click", async () => {
      if (state.boot?.window_label && state.boot.window_label !== "main" && invoke) {
        await invoke("show_in_main_explorer", { path: "" }).catch((err) => showToast(String(err), "err"));
      } else {
        state.viewerOnly = false;
        $("shell").classList.remove("viewer-only");
        setView("files");
      }
    });
    $("topbar-new-viewer-btn").addEventListener("click", async () => {
      if (state.viewerDesc?.path && invoke) {
        try {
          await invoke("open_viewer_window", { path: state.viewerDesc.path });
        } catch (err) { showToast(String(err), "err"); }
      }
    });
    $("topbar-pin-btn").addEventListener("click", () => toggleAlwaysOnTop());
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
    $("topbar-help-btn").addEventListener("click", () => openShortcutsModal());

    // Conmutadores de barra inferior de Archivos
    $("fx-dirs-first-btn").addEventListener("click", toggleDirsFirst);
    $("fx-color-icons-btn").addEventListener("click", toggleColorIcons);

    // Paleta «Ir a carpeta» (Ctrl+P)
    $("goto-backdrop").addEventListener("click", (e) => {
      if (e.target === $("goto-backdrop")) closeGoToPalette();
    });
    $("goto-input").addEventListener("input", (e) => {
      state.gotoIdx = 0;
      state.gotoItems = buildGoToCandidates(e.target.value);
      renderGoToList();
    });
    $("goto-input").addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.preventDefault(); closeGoToPalette(); return; }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        if (state.gotoItems.length) {
          state.gotoIdx = (state.gotoIdx + 1) % state.gotoItems.length;
          renderGoToList();
        }
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        if (state.gotoItems.length) {
          state.gotoIdx = (state.gotoIdx - 1 + state.gotoItems.length) % state.gotoItems.length;
          renderGoToList();
        }
        return;
      }
      if (e.key === "Enter") {
        e.preventDefault();
        confirmGoTo(e.ctrlKey || e.metaKey);
      }
    });
    $("goto-list").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-goto-idx]");
      if (btn) confirmGoTo(e.ctrlKey || e.metaKey, Number(btn.dataset.gotoIdx));
    });

    // Modal de renombrado en lote (F2 > 1)
    $("br-cancel").addEventListener("click", closeBatchRenameModal);
    $("batch-rename-backdrop").addEventListener("click", (e) => {
      if (e.target === $("batch-rename-backdrop")) closeBatchRenameModal();
    });
    $("br-template").addEventListener("input", () => {
      clearTimeout(state.batchRenameTimer);
      state.batchRenameTimer = setTimeout(refreshBatchRenamePreview, 50);
    });
    $("br-tokens").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-token]");
      if (!chip) return;
      const inp = $("br-template");
      const token = chip.dataset.token;
      const start = inp.selectionStart ?? inp.value.length;
      const end = inp.selectionEnd ?? inp.value.length;
      inp.setRangeText(token, start, end, "end");
      inp.focus();
      refreshBatchRenamePreview();
    });
    $("batch-rename-form").addEventListener("submit", (e) => {
      e.preventDefault();
      applyBatchRename();
    });

    // Hoja de atajos (F1)
    $("shortcuts-close").addEventListener("click", () => openShortcutsModal(false));
    $("shortcuts-backdrop").addEventListener("click", (e) => {
      if (e.target === $("shortcuts-backdrop")) openShortcutsModal(false);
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

    // Archivos: Selección por recuadro (rubber band) + arrastre nativo hacia fuera (solo icono + nombre)
    const fxVp = $("fx-viewport");
    const fxRb = $("fx-rubberband");

    function updateRubberBandBox(rb) {
      const rect = fxVp.getBoundingClientRect();
      const left = Math.min(rb.startX, rb.curX);
      const right = Math.max(rb.startX, rb.curX);
      const topContent = Math.min(rb.startY, rb.curY);
      const botContent = Math.max(rb.startY, rb.curY);

      fxRb.hidden = false;
      fxRb.style.left = `${Math.max(0, left)}px`;
      fxRb.style.top = `${Math.max(0, topContent)}px`;
      fxRb.style.width = `${Math.max(1, Math.min(rect.width, right) - Math.max(0, left))}px`;
      fxRb.style.height = `${Math.max(1, botContent - Math.max(0, topContent))}px`;

      const tab = activeTab();
      const display = tab.displayItems?.length
        ? tab.displayItems
        : tab.filtered.map((entry, entryIdx) => ({ isGroup: false, entry, entryIdx }));
      const firstVis = Math.max(0, Math.floor(topContent / ROW_H));
      const lastVis = Math.min(display.length - 1, Math.floor(botContent / ROW_H));

      const hitPaths = new Set();
      let lastHitEntryIdx = -1;
      for (let v = firstVis; v <= lastVis; v++) {
        const it = display[v];
        if (!it || it.isGroup) continue;
        hitPaths.add(it.entry.full_path);
        lastHitEntryIdx = it.entryIdx;
      }

      if (rb.ctrl) {
        const next = new Set(rb.baseSelection);
        for (const p of hitPaths) {
          if (next.has(p)) next.delete(p);
          else next.add(p);
        }
        tab.selected = next;
      } else if (rb.shift) {
        const next = new Set(rb.baseSelection);
        for (const p of hitPaths) next.add(p);
        tab.selected = next;
      } else {
        tab.selected = hitPaths;
      }
      if (lastHitEntryIdx >= 0) tab.focus = lastHitEntryIdx;
      renderVirtualRows();
      updateSelectionUI();
    }

    function cancelRubberBand() {
      const rb = state.rubberBand;
      if (!rb) return;
      const tab = activeTab();
      if (rb.active) {
        tab.selected = new Set(rb.baseSelection);
        renderVirtualRows();
        updateSelectionUI();
      }
      fxRb.hidden = true;
      state.rubberBand = null;
    }

    fxVp.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || state.view !== "files") return;
      hideCtx();
      const handle = e.target.closest(".fx-drag-handle[data-drag-idx]");
      if (handle) {
        state.dragOutPending = {
          startX: e.clientX,
          startY: e.clientY,
          idx: Number(handle.dataset.dragIdx),
          started: false,
        };
        return;
      }
      if (e.target.closest(".fx-group-row")) return;
      const rect = fxVp.getBoundingClientRect();
      // Dejar intacta la barra de desplazamiento vertical
      if (e.clientX >= rect.right - 14) return;
      const tab = activeTab();
      const x = e.clientX - rect.left;
      const y = e.clientY - rect.top + fxVp.scrollTop;
      state.rubberBand = {
        startX: x,
        startY: y,
        curX: x,
        curY: y,
        active: false,
        baseSelection: new Set(tab.selected),
        ctrl: e.ctrlKey || e.metaKey,
        shift: e.shiftKey,
        pointerId: e.pointerId,
      };
    });

    window.addEventListener("pointermove", (e) => {
      const d = state.dragOutPending;
      if (d && !d.started) {
        if (Math.hypot(e.clientX - d.startX, e.clientY - d.startY) > 5) {
          d.started = true;
          state.dragOutPending = null;
          state.suppressNextRowClick = true;
          const tab = activeTab();
          const entry = tab.filtered[d.idx];
          if (entry && !tab.selected.has(entry.full_path)) {
            tab.selected.clear();
            tab.selected.add(entry.full_path);
            tab.focus = d.idx;
            tab.anchor = d.idx;
            renderVirtualRows();
            updateSelectionUI();
          }
          const paths = getSelectedEntries(tab).map((x) => x.full_path);
          if (paths.length && invoke) {
            invoke("start_drag_out", { paths }).catch(() => {});
          }
        }
        return;
      }

      const rb = state.rubberBand;
      if (!rb) return;
      const rect = fxVp.getBoundingClientRect();
      rb.curX = clamp(e.clientX - rect.left, 0, rect.width);
      rb.curY = Math.max(0, e.clientY - rect.top + fxVp.scrollTop);
      if (!rb.active && Math.hypot(rb.curX - rb.startX, rb.curY - rb.startY) > 4) {
        rb.active = true;
        try { fxVp.setPointerCapture(rb.pointerId); } catch (_) {}
      }
      if (rb.active) {
        updateRubberBandBox(rb);
      }
    });

    const finishExplorerPointer = () => {
      state.dragOutPending = null;
      const rb = state.rubberBand;
      if (!rb) return;
      if (rb.active) {
        state.suppressNextRowClick = true;
      }
      fxRb.hidden = true;
      state.rubberBand = null;
    };
    window.addEventListener("pointerup", finishExplorerPointer);
    window.addEventListener("pointercancel", finishExplorerPointer);

    $("fx-rows").addEventListener("click", (e) => {
      if (state.suppressNextRowClick) {
        state.suppressNextRowClick = false;
        return;
      }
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
      else if (act === "zip-create") actionZipCreateSelected();
      else if (act === "zip-extract") actionZipExtractSelected();
      else if (act === "copy") actionCopySelected();
      else if (act === "duplicate") actionDuplicateSelected();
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
    $("fx-zip-create-btn").addEventListener("click", actionZipCreateSelected);
    $("fx-zip-extract-btn").addEventListener("click", actionZipExtractSelected);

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
    $("data-format-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-dfmt]");
      if (!chip) return;
      state.dataFormat = chip.dataset.dfmt;
      document.querySelectorAll("#data-format-chips .chip").forEach((c) => c.classList.toggle("active", c === chip));
      renderQueue();
    });
    $("doc-format-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-docfmt]");
      if (!chip) return;
      state.docFormat = chip.dataset.docfmt;
      document.querySelectorAll("#doc-format-chips .chip").forEach((c) => c.classList.toggle("active", c === chip));
      renderQueue();
    });
    document.querySelectorAll("#zip-op-segmented .seg").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.zipOp = btn.dataset.zipop;
        document.querySelectorAll("#zip-op-segmented .seg").forEach((b) => b.classList.toggle("active", b === btn));
        $("run-action-btn").textContent = state.zipOp === "extract" ? "Extraer ZIP" : "Crear ZIP";
        renderQueue();
      });
    });
    $("conv-copy-all-btn").addEventListener("click", async () => {
      if (!state.lastOutputs.length || !invoke) return;
      try {
        await invoke("copy_to_clipboard", { paths: state.lastOutputs });
        showToast(`${state.lastOutputs.length} resultado(s) copiados (CF_HDROP)`, "ok");
      } catch (err) {
        showToast(String(err), "err");
      }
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
      state.lastOutputs = [];
      $("batch-timing").hidden = true;
      $("batch-summary").hidden = true;
      $("convert-progress-bar").hidden = true;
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

    // ========= VISOR: EVENTOS DE FOTO, AUDIO Y VÍDEO =========
    const stageEl = $("viewer-stage");
    const vidEl = $("viewer-video");
    const audEl = $("viewer-audio");
    const tapeWrap = $("audio-tape-wrap");

    // Pausa mutua entre audio y vídeo + MediaSession
    audEl.addEventListener("play", () => {
      if (!vidEl.paused) vidEl.pause();
      startAudioRaf();
      updateAudioUi();
    });
    audEl.addEventListener("pause", () => {
      stopAudioRaf();
      updateAudioUi();
    });
    audEl.addEventListener("timeupdate", () => {
      if (state.view === "viewer" && state.viewerDesc?.kind === "audio" && !state.viewerAudio.rafId) {
        updateAudioUi();
      }
    });
    audEl.addEventListener("loadedmetadata", () => updateAudioUi());
    audEl.addEventListener("ended", () => {
      stopAudioRaf();
      updateAudioUi();
      if (state.viewerAudio.repeat === "one") {
        audEl.currentTime = 0;
        audEl.play().catch(() => {});
      } else {
        navigateViewerSibling(1, { fromEnded: true });
      }
    });

    vidEl.addEventListener("play", () => {
      if (!audEl.paused) audEl.pause();
      updateMediaSessionPosition(vidEl);
    });
    vidEl.addEventListener("pause", () => updateMediaSessionPosition(vidEl));
    vidEl.addEventListener("timeupdate", () => updateMediaSessionPosition(vidEl));

    // Controles de audio
    $("audio-play-btn").addEventListener("click", () => {
      if (audEl.paused) audEl.play().catch(() => {});
      else audEl.pause();
    });
    $("audio-prev-btn").addEventListener("click", () => navigateViewerSibling(-1, { wrap: true }));
    $("audio-next-btn").addEventListener("click", () => navigateViewerSibling(1, { wrap: true }));
    $("audio-shuffle-btn").addEventListener("click", () => {
      state.viewerAudio.shuffle = !state.viewerAudio.shuffle;
      updateAudioUi();
      showViewerHud(state.viewerAudio.shuffle ? "Aleatorio activado" : "Aleatorio desactivado");
    });
    $("audio-repeat-btn").addEventListener("click", () => {
      const order = ["off", "all", "one"];
      const next = order[(order.indexOf(state.viewerAudio.repeat) + 1) % order.length];
      state.viewerAudio.repeat = next;
      updateAudioUi();
      showViewerHud(next === "one" ? "Repetir pista" : next === "all" ? "Repetir carpeta" : "Sin repetición");
    });
    $("audio-speed-btn").addEventListener("click", () => {
      const a = state.viewerAudio;
      a.speedIdx = (a.speedIdx + 1) % a.speeds.length;
      audEl.playbackRate = a.speeds[a.speedIdx];
      updateAudioUi();
      showViewerHud(`Velocidad ${String(audEl.playbackRate).replace(".", ",")}×`);
    });
    $("audio-mute-btn").addEventListener("click", () => {
      audEl.muted = !audEl.muted;
      state.muted = audEl.muted;
      showViewerHud(audEl.muted ? "Silenciado" : "Audio activo");
    });
    $("audio-vol-slider").addEventListener("input", (e) => {
      const v = Number(e.target.value);
      audEl.volume = clamp(v, 0, 1);
      if (v > 0 && audEl.muted) audEl.muted = false;
    });
    $("audio-queue-btn").addEventListener("click", () => toggleViewerQueue());

    // Cinta de forma de onda arrastrable bajo cabezal fijo
    tapeWrap.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || state.viewerDesc?.kind !== "audio") return;
      const a = state.viewerAudio;
      a.dragging = true;
      a.dragMoved = false;
      a.dragStartX = e.clientX;
      a.dragStartTime = audEl.currentTime || 0;
      tapeWrap.classList.add("dragging");
      tapeWrap.setPointerCapture(e.pointerId);
    });
    tapeWrap.addEventListener("pointermove", (e) => {
      const a = state.viewerAudio;
      if (!a.dragging) return;
      const dur = Number.isFinite(audEl.duration) && audEl.duration > 0 ? audEl.duration : 0;
      if (!dur) return;
      const dx = e.clientX - a.dragStartX;
      if (Math.abs(dx) > 3) a.dragMoved = true;
      const { totalW } = audioTapeMetrics();
      const dt = (-dx / totalW) * dur;
      audEl.currentTime = clamp(a.dragStartTime + dt, 0, dur);
      updateAudioUi();
    });
    const endTapeDrag = (e) => {
      const a = state.viewerAudio;
      if (!a.dragging) return;
      a.dragging = false;
      tapeWrap.classList.remove("dragging");
      if (!a.dragMoved && Number.isFinite(audEl.duration) && audEl.duration > 0) {
        const rect = tapeWrap.getBoundingClientRect();
        const clickDx = e.clientX - (rect.left + rect.width / 2);
        const { totalW } = audioTapeMetrics();
        const dt = (clickDx / totalW) * audEl.duration;
        audEl.currentTime = clamp((audEl.currentTime || 0) + dt, 0, audEl.duration);
        updateAudioUi();
      }
    };
    tapeWrap.addEventListener("pointerup", endTapeDrag);
    tapeWrap.addEventListener("pointercancel", endTapeDrag);

    // Cola desplegable (L)
    $("viewer-queue-close").addEventListener("click", () => toggleViewerQueue(false));
    $("viewer-queue-list").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-vq-idx]");
      if (!btn) return;
      const idx = Number(btn.dataset.vqIdx);
      const item = state.viewerSiblings.items[idx];
      if (!item) return;
      state.viewerSiblings.index = idx;
      openInViewer(item.path).catch((err) => showToast(String(err), "err"));
    });

    // Barra inferior del visor (botones)
    $("vt-prev").addEventListener("click", () => navigateViewerSibling(-1));
    $("vt-next").addEventListener("click", () => navigateViewerSibling(1));
    $("vt-zoom-in").addEventListener("click", () => zoomPhotoAt(state.viewerPhoto.scale * 1.4));
    $("vt-zoom-out").addEventListener("click", () => zoomPhotoAt(state.viewerPhoto.scale / 1.4));
    $("vt-fit").addEventListener("click", () => { resetPhotoTransform(true); showViewerHud("Ajustar"); });
    $("vt-100").addEventListener("click", () => { zoomPhotoAt(1); showViewerHud("100%"); });
    $("vt-rotate").addEventListener("click", () => rotatePhotoView());
    $("vt-eyedropper").addEventListener("click", () => toggleEyedropper(false));
    $("vt-frame-prev").addEventListener("click", () => stepVideoFrame(-1));
    $("vt-frame-next").addEventListener("click", () => stepVideoFrame(1));
    $("vt-vid-speed").addEventListener("click", () => {
      const v = state.viewerVideo;
      v.speedIdx = (v.speedIdx + 1) % v.speeds.length;
      vidEl.playbackRate = v.speeds[v.speedIdx];
      updateViewerToolbar();
      showViewerHud(`Velocidad ${String(vidEl.playbackRate).replace(".", ",")}×`);
    });
    $("vt-vid-repeat").addEventListener("click", () => {
      state.viewerVideo.repeat = !state.viewerVideo.repeat;
      vidEl.loop = state.viewerVideo.repeat;
      updateViewerToolbar();
      showViewerHud(state.viewerVideo.repeat ? "Repetir vídeo activado" : "Repetir vídeo desactivado");
    });
    $("vt-vid-queue").addEventListener("click", () => toggleViewerQueue());
    $("vt-focus").addEventListener("click", () => setViewerFocus(!state.viewerFocus));
    $("vt-trash").addEventListener("click", () => trashCurrentViewerItem());

    // Controles del Lector de PDF integrado
    $("vt-pdf-prev").addEventListener("click", () => renderPdfPage(state.viewerPdf.page - 1));
    $("vt-pdf-next").addEventListener("click", () => renderPdfPage(state.viewerPdf.page + 1));
    $("vt-pdf-page-input").addEventListener("change", (e) => {
      renderPdfPage(Number(e.target.value) || 1);
    });
    $("vt-pdf-page-input").addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        renderPdfPage(Number(e.target.value) || 1);
        e.target.blur();
      }
    });
    $("vt-pdf-zoom-in").addEventListener("click", () => setPdfZoom(state.viewerPdf.scale * 1.25));
    $("vt-pdf-zoom-out").addEventListener("click", () => setPdfZoom(state.viewerPdf.scale / 1.25));
    $("vt-pdf-fit").addEventListener("click", () => {
      state.viewerPdf.fitMode = true;
      applyPdfDisplaySize();
      schedulePdfSharpRerender();
      showViewerHud("PDF: ajustar");
    });
    $("vt-pdf-100").addEventListener("click", () => {
      setPdfZoom(1.0);
      showViewerHud("PDF: 100%");
    });
    $("vt-pdf-theme").addEventListener("click", () => togglePdfTheme());
    $("vt-pdf-search").addEventListener("click", () => togglePdfSearch());
    $("vt-pdf-thumbs").addEventListener("click", () => togglePdfThumbs());
    $("vt-pdf-export").addEventListener("click", () => exportCurrentPdfPage());
    $("vt-pdf-edit").addEventListener("click", () => editCurrentPdfInTool());
    $("pdf-thumbs-close").addEventListener("click", () => togglePdfThumbs(false));
    $("pdf-thumbs-list").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-pdf-thumb]");
      if (btn) renderPdfPage(Number(btn.dataset.pdfThumb));
    });
    $("pdf-search-close").addEventListener("click", () => togglePdfSearch(false));
    $("pdf-search-prev").addEventListener("click", () => pdfSearchStep(-1));
    $("pdf-search-next").addEventListener("click", () => pdfSearchStep(1));
    $("pdf-search-input").addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        const val = e.target.value.trim();
        if (val && val === state.viewerPdf.searchQuery && state.viewerPdf.searchHits.length) {
          pdfSearchStep(e.shiftKey ? -1 : 1);
        } else {
          runPdfSearch(val);
        }
      } else if (e.key === "Escape") {
        e.preventDefault();
        togglePdfSearch(false);
      }
    });
    $("pdf-search-results").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-pdf-hit]");
      if (!btn) return;
      const idx = Number(btn.dataset.pdfHit);
      const hit = state.viewerPdf.searchHits[idx];
      if (!hit) return;
      state.viewerPdf.searchIdx = idx;
      renderPdfSearchResults();
      renderPdfPage(hit.page);
    });
    $("pdf-canvas-wrap").addEventListener("wheel", (e) => {
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "pdf") return;
      if (!e.ctrlKey) return;
      e.preventDefault();
      const factor = Math.exp(-e.deltaY * 0.002);
      setPdfZoom(state.viewerPdf.scale * factor, e.clientX, e.clientY);
    }, { passive: false });

    // Gestos de foto en #viewer-stage (rueda zoom hacia cursor hasta 128×, pan, cuentagotas, doble clic)
    stageEl.addEventListener("wheel", (e) => {
      if (state.view !== "viewer" || !state.viewerDesc || state.viewerDesc.cloud_only) return;
      if (e.target.closest("#viewer-queue-drawer")) return;
      if (state.viewerDesc.kind === "image") {
        e.preventDefault();
        const factor = Math.exp(-e.deltaY * 0.0018);
        zoomPhotoAt(state.viewerPhoto.scale * factor, e.clientX, e.clientY);
      } else if (state.viewerDesc.kind === "video") {
        e.preventDefault();
        const step = e.deltaY < 0 ? 5 : -5;
        const dur = Number.isFinite(vidEl.duration) ? vidEl.duration : Infinity;
        vidEl.currentTime = clamp((vidEl.currentTime || 0) + step, 0, dur);
        showViewerHud(`${step > 0 ? "+5 s" : "−5 s"} · ${formatClock(vidEl.currentTime)}`);
      }
    }, { passive: false });

    stageEl.addEventListener("pointerdown", (e) => {
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "image" || e.button !== 0) return;
      if (e.target.closest("#viewer-queue-drawer")) return;
      const p = state.viewerPhoto;
      p.lastMouseX = e.clientX;
      p.lastMouseY = e.clientY;
      if (p.eyedropper) {
        e.preventDefault();
        pickAndCopyColorAt(e.clientX, e.clientY);
        return;
      }
      e.preventDefault();
      p.panning = true;
      p.panStartX = e.clientX;
      p.panStartY = e.clientY;
      p.panOriginX = p.panX;
      p.panOriginY = p.panY;
      stageEl.setPointerCapture(e.pointerId);
      applyPhotoTransform();
    });

    stageEl.addEventListener("pointermove", (e) => {
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "image") return;
      const p = state.viewerPhoto;
      p.lastMouseX = e.clientX;
      p.lastMouseY = e.clientY;
      if (p.panning) {
        p.panX = p.panOriginX + (e.clientX - p.panStartX);
        p.panY = p.panOriginY + (e.clientY - p.panStartY);
        p.fitMode = false;
        applyPhotoTransform();
        return;
      }
      if (p.eyedropper) {
        const hit = screenToImagePixel(e.clientX, e.clientY);
        p.hoverPixel = hit;
        if (hit) samplePhotoPixel(hit.px, hit.py);
        if (p.scale >= 12) drawPixelGrid();
      }
    });

    const endPhotoPan = () => {
      const p = state.viewerPhoto;
      if (!p.panning) return;
      p.panning = false;
      applyPhotoTransform();
    };
    stageEl.addEventListener("pointerup", endPhotoPan);
    stageEl.addEventListener("pointercancel", endPhotoPan);

    stageEl.addEventListener("dblclick", (e) => {
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "image" || state.viewerPhoto.eyedropper) return;
      if (e.target.closest("#viewer-queue-drawer")) return;
      const p = state.viewerPhoto;
      if (p.fitMode || Math.abs(p.scale - 1) > 0.05) {
        zoomPhotoAt(1, e.clientX, e.clientY);
        showViewerHud("100%");
      } else {
        resetPhotoTransform(false);
        showViewerHud("Ajustar");
      }
    });

    // Gestos de vídeo: arrastrar horizontal para scrub, mantener pulsado para 2× temporal
    let videoPointerDown = false;
    vidEl.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || state.viewerDesc?.kind !== "video") return;
      const rect = vidEl.getBoundingClientRect();
      // Dejar intacta la barra nativa inferior del control <video>
      if (rect.bottom - e.clientY <= 54) return;
      const v = state.viewerVideo;
      videoPointerDown = true;
      v.scrubbing = false;
      v.holding2x = false;
      v.suppressClick = false;
      v.scrubStartX = e.clientX;
      v.scrubStartY = e.clientY;
      v.scrubStartTime = vidEl.currentTime || 0;
      clearTimeout(v.holdTimer);
      v.holdTimer = setTimeout(() => {
        if (!videoPointerDown || v.scrubbing) return;
        v.holding2x = true;
        v.preHoldRate = vidEl.playbackRate;
        vidEl.playbackRate = 2;
        if (vidEl.paused) vidEl.play().catch(() => {});
        showViewerHud("2× temporal", true);
      }, 260);
    });

    vidEl.addEventListener("pointermove", (e) => {
      if (!videoPointerDown || state.viewerDesc?.kind !== "video") return;
      const v = state.viewerVideo;
      const dx = e.clientX - v.scrubStartX;
      const dy = e.clientY - v.scrubStartY;
      if (!v.scrubbing && !v.holding2x && Math.abs(dx) > 8 && Math.abs(dx) > Math.abs(dy)) {
        clearTimeout(v.holdTimer);
        v.scrubbing = true;
        try { vidEl.setPointerCapture(e.pointerId); } catch (_) {}
      }
      if (v.scrubbing && Number.isFinite(vidEl.duration) && vidEl.duration > 0) {
        const secPerPx = Math.max(vidEl.duration / Math.max(vidEl.clientWidth || 640, 360), 0.035);
        const target = clamp(v.scrubStartTime + dx * secPerPx, 0, vidEl.duration);
        vidEl.currentTime = target;
        const delta = target - v.scrubStartTime;
        showViewerHud(`${delta >= 0 ? "+" : "−"}${Math.abs(delta).toFixed(1)} s · ${formatClock(target)} / ${formatClock(vidEl.duration)}`, true);
      }
    });

    const endVideoGesture = () => {
      if (!videoPointerDown) return;
      videoPointerDown = false;
      const v = state.viewerVideo;
      clearTimeout(v.holdTimer);
      if (v.holding2x) {
        vidEl.playbackRate = v.preHoldRate || v.speeds[v.speedIdx];
        v.holding2x = false;
        v.suppressClick = true;
        hideViewerHud();
      }
      if (v.scrubbing) {
        v.scrubbing = false;
        v.suppressClick = true;
        showViewerHud(`${formatClock(vidEl.currentTime)} / ${formatClock(vidEl.duration)}`);
      }
    };
    vidEl.addEventListener("pointerup", endVideoGesture);
    vidEl.addEventListener("pointercancel", endVideoGesture);
    vidEl.addEventListener("click", (e) => {
      if (state.viewerVideo.suppressClick) {
        e.preventDefault();
        e.stopPropagation();
        state.viewerVideo.suppressClick = false;
      }
    }, true);

    // Atajos globales de teclado
    window.addEventListener("keydown", (e) => {
      if (e.key === "F1") {
        e.preventDefault();
        openShortcutsModal();
        return;
      }
      if (state.shortcutsOpen) {
        if (e.key === "Escape") { e.preventDefault(); openShortcutsModal(false); }
        return;
      }
      if (state.gotoOpen) {
        if (e.key === "Escape") { e.preventDefault(); closeGoToPalette(); }
        return;
      }
      if (!$("batch-rename-backdrop").hidden) {
        if (e.key === "Escape") { e.preventDefault(); closeBatchRenameModal(); }
        return;
      }
      if (!$("modal-backdrop").hidden) {
        if (e.key === "Escape") { e.preventDefault(); closeModal(null); }
        return;
      }
      if (state.rubberBand?.active && e.key === "Escape") {
        e.preventDefault();
        cancelRubberBand();
        return;
      }
      const inInput = ["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName);

      if (e.key === "F11") {
        e.preventDefault();
        if (invoke) invoke("toggle_fullscreen").catch(() => {});
        return;
      }

      if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        openGoToPalette();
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
        if (e.key.toLowerCase() === "f" && state.view === "viewer" && state.viewerDesc?.kind === "pdf") {
          e.preventDefault();
          togglePdfSearch(true);
          return;
        }
      }

      // Atajos del Visor (Foto / Audio / Vídeo / PDF)
      if (state.view === "viewer" && !inInput && !e.ctrlKey && !e.altKey && !e.metaKey) {
        const kind = state.viewerDesc?.kind;
        const keyLow = e.key.toLowerCase();

        if (keyLow === "p") {
          e.preventDefault();
          toggleAlwaysOnTop();
          return;
        }

        if (e.key === "Escape") {
          if (kind === "pdf" && state.viewerPdf.searchOpen) { e.preventDefault(); togglePdfSearch(false); return; }
          if (state.viewerPhoto.eyedropper) { e.preventDefault(); toggleEyedropper(false); return; }
          if (state.viewerFocus) { e.preventDefault(); setViewerFocus(false); return; }
          if (state.viewerQueueOpen) { e.preventDefault(); toggleViewerQueue(false); return; }
          return;
        }

        if (kind === "pdf") {
          if (e.key === "ArrowLeft" || e.key === "PageUp") {
            e.preventDefault();
            renderPdfPage(state.viewerPdf.page - 1);
            return;
          }
          if (e.key === "ArrowRight" || e.key === "PageDown") {
            e.preventDefault();
            renderPdfPage(state.viewerPdf.page + 1);
            return;
          }
          if (e.key === "+" || e.key === "=") {
            e.preventDefault();
            setPdfZoom(state.viewerPdf.scale * 1.25);
            return;
          }
          if (e.key === "-" || e.key === "_") {
            e.preventDefault();
            setPdfZoom(state.viewerPdf.scale / 1.25);
            return;
          }
          if (e.key === "0") {
            e.preventDefault();
            state.viewerPdf.fitMode = true;
            applyPdfDisplaySize();
            schedulePdfSharpRerender();
            showViewerHud("PDF: ajustar");
            return;
          }
          if (e.key === "1") {
            e.preventDefault();
            setPdfZoom(1.0);
            showViewerHud("PDF: 100%");
            return;
          }
          if (keyLow === "t") {
            e.preventDefault();
            togglePdfTheme();
            return;
          }
          if (keyLow === "f") {
            e.preventDefault();
            setViewerFocus(!state.viewerFocus);
            return;
          }
          return;
        }
        if (e.key === "ArrowLeft") {
          e.preventDefault();
          navigateViewerSibling(-1);
          return;
        }
        if (e.key === "ArrowRight") {
          e.preventDefault();
          navigateViewerSibling(1);
          return;
        }
        if (e.key === "Delete") {
          e.preventDefault();
          trashCurrentViewerItem();
          return;
        }
        if (keyLow === "f") {
          e.preventDefault();
          setViewerFocus(!state.viewerFocus);
          return;
        }

        if (kind === "image") {
          if (e.key === "+" || e.key === "=") {
            e.preventDefault();
            zoomPhotoAt(state.viewerPhoto.scale * 1.4);
            showViewerHud(`${Math.round(state.viewerPhoto.scale * 100)}%`);
            return;
          }
          if (e.key === "-" || e.key === "_") {
            e.preventDefault();
            zoomPhotoAt(state.viewerPhoto.scale / 1.4);
            showViewerHud(`${Math.round(state.viewerPhoto.scale * 100)}%`);
            return;
          }
          if (e.key === "0") {
            e.preventDefault();
            resetPhotoTransform(true);
            showViewerHud("Ajustar");
            return;
          }
          if (e.key === "1") {
            e.preventDefault();
            zoomPhotoAt(1);
            showViewerHud("100%");
            return;
          }
          if (keyLow === "r") {
            e.preventDefault();
            rotatePhotoView();
            return;
          }
          if (keyLow === "c") {
            e.preventDefault();
            toggleEyedropper(true);
            return;
          }
        } else if (kind === "audio") {
          if (e.key === " " || keyLow === "k") {
            e.preventDefault();
            if (audEl.paused) audEl.play().catch(() => {});
            else audEl.pause();
            return;
          }
          if (keyLow === "l") { e.preventDefault(); toggleViewerQueue(); return; }
          if (keyLow === "m") { e.preventDefault(); $("audio-mute-btn").click(); return; }
          if (keyLow === "r") { e.preventDefault(); $("audio-repeat-btn").click(); return; }
          if (keyLow === "s") { e.preventDefault(); $("audio-shuffle-btn").click(); return; }
          if (e.key === "[" || e.key === "]") {
            e.preventDefault();
            const a = state.viewerAudio;
            a.speedIdx = clamp(a.speedIdx + (e.key === "]" ? 1 : -1), 0, a.speeds.length - 1);
            audEl.playbackRate = a.speeds[a.speedIdx];
            updateAudioUi();
            showViewerHud(`Velocidad ${String(audEl.playbackRate).replace(".", ",")}×`);
            return;
          }
        } else if (kind === "video") {
          if (e.key === " " || keyLow === "k") {
            e.preventDefault();
            if (vidEl.paused) vidEl.play().catch(() => {});
            else vidEl.pause();
            return;
          }
          if (e.key === ",") { e.preventDefault(); stepVideoFrame(-1); return; }
          if (e.key === ".") { e.preventDefault(); stepVideoFrame(1); return; }
          if (keyLow === "l") { e.preventDefault(); toggleViewerQueue(); return; }
          if (keyLow === "r") { e.preventDefault(); $("vt-vid-repeat").click(); return; }
          if (keyLow === "m") {
            e.preventDefault();
            vidEl.muted = !vidEl.muted;
            state.muted = vidEl.muted;
            showViewerHud(vidEl.muted ? "Silenciado" : "Sonido activo");
            return;
          }
          if (e.key === "[" || e.key === "]") {
            e.preventDefault();
            const v = state.viewerVideo;
            v.speedIdx = clamp(v.speedIdx + (e.key === "]" ? 1 : -1), 0, v.speeds.length - 1);
            vidEl.playbackRate = v.speeds[v.speedIdx];
            updateViewerToolbar();
            showViewerHud(`Velocidad ${String(vidEl.playbackRate).replace(".", ",")}×`);
            return;
          }
        }
        return;
      }

      if (state.view !== "files") return;

      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        reopenClosedTab();
        return;
      }
      if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        $("fx-tab-add").click();
        return;
      }
      if (e.ctrlKey && e.key.toLowerCase() === "w") {
        e.preventDefault();
        closeTabById(state.activeTabId);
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
      if (e.ctrlKey && e.key.toLowerCase() === "d") { e.preventDefault(); actionDuplicateSelected(); return; }
      if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "z") { e.preventDefault(); actionUndoLast(); return; }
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

    // Redimensionar ventana / stage -> recalcular filas virtualizadas y visor
    const handleViewerLayout = () => {
      if (state.view !== "viewer") return;
      if (state.viewerDesc?.kind === "image") {
        if (state.viewerPhoto.fitMode) resetPhotoTransform(false);
        else applyPhotoTransform();
      } else if (state.viewerDesc?.kind === "audio") {
        drawAudioWaveform();
      } else if (state.viewerDesc?.kind === "pdf" && state.viewerPdf.fitMode) {
        applyPdfDisplaySize();
      }
    };
    window.addEventListener("resize", () => {
      if (state.view === "files") renderVirtualRows();
      else handleViewerLayout();
    });
    if (typeof ResizeObserver === "function") {
      const ro = new ResizeObserver(handleViewerLayout);
      ro.observe(stageEl);
      ro.observe(tapeWrap);
    }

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
    navigateViewerSibling,
    zoomPhotoAt,
    resetPhotoTransform,
    rotatePhotoView,
    toggleEyedropper,
    setViewerFocus,
    toggleViewerQueue,
    stepVideoFrame,
    renderPdfPage,
    setPdfZoom,
    togglePdfTheme,
    togglePdfThumbs,
    runPdfSearch,
    exportCurrentPdfPage,
    openGoToPalette,
    closeGoToPalette,
    openShortcutsModal,
    openBatchRenameModal,
    applyBatchRename,
    actionDuplicateSelected,
    actionUndoLast,
    reopenClosedTab,
    toggleAlwaysOnTop,
    toggleDirsFirst,
    toggleColorIcons,
    revealFileInExplorerTab,
    runDeepSearch: (q) => runDeepSearch(activeTab(), q),
    invoke: (cmd, args) => invoke(cmd, args),
  };

  applyTheme(state.theme);
  applyRailState();
  applyExplorerPrefs();
  bindEvents();
  bootFast();
})();
