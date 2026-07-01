# OpenFormat Desktop V0.1 Design

## Goal

OpenFormat Desktop V0.1 is a local-first desktop file conversion workbench. It must be useful as a real tool, not just a UI mockup.

## V0.1 Scope

The release has three layers:

1. Queue and workflow: add files, auto-suggest tools, change per-file tool, delete tasks, clear queue, run one or all tasks, view logs.
2. Internal conversion: JSON, CSV, Markdown, plain text, and SHA-256 tools run without external dependencies.
3. External adapters: ImageMagick, FFmpeg, Pandoc, LibreOffice, and 7-Zip are called through whitelisted backend adapters when installed.

## Execution Modes

Desktop mode:

- Uses Tauri dialog for selecting files and output directories.
- Sends file paths to Rust backend.
- Writes results to the chosen output directory, or next to the source file by default.
- Records per-task output paths and logs.

Browser preview mode:

- Supports drag-and-drop File objects.
- Runs internal text/data tools in the browser.
- Uses downloads for generated output.
- External engine tools are disabled by backend availability and should be used in desktop mode.

## Implemented Tools

- `json-pretty`
- `json-minify`
- `csv-to-json`
- `json-to-csv`
- `markdown-to-html`
- `text-to-html`
- `sha256`
- `image-to-png`
- `image-to-jpg`
- `image-to-webp`
- `video-to-mp3`
- `audio-to-wav`
- `markdown-to-pdf`
- `docx-to-pdf`
- `archive-extract`

## Safety

Adapters are whitelisted. The backend never accepts arbitrary command strings. It builds argument arrays directly and writes outputs through generated paths.

## Known Gaps After V0.1

- Rich progress reporting for long FFmpeg/ImageMagick jobs.
- Pause/resume/cancel.
- Persistent history database.
- Advanced per-tool parameters.
- Folder recursion with preserved directory structure.
- Plugin marketplace.

