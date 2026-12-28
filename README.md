# Navaja-Rust

Reescritura nativa en **Rust** (`x86_64-pc-windows-msvc`) del núcleo, explorador, motor de imagen, motor de vídeo con límite estricto y portapapeles `CF_HDROP`, servidor multimedia local, CLI y aplicación de escritorio (**Tauri v2 / WebView2**, compilación pura con Cargo sin Node ni npm) de **Navaja**.

Consulta [ARCHITECTURE.md](ARCHITECTURE.md) para el diseño completo y la hoja de ruta.

## Compilación y pruebas

```powershell
cargo test --workspace
cargo build --release --workspace
```

Los ejecutables optimizados (`lto = "fat"`, `codegen-units = 1`, `opt-level = 3`, `strip = true`) se generan en `target\release\` sin Python, sin `.venv` y sin Node/npm:

| Binario | Tamaño exacto | Tamaño | Contenido |
|---|---:|---:|---|
| `target\release\navaja.exe` | 3.734.528 B | **3,56 MiB** (3,73 MB) | CLI nativa (`formatos`, `info`, `convertir`, `encoger`, `ls`, `buscar`, `hash`, `paginas`) |
| `target\release\navaja-desktop.exe` | 12.230.656 B | **11,66 MiB** (12,23 MB) | App de escritorio Tauri v2 (WebView2) con UI monocroma embebida, tipografías Barlow / JetBrains Mono y todos los motores Rust |

## Uso de la CLI (`navaja.exe`)

```powershell
.\target\release\navaja.exe formatos
.\target\release\navaja.exe formatos image --json
.\target\release\navaja.exe info foto.png
.\target\release\navaja.exe convertir "C:\Fotos\*.png" -a jpg -o C:\Salida --calidad 85
.\target\release\navaja.exe encoger clip.mp4 --preset discord --copiar
.\target\release\navaja.exe encoger clip.mp4 --mb 10 --formato mp4 --mantener-fps -o C:\Salida
.\target\release\navaja.exe encoger clip.mp4 --mb 8 --formato gif --json
.\target\release\navaja.exe ls "C:\Users\migue\Downloads" --orden fecha --json
.\target\release\navaja.exe buscar "C:\Proyectos" "*factura*" --json
.\target\release\navaja.exe hash archivo.zip --json
.\target\release\navaja.exe paginas "1-3, 5, 8-" 12 --json
```

Presets incluidos en `navaja encoger` (MB decimales, `1 MB = 1 000 000 B`):
`discord` (20 MB) · `nitro` (50 MB) · `whatsapp` (64 MB) · `whatsapp-ligero` (16 MB) · `messenger` (25 MB) · `correo` (18 MB), o límite personalizado con `--mb`.

## App de escritorio (`navaja-desktop.exe`)

```powershell
# Iniciar interfaz nativa (Tauri v2 + WebView2, estética monocroma DESIGN.md)
.\target\release\navaja-desktop.exe

# Verificación rápida sin abrir ventana (assets embebidos + comandos IPC + diagnóstico)
.\target\release\navaja-desktop.exe --smoke | Out-String
```

## Benchmarks medidos frente a Navaja (Python 3.13)

Mediana en este equipo Windows 11 (datos sintéticos en `%TEMP%`, misma salida verificada):

| Prueba | Navaja-Rust (`navaja.exe`) | Navaja Python | Mejora |
|---|---:|---:|---:|
| Arranque en frío CLI (`formatos --json`) | **16,9 ms** | 159,6 ms | **9,4×** |
| Listar 10.000 archivos (`ls --json`) | **29,6 ms** | 174,4 ms (30,8 ms en memoria) | **5,9×** |
| Búsqueda recursiva en 10.000 archivos (`*aguja*`) | **25,6 ms** | 62,0 ms (en memoria) | **2,4×** |
| Convertir 24 PNG (1600×1200) → JPG q=85 | **307,0 ms** | 1.036,5 ms | **3,4×** |

## Estructura del workspace

- [`crates/navaja-core`](crates/navaja-core/src/lib.rs): familias de archivo (`KINDS`), detección de visor, `parse_pages`, `human_size` y reserva atómica `unique_path` protegiendo originales.
- [`crates/navaja-fs`](crates/navaja-fs/src/lib.rs): listado Win32 en un pase (`WIN32_FIND_DATA` + OneDrive `CLOUD_ONLY`), orden natural del Explorador, búsqueda recursiva paralela (`rayon`), tamaño de carpetas y SHA-256.
- [`crates/navaja-image`](crates/navaja-image/src/lib.rs): metadatos rápidos, conversión paralela en lote (`jpg`, `png`, `webp`, `bmp`, `gif`, `tiff`, `ico`, `tga`, `qoi`), reescalado `Lanczos3`, aplanado alfa y miniaturas.
- [`crates/navaja-media`](crates/navaja-media/src/lib.rs): servidor HTTP/1.1 local en `127.0.0.1` con token de sesión y soporte `Range: bytes=...` (`206 Partial Content`) + `ffprobe` sin consola (`CREATE_NO_WINDOW`).
- [`crates/navaja-video`](crates/navaja-video/src/lib.rs): planificador puro (`plan_limit`) con presets de destino, presupuesto de audio, escalera de resolución (`360/480/720/1080/original`), regla 60→30 fps («nitidez antes que fluidez»), detección HDR (`smpte2084`/`arib-std-b67`) + SDR BT.709, remux rápido sin recodificar, bucle de 3 intentos, autodetección GPU (`h264_nvenc`/`h264_qsv`/`h264_amf` + fallback `libx264`), GIF 2 pasadas y copia al portapapeles Win32 `CF_HDROP` (`clipboard.rs`).
- [`crates/navaja-cli`](crates/navaja-cli/src/main.rs): binario nativo `navaja.exe` con salida legible y `--json`.
- [`crates/navaja-desktop`](crates/navaja-desktop/src/main.rs): binario nativo Windows `navaja-desktop.exe` con **Tauri v2**, 8 comandos IPC (`list_directory`, `search_directory`, `hash_file`, `probe_files`, `convert_images`, `shrink_videos`, `copy_to_clipboard`, `system_status`), UI monocroma embebida en `ui/` y modo `--smoke`.
