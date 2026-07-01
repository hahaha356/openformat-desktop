# OpenFormat Desktop V0.2 Design

## Goal

V0.2 expands OpenFormat Desktop from a V0.1 prototype into a usable local conversion workbench. The release focuses on practical conversion coverage, queue control, desktop file writing, and a clean foundation for future stronger versions.

## User-Facing Scope

- Tauri desktop application with Chinese UI.
- File queue with add, delete, clear, run single task, and run all tasks.
- Output directory picker, defaulting to the source file directory.
- Automatic conversion recommendation by file extension.
- Result and task log panels.
- External engine scan for optional adapters.

## Implemented Internal Tools

- JSON pretty print
- JSON minify
- CSV to JSON
- JSON to CSV
- CSV to TSV
- TSV to CSV
- JSON to NDJSON
- NDJSON / JSONL to JSON
- Markdown to HTML
- Text to HTML
- HTML to text
- Base64 encode
- Base64 decode
- SRT to WebVTT
- SHA-256 checksum

## Implemented External Adapter Hooks

- ImageMagick: image to PNG, JPG, WebP, PDF
- FFmpeg: video to MP3, GIF, MP4; audio to WAV, MP3
- Pandoc: Markdown to PDF
- LibreOffice: DOCX, ODT, RTF to PDF
- Poppler: PDF to text, PDF to PNG pages
- 7-Zip: archive extraction

## Validation

V0.2 should pass:

```powershell
& "C:\Program Files\nodejs\npm.cmd" run lint
& "C:\Program Files\nodejs\npm.cmd" test
& "C:\Program Files\nodejs\npm.cmd" run build
$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH
& "$env:USERPROFILE\.cargo\bin\cargo.exe" check --lib --message-format short
& "C:\Program Files\nodejs\npm.cmd" run tauri build
```

## Known Limits

- External conversions require the related command-line tools to be installed and available on PATH.
- Complex Markdown, Office layout fidelity, scanned PDF OCR, and advanced media presets are reserved for later versions.
- PDF to PNG returns the output directory because one input PDF can produce multiple page images.
