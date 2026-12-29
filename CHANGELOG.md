# Changelog · Navaja-Rust

Todos los hitos verificados del repositorio **`mangel21/Navaja-Rust`** (Windows x86-64, compilación pura con Cargo sin Python, Node ni DLLs externas).

## Sin publicar

- El instalador comprueba si la aplicación o la CLI de destino siguen en uso antes de actualizar o desinstalar. Los trabajos en curso siguen abiertos. Si Rust y Blood comparten carpeta, la desinstalación conserva la DLL compartida hasta retirar la última versión y respeta las copias ajenas.
- El explorador vuelve a abrir con doble clic, mantiene el archivo activo al ordenar y descarta las respuestas tardías de carpetas anteriores. Se puede cortar, mover y deshacer incluso un movimiento parcial.
- Un candado junto a la ruta fija la vista de una carpeta. Con él cerrado, la carpeta conserva su último orden, el sentido y «Carpetas primero», también al reiniciar, renombrarla, moverla o deshacerlo desde Navaja. Las demás comparten la última vista general, que ahora también se guarda. El motor comunica qué rutas ha restaurado al deshacer, incluso si se hace desde otra ventana. La flecha de «Tamaño» y «Modificado» señala el sentido real.
- La cola separa los formatos compatibles, los resultados y los fallos. El botón de reintento conserva los aciertos. El editor PDF mantiene la selección al reordenar y señala los PDF dañados por separado.
- Las tablas admiten JSONL, CSV de Excel con separador explícito, Windows-1252 y UTF-16 con BOM. Las claves repetidas conservan todas las columnas al exportar JSON.
- Las salidas PDF, PNG de páginas y ZIP usan nombres libres. El lote de tablas y documentos protege todos sus originales. La CLI simula también las colisiones internas de un movimiento.
- Un renombrado por lotes respeta los archivos creados por otra aplicación entre la vista previa y la ejecución.
- Se añaden pruebas de escritorio con el motor real y con respuestas simuladas.
- El paquete portable de CI empaqueta `vcruntime140.dll` junto a los ejecutables, audita la tabla PE de importaciones (`scripts/audit-imports.ps1`), el instalador copia/limpia esa DLL si está presente y los manifiestos de Winget/Scoop incluyen el `SHA256` verificado.

## v1.1.0 — Compatibilidad cotidiana, edición mínima, CLI 10/10 para agentes y cero fricción
- **Compatibilidad esencial de archivos:**
  - **HEIC / HEIF / AVIF** en `navaja-image` vía **Windows Imaging Component (WIC)** nativo (0 DLLs externas, con aviso claro si falta la extensión de sistema) + servicio PNG cacheado en `navaja-media` para el visor.
  - **Hojas de cálculo `.xlsx` / `.xls` / `.ods`** en `navaja-convert` (`calamine` + `rust_xlsxwriter`, 100 % Rust puro, escritura atómica con encabezados en negrita) y descripción en `info`.
  - **Conversión y extracción básica de audio** (`mp3`, `m4a`, `wav`, `flac`, `ogg`, `opus`) en `navaja-video`, CLI (`navaja audio`) y vista Convertir (válido también para extraer audio de vídeos con `ffmpeg` opcional).
- **Edición cotidiana mínima:**
  - **Imágenes:** giro horario (90°/180°/270°), volteo horizontal/vertical y recorte rectangular (`CropRect` / `Transform`) en `navaja-image`, CLI (`--rotar`, `--voltear-h`, `--voltear-v`, `--recortar`) y visor de fotos («Guardar copia»).
  - **PDF sencillo:** firma visual RGBA con transparencia (`/SMask`, respetando `/CropBox` y `/Rotate`, envolviendo contenido previo en `q…Q`) y copia/extracción de texto por rango con límite de caracteres Unicode (`pdf_extract_text_pages`).
