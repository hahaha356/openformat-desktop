# OpenFormat Desktop V1.0 Design

## Goal

V1.0 is the first formal release of OpenFormat Desktop. It should feel like a usable local file conversion workbench rather than a prototype: searchable tools, category filters, clear task operations, report export, and a broad set of internal conversions.

## User-Facing Scope

- Version 1.0.0 desktop build.
- 56 visible conversion actions.
- Tool search by name, id, format, engine, or description.
- Category filters for data, text, encoding, subtitles, images, media, documents, and archives.
- Task queue with add, delete, run one, run all, retry failed, clear completed, and clear all.
- Output directory picker.
- Open output file or folder from completed tasks.
- Export run report as JSON.
- Export tool catalog as JSON.

## New V1.0 Internal Tools

- JSON to YAML
- JSON to XML
- XML to text
- Text uppercase
- Text lowercase
- Reverse text lines
- Slugify text
- MD5 checksum

## New V1.0 External Adapter Hooks

- ImageMagick: resize image to fit within 1080px
- ImageMagick: grayscale image
- FFmpeg: audio to OGG
- FFmpeg: extract first video frame as PNG

## Validation

V1.0 should pass:

```powershell
& "C:\Program Files\nodejs\npm.cmd" run lint
& "C:\Program Files\nodejs\npm.cmd" test
& "C:\Program Files\nodejs\npm.cmd" run build
$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH
& "$env:USERPROFILE\.cargo\bin\cargo.exe" check --lib --message-format short
& "C:\Program Files\nodejs\npm.cmd" run tauri build
```

## Known Limits

- External conversions depend on separately installed command-line tools.
- Browser mode supports internal tools only.
- Conversions run sequentially for predictable resource use.
- YAML and XML outputs are practical exports, not full schema-aware serializers.
