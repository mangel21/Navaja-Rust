---
name: navaja
description: Ultra-fast local CLI toolkit for AI agents on Windows to inspect, search, filter, batch-rename, organize, deduplicate, and transform files (images + HEIC/AVIF + crop/rotate, videos, audio, PDFs + text/sign, tables + XLSX/ODS, documents, ZIP) in milliseconds with JSON output and OneDrive cloud-only safety.
---

# Navaja CLI for AI Agents (v1.1)

Use `navaja` whenever a task needs to inspect large folders, find files or duplicates, safely organize/batch-rename/trash files on Windows, or convert images, videos, audio, tables (including XLSX/ODS) and PDFs without writing ad-hoc Python/PowerShell/FFmpeg scripts.

Always pass `--json` for machine-readable output (including usage errors). Exit code `0` = success, `1` = runtime error, `2` = invalid arguments.
All commands accept both Spanish names and English aliases (`map`, `search`, `dupes`, `trash`, `move`, `rename`, `batch-rename`, `convert`, `shrink`, `data`, `pdf text`, `pdf sign`, `--dry-run`, `--overwrite`, `--limit`, `--stdin`).

## 1. Inspect, Filter & Search (OneDrive-safe, never downloads `CLOUD_ONLY` files)

```powershell
# Low-token folder x-ray: counts/bytes by family, heaviest files/dirs, OneDrive cloud-only count
navaja --json map "$env:USERPROFILE\Downloads" --top 15

# Paginated directory listing (folders first, Win32 attributes + F_CLOUD flag)
navaja --json ls "$env:USERPROFILE\Downloads" --sort date --limit 100 --offset 0 --local-only

# Parallel single-pass Win32 search with rich filters (--ext, --min-kb, --max-kb, --days, --local-only)
navaja --json search "C:\Proyectos" "*factura*" --ext pdf,xlsx --min-kb 5 --days 30 --local-only --limit 200

# Exact 3-phase duplicate finder (size -> 4 KB hash -> full parallel SHA-256, skips cloud-only)
navaja --json dupes "$env:USERPROFILE\Downloads" --min-kb 10
```

## 2. Safe, Reversible File Organization (`--dry-run` / `--simular` first!)

```powershell
# Atomic two-phase batch rename with templates ({nombre}, {ext}, {carpeta}, {n:03}, {n+K})
navaja --json batch-rename "C:\Facturas\*.pdf" --template "factura_{n:03}" --dry-run
navaja --json batch-rename "C:\Facturas\*.pdf" --template "factura_{n:03}"

# Move / rename / reversible Recycle Bin (supports --stdin for long path lists)
navaja --json move "a.pdf" "b.pdf" --dest "C:\Archivo" --dry-run
navaja --json trash "viejo.zip" --dry-run
Get-Content rutas.txt | navaja --json move --stdin --dest "C:\Archivo" --dry-run
```

## 3. Native Media, Data & Document Transformations

```powershell
# Parallel SIMD image conversion + crop/rotate/flip (reads HEIC/HEIF/AVIF via Windows WIC)
navaja --json convert "C:\Fotos\*.heic" --to jpg --output "C:\Salida" --quality 88 --rotate 90 --crop 0,0,1600,1200

# GPU-accelerated video shrink to strict MB limit (presets: discord, nitro, whatsapp, whatsapp-light, messenger, email)
navaja --json shrink "clip.mov" --preset whatsapp-light --copy
navaja --json shrink "demo.mp4" --mb 8 --format webm

# Audio conversion or audio extraction from video (mp3, m4a, wav, flac, ogg, opus; requires ffmpeg)
navaja --json audio "entrevista.mp4" --to mp3 --bitrate 192 --output "C:\Salida"

# JSONL input expects one object per nonempty line. Excel CSV accepts UTF-16 BOM and sep=;.
navaja --json data "medidas.jsonl" --to xlsx
# Read the actual output path from the response. PDF and ZIP number occupied names.

# Pure-Rust tabular data (CSV ⇄ JSON ⇄ TSV ⇄ Markdown ⇄ HTML ⇄ XLSX/ODS), Markdown/HTML & ZIP
navaja --json data "informe.xlsx" --to json --output "informe.json"
navaja --json data "ventas.csv" --to xlsx --output "ventas.xlsx"
navaja --json doc "apuntes.md" --to html --output "apuntes.html"
navaja --json zip create "carpeta" "notas.csv" --output "copia.zip"
navaja --json zip extract "copia.zip" --output "destino"

# Pure-native PDF operations: info, merge, extract, rotate, text (token-bounded), and visual sign
navaja --json pdf info "informe.pdf"
navaja --json pdf text "informe.pdf" --pages "1-5" --max-chars 12000
navaja --json pdf merge "a.pdf" "b.pdf" --output "completo.pdf"
navaja --json pdf extract "completo.pdf" --pages "1-3, 5, 8-" --output "resumen.pdf"
navaja --json pdf rotate "escaneo.pdf" --degrees 90 --pages "impares" --output "derecho.pdf"
navaja --json pdf sign "contrato.pdf" --page 1 --image "firma.png" --x 0.62 --y 0.80 --width 0.28 --height 0.10 --output "contrato-firmado.pdf"
```