- **CLI 10/10 para agentes de IA (`navaja.exe` + `skills/navaja/SKILL.md`):**
  - Protección OneDrive `CLOUD_ONLY` en `expand()` (con opt-in `--incluir-nube`), lectura de listas largas por `--stdin`, `renombrar-lote` (`batch-rename`) atómico con `--simular`, `pdf texto` (`pdf text`), `pdf firmar` (`pdf sign`), paginación en `ls` (`--limite`, `--offset`, `--solo-local`), filtros en `buscar` (`--ext`, `--min-kb`, `--max-kb`, `--dias`, `--solo-local`), alias en inglés para todos los subcomandos/flags y errores JSON consistentes también en código 2 (`clap`).
- **Adopción sin fricción:**
  - Instalador `scripts/instalar.ps1` compatible con **Windows PowerShell 5.1** + lanzador doble clic `scripts/instalar.cmd` (sin exigir `pwsh` ni cambiar `ExecutionPolicy`, cierra procesos activos y limpia solo archivos de Navaja al desinstalar), incluido en el ZIP de CI/Release.
  - Manifiestos listos para **Winget** (`packaging/winget/`) y **Scoop** (`packaging/scoop/navaja.json`), integración con Windows desde la vista **Sistema** y selector de idioma **Español / English** en vivo.

## v1.0.0 — Entrega portable cero fricción y cierre
- **Instalador portable sin administrador (`scripts/instalar.ps1`):** instala `navaja.exe` y `navaja-desktop.exe` en `%LOCALAPPDATA%\Programs\Navaja-Rust`, añade la CLI al `PATH`, crea accesos directos y permite activar menú contextual «Abrir con Navaja (Rust)» e Inicio rápido (`--precargar`), más `-Desinstalar` limpio.
- **CI y Releases portables automáticas (`.github/workflows/ci-release.yml`):** pruebas, `--smoke` y empaquetado `.zip` portable en Windows al publicar una etiqueta `v*`.
- **Compilación final compacta (`lto = "fat"`, `codegen-units = 1`, `strip = true`)**, licencia MIT (`LICENSE`), `ARCHITECTURE.md` v1.0, pruebas pesadas (PDF 100 pág., CSV 50k filas, ZIP 100 archivos + anti *zip-slip*) y benchmarks finales A/B y B/A.

## v0.9.0 — Explorador nivel File Pilot, integración Shell Win32 y ventanas flotantes
- **Explorador avanzado:** selección por recuadro (*rubber band*), arrastre nativo hacia fuera (`DoDragDrop` con `SHCreateShellItemArrayFromIDLists` + `BHID_DataObject`), paleta «Ir a carpeta» (`Ctrl+P`), hoja de atajos (`F1`), renombrado en lote atómico en dos fases (`F2` con `{nombre}`, `{ext}`, `{n:03}`, `{carpeta}`), deshacer reversible seguro (`Ctrl+Z`), duplicar (`Ctrl+D`), reabrir pestaña (`Ctrl+Mayús+T`), separadores por fecha, «Carpetas primero», tintes sutiles de icono por familia e iconos reales de `.exe`/`.lnk`/`.msi`/`.url` (`IShellItemImageFactory`, nunca hidratando OneDrive `CLOUD_ONLY`).
- **Ventanas flotantes y Windows 11 DWM:** fijar siempre delante (`P`, `HWND_TOPMOST` en el mismo `HWND`), «Mostrar en la carpeta», «Volver a Navaja» y color de barra de título DWM (`DWMWA_USE_IMMERSIVE_DARK_MODE` + `DWMWA_CAPTION_COLOR`) sincronizado con los 4 temas de `DESIGN.md`.

