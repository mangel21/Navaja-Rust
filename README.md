# Navaja-Rust

Reescritura nativa en **Rust** (`x86_64-pc-windows-msvc`) de **Navaja**: explorador Win32 ultrarrápido, motor de imagen SIMD, motor PDF nativo, motor de vídeo con GPU/presets y portapapeles `CF_HDROP`, **CLI orientada a agentes de IA** (`--json`, `--simular`, seguridad OneDrive `F_CLOUD`) y aplicación de escritorio **Tauri v2** (compilación pura con Cargo sin Node ni npm).

Consulta [ARCHITECTURE.md](ARCHITECTURE.md) para el diseño completo, [CHANGELOG.md](CHANGELOG.md) para el historial por versión y [`skills/navaja/SKILL.md`](skills/navaja/SKILL.md) para la skill lista para agentes.

## Cambios locales posteriores a 1.1.0

- **Candado de carpeta** junto a la ruta. Al cerrarlo se guardan la columna, el sentido y «Carpetas primero». Los cambios posteriores se guardan solos. Al abrirlo recuperas el orden general. Las subcarpetas tienen su propio ajuste. Si renombras o mueves una carpeta desde Navaja, sus vistas fijadas la acompañan, también al deshacer. Windows y otras aplicaciones pueden cambiar la ruta fuera de Navaja. En ese caso hay que volver a fijarla.
- **Archivos** conserva el foco, la selección visible y la posición al actualizar. Escribe parte de un nombre para saltar a él. El filtro ignora tildes. El botón central abre carpetas en otra pestaña y cierra pestañas.
- **Mover dentro de Navaja** con `Ctrl+X` y `Ctrl+V`. Si ya existe el nombre se numera la copia. Si se interrumpe el movimiento, quedan cortados los pendientes y `Ctrl+Z` devuelve lo ya movido. `Ctrl+Mayús+C` copia las rutas como texto.
- **Convertir** admite lotes mixtos. `Ctrl+Intro` procesa lo pendiente del modo activo. «Reintentar» repite solo los fallos. «Parar» se atiende entre vídeos, audios sin sobrescritura y extracciones ZIP. El doble clic abre el resultado. Se recuerdan formatos y calidad, mientras que carpeta y sobrescritura se eligen en cada sesión.
- **Tablas** lee CSV y TSV de Excel en UTF-8, Windows-1252 y UTF-16 con BOM. En CSV reconoce la primera línea `sep=;` y sus variantes con coma, tabulador y barra vertical. Admite JSONL de entrada con un objeto por línea. Si dos columnas se llaman igual, la salida JSON añade sufijos como `_2`.
- **PDF y ZIP** numeran las salidas ocupadas, incluso si escribes el nombre explícitamente. Al crear un ZIP en la carpeta de origen se excluyen el temporal y el destino anterior. Si comprimes archivos del mismo nombre desde carpetas distintas se conservan ambos.
- **Portabilidad Windows:** el ZIP portable incluye `vcruntime140.dll` junto a los ejecutables, el CI audita las importaciones PE con `scripts/audit-imports.ps1` y los manifiestos de Winget/Scoop incluyen el `SHA256` verificado.

## Empezar a usar en 1 minuto (sin instalar Python, Node ni programas externos)

