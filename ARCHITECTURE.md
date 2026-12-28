# Arquitectura de Navaja-Rust

Objetivo: reescribir el núcleo y la aplicación de escritorio de **Navaja** en **Rust nativo para Windows x86-64**, buscando arranque instantáneo (<50 ms en CLI, <200 ms ventana fría), consumo mínimo de RAM y paralelismo real sin GIL.

## Por qué Rust para Navaja

En la versión actual en Python (`main.py` + `pywebview`/WebView2 + `navaja/*.py`), los principales cuellos de botella medidos son:
1. **Arranque en frío:** ~1,4 s a 5,3 s (intérprete Python + imports + inicialización de WebView2 + servidor HTTP en Python).
2. **Memoria residente:** ~143 MiB privados en reposo para mantener la ventana y el visor precargados en la bandeja.
3. **Concurrencia limitada por GIL:** escaneos recursivos de carpetas, generación de miniaturas, conversión por lotes de imágenes y hashing compiten por el GIL o requieren hilos/procesos extra.
4. **Distribución:** entorno virtual Python + dependencias nativas (PyMuPDF, Pillow, pillow-heif, pandas, trimesh, yt-dlp).

Con Rust (`x86_64-pc-windows-msvc`, LTO `fat`, `codegen-units = 1`, `opt-level = 3`, `strip = true`):
- Binario nativo único sin intérprete ni `.venv` (`navaja.exe` v0.3: **7,15 MiB** con SIMD + PDF + vídeo + CLI de agentes; `navaja-desktop.exe`: **11,34 MiB** Tauri v2).
- Arranque de CLI en pocos milisegundos.
- Paralelismo real en todos los núcleos con `rayon` para búsqueda recursiva, cálculo de tamaños y conversión de imágenes por lotes.
- Integración directa con APIs Win32 (`windows` / `windows-sys`) sin `ctypes` ni capas intermedias.

## Estado actual (v0.3 — Rendimiento SIMD/Win32, PDF puro Rust y Desktop v0.3)

Espacio de trabajo Cargo organizado por responsabilidades:

| Crate | Responsabilidad | Equivalente en Navaja Python |
|---|---|---|
| `crates/navaja-core` | Familias de archivos (`KINDS`), detección de extensión/visor, `parse_pages`, `human_size`, `size_change`, reserva atómica `unique_path` y protección de originales | `navaja/registry.py`, `navaja/jobs.py`, `parse_pages` |
| `crates/navaja-fs` | Listado Win32 rápido (`FindFirstFileExW` + `FindExInfoBasic` + `FIND_FIRST_EX_LARGE_FETCH`), orden natural ASCII sin asignaciones (respaldo NFD para Unicode), búsqueda recursiva paralela con `rayon::scope` sin `PathBuf` en descartes, tamaño de carpetas, SHA-256 y operaciones nativas Win32 (`SHFileOperationW` Papelera, renombrado seguro, nueva carpeta, unidades, lugares rápidos, `ShellExecuteW` y Explorador) | `navaja/files.py`, `navaja/winshell.py` |
| `crates/navaja-image` | Metadatos rápidos, ruta SIMD directa `zune-png` + `jpeg-encoder` (`simd`) + `fast_image_resize` (`Lanczos3`), conversión paralela en lote (`jpg`, `png`, `webp`, `bmp`, `gif`, `tiff`, `ico`, `tga`, `qoi`), aplanado alfa sin división, escritura atómica y miniaturas | `navaja/engines/image.py` |
| `crates/navaja-pdf` | Motor PDF en Rust puro (`lopdf`): `pdf_info` (páginas, tamaño, título/autor/productor, cifrado), `pdf_merge` con materialización de atributos heredados, `pdf_extract` (orden exacto de `parse_pages`) y `pdf_rotate` (`90°/180°/270°`) | `navaja/engines/pdf.py` |
| `crates/navaja-media` | Servidor HTTP/1.1 local (`127.0.0.1`) con token de sesión, soporte `Range: bytes=...` (`206 Partial Content`), mapa MIME completo y envoltorio `ffprobe` con `CREATE_NO_WINDOW` | `navaja/viewer.py`, `navaja/engines/media.py` (probe) |
| `crates/navaja-video` | Planificador puro en Rust (`plan_limit`) con presets (Discord 20 MB, Nitro 50 MB, WhatsApp 64/16 MB, Messenger 25 MB, Correo 18 MB), escalera de resolución, regla 60→30 fps, HDR→SDR BT.709, remux rápido, bucle de 3 intentos, detección GPU (`h264_nvenc`/`qsv`/`amf` + fallback `libx264`), GIF 2 pasadas y portapapeles nativo Win32 `CF_HDROP` | `navaja/engines/media.py` (`video.limit`), `KingMrock/video-shrink` |
| `crates/navaja-cli` | Binario `navaja.exe` (`clap`) con `formatos`, `info`, `convertir`, `encoger`, `ls`, `buscar`, `hash`, `paginas`, `pdf info|unir|extraer|rotar`, salida con `BufWriter` (256 KB) y `--json` | `cli.py`, `navaja/cli.py` |
| `crates/navaja-desktop` | Aplicación nativa Windows (`navaja-desktop.exe`) con **Tauri v2**, 4 vistas (**Archivos**, **Convertir**, **PDF**, **Sistema**), 4 temas (`DESIGN.md`: Negro, Grafito, Claro, Crema), explorador virtualizado con pestañas y Quick Look (`navaja-media`), 19 comandos IPC y verificación `--smoke` | `main.py` + `pywebview` + `ui/` |

