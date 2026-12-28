(() => {
  "use strict";

  const invoke = window.__TAURI__?.core?.invoke;
  const listen = window.__TAURI__?.event?.listen;

  const state = {
    view: "convert",
    mode: "image", // "image" | "video"
    queue: [],     // { path, name, ext, kind, size, humanSize, meta, status, output, detail, elapsedMs }
    imageFormat: "jpg",
    videoPreset: "discord",
    videoFormat: "mp4",
    system: null,
    files: {
      currentDir: "",
      parent: null,
      sort: "nombre",
      entries: [],
      searchMode: false,
      selected: null,
    },
    busy: false,
  };

  const $ = (id) => document.getElementById(id);

  let toastTimer = null;
  function showToast(message, kind = "") {
    const el = $("toast");
    el.textContent = message;
    el.className = "toast" + (kind ? ` ${kind}` : "");
    el.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      el.hidden = true;
    }, 3400);
  }

  function formatMs(ms) {
    if (ms == null || Number.isNaN(ms)) return "—";
    return ms < 1000 ? `${ms.toFixed(1)} ms` : `${(ms / 1000).toFixed(2)} s`;
  }

  function formatBytes(bytes) {
    if (bytes == null) return "—";
    let n = bytes;
    const units = ["B", "KB", "MB", "GB"];
    let i = 0;
    while (n >= 1024 && i < units.length - 1) {
      n /= 1024;
      i++;
    }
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

  function currentTargetLabel() {
    if (state.mode === "image") {
      return state.imageFormat.toUpperCase();
    }
    const custom = $("vid-custom-mb").value.trim();
    const limitLabel = custom ? `${custom} MB` : state.videoPreset.toUpperCase();
    return state.videoFormat === "gif" ? `GIF · ${limitLabel}` : limitLabel;
  }

  // Navegación
  function setView(view) {
    state.view = view;
    document.querySelectorAll(".nav-item").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.view === view);
    });
    document.querySelectorAll(".view").forEach((sec) => {
      sec.classList.toggle("active", sec.id === `view-${view}`);
    });
    if (view === "files" && !state.files.currentDir) {
      loadDirectory("");
    }
  }

  function setMode(mode) {
    state.mode = mode;
    document.querySelectorAll("#mode-segmented .seg").forEach((b) => {
      b.classList.toggle("active", b.dataset.mode === mode);
    });
    $("inspector-image").hidden = mode !== "image";
    $("inspector-video").hidden = mode !== "video";
    $("run-action-btn").textContent = mode === "image" ? "Convertir lote" : "Encoger vídeo";
    renderQueue();
  }

  // Cola de Convertir
  async function addFilesToQueue(rawPaths) {
    const cleaned = rawPaths
      .map((p) => String(p).trim().replace(/^"(.*)"$/, "$1"))
      .filter((p) => p.length > 0);
    if (!cleaned.length) return;

    const existing = new Set(state.queue.map((q) => q.path.toLowerCase()));
    const fresh = cleaned.filter((p) => !existing.has(p.toLowerCase()));
    if (!fresh.length) {
      showToast("Esos archivos ya están en el lote.");
      return;
    }

    try {
      const probed = await invoke("probe_files", { paths: fresh });
      let sawVideo = false;
      let sawImage = false;
      for (const item of probed) {
        if (item.kind === "video") sawVideo = true;
        if (item.kind === "image") sawImage = true;
        let meta = item.human_size;
        if (item.image) {
          meta = `${item.image.width}×${item.image.height} · ${item.human_size}`;
        } else if (item.video) {
          const v = item.video;
          meta = `${v.width}×${v.height} · ${v.fps.toFixed(0)} fps · ${v.duration_secs.toFixed(1)} s · ${item.human_size}${v.is_hdr ? " · HDR" : ""}`;
        } else if (item.error) {
          meta = item.error;
        }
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
          elapsedMs: null,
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
          item.status === "running"
            ? "tag running"
            : item.status === "done"
            ? "tag done"
            : item.status === "error"
            ? "tag err"
            : "tag";
        const metaClass =
          item.status === "done" ? "row-meta mono ok" : item.status === "error" ? "row-meta err" : "row-meta mono";
        const metaText = item.detail || item.meta;
        const copyBtn = item.output
          ? `<button class="icon-btn" data-copy-idx="${idx}" type="button">Copiar</button>`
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
              ${copyBtn}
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
      item.detail = state.mode === "image" ? "Convirtiendo..." : "Ajustando bitrate...";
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
            ]
              .filter(Boolean)
              .join(" · ");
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
        if (item.status === "running") {
          item.status = "error";
          item.detail = String(err);
        }
      });
      showToast(String(err), "err");
    } finally {
      state.busy = false;
      renderQueue();
    }
  }

  // Vista Archivos
  async function loadDirectory(path) {
    try {
      const res = await invoke("list_directory", { path, sort: state.files.sort });
      state.files.currentDir = res.path;
      state.files.parent = res.parent;
      state.files.entries = res.entries;
      state.files.searchMode = false;
      state.files.selected = null;

      $("files-path-input").value = res.path;
      $("files-timing").textContent = formatMs(res.elapsed_ms);
      $("files-count").textContent = `${res.total} elementos`;
      $("files-up-btn").disabled = !res.parent;
      $("files-search-clear").hidden = true;
      renderFilesTable();
      renderFileDetail(null);
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function runSearch(pattern) {
    const q = pattern.trim();
    if (!q) {
      loadDirectory(state.files.currentDir);
      return;
    }
    try {
      const res = await invoke("search_directory", {
        root: state.files.currentDir,
        pattern: q,
        limit: 400,
      });
      state.files.searchMode = true;
      state.files.entries = res.results.map((r) => ({
        name: r.name,
        full_path: r.path,
        is_dir: false,
        size: 0,
        human_size: r.folder,
        modified: 0,
        ext: r.ext,
        kind: r.kind,
      }));
      $("files-timing").textContent = formatMs(res.elapsed_ms);
      $("files-count").textContent = `${res.count} coincidencias`;
      $("files-search-clear").hidden = false;
      renderFilesTable();
      renderFileDetail(null);
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  function renderFilesTable() {
    const tbody = $("files-tbody");
    tbody.innerHTML = state.files.entries
      .map((e, idx) => {
        const selected = state.files.selected?.full_path === e.full_path ? "selected" : "";
        const typeLabel = e.is_dir ? "CARPETA" : (e.ext || "ARCHIVO").toUpperCase();
        return `
          <tr class="${selected}" data-fidx="${idx}">
            <td class="${e.is_dir ? "file-dir" : ""}" title="${escapeHtml(e.full_path)}">${escapeHtml(e.name)}</td>
            <td><span class="file-ext-tag">${escapeHtml(typeLabel)}</span></td>
            <td class="num mono">${escapeHtml(e.human_size)}</td>
            <td class="num mono">${e.modified ? escapeHtml(formatDate(e.modified)) : "—"}</td>
          </tr>`;
      })
      .join("");
  }

  async function renderFileDetail(entry) {
    state.files.selected = entry;
    $("detail-hash-box").hidden = true;
    if (!entry) {
      $("file-detail-empty").hidden = false;
      $("file-detail-body").hidden = true;
      $("detail-send-convert").disabled = true;
      $("detail-hash-btn").disabled = true;
      $("detail-copy-btn").disabled = true;
      return;
    }
    $("file-detail-empty").hidden = true;
    $("file-detail-body").hidden = false;
    $("detail-name").textContent = entry.name;
    $("detail-path").textContent = entry.full_path;
    $("detail-hash-btn").disabled = entry.is_dir;
    $("detail-copy-btn").disabled = false;
    $("detail-send-convert").disabled = entry.is_dir || !["image", "video"].includes(entry.kind || "");

    const rows = [
      ["Tipo", entry.is_dir ? "Carpeta" : entry.kind || "archivo"],
      ["Extensión", entry.is_dir ? "—" : (entry.ext || "—").toUpperCase()],
      ["Tamaño", entry.human_size],
    ];
    $("detail-kv").innerHTML = rows.map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");

    if (!entry.is_dir && ["image", "video", "audio"].includes(entry.kind || "")) {
      try {
        const [probe] = await invoke("probe_files", { paths: [entry.full_path] });
        if (probe?.image) {
          rows.push(["Dimensiones", `${probe.image.width} × ${probe.image.height}`]);
          rows.push(["Canal alfa", probe.image.has_alpha ? "Sí" : "No"]);
        } else if (probe?.video) {
          rows.push(["Resolución", `${probe.video.width} × ${probe.video.height}`]);
          rows.push(["Duración", `${probe.video.duration_secs.toFixed(1)} s`]);
          rows.push(["FPS", `${probe.video.fps.toFixed(2)}`]);
          rows.push(["Códec", probe.video.video_codec.toUpperCase()]);
          if (probe.video.is_hdr) rows.push(["Rango", "HDR"]);
        }
        $("detail-kv").innerHTML = rows.map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");
      } catch (_) {}
    }
  }

  // Vista Sistema + carga inicial
  async function loadSystemStatus() {
    if (!invoke) return;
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
      ]
        .map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`)
        .join("");

      $("sys-media-kv").innerHTML = [
        ["FFmpeg", s.ffmpeg ? "Disponible" : "No encontrado"],
        ["FFprobe", s.ffprobe ? "Disponible" : "No encontrado"],
        ["GPU H.264", s.gpu_label || "CPU (libx264)"],
        ["Portapapeles", "Win32 CF_HDROP nativo"],
      ]
        .map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`)
        .join("");

      $("sys-formats-kv").innerHTML = [
        ["Imagen", s.image_targets.map((x) => x.toUpperCase()).join(" · ")],
        ["Vídeo", s.video_formats.map((x) => x.toUpperCase()).join(" · ")],
        ["Presets MB", s.video_presets.map((p) => `${p.label} (${p.mb} MB)`).join(" · ")],
      ]
        .map(([k, v]) => `<dt>${k}</dt><dd class="mono">${escapeHtml(v)}</dd>`)
        .join("");

      // Chips de formatos de imagen
      $("image-format-chips").innerHTML = s.image_targets
        .map(
          (fmt) =>
            `<button class="chip ${fmt === state.imageFormat ? "active" : ""}" data-ifmt="${fmt}" type="button">${fmt.toUpperCase()}</button>`
        )
        .join("");

      // Chips de presets de vídeo
      $("video-preset-chips").innerHTML = s.video_presets
        .map(
          (p) =>
            `<button class="chip ${p.id === state.videoPreset ? "active" : ""}" data-vpreset="${p.id}" type="button">${escapeHtml(p.label)} · ${p.mb} MB</button>`
        )
        .join("");

      // Accesos rápidos de Archivos
      $("files-quick-bar").innerHTML = s.quick_dirs
        .map(
          (q) =>
            `<button class="quick-pill" data-qdir="${escapeHtml(q.path)}" type="button">${escapeHtml(q.label)}</button>`
        )
        .join("");
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  // Eventos DOM
  function bindEvents() {
    $("brand-toggle").addEventListener("click", () => {
      $("shell").classList.toggle("collapsed");
    });

    document.querySelectorAll(".nav-item").forEach((btn) => {
      btn.addEventListener("click", () => setView(btn.dataset.view));
    });

    document.querySelectorAll("#mode-segmented .seg").forEach((btn) => {
      btn.addEventListener("click", () => setMode(btn.dataset.mode));
    });

    $("image-format-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-ifmt]");
      if (!chip) return;
      state.imageFormat = chip.dataset.ifmt;
      document.querySelectorAll("#image-format-chips .chip").forEach((c) => {
        c.classList.toggle("active", c === chip);
      });
      renderQueue();
    });

    $("video-preset-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-vpreset]");
      if (!chip) return;
      state.videoPreset = chip.dataset.vpreset;
      $("vid-custom-mb").value = "";
      document.querySelectorAll("#video-preset-chips .chip").forEach((c) => {
        c.classList.toggle("active", c === chip);
      });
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
        document.querySelectorAll("#video-format-segmented .seg").forEach((b) => {
          b.classList.toggle("active", b === btn);
        });
        renderQueue();
      });
    });

    $("img-quality").addEventListener("input", (e) => {
      $("img-quality-val").textContent = e.target.value;
    });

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
      if (rm && !state.busy) {
        state.queue.splice(Number(rm.dataset.removeIdx), 1);
        renderQueue();
        return;
      }
      const cp = e.target.closest("[data-copy-idx]");
      if (cp) {
        const item = state.queue[Number(cp.dataset.copyIdx)];
        if (item?.output) {
          try {
            await invoke("copy_to_clipboard", { paths: [item.output] });
            showToast("Archivo copiado al portapapeles (CF_HDROP).", "ok");
          } catch (err) {
            showToast(String(err), "err");
          }
        }
      }
    });

    $("run-action-btn").addEventListener("click", runActiveBatch);

    // Archivos
    $("files-path-form").addEventListener("submit", (e) => {
      e.preventDefault();
      loadDirectory($("files-path-input").value);
    });
    $("files-up-btn").addEventListener("click", () => {
      if (state.files.parent) loadDirectory(state.files.parent);
    });
    $("files-search-form").addEventListener("submit", (e) => {
      e.preventDefault();
      runSearch($("files-search-input").value);
    });
    $("files-search-clear").addEventListener("click", () => {
      $("files-search-input").value = "";
      loadDirectory(state.files.currentDir);
    });
    $("files-quick-bar").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-qdir]");
      if (btn) loadDirectory(btn.dataset.qdir);
    });
    document.querySelectorAll("#files-sort .seg").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.files.sort = btn.dataset.sort;
        document.querySelectorAll("#files-sort .seg").forEach((b) => {
          b.classList.toggle("active", b === btn);
        });
        if (!state.files.searchMode) loadDirectory(state.files.currentDir);
      });
    });

    $("files-tbody").addEventListener("click", (e) => {
      const row = e.target.closest("tr[data-fidx]");
      if (!row) return;
      const entry = state.files.entries[Number(row.dataset.fidx)];
      if (!entry) return;
      state.files.selected = entry;
      renderFilesTable();
      renderFileDetail(entry);
    });
    $("files-tbody").addEventListener("dblclick", (e) => {
      const row = e.target.closest("tr[data-fidx]");
      if (!row) return;
      const entry = state.files.entries[Number(row.dataset.fidx)];
      if (entry?.is_dir) loadDirectory(entry.full_path);
    });

    $("detail-send-convert").addEventListener("click", async () => {
      const sel = state.files.selected;
      if (!sel || sel.is_dir) return;
      setView("convert");
      await addFilesToQueue([sel.full_path]);
    });

    $("detail-hash-btn").addEventListener("click", async () => {
      const sel = state.files.selected;
      if (!sel || sel.is_dir) return;
      try {
        const res = await invoke("hash_file", { path: sel.full_path });
        $("detail-hash-val").textContent = res.sha256;
        $("detail-hash-box").hidden = false;
        showToast(`SHA-256 calculado en ${formatMs(res.elapsed_ms)}`, "ok");
      } catch (err) {
        showToast(String(err), "err");
      }
    });

    $("detail-copy-btn").addEventListener("click", async () => {
      const sel = state.files.selected;
      if (!sel) return;
      try {
        await invoke("copy_to_clipboard", { paths: [sel.full_path] });
        showToast("Archivo copiado al portapapeles (CF_HDROP).", "ok");
      } catch (err) {
        showToast(String(err), "err");
      }
    });

    $("sys-refresh-btn").addEventListener("click", loadSystemStatus);

    // Drag & Drop nativo de Tauri v2
    if (listen) {
      listen("tauri://drag-enter", () => {
        if (state.view === "convert") $("drop-overlay").hidden = false;
      });
      listen("tauri://drag-leave", () => {
        $("drop-overlay").hidden = true;
      });
      listen("tauri://drag-drop", (event) => {
        $("drop-overlay").hidden = true;
        const paths = event?.payload?.paths;
        if (Array.isArray(paths) && paths.length) {
          setView("convert");
          addFilesToQueue(paths);
        }
      });
    }
  }

  bindEvents();
  loadSystemStatus();
})();
