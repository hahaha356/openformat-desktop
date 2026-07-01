# OpenFormat Desktop V0.3 Design

## Goal

V0.3 expands the app from a broad V0.2 converter into a more comfortable desktop workbench. The emphasis is on more internal no-dependency tools, more external adapter coverage, and faster task recovery.

## User-Facing Improvements

- Version updated to 0.3.0.
- 43 visible conversion actions.
- Retry failed tasks.
- Clear completed tasks.
- Open output file or folder from each completed desktop task.
- Browser fallback now covers more internal tools.

## New Internal Tools

- Text to numbered lines
- Sort text lines ascending
- Remove duplicate text lines
- Text statistics as JSON
- URL encode
- URL decode
- Hex encode
- Hex decode
- WebVTT to SRT

## New External Adapter Hooks

- Poppler: PDF to HTML
- Tesseract: image OCR to text
- Calibre: ebook to EPUB
- Calibre: ebook to PDF
- 7-Zip: archive contents list export

## Validation

V0.3 should pass:

```powershell
& "C:\Program Files\nodejs\npm.cmd" run lint
& "C:\Program Files\nodejs\npm.cmd" test
& "C:\Program Files\nodejs\npm.cmd" run build
$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH
& "$env:USERPROFILE\.cargo\bin\cargo.exe" check --lib --message-format short
& "C:\Program Files\nodejs\npm.cmd" run tauri build
```

## Known Limits

- External tools still need to be installed separately and available on PATH.
- OCR language quality depends on installed Tesseract language packs.
- Ebook conversion quality depends on Calibre and source document structure.
- The app still runs conversions sequentially to keep V0.3 predictable and easy to debug.