## v0.8.0 — Lector de PDF 100 % Rust puro (`hayro`), motor de datos/documentos/ZIP y Convertir completo
- **Lector de PDF integrado sin `pdfium.dll` (`crates/navaja-pdf` con `hayro 0.10` + `lopdf`):** renderizado PNG bajo demanda con caché HTTP LRU de 48 páginas (`/pdf-page/...`), tema papel claro / `T` oscuro invertido, zoom hacia el cursor con re-renderizado nítido, barra lateral de miniaturas a la derecha, búsqueda de texto (`Ctrl+F`), exportar página a PNG y «Editar páginas…».
- **Motor puro `crates/navaja-convert`:** `CSV ⇄ JSON ⇄ TSV ⇄ Markdown ⇄ HTML` (RFC-4180, BOM, autodetección de delimitador), `Markdown ⇄ HTML` y `ZIP` (`zip` + `zlib-rs` con protección *anti zip-slip*), disponible en CLI (`datos`, `doc`, `zip`) y en la vista Convertir/Archivos.
- **Vídeo WebM (`libvpx-vp9` + `libopus`)** añadido junto a `mp4`/`gif` y conectado en la vista Convertir unificada.

## v0.7.0 — Visor Zeiger 128×, reproductor de audio nativo Untitled y vídeo avanzado
- **Visor de fotos nivel Zeiger:** zoom hasta 128× hacia el cursor con `image-rendering: pixelated` y rejilla `<canvas>` desde 12×, *pan*, cuentagotas (`C`, `#RRGGBB`), rotación (`R`), modo foco (`F`), Papelera (`Supr`) y precarga silenciosa de ±4 vecinos (orden natural, saltando OneDrive `CLOUD_ONLY`).
- **Reproductor de audio nativo estilo Untitled:** disco vinilo acoplado a `currentTime` + brazo animado + forma de onda real (`AudioContext.decodeAudioData`) arrastrable bajo cabezal fijo + cola `L` + `mediaSession` + pausa mutua con vídeo.
- **Reproductor de vídeo mejorado:** *scrubbing* por arrastre, `2×` pulsado, rueda ±5 s, fotograma a fotograma con `fps` real y salto rápido HEVC en `startup.rs`.

## v0.6.0 — Windows Media Foundation nativo, `DWMWA_CLOAK` y endurecimiento Win32/COM
- Entrada en frío bajo **300 ms** (**284,9 ms**; lanzador `ShellExecuteExW` **330,3 ms**), JPEG 1200×800 en frío en **319,8 ms** y primer fotograma H.264 720p en frío vía Media Foundation (`MF_LOW_LATENCY`, cero `ffmpeg`) en **330,7 ms** (**HEVC `.mov` en 464,3 ms**).
- Pintado síncrono del primer fotograma antes de desvelar el `HWND`, relevo vídeo sin hueco negro (`requestVideoFrameCallback`), `CURRENTMEDIATYPECHANGED`, `MF_MT_VIDEO_ROTATION`, mutex con nombre + token IPC por usuario, `args_os()` y `is_cloud_only_win` con `\\?\` *fail-closed*.

## v0.5.0 — Panel nativo Win32 previo a WebView2 e Inicio rápido (`--precargar`)
- Panel nativo Win32 (`startup.rs`) sobre el mismo `HWND` aceptando `WM_DROPFILES`, teclado/cursor temprano y fotos EXIF antes de montar `CoreWebView2`.
- Instancia residente en bandeja (`instance.rs`, puerto `:47629`, vuelta en ~59 ms y foto nueva en ~111 ms).

## v0.4.0 — Arranque perezoso, estabilidad visual y suite de regresiones
- Carga perezosa real de motores/GPU, barra fija de 34 px lógicos, mismo `HWND`, EXIF, guardia OneDrive `CLOUD_ONLY`, descriptor versionado `(ruta, tamaño, mtime)`, HEVC `/tx/` separado y suite automatizada de 4 regresiones.

## v0.1.0 – v0.3.0 — Cimiento Rust, SIMD, PDF puro, Explorador Win32 y CLI para agentes
- Motor de imagen SIMD (`zune-png`/`jpeg-encoder`/`fast_image_resize`), PDF puro (`lopdf`), `FindFirstFileExW` + Papelera `SHFileOperationW`, `navaja-video` (NVENC + `CF_HDROP`), app Tauri v2 (4 vistas, 4 temas `DESIGN.md`) y CLI para agentes (`mapa`, `duplicados`, `mover`/`renombrar`/`papelera --simular` + `skills/navaja/SKILL.md`).