## Hoja de ruta completa

### Fase 2 — Escritorio nativo (dos caminos evaluados)
1. **Camino rápido con paridad visual inmediata (`Tauri v2` / `wry` + `tao` sobre WebView2):**
   - Reutiliza directamente la interfaz monocroma actual (`Navaja/ui/`, HTML/CSS/JS sin compilación).
   - Validado en producción por proyectos como `KingMrock/video-shrink` (~1,3 MB en Rust + Tauri 2 + vanilla JS).
   - Elimina Python, `pywebview` y `bottle`, baja el arranque en frío drásticamente y mantiene el 100 % del diseño actual (`DESIGN.md`) y Darkline embebido.
2. **Camino velocidad extrema y <30 MiB RAM (UI GPU nativa con `gpui` / `wgpu` / `egui`):**
   - Elimina por completo WebView2 (cero proceso Chromium).
   - Requiere reescribir las 7 vistas y visores en Rust; ideal como evolución o para los visores independientes ultrarrápidos (fotos, explorador, mini-reproductor).

### Fase 3 — Motores restantes y Windows profundo
- **Vídeo y audio:**
  - Encoder nativo Windows Media Foundation (`windows` crate: `Win32_Media_MediaFoundation` + D3D11/DXGI) para recorte/compresión H.264 rápida sin depender de FFmpeg cuando el clip es compatible.
  - Orquestación asíncrona de `ffmpeg` (NVENC RTX 3060) para HEVC 10-bit HDR/Dolby Vision, presets por destino (Discord 20 MB, WhatsApp 64/16 MB, Email 18 MB), 60→30 fps automático bajo límite estricto y GIF 2 pasadas.
- **Imágenes avanzadas:** `libheif-rs` / WIC nativo de Windows para HEIC/HEIF/AVIF y `resvg` para SVG en Rust puro.
- **PDF:** `pdfium-render` (renderizado de páginas ultrarrápido + texto) + `lopdf` (unir, dividir, rotar, anotaciones incrementales con copia de seguridad).
- **Integración Windows nativa (`windows` / `windows-sys`):** `IFileOperation` / `SHFileOperation`, portapapeles `CF_HDROP` (incluyendo auto-copia al terminar), arrastre saliente (`drag` / `DoDragDrop`), iconos de shell (`IShellItemImageFactory`), captura de pantalla vía DXGI Desktop Duplication y instancia única por Named Pipe.
- **Compresión moderna:** soporte nativo de `zstd` (alta velocidad / ratio alto) y `7z` además de `zip`.
- **Descargas y documentos:** delegar en `yt-dlp` y `pandoc` como procesos externos sin ventana (`CREATE_NO_WINDOW`) y mantener los flujos de datos/3D (`polars`/`csv`, `stl_io`/`gltf`) en Rust puro.
