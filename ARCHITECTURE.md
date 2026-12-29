# Arquitectura de Navaja-Rust (v1.0)

**Navaja-Rust** es una reescritura nativa en **Rust (`x86_64-pc-windows-msvc`, edition 2024)** de **Navaja** diseñada para arrancar al instante en Windows sin intérprete Python, sin Node/npm y sin DLLs de terceros.

## Principios de diseño

1. **Cero dependencias externas para el uso diario:** explorador Win32, visores de foto/audio/vídeo H.264, lector y editor de PDF, conversión de imágenes/datos/documentos/ZIP, Papelera y CLI de agentes funcionan únicamente con APIs nativas de Windows 10/11 y crates Rust puros. `ffmpeg` es opcional y solo interviene en compresión/recodificación de vídeo o HEVC sin extensión de Microsoft Store.
2. **Arranque gráfico en dos capas sobre el mismo `HWND`:**
   - **Capa 1 (< 300 ms en frío):** ventana Win32 con `DWMWA_CLOAK` (cero parpadeo), barra fija de **34 px lógicos**, `WM_DROPFILES`, teclado/cursor temprano, foto EXIF (`StretchDIBits`) y fotograma 0 de vídeo vía **Windows Media Foundation (`IMFSourceReader`, `MF_LOW_LATENCY`)** pintado síncronamente en el primer `RedrawWindow`.
   - **Capa 2 (en paralelo):** único `CoreWebView2` + `MediaServer` HTTP/1.1 en `127.0.0.1` que realiza un relevo transparente en el **mismo `HWND`** (esperando a `requestVideoFrameCallback` en vídeo para evitar huecos negros).
   - **Inicio rápido (`--precargar`):** instancia residente en bandeja con mutex con nombre (`Local\NavajaRustResident-<puerto>`, verificación en < 0,05 ms) y token aleatorio por usuario.
3. **Seguridad de archivos y OneDrive:** toda lectura/vista previa comprueba `is_cloud_only_win` (normalizando rutas largas `\\?\` y `\\?\UNC\`, *fail-closed* ante errores de atributos) para no hidratar nunca archivos OneDrive `CLOUD_ONLY`; renombrados en lote atómicos en dos fases; `Ctrl+Z` verificado contra sobrescrituras; ZIP con protección *anti zip-slip*.

## Espacio de trabajo Cargo

| Crate | Responsabilidad |
|---|---|
| `crates/navaja-core` | Familias de archivos (`KINDS`), `parse_pages`, `human_size`, `unique_path` atómico y protección de originales. |
| `crates/navaja-fs` | `FindFirstFileExW` en un pase + `F_CLOUD` OneDrive, orden natural, búsqueda recursiva `rayon`, Papelera `SHFileOperationW`, `batch_rename` atómico, duplicado seguro, `mapa` 10k, `duplicados` 3 fases y organización con `--simular`. |
| `crates/navaja-image` | Metadatos y orientación EXIF, ruta SIMD directa (`zune-png` + `jpeg-encoder` + `fast_image_resize`), conversión paralela en 9 formatos y miniaturas. |
| `crates/navaja-pdf` | Lector y editor 100 % Rust puro: rasterización de páginas a PNG con **`hayro`** (sin `pdfium.dll`), búsqueda/extracción de texto, `pdf_info`, `pdf_merge`, `pdf_extract` y `pdf_rotate` con `lopdf`. |
| `crates/navaja-convert` | Conversor puro Rust sin Python/Pandas/Pandoc/7-Zip: `CSV ⇄ JSON ⇄ TSV ⇄ Markdown ⇄ HTML`, `Markdown ⇄ HTML`, y `ZIP` (`zip` + `zlib-rs` con protección *zip-slip*). |
| `crates/navaja-media` | Servidor HTTP/1.1 local autenticado (`Range: bytes=...` `206`), caché LRU de páginas PDF `/pdf-page/...`, iconos Shell `/shell-icon/...`, descriptor versionado `(ruta, tamaño, mtime)` y transcodificación `/tx/` bajo demanda para HEVC. |
| `crates/navaja-video` | Planificador puro `plan_limit` (presets Discord/Nitro/WhatsApp/Messenger/Correo), escalera de resolución, 60→30 fps, HDR→SDR, `mp4`/`webm`/`gif`, NVENC/QSV/AMF y portapapeles `CF_HDROP`. |
| `crates/navaja-cli` | Binario `navaja.exe` con salida humana y `--json` (`formatos`, `mapa`, `duplicados`, `ls`, `buscar`, `mover`, `renombrar`, `papelera`, `convertir`, `datos`, `doc`, `zip`, `encoger`, `pdf`). |
| `crates/navaja-desktop` | App `navaja-desktop.exe` (Tauri v2 + `startup.rs` + `instance.rs`): Explorador File Pilot (`Ctrl+P`, `F1`, `F2` lote, `Ctrl+Z`, *rubber band*, `DoDragDrop`, `IShellItemImageFactory`), visores Zeiger 128× / Audio Untitled / Vídeo / PDF `hayro`, Convertir unificado, editor PDF, ventanas flotantes fijables (`P`) y temas DWM Windows 11. |
