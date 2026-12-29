---
name: navaja
description: Ultra-fast local CLI toolkit for AI agents on Windows to inspect, search, organize, deduplicate, and transform files (images, videos, PDFs, tables, documents, ZIP) in milliseconds with JSON output and OneDrive cloud-only safety.
---

# Navaja CLI for AI Agents

Use `navaja` whenever a task needs to inspect large folders, find files or duplicates, safely organize/trash files on Windows, or convert images, videos, and PDFs without writing ad-hoc Python/PowerShell/FFmpeg scripts.

Always pass `--json` for machine-readable output. Exit code `0` = success, `1` = runtime error, `2` = invalid arguments.

## 1. Inspect & Search (OneDrive-safe, never downloads `CLOUD_ONLY` files)

```powershell
# Low-token folder x-ray: counts/bytes by family, heaviest files/dirs, OneDrive cloud-only count
navaja --json mapa "$env:USERPROFILE\Downloads" --top 15

# Fast directory listing (folders first, Win32 attributes + F_CLOUD flag)
navaja --json ls "$env:USERPROFILE\Downloads" --orden fecha

# Parallel multi-core recursive filename search (* and ? wildcards, skips .git/node_modules)
navaja --json buscar "C:\Proyectos" "*factura*.pdf" --limite 200

# Exact 3-phase duplicate finder (size -> 4 KB hash -> full parallel SHA-256, skips cloud-only)
navaja --json duplicados "$env:USERPROFILE\Downloads" --min-kb 10
```

## 2. Safe, Reversible File Organization (`--simular` dry-run first!)

```powershell
# Always preview moves/renames/trash with --simular before mutating user folders
navaja --json mover "a.pdf" "b.pdf" -d "C:\Archivo" --simular
navaja --json mover "a.pdf" "b.pdf" -d "C:\Archivo"           # collision-safe: auto-numbers (1)

navaja --json renombrar "borrador.pdf" "informe-final.pdf" --simular
navaja --json renombrar "borrador.pdf" "informe-final.pdf"

# Reversible Windows Recycle Bin (SHFileOperationW FOF_ALLOWUNDO — NEVER permanent rm)
navaja --json papelera "viejo.zip" --simular
navaja --json papelera "viejo.zip"
```

## 3. Native Media & Document Transformations

```powershell
# Parallel multi-core image conversion (jpg, png, webp, bmp, gif, tiff, ico, tga, qoi)
navaja --json convertir "C:\Fotos\*.png" -a jpg -o "C:\Salida" --calidad 85 --max-lado 1920

# GPU-accelerated video shrink to strict MB limit (presets: discord, nitro, whatsapp, whatsapp-ligero, messenger, correo; formats: mp4, webm, gif)
navaja --json encoger "clip.mov" --preset whatsapp-ligero --copiar
navaja --json encoger "demo.mp4" --mb 8 --formato webm

# Pure-Rust tabular data, document & ZIP conversions (zero external dependencies, anti zip-slip)
navaja --json datos "notas.csv" -a json -o "notas.json"
navaja --json doc "apuntes.md" -a html -o "apuntes.html"
navaja --json zip crear "carpeta" "notas.csv" -o "copia.zip"
navaja --json zip extraer "copia.zip" -o "destino"

# Pure-native PDF operations (info, merge, extract page ranges, rotate)
navaja --json pdf info "informe.pdf"
navaja --json pdf unir "a.pdf" "b.pdf" -o "completo.pdf"
navaja --json pdf extraer "completo.pdf" --paginas "1-3, 5, 8-" -o "resumen.pdf"
navaja --json pdf rotar "escaneo.pdf" --grados 90 --paginas "impares" -o "derecho.pdf"
```
