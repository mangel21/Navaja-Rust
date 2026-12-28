# Navaja-Rust

Reescritura nativa en **Rust** (`x86_64-pc-windows-msvc`) de **Navaja**: explorador Win32 ultrarrápido, motor de imagen SIMD, motor PDF nativo, motor de vídeo con GPU/presets y portapapeles `CF_HDROP`, **CLI orientada a agentes de IA** (`--json`, `--simular`, seguridad OneDrive `F_CLOUD`) y aplicación de escritorio **Tauri v2** (compilación pura con Cargo sin Node ni npm).

Consulta [ARCHITECTURE.md](ARCHITECTURE.md) para el diseño completo y [`skills/navaja/SKILL.md`](skills/navaja/SKILL.md) para la skill lista para agentes.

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

**35/35 pruebas en verde** (0 fallos) y `--smoke` de escritorio en verde (`"ok": true`). Binarios release (`lto = "fat"`, `codegen-units = 1`, `opt-level = 3`, `strip = true`, `panic = "abort"`):

| Binario | Tamaño exacto | Tamaño | Contenido |
|---|---:|---:|---|
| `target\release\navaja.exe` | 7.499.264 B | **7,15 MiB** (7,50 MB) | CLI nativa (`formatos`, `info`, `convertir`, `encoger`, `pdf`, `ls`, `buscar`, `mapa`, `duplicados`, `mover`, `renombrar`, `papelera`, `hash`, `paginas`) |
| `target\release\navaja-desktop.exe` | 11.892.224 B | **11,34 MiB** (11,89 MB) | App de escritorio Tauri v2 (WebView2) con UI monocroma embebida, 4 temas, Quick Look y todos los motores Rust |

## Uso de la CLI (`navaja.exe`)

```powershell
# Inspección rápida para humanos o agentes (sin descargar archivos OneDrive solo nube)
.\target\release\navaja.exe --json mapa "C:\Users\migue\Downloads" --top 15
.\target\release\navaja.exe --json duplicados "C:\Users\migue\Downloads" --min-kb 10
.\target\release\navaja.exe --json ls "C:\Users\migue\Downloads" --orden fecha
.\target\release\navaja.exe --json buscar "C:\Proyectos" "*factura*"

# Organización segura con simulación previa (--simular) y Papelera de Windows
.\target\release\navaja.exe --json mover "a.pdf" "b.pdf" -d "C:\Archivo" --simular
.\target\release\navaja.exe --json renombrar "borrador.pdf" "final.pdf" --simular
.\target\release\navaja.exe --json papelera "viejo.zip" --simular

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

## Benchmarks medidos v0.3 (Windows 11, 16 hilos, mediana)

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
- [`crates/navaja-fs`](crates/navaja-fs/src/lib.rs) y [`agent.rs`](crates/navaja-fs/src/agent.rs): listado Win32 `FindFirstFileExW` en un pase (+ OneDrive `F_CLOUD`), orden natural, búsqueda recursiva `rayon`, Papelera `SHFileOperationW`, `map_folder`, `find_duplicates` 3 fases y organización con `--simular`.
- [`crates/navaja-image`](crates/navaja-image/src/lib.rs): ruta SIMD `zune-png` + `jpeg-encoder` + `fast_image_resize` (`Lanczos3`), conversión paralela (9 formatos), aplanado alfa y miniaturas.
- [`crates/navaja-pdf`](crates/navaja-pdf/src/lib.rs): `pdf_info`, `pdf_merge`, `pdf_extract` y `pdf_rotate` en Rust puro (`lopdf`).
- [`crates/navaja-media`](crates/navaja-media/src/lib.rs): servidor HTTP/1.1 local `127.0.0.1` con token y `Range: bytes=...` (`206 Partial Content`) + `ffprobe` sin consola.
- [`crates/navaja-video`](crates/navaja-video/src/lib.rs): planificador `plan_limit`, presets 2026, escalera de resolución, 60→30 fps, HDR→SDR, remux rápido, NVENC/QSV/AMF, GIF 2 pasadas y portapapeles `CF_HDROP`.
- [`crates/navaja-cli`](crates/navaja-cli/src/main.rs): binario `navaja.exe` con salida legible y `--json`.
- [`crates/navaja-desktop`](crates/navaja-desktop/src/main.rs): binario `navaja-desktop.exe` (Tauri v2), 19 comandos IPC, 4 vistas, 4 temas y `--smoke`.
- [`skills/navaja/SKILL.md`](skills/navaja/SKILL.md): skill lista para instalar en agentes de IA (Claude Code, Codex, Antigravity).
