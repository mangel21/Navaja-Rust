# Navaja-Rust

Reescritura nativa en **Rust** (`x86_64-pc-windows-msvc`) del núcleo, explorador, motor de imagen, servidor multimedia local y CLI de **Navaja**.

Consulta [ARCHITECTURE.md](ARCHITECTURE.md) para el diseño completo y la hoja de ruta hacia la app de escritorio (Tauri v2 / WebView2 o UI GPU nativa).

## Compilación y pruebas

```powershell
cargo test --workspace
cargo build --release
```

El ejecutable optimizado (`lto = "fat"`, `codegen-units = 1`, `opt-level = 3`, `strip = true`) se genera en `target\release\navaja.exe` (~3,5 MB, sin Python ni `.venv`).

## Uso de la CLI

```powershell
.\target\release\navaja.exe formatos
.\target\release\navaja.exe formatos image --json
.\target\release\navaja.exe info foto.png
.\target\release\navaja.exe convertir "C:\Fotos\*.png" -a jpg -o C:\Salida --calidad 85
.\target\release\navaja.exe ls "C:\Users\migue\Downloads" --orden fecha --json
.\target\release\navaja.exe buscar "C:\Proyectos" "*factura*" --json
.\target\release\navaja.exe hash archivo.zip --json
.\target\release\navaja.exe paginas "1-3, 5, 8-" 12 --json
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
- [`crates/navaja-cli`](crates/navaja-cli/src/main.rs): binario nativo `navaja.exe` con salida legible y `--json`.