1. **Opción más rápida (portable):** descarga `Navaja-Rust-win64-portable.zip` desde [Releases](https://github.com/mangel21/Navaja-Rust/releases), descomprímelo donde quieras y abre `navaja-desktop.exe`.
2. **Instalar en tu cuenta de Windows (sin permisos de administrador ni `pwsh`):**
   - En el ZIP, abre `instalar.cmd` con doble clic. Desde el repositorio puedes ejecutar lo siguiente en una consola normal.
     ```powershell
     scripts\instalar.cmd -Escritorio -MenuContextual -InicioRapido
     ```
   - Funciona con el **Windows PowerShell 5.1** de serie (y con PowerShell 7). Instala `navaja.exe` y `navaja-desktop.exe` en `%LOCALAPPDATA%\Programs\Navaja-Rust`, añade la CLI al `PATH` del usuario, crea accesos directos, registra «Abrir con Navaja (Rust)» en el menú contextual y opcionalmente activa `--precargar` en bandeja. También puedes activar o quitar esa integración desde la vista **Sistema** de la propia app.
   - Usa `-SoloCarpeta -Destino <ruta>` para una copia portátil, `-Idioma en` para inglés, o `-Desinstalar` para retirarlo limpiamente.
   - Si la aplicación o la CLI siguen trabajando en esa carpeta, el instalador sale con un aviso. Cierra Navaja y vuelve a ejecutarlo. Para salir del modo residente, usa el icono de la bandeja.
   - Manifiestos preparados para **Winget** (`packaging/winget/`) y **Scoop** (`packaging/scoop/navaja.json`).

### Qué funciona 100 % sin dependencias externas (solo Windows 10/11)

| Función | Navaja-Rust v1.1 |
|---|---|
| Explorador Win32 `FindFirstFileExW`, pestañas, búsqueda paralela con filtros, `Ctrl+P`, `F1`, `F2` lote atómico, `Ctrl+Z`, arrastre `DoDragDrop`, iconos reales `.exe`/`.lnk` | 100 % nativo |
| Visor de fotos nivel Zeiger (EXIF, zoom 128×/rejilla, cuentagotas `#RRGGBB`, rotación `R`, volteo, **recorte** y «Guardar copia», vecinos sin descargar OneDrive `CLOUD_ONLY`, Papelera) | 100 % nativo |
| Reproductor de audio estilo Untitled (MP3/WAV/M4A/AAC/FLAC/OGG, vinilo, forma de onda real, cola de carpeta, pausa mutua) | 100 % nativo |
| Reproductor de vídeo H.264 + controles + *seek* + fotograma a fotograma | 100 % nativo (MF + WV2) |
| Lector y editor de PDF (renderizado de páginas, tema claro/oscuro, zoom, búsqueda `Ctrl+F`, **copiar texto**, **firma visual**, unir/extraer/rotar) | 100 % nativo (`hayro` + `lopdf`) |
| Conversión y edición de imágenes en lote paralelo (9 formatos + lectura **HEIC/HEIF/AVIF** vía Windows WIC) | 100 % nativo SIMD + WIC |
| Conversión de datos y documentos (`CSV ⇄ JSON ⇄ TSV ⇄ Markdown ⇄ HTML ⇄ XLSX/ODS`) y `ZIP` (anti *zip-slip*) | 100 % nativo (`navaja-convert`) |
| Interfaz bilingüe **Español / English** e integración con Windows desde Ajustes/Sistema | 100 % nativo |
| CLI para agentes de IA (`mapa`, `duplicados`, `ls` paginado, `buscar` con filtros, `renombrar-lote --simular`, `mover`, `papelera`, `pdf texto/firmar`, `--stdin`, alias EN, `--json`) | 100 % nativo |
| *Opcional (solo si está en `PATH`):* HEVC sin extensión de Microsoft Store, compresión de vídeo (`encoger` MP4/WebM/GIF) y conversión/extracción de **audio** (`mp3/m4a/wav/flac/ogg/opus`) | Usa `ffmpeg` (NVENC/QSV/AMF/CPU) si está presente |

## Novedades en v1.1.0 (compatibilidad cotidiana, edición mínima, CLI 10/10 para agentes y cero fricción)

- **Compatibilidad esencial:** lectura **HEIC/HEIF/AVIF** en Windows vía WIC nativo (sin DLLs externas) con vista previa cacheada en el visor; lectura/escritura pura en Rust de **`.xlsx` / `.xls` / `.ods`** (`calamine` + `rust_xlsxwriter`); y conversión/extracción de **audio** (`mp3`, `m4a`, `wav`, `flac`, `ogg`, `opus`) en CLI y Convertir.
- **Edición cotidiana mínima:** girar (90°/180°/270°), voltear y recortar fotos desde CLI o visor («Guardar copia»); **firma visual** en PDF (dibujada o desde PNG, respetando `/CropBox` y `/Rotate`) y copia/extracción de texto en el lector PDF.
- **CLI 10/10 para agentes:** protección OneDrive `CLOUD_ONLY` en `expand()`, `--stdin` para listas largas, `renombrar-lote` (`batch-rename --dry-run`), `pdf texto` (`--max-chars`), `pdf firmar`, paginación en `ls`, filtros (`--ext`, `--min-kb`, `--max-kb`, `--dias`, `--solo-local`) en `buscar`, alias en inglés en todos los comandos/flags y errores JSON consistentes (código 2 incluido).
- **Cero fricción e internacionalización:** `scripts/instalar.cmd` + `instalar.ps1` compatible con PowerShell 5.1, manifiestos **Winget** y **Scoop**, integración con Windows desde la vista **Sistema** y cambio de idioma **Español / English** en vivo.

## Novedades en v1.0.0 (entrega portable cero fricción, CI/Release y compilación compacta)

- **Instalador portable sin administrador (`scripts/instalar.ps1`), CI/Release en GitHub Actions (`.github/workflows/ci-release.yml`), licencia MIT (`LICENSE`), `CHANGELOG.md` y `ARCHITECTURE.md` v1.0.**
- **Compilación release compacta (`lto = "fat"`, `codegen-units = 1`, `strip = true`)** verificada con pruebas pesadas (PDF 100 páginas, CSV 50.000 filas, ZIP 100 archivos + protección *anti zip-slip*), suite completa de regresiones y benchmarks A/B y B/A.

## Novedades en v0.9 (Explorador nivel File Pilot, `DoDragDrop`, iconos reales del Shell y ventanas flotantes)

- **Integración nativa Win32 Shell y DWM (`crates/navaja-desktop/src/win_shell.rs`, cero dependencias externas):**
  - **Iconos reales del Shell (`IShellItemImageFactory`):** extrae iconos nativos de `.exe`, `.lnk`, `.msi`, `.url` e `.ico` a PNG en memoria (`32×32`) servidos en `/shell-icon/<token>?path=...` con caché LRU (256 entradas) y bloqueo previo para OneDrive `CLOUD_ONLY`.
  - **Arrastre nativo hacia fuera (`DoDragDrop`):** usa `SHCreateShellItemArrayFromIDLists` + `BindToHandler(BHID_DataObject)` + `IDropSource` COM en el hilo STA para arrastrar archivos desde Navaja hacia Explorer, navegador o cualquier app de Windows (evitando re-soltarse encima con `dropped_by_us`).
  - **Ventana fijada siempre delante (`P`):** `SetWindowPos` (`HWND_TOPMOST` / `HWND_NOTOPMOST`) sobre el mismo `HWND` sin recrear la ventana.
  - **Barra de título Windows 11 (`DWMWA_CAPTION_COLOR`):** sincroniza el color real de la barra de título con los 4 temas monocromos (`Negro`, `Grafito`, `Claro`, `Crema`).
- **Explorador productivo nivel File Pilot (`crates/navaja-fs/src/explorer.rs` + `ui/`):**
  - **Renombrado en lote (`F2`):** tokens `{nombre}`, `{ext}`, `{n}`, `{n:02}`..`{n:04}`, `{n+K}`, `{carpeta}`, vista previa con validación de nombres reservados de Windows (`CON`, etc.) y renombrado **atómico en dos fases** (permite intercambios circulares con reversión ante fallo).
  - **Deshacer seguro (`Ctrl+Z`):** pila de hasta 50 acciones (`Rename`, `Move`, `CreateDir`) verificando no sobrescribir archivos ajenos ni borrar carpetas no vacías.
  - **Duplicar (`Ctrl+D`), selección por recuadro (*rubber band*), paleta «Ir a carpeta» (`Ctrl+P`), hoja de atajos (`F1`), reabrir pestaña cerrada (`Ctrl+Mayús+T`), separadores por fecha (`Hoy`, `Ayer`, `Esta semana`, `Este mes`, `Anterior`), conmutadores «Carpetas primero» e «Iconos en color» y barra superior fija de 34 px con «Fijar (`P`)», «Mostrar en la carpeta» y «Volver a Navaja».**

## Novedades en v0.8 (lector de PDF 100 % Rust puro con `hayro`, motor de datos/documentos/ZIP y Convertir completo)

- **Lector de PDF integrado sin dependencias externas (`crates/navaja-pdf` con `hayro 0.10` + `lopdf` + caché HTTP LRU en `navaja-media`):**
  - Renderizado real de páginas PDF 100 % en Rust puro (cero `pdfium.dll`, cero C/C++ externo), servido en `/pdf-page/...` con caché LRU de 48 páginas y protección estricta OneDrive `CLOUD_ONLY`.
  - Interfaz en `#view-viewer` (barra fija de 34 px): tema papel claro por defecto con atajo `T` para modo oscuro invertido, navegación (`←`/`→`, `RePág`/`AvPág`, ir a página), zoom hacia el cursor con re-renderizado nítido, barra lateral de miniaturas plegable a la **derecha**, búsqueda de texto (`Ctrl+F`), exportar página a PNG y «Editar páginas…».
- **Motor puro de datos, documentos y archivos ZIP (`crates/navaja-convert`, cero Python/Pandas/Pandoc/7-Zip):**
  - **Datos tabulares (`CSV ⇄ JSON ⇄ TSV ⇄ Markdown ⇄ HTML`):** parser RFC-4180 con autodetección de delimitador (`,`, `;`, `\t`), UTF-8 BOM y orden de columnas preservado.
  - **Documentos:** `Markdown → HTML` monocromo estilizado y `HTML → Markdown / texto plano`.
  - **ZIP (`zip` + `zlib-rs` puro):** compresión recursiva saltando `CLOUD_ONLY` y extracción con protección estricta contra *zip-slip* y `unique_path`.
  - Nuevas subórdenes CLI: `navaja datos`, `navaja doc`, `navaja zip crear` y `navaja zip extraer`, además de `--formato webm` (`libvpx-vp9` + `libopus`) en `navaja encoger`.
- **Vista Convertir unificada:** imágenes SIMD, vídeo (`mp4`/`webm`/`gif` con presets de MB, ahorro real y `CF_HDROP`), datos, documentos y ZIP, indicando claramente que todo salvo la transcodificación `ffmpeg` funciona al 100 % sin dependencias externas.

## Novedades en v0.7 (visor Zeiger 128×, reproductor de audio nativo Untitled y vídeo avanzado)

- **Visor de fotos nivel Zeiger (`#view-viewer` + `list_media_siblings`):**
  - Zoom fluido hacia el cursor hasta **128×** (`rueda`, `+`, `-`, `0`, `1`), renderizado `image-rendering: pixelated` y rejilla de píxeles alineada en `<canvas>` a partir de 12×.
  - Arrastrar para desplazar (*pan*), **cuentagotas (`C`)** con lectura de píxel real y copia de `#RRGGBB`, rotación de vista (`R`, 0/90/180/270°), modo foco (`F`), envío reversible a Papelera (`Supr` avanzando al siguiente archivo) y precarga silenciosa de ±4 vecinos de la carpeta (en orden natural y saltando `CLOUD_ONLY` sin descargar de OneDrive).
- **Reproductor de audio nativo estilo Untitled (cero dependencias externas):**
  - Disco vinilo giratorio acoplado a `audio.currentTime` (sombra fija) con brazo/aguja animado, forma de onda real decodificada con `AudioContext.decodeAudioData` (acotada a ≤ 25 MB con fallback determinista) arrastrable como una cinta bajo cabezal fijo, cola automática de la carpeta (`←`/`→` y panel `L`), velocidad (`0,5×`–`2×`), repetir/aleatorio, `navigator.mediaSession` y pausa mutua con vídeo.
- **Reproductor de vídeo mejorado + salto rápido HEVC:**
  - Arrastre horizontal para *scrubbing*, mantener pulsado para `2×` temporal, rueda `±5 s`, avance fotograma a fotograma (`,` / `.`) usando el `fps` real de `PlaybackAnalysis`, velocidad, repetir y cola de carpeta (`L`).
  - En `startup.rs`, detección temprana de `MFVideoFormat_HEVC` sin decodificador para saltar al instante al fallback `ffmpeg` BMP sin iterar `ReadSample`.

## Novedades en v0.6 (Media Foundation nativo, `DWMWA_CLOAK`, relevo sin parpadeo y endurecimiento Win32/COM)

- **Arranque en frío por debajo de 300 ms (`DWMWA_CLOAK` + pintado síncrono + mutex con nombre):**
  - El panel Win32 (`startup.rs`) aplica `DWMWA_CLOAK` antes del primer `ShowWindow`/`RedrawWindow` y pinta la foto EXIF o el fotograma 0 de vídeo directamente en el **primer fotograma desvelado** si ya terminó de decodificarse durante `WindowBuilder`, evitando la cola `PostMessageW` durante `add_child`.
  - Mutex con nombre (`Local\NavajaRustResident-<puerto>`) y token aleatorio por usuario en `instance.rs`: elimina la espera de 15–30 ms de `TcpStream::connect_timeout` cuando no hay instancia residente y autentica la entrega IPC; `args_os()` evita pánicos con argumentos UTF-16 no válidos.
  - Entrada disponible en frío: **284,9 ms** (pico **310,6 ms**; desde lanzador `ShellExecuteExW`: **330,3 ms**, pico **341,5 ms**, **3,0×** frente a 996 ms en Python).
  - JPEG 1200×800 visible en frío: **319,8 ms** (mín. **300,9** / pico **347,0 ms**, **3,1×** frente a 980 ms en Python).
- **Vídeo nativo en frío vía Windows Media Foundation (`IMFSourceReader` + `MF_LOW_LATENCY`, cero DLL externas):**
  - Decodifica el fotograma 0 de H.264 en proceso sin lanzar `ffmpeg.exe`, releyendo `GetCurrentMediaType` ante `CURRENTMEDIATYPECHANGED` (evita imagen torcida en anchos no múltiplos de 16 como 854×480), rotando según `MF_MT_VIDEO_ROTATION` (vídeos de móvil 90°/180°/270°) y cayendo automáticamente a `ffmpeg` BMP para HEVC/MKV/WebM.
  - En `app.js`, el panel nativo espera a `requestVideoFrameCallback` (con tope de 2,5 s) antes de `finish_startup`, eliminando el hueco negro entre el fotograma 0 y `<video>`.
  - **H.264 720p en frío:** **330,7 ms** (mín. **321,6** / pico **370,5 ms** — **6,5×** más rápido que v0.5 y **8,3×** frente a 2.750 ms en Python).
  - **HEVC `.mov` en frío:** **464,3 ms** (mín. **389,8** / pico **468,4 ms**).
- **Seguridad OneDrive en rutas largas (`crates/navaja-fs/src/lib.rs`):** `is_cloud_only_win` normaliza rutas con prefijo `\\?\` / `\\?\UNC\` y falla cerrado ante errores inesperados de atributos.

## Novedades en v0.5 (arranque nativo Win32 < 400 ms + Inicio rápido)

- **Panel nativo Win32 sobre el mismo `HWND` (`crates/navaja-desktop/src/startup.rs`):** crea la ventana principal al instante con `tauri::window::WindowBuilder`, pinta la barra fija de **34 px lógicos**, acepta `WM_DROPFILES` + escritura/búsqueda temprana (`Ctrl+Mayús+F` conservando texto y posición del cursor) o pinta la foto decodificada con **EXIF** (`StretchDIBits`, nunca si `is_cloud_only`) **antes de que termine `CoreWebView2`**, y al montar WebView2 realiza el relevo en el **mismo `HWND`** sin parpadeo ni pérdida de entrada.
  - Entrada disponible en frío: **348,7 ms** (pico 426,4 ms; desde lanzador `ShellExecuteExW`: **397,4 ms**, pico 445,4 ms) frente a **1.682,2 ms** en v0.4 y **996 ms** en Python.
  - JPEG 1200×800 visible en frío: **543,3 ms** (mín. 459,9 / pico 597,6 ms) frente a **1.678,0 ms** en v0.4 y **980 ms** en Python.
- **Inicio rápido / instancia residente (`crates/navaja-desktop/src/instance.rs`):** `--precargar` mantiene una instancia en bandeja (puerto loopback dedicado `47629` o `--puerto-instancia` / `NAVAJA_IPC_PORT`, nunca choca con `:47613` de Navaja Python) con bandeja nativa (`TrayIconBuilder`), entrega autenticada con banner + `AllowSetForegroundWindow` y vuelta desde bandeja en **66,2 ms** (foto nueva 1200×800 en **112,5 ms**, pico 170,2 ms, mismo `HWND`).

## Novedades en v0.4 (arranque gráfico, estabilidad visual, visor y regresiones)

- **Arranque gráfico optimizado en `navaja-desktop.exe` (Tauri v2):** único WebView2 en paralelo con `MediaServer` en segundo plano (`OnceLock`), comando `fast_boot_info` (<1 ms sin subprocesos) y carga perezosa real de lugares/unidades, detección GPU/`ffmpeg`/`nvenc`, miniaturas y catálogo; el montaje completo baja de **2.008,5 ms (pico 2.230,3 ms)** en v0.3 a **1.560,2 ms (pico 1.672,6 ms)** (y frente a 2.640 ms en Python).
- **Estabilidad visual, EXIF y seguridad OneDrive:**
  - Barra superior fija de **34 px lógicos** reservada desde el primer fotograma (cero salto al activar herramientas ni al 150 % DPI).
  - Mismo `HWND` al cambiar de vista, entrar/salir de pantalla completa (`F11`) y ocultar/restaurar desde bandeja (`NAVAJA_TRAY=1`), más segundo visor independiente (`open_viewer_window`).
  - Orientación **EXIF** respetada en `navaja-image::probe`/conversión y en el visor (`image-orientation: from-image`).
  - Protección estricta `is_cloud_only` (`GetFileAttributesW`: `0x1000 | 0x40000 | 0x400000`): nunca descarga archivos de OneDrive solo en la nube para vistas previas, hash, PDF ni escaneos.
- **Visor abierto y vídeo sin latencia percibida (`crates/navaja-media` + `#view-viewer`):**
  - Entrega de ruta y descriptor versionado `(ruta, tamaño, mtime_ms)` en la primera respuesta con reutilización e invalidación automática al sobrescribir en disco.
  - `ffprobe` solapado con precarga nativa en H.264/VP9/AV1, verificación real de fotograma no en blanco (`requestVideoFrameCallback` + canvas 4×4) y audio, y ruta explícita `/tx/` de transcodificación fragmentada MP4 para **HEVC** (H.264 720p en **2.086,2 ms**, pico **2.326,8 ms**; HEVC `/tx/` en **2.191,2 ms**, pico **2.212,2 ms**).
- **Suite automatizada de regresiones (`scripts/test_v04_regressions.py`) y banco de 4 hitos (`scripts/bench_v04_startup.py`):** arrastre temprano con `ñ` y tildes (`Dársena — ñ.txt`), búsqueda durante carga (`Ctrl+Mayús+F` → «Lápiz azul» conservando foco), cierre limpio en el primer pintado (`exit=0`) y ciclo completo de ventanas (segundo visor, pantalla completa, bandeja y barra de 34 px).

## Novedades en v0.3 + Agent CLI

- **Motor de imagen SIMD (`crates/navaja-image`):** ruta directa `zune-png` + `jpeg-encoder` (`simd`) + `fast_image_resize` (`Lanczos3`), bajando 24 PNG (1600×1200) → JPG de **304 ms → 113,6 ms** (**5,1×** frente a Python Pillow).
- **Motor PDF puro en Rust (`crates/navaja-pdf`, `lopdf`):** `pdf info`, `pdf unir`, `pdf extraer` y `pdf rotar` (90/180/270°) con soporte completo de rangos `parse_pages`.
- **Explorador Win32 en un pase (`crates/navaja-fs`):** `FindFirstFileExW` (`FindExInfoBasic` + `FIND_FIRST_EX_LARGE_FETCH`), orden natural ASCII sin asignaciones, Papelera reversible (`SHFileOperationW`), renombrado seguro, nueva carpeta, unidades y lugares rápidos.
- **Toolkit CLI para agentes de IA (`navaja.exe --json` + `skills/navaja/SKILL.md`):**
  - `mapa <carpeta>`: radiografía en **29,4 ms** para 10.000 archivos (familias, top pesados, carpetas y contador de archivos OneDrive solo en la nube sin descargarlos).
  - `duplicados <carpeta>`: detector exacto en 3 fases (tamaño → prefijo 4 KB → SHA-256 paralelo) saltando archivos `CLOUD_ONLY`.
  - `mover`, `renombrar` y `papelera`: todos admiten `--simular` (*dry-run*) antes de tocar disco y `unique_path` contra colisiones.
- **App de escritorio v0.3 (`crates/navaja-desktop`, Tauri v2):** 4 vistas (**Archivos**, **Convertir**, **PDF**, **Sistema**), 4 temas oficiales de `DESIGN.md` (**Negro**, **Grafito**, **Claro**, **Crema**), explorador virtualizado con pestañas, migas de pan y Quick Look (`Espacio` sobre `navaja-media`).

## Compilación y pruebas

```powershell
cargo test --workspace --lib --bins --tests
cargo build --release --workspace
```

Para probar la interfaz en Windows, instala `playwright`, `websockets` y `Pillow` en Python. `python scripts/test_ui_diario.py` usa Edge sin ventana con respuestas simuladas. El mismo entorno permite comprobar las vistas fijadas con `python scripts/test_ui_candado.py`. `python scripts/test_escritorio_diario.py` prueba el ejecutable compilado en un perfil temporal, incluido deshacer entre ventanas y reiniciar la aplicación. `python scripts/test_v04_regressions.py --rust-only` comprueba además el arranque, la bandeja y los visores con FFmpeg disponible.

**Referencia histórica de v1.0.0** · **59/59 pruebas en verde** (0 fallos), `--smoke` de escritorio en verde (`"ok": true`, v1.0.0, `navaja.exe` **7,79 MiB** y `navaja-desktop.exe` **19,10 MiB** con `lto = "fat"`), **suite completa de regresiones gráficas v1.0 en verde** (`scripts/test_v04_regressions.py`) y **pruebas pesadas v1.0 en verde** (PDF 100 páginas extraer en **41,0 ms**, CSV 50.000 filas → JSON en **109,9 ms**, ZIP 100 archivos roundtrip + rechazo *zip-slip*).

## Uso de la CLI (`navaja.exe`)

```powershell
# Inspección rápida para humanos o agentes (sin descargar archivos OneDrive solo nube)
.\target\release\navaja.exe --json mapa "$env:USERPROFILE\Downloads" --top 15
.\target\release\navaja.exe --json duplicados "$env:USERPROFILE\Downloads" --min-kb 10
.\target\release\navaja.exe --json ls "$env:USERPROFILE\Downloads" --orden fecha
.\target\release\navaja.exe --json buscar "C:\Proyectos" "*factura*"

# Organización segura con simulación previa (--simular) y Papelera de Windows
.\target\release\navaja.exe --json mover "a.pdf" "b.pdf" -d "C:\Archivo" --simular
.\target\release\navaja.exe --json renombrar "borrador.pdf" "final.pdf" --simular
.\target\release\navaja.exe --json papelera "viejo.zip" --simular

# Un objeto por línea. Las claves nuevas se añaden como columnas.
.\target\release\navaja.exe datos "medidas.jsonl" -a xlsx

# Conversión multimedia y PDF nativos
.\target\release\navaja.exe convertir "C:\Fotos\*.png" -a jpg -o C:\Salida --calidad 85
.\target\release\navaja.exe encoger clip.mp4 --preset discord --copiar
.\target\release\navaja.exe pdf info informe.pdf
.\target\release\navaja.exe pdf unir a.pdf b.pdf -o completo.pdf
.\target\release\navaja.exe pdf extraer completo.pdf --paginas "1-3, 5, 8-" -o resumen.pdf
.\target\release\navaja.exe pdf rotar escaneo.pdf --grados 90 --paginas "impares" -o derecho.pdf
```

Presets incluidos en `navaja encoger` (MB decimales, `1 MB = 1 000 000 B`):
`discord` (20 MB) · `nitro` (50 MB) · `whatsapp` (64 MB) · `whatsapp-ligero` (16 MB) · `messenger` (25 MB) · `correo` (18 MB), o límite personalizado con `--mb`.

## App de escritorio (`navaja-desktop.exe`)

```powershell
# Iniciar interfaz nativa (Tauri v2 + WebView2, estética monocroma DESIGN.md)
.\target\release\navaja-desktop.exe

# Verificación rápida sin abrir ventana (assets embebidos + 19 comandos IPC + diagnóstico)
.\target\release\navaja-desktop.exe --smoke | Out-String
```

## Benchmarks medidos v1.0 (Windows 11, CPU en reposo, perfiles independientes, alternancia A/B y B/A)

Separando los **4 hitos gráficos reales** (mediana y pico máximo) del arranque CLI, con ambos binarios v1.0.0 completos (`hayro` PDF, `navaja-convert`, Zeiger, audio nativo, Explorador File Pilot, Shell Win32):

| Escenario (perfil reutilizado, A/B y B/A) | Navaja-Rust v1.0 (`19,10 MiB`) | Navaja-Blood v1.0 (`4,09 MiB`) | Navaja Python (ref.) |
|---|---:|---:|---:|
| Proceso creado (`proceso`) | **22,6 ms** (pico 23,2) | **23,6 ms** (pico 25,9) | — |
| Ventana principal · entrada disponible | **301,6 ms** (pico 316,0) | 576,9 ms (pico 598,7) | 996 ms (lanzador, 862–1.112) |
| Ventana principal · desde lanzador (`ShellExecuteExW`) | **326,9 ms** (pico 337,2) | 607,3 ms (pico 616,0) | 996 ms (862–1.112) |
| Ventana principal · todo montado | 1.667,6 ms (pico 1.690,1) | **605,3 ms** (pico 628,2) | 2.640 ms |
| JPEG 1200×800 · foto visible en frío | **338,9 ms** (pico 355,6) | 617,4 ms (pico 737,7; todo 626,6) | 980 ms (visor 2.440 ms) |
| JPEG 1200×800 · Inicio rápido (`--precargar`, mismo `HWND`) | 121,8 ms (pico 168,1; ventana 63,2) | **96,8 ms** (pico 111,4; entrega 42,5) | 42,5 ms (ventana 198–252 ms) |
| Vídeo H.264 720p · primer fotograma real en frío (cero `ffmpeg`) | **345,4 ms** (pico 356,2; relevo 2.131,5) | **638,8 ms** (NV12+WASAPI vivo, pico 691,9) | 2.750 ms (pico 25 s) |
| Vídeo HEVC `.mov` · primer fotograma real en frío | **450,2 ms** (pico 491,2; relevo 2.279,6) | **644,2 ms** (vivo, pico 667,1) | 2.500–2.900 ms |
| Agente `mapa` 10.000 archivos (`--json`, 20×500) | 43,0 ms (mín. 40,0) | **39,1 ms** (mín. 37,6 / pico 45,7) | 284,7 ms |
| Pruebas pesadas v1.0 (PDF 100 pág. extraer / CSV 50k→JSON) | 41,0 ms / 109,9 ms | **27,4 ms** / **63,5 ms** | — |

## Benchmarks medidos v0.3 (CLI y motores, Windows 11, 16 hilos, mediana)

| Prueba | Navaja-Rust v0.3 | Navaja-Blood v0.3 | Navaja Python 3.13 | Mejora Rust vs Python |
|---|---:|---:|---:|---:|
| Arranque frío CLI (`formatos`) | 21,8 ms | **17,0 ms** | 174,7 ms | **8,0×** |
| Listar 10.000 archivos (`ls`) | **40,3 ms** | 42,5 ms | 184,1 ms | **4,6×** |
| Búsqueda recursiva 10.000 archivos (`*aguja*`) | **29,3 ms** | 35,9 ms | 214,7 ms | **7,3×** |
| Convertir 24 PNG (1600×1200) → JPG q=85 | **113,6 ms** | 139,1 ms | 577,0 ms | **5,1×** |
| Agente `mapa` 10.000 archivos (`--json`) | **29,4 ms** | 192,6 ms | 284,7 ms | **9,7×** |
| Agente `duplicados` 600 archivos (30 grupos) | **42,4 ms** | 55,5 ms | 159,8 ms | **3,8×** |
| PDF unir (20 × 2 pág = 40 pág) | 29,8 ms | **24,2 ms** | 1.776,6 ms | **59,7×** |
| PDF extraer (`1-10, 20-30`) | 29,5 ms | **25,6 ms** | 1.392,4 ms | **47,2×** |

## Estructura del workspace

- [`crates/navaja-core`](crates/navaja-core/src/lib.rs): familias de archivo (`KINDS`), detección de visor, `parse_pages`, `human_size` y reserva atómica `unique_path`.
- [`crates/navaja-fs`](crates/navaja-fs/src/lib.rs), [`agent.rs`](crates/navaja-fs/src/agent.rs) y [`explorer.rs`](crates/navaja-fs/src/explorer.rs): listado Win32 `FindFirstFileExW` en un pase (+ OneDrive `F_CLOUD`), orden natural, búsqueda recursiva `rayon`, Papelera `SHFileOperationW`, `batch_rename` atómico en dos fases, `UndoStack`, duplicado seguro, `map_folder`, `find_duplicates` 3 fases y organización con `--simular`.
- [`crates/navaja-image`](crates/navaja-image/src/lib.rs): ruta SIMD `zune-png` + `jpeg-encoder` + `fast_image_resize` (`Lanczos3`), orientación EXIF, conversión paralela (9 formatos), aplanado alfa y miniaturas.
- [`crates/navaja-pdf`](crates/navaja-pdf/src/lib.rs): lector (`hayro` 100 % Rust puro + extracción/búsqueda de texto) y editor (`pdf_info`, `pdf_merge`, `pdf_extract`, `pdf_rotate` con `lopdf`).
- [`crates/navaja-convert`](crates/navaja-convert/src/lib.rs): motor puro Rust para `CSV ⇄ JSON ⇄ TSV ⇄ Markdown ⇄ HTML`, `Markdown ⇄ HTML` y `ZIP` (`zip` + `zlib-rs`, anti *zip-slip*).
- [`crates/navaja-media`](crates/navaja-media/src/lib.rs): servidor HTTP/1.1 local `127.0.0.1` con token, `Range: bytes=...` (`206`), caché LRU `/pdf-page/...`, iconos Shell `/shell-icon/...` y `/tx/` para HEVC.
- [`crates/navaja-video`](crates/navaja-video/src/lib.rs): planificador `plan_limit`, presets 2026, escalera de resolución, 60→30 fps, HDR→SDR, `mp4`/`webm`/`gif`, NVENC/QSV/AMF y portapapeles `CF_HDROP`.
- [`crates/navaja-cli`](crates/navaja-cli/src/main.rs): binario `navaja.exe` con salida legible y `--json`.
- [`crates/navaja-desktop`](crates/navaja-desktop/src/main.rs): binario `navaja-desktop.exe` (Tauri v2 + `startup.rs` Media Foundation + `instance.rs` + `win_shell.rs`), 4 vistas, 4 temas DWM Windows 11 y `--smoke`.
- [`scripts/instalar.ps1`](scripts/instalar.ps1): instalador portable sin permisos de administrador (`-Escritorio`, `-MenuContextual`, `-InicioRapido`, `-SoloCarpeta`, `-Desinstalar`).
- [`skills/navaja/SKILL.md`](skills/navaja/SKILL.md): skill lista para instalar en agentes de IA (Claude Code, Codex, Antigravity).
