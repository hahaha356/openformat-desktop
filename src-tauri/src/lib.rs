use base64::{engine::general_purpose, Engine as _};
use encoding_rs::{BIG5, GB18030, UTF_16BE, UTF_16LE, WINDOWS_1252};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

static CANCEL_REQUESTED: AtomicBool = AtomicBool::new(false);
static ACTIVE_CHILDREN: OnceLock<Mutex<BTreeSet<u32>>> = OnceLock::new();

#[derive(Clone, Serialize)]
struct EngineStatus {
    id: &'static str,
    name: &'static str,
    binary: &'static str,
    category: &'static str,
    installed: bool,
    version: Option<String>,
    install_hint: &'static str,
}

#[derive(Clone, Serialize)]
struct ToolSpec {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    input_exts: Vec<&'static str>,
    output_ext: &'static str,
    engine: &'static str,
    implemented: bool,
    description: &'static str,
}

#[derive(Serialize)]
struct FileAnalysis {
    file_name: String,
    extension: String,
    is_directory: bool,
    size_bytes: Option<u64>,
    suggested_tool_ids: Vec<&'static str>,
    warnings: Vec<String>,
}

#[derive(Deserialize)]
struct DesktopTaskInput {
    input_path: String,
    output_dir: Option<String>,
    tool_id: String,
}

#[derive(Serialize)]
struct DesktopTaskResult {
    ok: bool,
    input_path: String,
    output_path: Option<String>,
    output_name: Option<String>,
    summary: String,
    log: Vec<String>,
}

fn engine_definitions() -> Vec<EngineStatus> {
    vec![
        EngineStatus {
            id: "pandoc",
            name: "Pandoc",
            binary: "pandoc",
            category: "Documents",
            installed: false,
            version: None,
            install_hint: "Bundle pandoc.exe under tools/bin or install Pandoc and add it to PATH.",
        },
        EngineStatus {
            id: "libreoffice",
            name: "LibreOffice",
            binary: "soffice",
            category: "Office",
            installed: false,
            version: None,
            install_hint: "Bundle LibreOffice under tools/libreoffice/program or install LibreOffice and add soffice.exe to PATH.",
        },
        EngineStatus {
            id: "ffmpeg",
            name: "FFmpeg",
            binary: "ffmpeg",
            category: "Audio / Video",
            installed: false,
            version: None,
            install_hint: "Bundle ffmpeg.exe under tools/bin or install FFmpeg and add it to PATH.",
        },
        EngineStatus {
            id: "imagemagick",
            name: "ImageMagick",
            binary: "magick",
            category: "Images",
            installed: false,
            version: None,
            install_hint: "Bundle magick.exe under tools/bin or install ImageMagick and add it to PATH.",
        },
        EngineStatus {
            id: "poppler",
            name: "Poppler",
            binary: "pdfinfo",
            category: "PDF",
            installed: false,
            version: None,
            install_hint: "Bundle Poppler utilities under tools/bin or install Poppler and add it to PATH.",
        },
        EngineStatus {
            id: "tesseract",
            name: "Tesseract OCR",
            binary: "tesseract",
            category: "OCR",
            installed: false,
            version: None,
            install_hint: "Bundle Tesseract under tools/bin or install Tesseract OCR and language packs.",
        },
        EngineStatus {
            id: "calibre",
            name: "Calibre",
            binary: "ebook-convert",
            category: "Ebooks",
            installed: false,
            version: None,
            install_hint: "Bundle Calibre under tools/calibre or install Calibre and add ebook-convert.exe to PATH.",
        },
        EngineStatus {
            id: "sevenzip",
            name: "7-Zip",
            binary: "7z",
            category: "Archives",
            installed: false,
            version: None,
            install_hint: "Bundle 7z.exe under tools/bin or install 7-Zip and add it to PATH.",
        },
    ]
}

fn tool_catalog() -> Vec<ToolSpec> {
    vec![
        tool("json-pretty", "JSON Pretty", "Data", &["json"], "pretty.json", "internal", true, "Format JSON with indentation."),
        tool("json-minify", "JSON Minify", "Data", &["json"], "min.json", "internal", true, "Remove JSON whitespace."),
        tool("csv-to-json", "CSV to JSON", "Data", &["csv"], "json", "internal", true, "Convert CSV rows to JSON objects."),
        tool("json-to-csv", "JSON to CSV", "Data", &["json"], "csv", "internal", true, "Convert a JSON object array to CSV."),
        tool("csv-to-tsv", "CSV to TSV", "Data", &["csv"], "tsv", "internal", true, "Convert CSV to tab-separated text."),
        tool("tsv-to-csv", "TSV to CSV", "Data", &["tsv"], "csv", "internal", true, "Convert tab-separated text to CSV."),
        tool("json-to-ndjson", "JSON to NDJSON", "Data", &["json"], "ndjson", "internal", true, "Convert a JSON array to newline-delimited JSON."),
        tool("ndjson-to-json", "NDJSON to JSON", "Data", &["ndjson", "jsonl"], "json", "internal", true, "Convert newline-delimited JSON to a JSON array."),
        tool("json-to-yaml", "JSON to YAML", "Data", &["json"], "yaml", "internal", true, "Convert JSON to a readable YAML-like document."),
        tool("json-to-xml", "JSON to XML", "Data", &["json"], "xml", "internal", true, "Convert JSON to a simple XML document."),
        tool("xml-to-text", "XML to Text", "Data", &["xml"], "txt", "internal", true, "Extract text content from XML."),
        tool("markdown-to-html", "Markdown to HTML", "Documents", &["md", "markdown"], "html", "internal", true, "Convert lightweight Markdown to HTML."),
        tool("markdown-to-docx", "Markdown to DOCX", "Documents", &["md", "markdown"], "docx", "pandoc", true, "Convert Markdown to Word DOCX with Pandoc."),
        tool("markdown-to-odt", "Markdown to ODT", "Documents", &["md", "markdown"], "odt", "pandoc", true, "Convert Markdown to ODT with Pandoc."),
        tool("markdown-to-rtf", "Markdown to RTF", "Documents", &["md", "markdown"], "rtf", "pandoc", true, "Convert Markdown to RTF with Pandoc."),
        tool("markdown-to-epub", "Markdown to EPUB", "Documents", &["md", "markdown"], "epub", "pandoc", true, "Convert Markdown to EPUB with Pandoc."),
        tool("markdown-to-pptx", "Markdown to PPTX", "Documents", &["md", "markdown"], "pptx", "pandoc", true, "Convert Markdown to PowerPoint with Pandoc."),
        tool("text-to-html", "Text to HTML", "Documents", &["txt", "log"], "html", "internal", true, "Wrap plain text in an HTML page."),
        tool("text-to-docx", "Text to DOCX", "Documents", &["txt", "log"], "docx", "pandoc", true, "Convert plain text to Word DOCX with Pandoc."),
        tool("html-to-text", "HTML to Text", "Documents", &["html", "htm"], "txt", "internal", true, "Extract readable text from simple HTML."),
        tool("html-to-markdown", "HTML to Markdown", "Documents", &["html", "htm"], "md", "pandoc", true, "Convert HTML to Markdown with Pandoc."),
        tool("html-to-docx", "HTML to DOCX", "Documents", &["html", "htm"], "docx", "pandoc", true, "Convert HTML to Word DOCX with Pandoc."),
        tool("text-to-lines", "Text to Numbered Lines", "Text", &["txt", "log", "md", "csv", "tsv"], "lines.txt", "internal", true, "Add line numbers to a text file."),
        tool("text-sort-asc", "Sort Lines A-Z", "Text", &["txt", "log", "csv", "tsv"], "sorted.txt", "internal", true, "Sort text lines ascending."),
        tool("text-dedupe-lines", "Dedupe Lines", "Text", &["txt", "log", "csv", "tsv"], "dedupe.txt", "internal", true, "Remove duplicate lines while keeping first occurrence order."),
        tool("text-word-count", "Text Statistics", "Text", &["txt", "log", "md", "html", "csv", "tsv", "json"], "stats.json", "internal", true, "Generate line, word, character, and byte counts."),
        tool("text-uppercase", "Text Uppercase", "Text", &["txt", "log", "md", "csv", "tsv"], "upper.txt", "internal", true, "Convert text to uppercase."),
        tool("text-lowercase", "Text Lowercase", "Text", &["txt", "log", "md", "csv", "tsv"], "lower.txt", "internal", true, "Convert text to lowercase."),
        tool("text-trim-lines", "Trim Lines", "Text", &["txt", "log", "md", "csv", "tsv"], "trimmed.txt", "internal", true, "Trim whitespace around every line."),
        tool("text-reverse-lines", "Reverse Lines", "Text", &["txt", "log", "md", "csv", "tsv"], "reversed.txt", "internal", true, "Reverse line order."),
        tool("slugify-text", "Slugify Text", "Text", &["txt", "md"], "slug.txt", "internal", true, "Create URL-friendly slugs from text."),
        tool("base64-encode", "Base64 Encode", "Utility", &[], "base64.txt", "internal", true, "Encode any file as Base64 text."),
        tool("base64-decode", "Base64 Decode", "Utility", &["b64", "base64", "txt"], "decoded", "internal", true, "Decode Base64 text to bytes."),
        tool("url-encode", "URL Encode", "Utility", &["txt", "url"], "urlencoded.txt", "internal", true, "Percent-encode text for URLs."),
        tool("url-decode", "URL Decode", "Utility", &["txt", "url"], "urldecoded.txt", "internal", true, "Decode percent-encoded URL text."),
        tool("hex-encode", "Hex Encode", "Utility", &[], "hex.txt", "internal", true, "Encode bytes as hexadecimal text."),
        tool("hex-decode", "Hex Decode", "Utility", &["hex", "txt"], "decoded", "internal", true, "Decode hexadecimal text to bytes."),
        tool("srt-to-vtt", "SRT to VTT", "Subtitles", &["srt"], "vtt", "internal", true, "Convert SRT subtitles to WebVTT."),
        tool("vtt-to-srt", "VTT to SRT", "Subtitles", &["vtt"], "srt", "internal", true, "Convert WebVTT subtitles to SRT."),
        tool("sha256", "SHA-256", "Utility", &[], "sha256.txt", "internal", true, "Calculate a SHA-256 checksum."),
        tool("md5", "MD5", "Utility", &[], "md5.txt", "internal", true, "Calculate an MD5 checksum."),
        tool("image-to-png", "Image to PNG", "Images", &["jpg", "jpeg", "webp", "bmp", "tiff", "gif", "svg"], "png", "imagemagick", true, "Convert an image to PNG with ImageMagick."),
        tool("image-to-jpg", "Image to JPG", "Images", &["png", "jpeg", "webp", "bmp", "tiff", "gif", "svg"], "jpg", "imagemagick", true, "Convert an image to JPG with ImageMagick."),
        tool("image-to-webp", "Image to WebP", "Images", &["png", "jpg", "jpeg", "bmp", "tiff", "gif", "svg"], "webp", "imagemagick", true, "Convert an image to WebP with ImageMagick."),
        tool("image-to-pdf", "Image to PDF", "Images", &["png", "jpg", "jpeg", "webp", "bmp", "tiff", "gif", "svg"], "pdf", "imagemagick", true, "Convert an image to PDF with ImageMagick."),
        tool("image-resize-1080", "Resize Image 1080px", "Images", &["png", "jpg", "jpeg", "webp", "bmp", "tiff"], "1080.png", "imagemagick", true, "Resize an image to fit within 1080px."),
        tool("image-grayscale", "Image Grayscale", "Images", &["png", "jpg", "jpeg", "webp", "bmp", "tiff"], "gray.png", "imagemagick", true, "Convert an image to grayscale."),
        tool("video-to-mp3", "Video to MP3", "Audio / Video", &["mp4", "mkv", "mov", "avi", "webm"], "mp3", "ffmpeg", true, "Extract audio from video with FFmpeg."),
        tool("video-to-gif", "Video to GIF", "Audio / Video", &["mp4", "mkv", "mov", "avi", "webm"], "gif", "ffmpeg", true, "Convert a video clip to GIF with FFmpeg."),
        tool("video-to-mp4", "Video to MP4", "Audio / Video", &["mkv", "mov", "avi", "webm"], "mp4", "ffmpeg", true, "Convert video to MP4 with FFmpeg."),
        tool("audio-to-wav", "Audio to WAV", "Audio / Video", &["mp3", "flac", "aac", "ogg", "m4a"], "wav", "ffmpeg", true, "Convert audio to WAV with FFmpeg."),
        tool("audio-to-mp3", "Audio to MP3", "Audio / Video", &["wav", "flac", "aac", "ogg", "m4a"], "mp3", "ffmpeg", true, "Convert audio to MP3 with FFmpeg."),
        tool("audio-to-ogg", "Audio to OGG", "Audio / Video", &["wav", "mp3", "flac", "aac", "m4a"], "ogg", "ffmpeg", true, "Convert audio to OGG with FFmpeg."),
        tool("video-frame-png", "Video First Frame", "Audio / Video", &["mp4", "mkv", "mov", "avi", "webm"], "frame.png", "ffmpeg", true, "Extract the first video frame as PNG."),
        tool("markdown-to-pdf", "Markdown to PDF", "Documents", &["md", "markdown"], "pdf", "pandoc", true, "Convert Markdown to PDF with Pandoc and LibreOffice."),
        tool("docx-to-pdf", "DOCX to PDF", "Documents", &["docx", "odt", "rtf"], "pdf", "libreoffice", true, "Convert Office documents to PDF with LibreOffice."),
        tool("docx-to-html", "DOCX to HTML", "Documents", &["docx", "odt", "rtf"], "html", "pandoc", true, "Convert Office documents to HTML with Pandoc."),
        tool("docx-to-markdown", "DOCX to Markdown", "Documents", &["docx", "odt", "rtf"], "md", "pandoc", true, "Convert Office documents to Markdown with Pandoc."),
        tool("docx-to-text", "DOCX to Text", "Documents", &["docx", "odt", "rtf"], "txt", "pandoc", true, "Convert Office documents to plain text with Pandoc."),
        tool("docx-to-epub", "DOCX to EPUB", "Documents", &["docx", "odt", "rtf"], "epub", "pandoc", true, "Convert Office documents to EPUB with Pandoc."),
        tool("pdf-to-text", "PDF to Text", "PDF", &["pdf"], "txt", "poppler", true, "Extract text from a PDF with Poppler."),
        tool("pdf-to-png", "PDF to PNG", "PDF", &["pdf"], "png", "poppler", true, "Render PDF pages to PNG images with Poppler."),
        tool("pdf-to-jpg", "PDF to JPG", "PDF", &["pdf"], "jpg", "poppler", true, "Render PDF pages to JPG images with Poppler."),
        tool("pdf-to-html", "PDF to HTML", "PDF", &["pdf"], "html", "poppler", true, "Convert PDF to HTML with Poppler."),
        tool("pdf-to-docx", "PDF to DOCX", "PDF", &["pdf"], "docx", "poppler+pandoc", true, "Convert text-based PDFs to readable editable DOCX."),
        tool("pdf-to-epub", "PDF to EPUB", "PDF", &["pdf"], "epub", "calibre", true, "Convert PDFs to EPUB with Calibre."),
        tool("pdf-to-markdown", "PDF to Markdown", "PDF", &["pdf"], "md", "poppler", true, "Extract PDF text into a Markdown document."),
        tool("ocr-image-to-text", "OCR Image to Text", "OCR", &["png", "jpg", "jpeg", "webp", "bmp", "tiff"], "ocr.txt", "tesseract", true, "Extract text from an image with Tesseract OCR."),
        tool("ocr-image-to-docx", "OCR Image to DOCX", "OCR", &["png", "jpg", "jpeg", "webp", "bmp", "tiff"], "ocr.docx", "tesseract", true, "Extract text from an image into Word DOCX."),
        tool("pdf-ocr-to-text", "Scanned PDF OCR to Text", "OCR", &["pdf"], "ocr.txt", "tesseract", true, "OCR scanned PDF pages into text."),
        tool("pdf-ocr-to-docx", "Scanned PDF OCR to DOCX", "OCR", &["pdf"], "ocr.docx", "tesseract", true, "OCR scanned PDF pages into editable Word DOCX."),
        tool("pdf-extract-images", "Extract PDF Images", "PDF", &["pdf"], "images", "poppler", true, "Extract embedded images from a PDF."),
        tool("pdf-to-svg", "PDF to SVG", "PDF", &["pdf"], "svg", "poppler", true, "Render PDF pages to SVG files."),
        tool("office-to-docx", "Office to DOCX", "Documents", &["odt", "rtf"], "docx", "libreoffice", true, "Convert ODT/RTF documents to DOCX with LibreOffice."),
        tool("office-to-odt", "Office to ODT", "Documents", &["docx", "rtf"], "odt", "libreoffice", true, "Convert DOCX/RTF documents to ODT with LibreOffice."),
        tool("office-to-rtf", "Office to RTF", "Documents", &["docx", "odt"], "rtf", "libreoffice", true, "Convert DOCX/ODT documents to RTF with LibreOffice."),
        tool("pptx-to-pdf", "PPTX to PDF", "Presentations", &["pptx", "ppt", "odp"], "pdf", "libreoffice", true, "Convert presentations to PDF with LibreOffice."),
        tool("pptx-to-html", "PPTX to HTML", "Presentations", &["pptx", "ppt", "odp"], "html", "libreoffice", true, "Convert presentations to HTML with LibreOffice."),
        tool("pptx-to-odp", "PPTX to ODP", "Presentations", &["pptx", "ppt"], "odp", "libreoffice", true, "Convert PowerPoint files to ODP with LibreOffice."),
        tool("xlsx-to-pdf", "XLSX to PDF", "Spreadsheets", &["xlsx", "xls", "ods", "csv"], "pdf", "libreoffice", true, "Convert spreadsheets to PDF with LibreOffice."),
        tool("xlsx-to-html", "XLSX to HTML", "Spreadsheets", &["xlsx", "xls", "ods", "csv"], "html", "libreoffice", true, "Convert spreadsheets to HTML with LibreOffice."),
        tool("xlsx-to-csv", "XLSX to CSV", "Spreadsheets", &["xlsx", "xls", "ods"], "csv", "libreoffice", true, "Convert spreadsheets to CSV with LibreOffice."),
        tool("xlsx-to-ods", "XLSX to ODS", "Spreadsheets", &["xlsx", "xls", "csv"], "ods", "libreoffice", true, "Convert spreadsheets to ODS with LibreOffice."),
        tool("csv-to-xlsx", "CSV to XLSX", "Spreadsheets", &["csv"], "xlsx", "libreoffice", true, "Convert CSV to XLSX with LibreOffice."),
        tool("ebook-to-epub", "Ebook to EPUB", "Ebooks", &["pdf", "mobi", "azw3", "txt", "html", "docx"], "epub", "calibre", true, "Convert ebooks to EPUB with Calibre."),
        tool("ebook-to-pdf", "Ebook to PDF", "Ebooks", &["epub", "mobi", "azw3", "txt", "html", "docx"], "pdf", "calibre", true, "Convert ebooks to PDF with Calibre."),
        tool("archive-to-zip", "Folder to ZIP", "Archives", &[], "zip", "sevenzip", true, "Compress a folder into a ZIP archive with 7-Zip."),
        tool("archive-to-7z", "Folder to 7Z", "Archives", &[], "7z", "sevenzip", true, "Compress a folder into a 7Z archive with 7-Zip."),
        tool("archive-list", "List Archive Contents", "Archives", &["zip", "7z", "rar", "tar", "gz"], "archive-list.txt", "sevenzip", true, "Export an archive file list with 7-Zip."),
        tool("archive-extract", "Extract Archive", "Archives", &["zip", "7z", "rar", "tar", "gz"], "folder", "sevenzip", true, "Extract archives with 7-Zip."),
    ]
}

fn tool(
    id: &'static str,
    name: &'static str,
    category: &'static str,
    input_exts: &[&'static str],
    output_ext: &'static str,
    engine: &'static str,
    implemented: bool,
    description: &'static str,
) -> ToolSpec {
    ToolSpec {
        id,
        name,
        category,
        input_exts: input_exts.to_vec(),
        output_ext,
        engine,
        implemented,
        description,
    }
}

fn tool_file_name(binary: &str) -> String {
    if cfg!(windows) && !binary.ends_with(".exe") && !binary.ends_with(".cmd") {
        format!("{binary}.exe")
    } else {
        binary.to_string()
    }
}

fn bundled_tool_candidates(binary: &str) -> Vec<PathBuf> {
    let file_name = tool_file_name(binary);
    let mut roots = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.to_path_buf());
            roots.push(dir.join("resources"));
            roots.push(dir.join("_up_"));
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            roots.push(parent.to_path_buf());
        }
    }

    roots
        .into_iter()
        .flat_map(|root| {
            [
                root.join("tools").join("ffmpeg").join("bin").join(&file_name),
                root.join("tools").join("imagemagick").join(&file_name),
                root.join("tools").join("poppler").join("Library").join("bin").join(&file_name),
                root.join("tools").join("poppler").join("bin").join(&file_name),
                root.join("tools").join("tesseract").join(&file_name),
                root.join("tools").join("ghostscript").join("bin").join(&file_name),
                root.join("tools").join("pandoc").join(&file_name),
                root.join("tools").join("calibre").join("Calibre").join(&file_name),
                root.join("tools").join("calibre").join(&file_name),
                root.join("tools").join("7zip").join(&file_name),
                root.join("tools").join("libreoffice").join("program").join(&file_name),
                root.join("tools").join(binary).join(&file_name),
                root.join("tools").join("bin").join(&file_name),
            ]
        })
        .collect()
}

fn resolve_binary(binary: &str) -> String {
    bundled_tool_candidates(binary)
        .into_iter()
        .find(|path| path.exists())
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|| binary.to_string())
}

fn bundled_template_path(file_name: &str) -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            roots.push(parent.to_path_buf());
            if let Some(grandparent) = parent.parent() {
                roots.push(grandparent.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            roots.push(parent.to_path_buf());
        }
    }

    roots
        .into_iter()
        .map(|root| root.join("tools").join("templates").join(file_name))
        .find(|path| path.exists())
}

fn pandoc_docx_style_args() -> Vec<String> {
    bundled_template_path("readable-reference.docx")
        .map(|path| vec![format!("--reference-doc={}", path.to_string_lossy())])
        .unwrap_or_default()
}

fn probe_engine(mut engine: EngineStatus) -> EngineStatus {
    let resolved = resolve_binary(engine.binary);
    let mut command = Command::new(&resolved);
    command_no_window(&mut command);
    let output = command.arg("--version").output();
    if let Ok(result) = output {
        engine.installed = result.status.success() || !result.stdout.is_empty() || !result.stderr.is_empty();
        let text = if result.stdout.is_empty() {
            String::from_utf8_lossy(&result.stderr).to_string()
        } else {
            String::from_utf8_lossy(&result.stdout).to_string()
        };
        let first_line = text.lines().next().map(|line| line.trim().to_string()).unwrap_or_default();
        engine.version = Some(if resolved == engine.binary {
            first_line
        } else {
            format!("{first_line} ({resolved})")
        });
    }
    engine
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn base_name(path: &Path) -> String {
    let raw = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .or_else(|| path.file_name().map(|name| name.to_string_lossy().to_string()))
        .unwrap_or_else(|| "output".to_string());
    safe_output_stem(&raw)
}

fn safe_output_stem(value: &str) -> String {
    let cleaned = value
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                ch
            }
        })
        .collect::<String>();
    let trimmed = cleaned.trim().trim_matches('.').trim().to_string();
    if trimmed.is_empty() { "output".to_string() } else { trimmed }
}

fn output_dir_for(input_path: &Path, requested: &Option<String>) -> Result<PathBuf, String> {
    if let Some(dir) = requested {
        if !dir.trim().is_empty() {
            let path = PathBuf::from(dir);
            fs::create_dir_all(&path).map_err(|err| format!("Failed to create output directory: {err}"))?;
            return Ok(path);
        }
    }
    input_path
        .parent()
        .map(|path| path.to_path_buf())
        .ok_or_else(|| "Input file has no parent directory.".to_string())
}

fn output_path(input_path: &Path, requested_dir: &Option<String>, suffix: &str) -> Result<PathBuf, String> {
    let dir = output_dir_for(input_path, requested_dir)?;
    output_path_with_stem(&dir, &base_name(input_path), suffix)
}

fn output_path_with_stem(dir: &Path, stem: &str, suffix: &str) -> Result<PathBuf, String> {
    let stem = safe_output_stem(stem);
    Ok(dir.join(format!("{stem}.{suffix}")))
}

fn temporary_output_path(dir: &Path, suffix: &str) -> PathBuf {
    let unique = format!(
        "openformat-{}-{}.{}",
        std::process::id(),
        chrono_like_stamp(),
        suffix
    );
    dir.join(unique)
}

fn temporary_work_dir(label: &str) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!(
        "openformat-{}-{}-{}",
        safe_output_stem(label),
        std::process::id(),
        chrono_like_stamp()
    ));
    fs::create_dir_all(&dir).map_err(|err| format!("Failed to create temporary work directory: {err}"))?;
    Ok(dir)
}

fn cleanup_work_dir(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

fn finalize_generated_file(generated: &Path, output: &Path, output_label: &str) -> Result<(), String> {
    if output.exists() {
        fs::remove_file(output).map_err(|err| format!("Failed to replace old {output_label} output: {err}"))?;
    }
    match fs::rename(generated, output) {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            fs::copy(generated, output)
                .map_err(|copy_err| format!("Failed to finalize {output_label} output: {rename_err}; copy fallback also failed: {copy_err}"))?;
            fs::remove_file(generated).ok();
            Ok(())
        }
    }
}

fn chrono_like_stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default()
}

fn decode_score(text: &str, had_errors: bool) -> usize {
    let replacement_count = text.matches('\u{fffd}').count();
    let control_count = text
        .chars()
        .filter(|ch| ch.is_control() && !matches!(*ch, '\n' | '\r' | '\t'))
        .count();
    replacement_count * 100 + control_count * 20 + usize::from(had_errors) * 50
}

fn decode_text_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        return String::from_utf8_lossy(&bytes[3..]).trim_start_matches('\u{feff}').to_string();
    }
    if bytes.starts_with(&[0xff, 0xfe]) {
        let (text, _, _) = UTF_16LE.decode(&bytes[2..]);
        return text.trim_start_matches('\u{feff}').to_string();
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        let (text, _, _) = UTF_16BE.decode(&bytes[2..]);
        return text.trim_start_matches('\u{feff}').to_string();
    }

    let mut candidates = Vec::new();
    match String::from_utf8(bytes.to_vec()) {
        Ok(text) => candidates.push((decode_score(&text, false), text)),
        Err(_) => candidates.push((usize::MAX / 2, String::from_utf8_lossy(bytes).to_string())),
    }
    for encoding in [GB18030, BIG5, WINDOWS_1252] {
        let (text, _, had_errors) = encoding.decode(bytes);
        let text = text.to_string();
        candidates.push((decode_score(&text, had_errors), text));
    }
    candidates
        .into_iter()
        .min_by_key(|(score, _)| *score)
        .map(|(_, text)| text.trim_start_matches('\u{feff}').to_string())
        .unwrap_or_default()
}

fn read_text(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|err| format!("Failed to read input file: {err}"))?;
    Ok(decode_text_bytes(&bytes))
}

fn rewrite_local_html_links(html: &str) -> String {
    let mut output = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("href=\"") {
        let (before, after_prefix) = rest.split_at(start);
        output.push_str(before);
        output.push_str("href=\"");
        let after_value = &after_prefix[6..];
        if let Some(end) = after_value.find('"') {
            let (href, after_href) = after_value.split_at(end);
            if let Some(fragment_start) = href.rfind(".html#") {
                output.push_str(&href[(fragment_start + ".html".len())..]);
            } else {
                output.push_str(href);
            }
            output.push('"');
            rest = &after_href[1..];
        } else {
            output.push_str(after_value);
            rest = "";
        }
    }
    output.push_str(rest);
    output
}

fn polish_pdf_html(path: &Path) -> Result<(), String> {
    let mut html = read_text(path)?;
    html = html.replace(" bgcolor=\"#A0A0A0\"", "");
    html = html.replace(" bgcolor=\"#a0a0a0\"", "");
    html = rewrite_local_html_links(&html);
    let style = r#"<style type="text/css">
html { background: #eef2f5; }
body {
  background: #ffffff !important;
  color: #111827;
}
div[id^="page"][id$="-div"] {
  background: #ffffff;
  margin: 24px auto;
  box-shadow: 0 8px 24px rgba(15, 23, 42, .10);
}
a { color: #146c94; }
h1 { color: #111827; }
</style>
"#;
    if let Some(index) = html.find("</head>") {
        html.insert_str(index, style);
    } else if let Some(index) = html.find("<body") {
        html.insert_str(index, style);
    }
    write_text(path, &html)
}

fn find_generated_file(
    dir: &Path,
    temp_output: &Path,
    before: &BTreeSet<PathBuf>,
    extension: &str,
    tool_name: &str,
) -> Result<PathBuf, String> {
    if temp_output.exists() {
        return Ok(temp_output.to_path_buf());
    }

    let expected_with_extension = temp_output.with_extension(extension);
    if expected_with_extension.exists() {
        return Ok(expected_with_extension);
    }

    let mut generated = fs::read_dir(dir)
        .map_err(|err| format!("Failed to inspect generated {extension} files: {err}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().map(|ext| ext.to_string_lossy().eq_ignore_ascii_case(extension)).unwrap_or(false))
        .filter(|path| !before.contains(path))
        .collect::<Vec<_>>();

    generated.sort_by_key(|path| {
        fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    generated
        .pop()
        .ok_or_else(|| format!("{tool_name} finished but no {extension} output file was found."))
}

fn snapshot_files_with_extension(dir: &Path, extension: &str) -> BTreeSet<PathBuf> {
    fs::read_dir(dir)
        .ok()
        .into_iter()
        .flat_map(|entries| entries.filter_map(Result::ok))
        .map(|entry| entry.path())
        .filter(|path| path.extension().map(|ext| ext.to_string_lossy().eq_ignore_ascii_case(extension)).unwrap_or(false))
        .collect()
}

fn libreoffice_convert(input: &Path, dir: &Path, format: &str, output_suffix: &str) -> Result<(PathBuf, Vec<String>), String> {
    let output = output_path_with_stem(dir, &base_name(input), output_suffix)?;
    let work_dir = temporary_work_dir("libreoffice")?;
    let result = (|| {
        let before = snapshot_files_with_extension(&work_dir, output_suffix);
        let args = vec![
            "--headless".to_string(),
            "--convert-to".to_string(),
            format.to_string(),
            "--outdir".to_string(),
            work_dir.to_string_lossy().to_string(),
            input.to_string_lossy().to_string(),
        ];
        let log = run_external("soffice", &args)?;
        let expected = work_dir.join(format!("{}.{}", base_name(input), output_suffix));
        let generated = find_generated_file(&work_dir, &expected, &before, output_suffix, "LibreOffice")?;
        finalize_generated_file(&generated, &output, output_suffix)?;
        Ok((output.clone(), log))
    })();
    cleanup_work_dir(&work_dir);
    result
}

fn text_to_docx(input: &Path, output: &Path) -> Result<Vec<String>, String> {
    let work_dir = temporary_work_dir("text-docx")?;
    let result = (|| {
        let text = read_text(input)?;
        let temp_md = temporary_output_path(&work_dir, "md");
        write_text(&temp_md, &readable_markdown_from_text(&base_name(input), &text))?;
        let mut args = vec![
            temp_md.to_string_lossy().to_string(),
            "-o".to_string(),
            output.to_string_lossy().to_string(),
            "--wrap=none".to_string(),
        ];
        args.extend(pandoc_docx_style_args());
        run_external("pandoc", &args)
    })();
    cleanup_work_dir(&work_dir);
    result
}

fn write_text(path: &Path, content: &str) -> Result<(), String> {
    fs::write(path, content).map_err(|err| format!("Failed to write output file: {err}"))
}

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut in_quotes = false;
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;

    while index < chars.len() {
        let ch = chars[index];
        let next = chars.get(index + 1).copied();
        if ch == '"' && in_quotes && next == Some('"') {
            cell.push('"');
            index += 1;
        } else if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ',' && !in_quotes {
            row.push(cell.clone());
            cell.clear();
        } else if (ch == '\n' || ch == '\r') && !in_quotes {
            if ch == '\r' && next == Some('\n') {
                index += 1;
            }
            row.push(cell.clone());
            if row.iter().any(|item| !item.is_empty()) {
                rows.push(row.clone());
            }
            row.clear();
            cell.clear();
        } else {
            cell.push(ch);
        }
        index += 1;
    }

    row.push(cell);
    if row.iter().any(|item| !item.is_empty()) {
        rows.push(row);
    }
    rows
}

fn csv_to_json(text: &str) -> Result<String, String> {
    let rows = parse_csv(text);
    if rows.len() < 2 {
        return Err("CSV needs a header row and at least one data row.".to_string());
    }
    let headers: Vec<String> = rows[0]
        .iter()
        .enumerate()
        .map(|(index, header)| {
            let trimmed = header.trim();
            if trimmed.is_empty() {
                format!("field_{}", index + 1)
            } else {
                trimmed.to_string()
            }
        })
        .collect();

    let data: Vec<serde_json::Value> = rows[1..]
        .iter()
        .map(|row| {
            let mut object = serde_json::Map::new();
            for (index, header) in headers.iter().enumerate() {
                object.insert(header.clone(), serde_json::Value::String(row.get(index).cloned().unwrap_or_default()));
            }
            serde_json::Value::Object(object)
        })
        .collect();
    serde_json::to_string_pretty(&data).map_err(|err| err.to_string())
}

fn json_to_csv(text: &str) -> Result<String, String> {
    let parsed: serde_json::Value = serde_json::from_str(text).map_err(|err| err.to_string())?;
    let rows = parsed.as_array().ok_or_else(|| "JSON must be an array of objects.".to_string())?;

    let mut headers = BTreeSet::new();
    for item in rows {
        let object = item.as_object().ok_or_else(|| "Every JSON array item must be an object.".to_string())?;
        for key in object.keys() {
            headers.insert(key.clone());
        }
    }
    let headers: Vec<String> = headers.into_iter().collect();

    let mut output = String::new();
    output.push_str(&headers.join(","));
    for item in rows {
        let object = item.as_object().unwrap();
        output.push('\n');
        let values: Vec<String> = headers
            .iter()
            .map(|key| csv_escape(object.get(key).unwrap_or(&serde_json::Value::Null)))
            .collect();
        output.push_str(&values.join(","));
    }
    Ok(output)
}

fn csv_escape_text(text: &str) -> String {
    if text.contains(',') || text.contains('"') || text.contains('\n') || text.contains('\r') {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

fn csv_to_tsv(text: &str) -> String {
    parse_csv(text)
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|cell| cell.replace('\t', " ").replace(['\r', '\n'], " "))
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn tsv_to_csv(text: &str) -> String {
    text.lines()
        .map(|line| {
            line.split('\t')
                .map(csv_escape_text)
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn json_to_ndjson(text: &str) -> Result<String, String> {
    let parsed: serde_json::Value = serde_json::from_str(text).map_err(|err| err.to_string())?;
    let rows = parsed.as_array().ok_or_else(|| "JSON must be an array.".to_string())?;
    let lines: Result<Vec<String>, String> = rows
        .iter()
        .map(|item| serde_json::to_string(item).map_err(|err| err.to_string()))
        .collect();
    Ok(lines?.join("\n"))
}

fn ndjson_to_json(text: &str) -> Result<String, String> {
    let values: Result<Vec<serde_json::Value>, String> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).map_err(|err| err.to_string()))
        .collect();
    serde_json::to_string_pretty(&values?).map_err(|err| err.to_string())
}

fn yaml_scalar(value: &str) -> String {
    if value.is_empty()
        || value.contains(':')
        || value.contains('#')
        || value.contains('\n')
        || value.starts_with(' ')
        || value.ends_with(' ')
    {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        value.to_string()
    }
}

fn json_value_to_yaml(value: &serde_json::Value, indent: usize) -> String {
    match value {
        serde_json::Value::Null => "null".to_string(),
        serde_json::Value::Bool(value) => value.to_string(),
        serde_json::Value::Number(value) => value.to_string(),
        serde_json::Value::String(value) => yaml_scalar(value),
        serde_json::Value::Array(items) => {
            if items.is_empty() {
                return "[]".to_string();
            }
            items
                .iter()
                .map(|item| {
                    let rendered = json_value_to_yaml(item, indent + 2);
                    if rendered.contains('\n') {
                        format!("{}- {}", " ".repeat(indent), rendered.replacen('\n', &format!("\n{}", " ".repeat(indent + 2)), 1))
                    } else {
                        format!("{}- {}", " ".repeat(indent), rendered)
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        serde_json::Value::Object(object) => {
            if object.is_empty() {
                return "{}".to_string();
            }
            object
                .iter()
                .map(|(key, value)| {
                    let rendered = json_value_to_yaml(value, indent + 2);
                    if rendered.contains('\n') {
                        format!("{}{}:\n{}", " ".repeat(indent), key, rendered)
                    } else {
                        format!("{}{}: {}", " ".repeat(indent), key, rendered)
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
    }
}

fn json_to_yaml(text: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|err| err.to_string())?;
    Ok(json_value_to_yaml(&value, 0))
}

fn xml_tag_name(key: &str) -> String {
    let mut output: String = key
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' { ch } else { '_' })
        .collect();
    if output.is_empty() || output.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        output.insert_str(0, "item_");
    }
    output
}

fn json_value_to_xml(name: &str, value: &serde_json::Value, indent: usize) -> String {
    let pad = " ".repeat(indent);
    let tag = xml_tag_name(name);
    match value {
        serde_json::Value::Null => format!("{pad}<{tag} />"),
        serde_json::Value::Bool(value) => format!("{pad}<{tag}>{value}</{tag}>"),
        serde_json::Value::Number(value) => format!("{pad}<{tag}>{value}</{tag}>"),
        serde_json::Value::String(value) => format!("{pad}<{tag}>{}</{tag}>", escape_html(value)),
        serde_json::Value::Array(items) => items
            .iter()
            .map(|item| json_value_to_xml(&tag, item, indent))
            .collect::<Vec<_>>()
            .join("\n"),
        serde_json::Value::Object(object) => {
            let children = object
                .iter()
                .map(|(key, value)| json_value_to_xml(key, value, indent + 2))
                .collect::<Vec<_>>()
                .join("\n");
            format!("{pad}<{tag}>\n{children}\n{pad}</{tag}>")
        }
    }
}

fn json_to_xml(text: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|err| err.to_string())?;
    Ok(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", json_value_to_xml("root", &value, 0)))
}

fn html_to_text(text: &str) -> String {
    let mut output = String::new();
    let mut in_tag = false;
    let mut last_space = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !last_space {
                    output.push(' ');
                    last_space = true;
                }
            }
            _ if !in_tag => {
                if ch.is_whitespace() {
                    if !last_space {
                        output.push(' ');
                        last_space = true;
                    }
                } else {
                    output.push(ch);
                    last_space = false;
                }
            }
            _ => {}
        }
    }
    output
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .trim()
        .to_string()
}

fn text_reverse_lines(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.reverse();
    lines.join("\n")
}

fn slugify_text(text: &str) -> String {
    let mut output = String::new();
    let mut last_dash = false;
    for ch in text.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            output.push(ch);
            last_dash = false;
        } else if !last_dash {
            output.push('-');
            last_dash = true;
        }
    }
    output.trim_matches('-').to_string()
}

fn srt_to_vtt(text: &str) -> String {
    let body = text.replace("-->", "-->").replace(',', ".");
    if body.trim_start().starts_with("WEBVTT") {
        body
    } else {
        format!("WEBVTT\n\n{}", body)
    }
}

fn vtt_to_srt(text: &str) -> String {
    let mut counter = 1;
    let mut output = Vec::new();
    for block in text.replace("\r\n", "\n").split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && *line != "WEBVTT" && !line.starts_with("NOTE"))
            .collect();
        if lines.iter().any(|line| line.contains("-->")) {
            output.push(counter.to_string());
            counter += 1;
            for line in lines {
                output.push(line.replace('.', ","));
            }
            output.push(String::new());
        }
    }
    output.join("\n")
}

fn text_to_lines(text: &str) -> String {
    text.lines()
        .enumerate()
        .map(|(index, line)| format!("{:>6}  {}", index + 1, line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn text_sort_asc(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.sort_by_key(|line| line.to_lowercase());
    lines.join("\n")
}

fn text_dedupe_lines(text: &str) -> String {
    let mut seen = BTreeSet::new();
    let mut output = Vec::new();
    for line in text.lines() {
        if seen.insert(line.to_string()) {
            output.push(line);
        }
    }
    output.join("\n")
}

fn text_stats(text: &str, byte_len: u64) -> Result<String, String> {
    let value = serde_json::json!({
        "lines": text.lines().count(),
        "words": text.split_whitespace().count(),
        "characters": text.chars().count(),
        "bytes": byte_len,
        "non_empty_lines": text.lines().filter(|line| !line.trim().is_empty()).count()
    });
    serde_json::to_string_pretty(&value).map_err(|err| err.to_string())
}

fn url_encode(text: &str) -> String {
    let mut output = String::new();
    for byte in text.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => output.push(*byte as char),
            b' ' => output.push_str("%20"),
            other => output.push_str(&format!("%{other:02X}")),
        }
    }
    output
}

fn url_decode(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let mut output = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = text
                .get(index + 1..index + 3)
                .ok_or_else(|| "Invalid percent escape.".to_string())?;
            let value = u8::from_str_radix(hex, 16).map_err(|err| format!("Invalid percent escape: {err}"))?;
            output.push(value);
            index += 3;
        } else if bytes[index] == b'+' {
            output.push(b' ');
            index += 1;
        } else {
            output.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(output).map_err(|err| format!("Decoded URL text is not UTF-8: {err}"))
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().join("")
}

fn hex_decode(text: &str) -> Result<Vec<u8>, String> {
    let clean: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
    if clean.len() % 2 != 0 {
        return Err("Hex input must contain an even number of digits.".to_string());
    }
    (0..clean.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&clean[index..index + 2], 16).map_err(|err| format!("Invalid hex input: {err}")))
        .collect()
}

fn csv_escape(value: &serde_json::Value) -> String {
    let text = match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(value) => value.clone(),
        other => other.to_string(),
    };
    if text.contains(',') || text.contains('"') || text.contains('\n') || text.contains('\r') {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn wrap_html(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"UTF-8\" />\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\" />\n<title>{}</title>\n<style>\n:root{{color-scheme:light;}}\n*{{box-sizing:border-box;}}\nhtml{{background:#f4f7fa;}}\nbody{{max-width:920px;margin:42px auto;padding:0 28px 56px;font-family:\"Microsoft YaHei\",\"Segoe UI\",Arial,sans-serif;line-height:1.78;color:#17202a;background:#fff;border:1px solid #dde5ee;border-radius:8px;box-shadow:0 14px 38px rgba(15,23,42,.08);}}\nh1{{margin:34px 0 18px;font-size:30px;line-height:1.28;color:#101828;border-bottom:1px solid #e7edf3;padding-bottom:12px;}}\nh2{{margin:28px 0 12px;font-size:22px;line-height:1.35;color:#123047;}}\np{{margin:0 0 14px;}}\nul,ol{{padding-left:24px;margin:0 0 16px;}}\nli{{margin:5px 0;}}\na{{color:#146c94;text-decoration-thickness:1px;text-underline-offset:3px;}}\npre{{white-space:pre-wrap;word-break:break-word;background:#f7f9fb;border:1px solid #dde5ee;border-radius:7px;padding:14px 16px;overflow:auto;}}\ncode{{background:#eef2f5;padding:2px 5px;border-radius:4px;font-family:\"Cascadia Mono\",\"Consolas\",monospace;font-size:.94em;}}\ntable{{width:100%;border-collapse:collapse;margin:18px 0;table-layout:fixed;}}\nth,td{{border:1px solid #dde5ee;padding:9px 11px;text-align:left;vertical-align:top;word-break:break-word;}}\nth{{background:#f1f5f9;color:#123047;}}\n.vocab-table .term{{width:22%;font-weight:800;color:#101828;}}\n.vocab-table .pos{{width:12%;color:#52606d;font-family:\"Cascadia Mono\",\"Consolas\",monospace;}}\n.vocab-table tbody tr:nth-child(even){{background:#fbfdff;}}\n@media (max-width:720px){{body{{margin:0;padding:18px 16px 36px;border:0;border-radius:0;box-shadow:none;}}h1{{font-size:25px;}}h2{{font-size:20px;}}table{{font-size:14px;}}}}\n</style>\n</head>\n<body>\n{}\n</body>\n</html>\n",
        escape_html(title),
        body
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct VocabularyEntry {
    term: String,
    part_of_speech: String,
    meaning: String,
}

fn normalize_readable_text(text: &str) -> String {
    let mut output = String::new();
    let mut blank_seen = false;
    for raw_line in text.replace('\u{00a0}', " ").lines() {
        let mut line = raw_line.split_whitespace().collect::<Vec<_>>().join(" ");
        line = line.replace(" ,", ",").replace(" .", ".").replace(" ;", ";").replace(" :", ":");
        if line.trim().is_empty() {
            if !blank_seen && !output.trim().is_empty() {
                output.push_str("\n\n");
            }
            blank_seen = true;
        } else {
            if !output.ends_with('\n') && !output.is_empty() {
                output.push('\n');
            }
            output.push_str(line.trim());
            blank_seen = false;
        }
    }
    output.trim().to_string()
}

fn split_readable_paragraphs(text: &str) -> Vec<String> {
    let normalized = normalize_readable_text(text);
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !current.trim().is_empty() {
                paragraphs.push(current.trim().to_string());
                current.clear();
            }
            continue;
        }
        if current.is_empty() {
            current.push_str(trimmed);
        } else if current.ends_with(['.', '。', '!', '！', '?', '？', ';', '；']) || trimmed.starts_with('#') || current.chars().count() > 180 {
            paragraphs.push(current.trim().to_string());
            current.clear();
            current.push_str(trimmed);
        } else {
            current.push(' ');
            current.push_str(trimmed);
        }
    }
    if !current.trim().is_empty() {
        paragraphs.push(current.trim().to_string());
    }
    paragraphs
}

fn paragraph_to_markdown(paragraph: &str) -> String {
    let trimmed = paragraph.trim();
    if trimmed.starts_with("# ") || trimmed.starts_with("## ") || trimmed.starts_with("### ") {
        return trimmed.to_string();
    }
    if trimmed.chars().count() <= 90 {
        return trimmed.to_string();
    }

    let mut output = String::new();
    let mut current = String::new();
    for ch in trimmed.chars() {
        current.push(ch);
        let sentence_end = matches!(ch, '。' | '！' | '？' | ';' | '；');
        if sentence_end && current.chars().count() >= 28 {
            if !output.is_empty() {
                output.push_str("\n\n");
            }
            output.push_str(current.trim());
            current.clear();
        }
    }
    if !current.trim().is_empty() {
        if !output.is_empty() {
            output.push_str("\n\n");
        }
        output.push_str(current.trim());
    }
    if output.is_empty() { trimmed.to_string() } else { output }
}

fn vocabulary_regex() -> Regex {
    Regex::new(r"(?x)([A-Za-z][A-Za-z\-']{1,})(?:\s+)(n|v|adj|adv|prep|conj|pron|num|interj|vt|vi|phr|abbr)\.").expect("vocabulary regex should compile")
}

fn is_part_of_speech(value: &str) -> bool {
    let normalized = value
        .split(['/', '／', ',', '，', ' '])
        .next()
        .unwrap_or(value)
        .trim()
        .trim_matches('.')
        .to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "n" | "v" | "adj" | "adv" | "prep" | "conj" | "pron" | "num" | "interj" | "vt" | "vi" | "phr" | "abbr"
    )
}

fn normalize_part_of_speech(value: &str) -> String {
    value
        .split(['/', '／', ',', '，', ' '])
        .next()
        .unwrap_or(value)
        .trim()
        .trim_matches('.')
        .to_string()
}

fn clean_vocab_field(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .trim_matches(|ch| matches!(ch, ',' | '，' | ';' | '；' | '、' | '|' | ' '))
        .trim()
        .to_string()
}

fn detect_pipe_vocabulary_entries(text: &str) -> Vec<VocabularyEntry> {
    let normalized = normalize_readable_text(text)
        .replace("｜", "|")
        .replace("∣", "|")
        .replace("ǀ", "|");
    if !normalized.contains('|') {
        return Vec::new();
    }

    let mut entries = Vec::new();
    for chunk in normalized.split("||") {
        let parts = chunk
            .split('|')
            .map(clean_vocab_field)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        if parts.len() < 3 {
            continue;
        }

        let mut index = 0;
        while index + 2 < parts.len() {
            let term = clean_vocab_field(&parts[index]);
            let pos = clean_vocab_field(&parts[index + 1]);
            let meaning = clean_vocab_field(&parts[index + 2]);
            if term.chars().any(|ch| ch.is_alphabetic()) && is_part_of_speech(&pos) && !meaning.is_empty() {
                let normalized_pos = normalize_part_of_speech(&pos);
                entries.push(VocabularyEntry {
                    term,
                    part_of_speech: format!("{}.", normalized_pos),
                    meaning,
                });
                index += 3;
            } else {
                index += 1;
            }
        }
    }

    let useful = entries
        .iter()
        .filter(|entry| entry.meaning.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)))
        .count();
    if useful >= 4 { entries } else { Vec::new() }
}

fn detect_vocabulary_entries(text: &str) -> Vec<VocabularyEntry> {
    let pipe_entries = detect_pipe_vocabulary_entries(text);
    if !pipe_entries.is_empty() {
        return pipe_entries;
    }

    let normalized = normalize_readable_text(text);
    let regex = vocabulary_regex();
    let matches = regex.find_iter(&normalized).collect::<Vec<_>>();
    if matches.len() < 6 {
        return Vec::new();
    }

    let mut entries = Vec::new();
    for (index, matched) in matches.iter().enumerate() {
        let Some(captures) = regex.captures(matched.as_str()) else {
            continue;
        };
        let term = captures.get(1).map(|item| item.as_str()).unwrap_or_default().trim().to_string();
        let part_of_speech = captures.get(2).map(|item| format!("{}.", item.as_str())).unwrap_or_default();
        let meaning_start = matched.end();
        let meaning_end = matches.get(index + 1).map(|next| next.start()).unwrap_or(normalized.len());
        let meaning = normalized[meaning_start..meaning_end]
            .trim()
            .trim_matches(|ch| matches!(ch, ',' | '，' | ';' | '；' | '、'))
            .trim()
            .to_string();
        if !term.is_empty() && !meaning.is_empty() {
            entries.push(VocabularyEntry { term, part_of_speech, meaning });
        }
    }

    let useful = entries
        .iter()
        .filter(|entry| entry.meaning.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)))
        .count();
    if useful >= 6 { entries } else { Vec::new() }
}

fn readable_html_from_text(title: &str, text: &str) -> String {
    let entries = detect_vocabulary_entries(text);
    if !entries.is_empty() {
        let mut rows = String::new();
        for entry in entries {
            rows.push_str(&format!(
                "<tr><td class=\"term\">{}</td><td class=\"pos\">{}</td><td>{}</td></tr>\n",
                escape_html(&entry.term),
                escape_html(&entry.part_of_speech),
                escape_html(&entry.meaning)
            ));
        }
        return wrap_html(title, &format!(
            "<h1>{}</h1>\n<table class=\"vocab-table\"><thead><tr><th>单词/术语</th><th>词性</th><th>释义</th></tr></thead><tbody>\n{}</tbody></table>",
            escape_html(title),
            rows
        ));
    }

    let paragraphs = split_readable_paragraphs(text)
        .into_iter()
        .map(|paragraph| {
            if paragraph.starts_with("# ") {
                format!("<h1>{}</h1>", escape_html(paragraph.trim_start_matches("# ")))
            } else if paragraph.starts_with("## ") {
                format!("<h2>{}</h2>", escape_html(paragraph.trim_start_matches("## ")))
            } else {
                format!("<p>{}</p>", escape_html(&paragraph))
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    wrap_html(title, &paragraphs)
}

fn readable_markdown_from_text(title: &str, text: &str) -> String {
    let entries = detect_vocabulary_entries(text);
    if !entries.is_empty() {
        let mut output = format!("# {title}\n\n| 单词/术语 | 词性 | 释义 |\n|---|---|---|\n");
        for entry in entries {
            output.push_str(&format!(
                "| {} | {} | {} |\n",
                entry.term.replace('|', "\\|"),
                entry.part_of_speech.replace('|', "\\|"),
                entry.meaning.replace('|', "\\|")
            ));
        }
        return output;
    }

    let mut output = format!("# {title}\n\n");
    for paragraph in split_readable_paragraphs(text) {
        output.push_str(&paragraph_to_markdown(&paragraph));
        output.push_str("\n\n");
    }
    output.trim_end().to_string() + "\n"
}

fn markdown_to_html(text: &str) -> String {
    let mut html = Vec::new();
    let mut in_list = false;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("# ") {
            if in_list {
                html.push("</ul>".to_string());
                in_list = false;
            }
            html.push(format!("<h1>{}</h1>", escape_html(trimmed.trim_start_matches("# "))));
        } else if trimmed.starts_with("## ") {
            if in_list {
                html.push("</ul>".to_string());
                in_list = false;
            }
            html.push(format!("<h2>{}</h2>", escape_html(trimmed.trim_start_matches("## "))));
        } else if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            if !in_list {
                html.push("<ul>".to_string());
                in_list = true;
            }
            html.push(format!("<li>{}</li>", escape_html(&trimmed[2..])));
        } else if trimmed.is_empty() {
            if in_list {
                html.push("</ul>".to_string());
                in_list = false;
            }
        } else {
            if in_list {
                html.push("</ul>".to_string());
                in_list = false;
            }
            html.push(format!("<p>{}</p>", escape_html(trimmed)));
        }
    }

    if in_list {
        html.push("</ul>".to_string());
    }
    wrap_html("Markdown Export", &html.join("\n"))
}

fn compact_command_output(text: &str) -> String {
    const MAX_LINES: usize = 24;
    const MAX_LINE_CHARS: usize = 600;

    let mut lines: Vec<String> = text
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            let mut output: String = trimmed.chars().take(MAX_LINE_CHARS).collect();
            if trimmed.chars().count() > MAX_LINE_CHARS {
                output.push_str("...");
            }
            output
        })
        .filter(|line| !line.is_empty())
        .collect();

    if lines.len() > MAX_LINES {
        let omitted = lines.len() - MAX_LINES + 1;
        lines.truncate(MAX_LINES - 1);
        lines.push(format!("Command output truncated: {omitted} lines omitted."));
    }

    lines.join("\n")
}

fn active_children() -> &'static Mutex<BTreeSet<u32>> {
    ACTIVE_CHILDREN.get_or_init(|| Mutex::new(BTreeSet::new()))
}

fn register_child(pid: u32) {
    if let Ok(mut children) = active_children().lock() {
        children.insert(pid);
    }
}

fn unregister_child(pid: u32) {
    if let Ok(mut children) = active_children().lock() {
        children.remove(&pid);
    }
}

fn cancel_error() -> String {
    "转换已被紧急停止。".to_string()
}

fn ensure_not_cancelled() -> Result<(), String> {
    if CANCEL_REQUESTED.load(Ordering::SeqCst) {
        Err(cancel_error())
    } else {
        Ok(())
    }
}

fn command_no_window(command: &mut Command) {
    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }
}

fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut command = Command::new("taskkill");
        command_no_window(&mut command);
        let _ = command
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output();
    }

    #[cfg(not(windows))]
    {
        let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).output();
    }
}

fn terminate_active_children() -> usize {
    let pids = active_children()
        .lock()
        .map(|children| children.iter().copied().collect::<Vec<_>>())
        .unwrap_or_default();
    for pid in &pids {
        kill_process_tree(*pid);
    }
    pids.len()
}

fn run_external(binary: &str, args: &[String]) -> Result<Vec<String>, String> {
    ensure_not_cancelled()?;
    let resolved = resolve_binary(binary);
    let mut command = Command::new(&resolved);
    command_no_window(&mut command);
    if binary == "ffmpeg" {
        command.args(["-hide_banner", "-loglevel", "error"]);
    }
    command.args(args);
    if binary == "magick" {
        if let Some(magick_dir) = Path::new(&resolved).parent() {
            let existing_path = std::env::var("PATH").unwrap_or_default();
            command.env("PATH", format!("{};{}", magick_dir.to_string_lossy(), existing_path));
            command.env("MAGICK_HOME", magick_dir);
            command.env("MAGICK_CONFIGURE_PATH", magick_dir);
            let coder_dir = magick_dir.join("modules").join("coders");
            if coder_dir.exists() {
                command.env("MAGICK_CODER_MODULE_PATH", coder_dir);
            }
        }
    }
    if binary == "tesseract" {
        if let Some(tessdata_dir) = bundled_tessdata_dir() {
            command.env("TESSDATA_PREFIX", tessdata_dir);
        }
    }
    let child = command
        .spawn()
        .map_err(|err| format!("Failed to start {binary}. Put {} under tools/bin or install it on PATH. Details: {err}", tool_file_name(binary)))?;
    let pid = child.id();
    register_child(pid);
    let output = child
        .wait_with_output()
        .map_err(|err| format!("Failed while waiting for {binary}: {err}"));
    unregister_child(pid);
    let output = output?;
    ensure_not_cancelled()?;
    let stdout = compact_command_output(&String::from_utf8_lossy(&output.stdout));
    let stderr = compact_command_output(&String::from_utf8_lossy(&output.stderr));
    if output.status.success() {
        Ok(vec![stdout, stderr].into_iter().filter(|item| !item.is_empty()).collect())
    } else {
        Err(format!(
            "{binary} failed: {}",
            if stderr.is_empty() { stdout } else { stderr }
        ))
    }
}

fn bundled_tessdata_dir() -> Option<PathBuf> {
    bundled_tool_candidates("tesseract")
        .into_iter()
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .flat_map(|dir| {
            [
                dir.join("tessdata"),
                dir.parent()
                    .unwrap_or(&dir)
                    .join("tesseract-languages"),
                dir.parent()
                    .unwrap_or(&dir)
                    .join("tesseract")
                    .join("tessdata"),
            ]
        })
        .find(|path| path.join("eng.traineddata").exists())
}

fn success(input: &Path, output: PathBuf, summary: String, mut log: Vec<String>) -> DesktopTaskResult {
    log.insert(0, summary.clone());
    DesktopTaskResult {
        ok: true,
        input_path: input.to_string_lossy().to_string(),
        output_name: output.file_name().map(|name| name.to_string_lossy().to_string()),
        output_path: Some(output.to_string_lossy().to_string()),
        summary,
        log,
    }
}

fn failure(input_path: &str, message: String) -> DesktopTaskResult {
    DesktopTaskResult {
        ok: false,
        input_path: input_path.to_string(),
        output_path: None,
        output_name: None,
        summary: message.clone(),
        log: vec![message],
    }
}

fn execute_task(task: DesktopTaskInput) -> DesktopTaskResult {
    match execute_task_inner(&task) {
        Ok(result) => result,
        Err(message) => failure(&task.input_path, message),
    }
}

fn execute_task_inner(task: &DesktopTaskInput) -> Result<DesktopTaskResult, String> {
    let input = PathBuf::from(&task.input_path);
    if !input.exists() {
        return Err("Input file does not exist.".to_string());
    }
    if input.is_dir() && !matches!(task.tool_id.as_str(), "archive-to-zip" | "archive-to-7z") {
        return Err("当前输入是文件夹，不能按普通文件读取。请改用“文件夹压缩 ZIP”或“文件夹压缩 7Z”。".to_string());
    }

    match task.tool_id.as_str() {
        "json-pretty" => {
            let output = output_path(&input, &task.output_dir, "pretty.json")?;
            let value: serde_json::Value = serde_json::from_str(&read_text(&input)?).map_err(|err| err.to_string())?;
            write_text(&output, &(serde_json::to_string_pretty(&value).map_err(|err| err.to_string())? + "\n"))?;
            Ok(success(&input, output, "JSON formatted.".to_string(), vec![]))
        }
        "json-minify" => {
            let output = output_path(&input, &task.output_dir, "min.json")?;
            let value: serde_json::Value = serde_json::from_str(&read_text(&input)?).map_err(|err| err.to_string())?;
            write_text(&output, &serde_json::to_string(&value).map_err(|err| err.to_string())?)?;
            Ok(success(&input, output, "JSON minified.".to_string(), vec![]))
        }
        "csv-to-json" => {
            let output = output_path(&input, &task.output_dir, "json")?;
            write_text(&output, &(csv_to_json(&read_text(&input)?)? + "\n"))?;
            Ok(success(&input, output, "CSV converted to JSON.".to_string(), vec![]))
        }
        "json-to-csv" => {
            let output = output_path(&input, &task.output_dir, "csv")?;
            write_text(&output, &json_to_csv(&read_text(&input)?)?)?;
            Ok(success(&input, output, "JSON converted to CSV.".to_string(), vec![]))
        }
        "csv-to-tsv" => {
            let output = output_path(&input, &task.output_dir, "tsv")?;
            write_text(&output, &csv_to_tsv(&read_text(&input)?))?;
            Ok(success(&input, output, "CSV converted to TSV.".to_string(), vec![]))
        }
        "tsv-to-csv" => {
            let output = output_path(&input, &task.output_dir, "csv")?;
            write_text(&output, &tsv_to_csv(&read_text(&input)?))?;
            Ok(success(&input, output, "TSV converted to CSV.".to_string(), vec![]))
        }
        "json-to-ndjson" => {
            let output = output_path(&input, &task.output_dir, "ndjson")?;
            write_text(&output, &json_to_ndjson(&read_text(&input)?)?)?;
            Ok(success(&input, output, "JSON converted to NDJSON.".to_string(), vec![]))
        }
        "ndjson-to-json" => {
            let output = output_path(&input, &task.output_dir, "json")?;
            write_text(&output, &(ndjson_to_json(&read_text(&input)?)? + "\n"))?;
            Ok(success(&input, output, "NDJSON converted to JSON.".to_string(), vec![]))
        }
        "json-to-yaml" => {
            let output = output_path(&input, &task.output_dir, "yaml")?;
            write_text(&output, &(json_to_yaml(&read_text(&input)?)? + "\n"))?;
            Ok(success(&input, output, "JSON converted to YAML.".to_string(), vec![]))
        }
        "json-to-xml" => {
            let output = output_path(&input, &task.output_dir, "xml")?;
            write_text(&output, &(json_to_xml(&read_text(&input)?)? + "\n"))?;
            Ok(success(&input, output, "JSON converted to XML.".to_string(), vec![]))
        }
        "xml-to-text" => {
            let output = output_path(&input, &task.output_dir, "txt")?;
            write_text(&output, &(html_to_text(&read_text(&input)?) + "\n"))?;
            Ok(success(&input, output, "XML converted to text.".to_string(), vec![]))
        }
        "markdown-to-html" => {
            let output = output_path(&input, &task.output_dir, "html")?;
            write_text(&output, &markdown_to_html(&read_text(&input)?))?;
            Ok(success(&input, output, "Markdown converted to HTML.".to_string(), vec![]))
        }
        "text-to-docx" => {
            let output = output_path(&input, &task.output_dir, "docx")?;
            let log = text_to_docx(&input, &output)?;
            Ok(success(&input, output, "Text converted to readable DOCX.".to_string(), log))
        }
        "markdown-to-docx" | "markdown-to-odt" | "markdown-to-rtf" | "markdown-to-epub" | "markdown-to-pptx" | "html-to-docx" | "docx-to-html" | "docx-to-markdown" | "docx-to-text" | "docx-to-epub" | "html-to-markdown" => {
            let (suffix, extra_args): (&str, Vec<String>) = match task.tool_id.as_str() {
                "markdown-to-docx" | "html-to-docx" => ("docx", vec![]),
                "markdown-to-odt" => ("odt", vec![]),
                "markdown-to-rtf" => ("rtf", vec![]),
                "markdown-to-epub" => ("epub", vec![]),
                "markdown-to-pptx" => ("pptx", vec![]),
                "docx-to-html" => ("html", vec!["-s".to_string()]),
                "docx-to-markdown" | "html-to-markdown" => ("md", vec!["-t".to_string(), "markdown".to_string()]),
                "docx-to-text" => ("txt", vec!["-t".to_string(), "plain".to_string()]),
                "docx-to-epub" => ("epub", vec![]),
                _ => ("out", vec![]),
            };
            let output = output_path(&input, &task.output_dir, suffix)?;
            let mut args = vec![input.to_string_lossy().to_string()];
            args.extend(extra_args);
            args.extend(["-o".to_string(), output.to_string_lossy().to_string()]);
            if suffix == "docx" {
                args.extend(pandoc_docx_style_args());
            }
            let log = run_external("pandoc", &args)?;
            Ok(success(&input, output, format!("Document converted to {suffix}."), log))
        }
        "text-to-html" => {
            let output = output_path(&input, &task.output_dir, "html")?;
            write_text(&output, &readable_html_from_text("Text Export", &read_text(&input)?))?;
            Ok(success(&input, output, "Text converted to HTML.".to_string(), vec![]))
        }
        "html-to-text" => {
            let output = output_path(&input, &task.output_dir, "txt")?;
            write_text(&output, &(html_to_text(&read_text(&input)?) + "\n"))?;
            Ok(success(&input, output, "HTML converted to text.".to_string(), vec![]))
        }
        "text-to-lines" => {
            let output = output_path(&input, &task.output_dir, "lines.txt")?;
            write_text(&output, &(text_to_lines(&read_text(&input)?) + "\n"))?;
            Ok(success(&input, output, "Line numbers added.".to_string(), vec![]))
        }
        "text-sort-asc" => {
            let output = output_path(&input, &task.output_dir, "sorted.txt")?;
            write_text(&output, &(text_sort_asc(&read_text(&input)?) + "\n"))?;
            Ok(success(&input, output, "Lines sorted ascending.".to_string(), vec![]))
        }
        "text-dedupe-lines" => {
            let output = output_path(&input, &task.output_dir, "dedupe.txt")?;
            write_text(&output, &(text_dedupe_lines(&read_text(&input)?) + "\n"))?;
            Ok(success(&input, output, "Duplicate lines removed.".to_string(), vec![]))
        }
        "text-word-count" => {
            let output = output_path(&input, &task.output_dir, "stats.json")?;
            let text = read_text(&input)?;
            let byte_len = fs::metadata(&input).map_err(|err| format!("Failed to read metadata: {err}"))?.len();
            write_text(&output, &(text_stats(&text, byte_len)? + "\n"))?;
            Ok(success(&input, output, "Text statistics generated.".to_string(), vec![]))
        }
        "text-uppercase" => {
            let output = output_path(&input, &task.output_dir, "upper.txt")?;
            write_text(&output, &(read_text(&input)?.to_uppercase() + "\n"))?;
            Ok(success(&input, output, "Text converted to uppercase.".to_string(), vec![]))
        }
        "text-lowercase" => {
            let output = output_path(&input, &task.output_dir, "lower.txt")?;
            write_text(&output, &(read_text(&input)?.to_lowercase() + "\n"))?;
            Ok(success(&input, output, "Text converted to lowercase.".to_string(), vec![]))
        }
        "text-trim-lines" => {
            let output = output_path(&input, &task.output_dir, "trimmed.txt")?;
            let text = read_text(&input)?;
            let trimmed = text.lines().map(str::trim).collect::<Vec<_>>().join("\n");
            write_text(&output, &(trimmed + "\n"))?;
            Ok(success(&input, output, "Line whitespace trimmed.".to_string(), vec![]))
        }
        "text-reverse-lines" => {
            let output = output_path(&input, &task.output_dir, "reversed.txt")?;
            write_text(&output, &(text_reverse_lines(&read_text(&input)?) + "\n"))?;
            Ok(success(&input, output, "Lines reversed.".to_string(), vec![]))
        }
        "slugify-text" => {
            let output = output_path(&input, &task.output_dir, "slug.txt")?;
            write_text(&output, &(slugify_text(&read_text(&input)?) + "\n"))?;
            Ok(success(&input, output, "Slug generated.".to_string(), vec![]))
        }
        "base64-encode" => {
            let output = output_path(&input, &task.output_dir, "base64.txt")?;
            let bytes = fs::read(&input).map_err(|err| format!("Failed to read input file: {err}"))?;
            write_text(&output, &(general_purpose::STANDARD.encode(bytes) + "\n"))?;
            Ok(success(&input, output, "File encoded as Base64.".to_string(), vec![]))
        }
        "base64-decode" => {
            let output = output_path(&input, &task.output_dir, "decoded")?;
            let text = read_text(&input)?;
            let bytes = general_purpose::STANDARD
                .decode(text.split_whitespace().collect::<String>())
                .map_err(|err| format!("Invalid Base64 input: {err}"))?;
            fs::write(&output, bytes).map_err(|err| format!("Failed to write decoded output: {err}"))?;
            Ok(success(&input, output, "Base64 decoded.".to_string(), vec![]))
        }
        "url-encode" => {
            let output = output_path(&input, &task.output_dir, "urlencoded.txt")?;
            write_text(&output, &(url_encode(&read_text(&input)?) + "\n"))?;
            Ok(success(&input, output, "URL encoded.".to_string(), vec![]))
        }
        "url-decode" => {
            let output = output_path(&input, &task.output_dir, "urldecoded.txt")?;
            write_text(&output, &(url_decode(&read_text(&input)?)? + "\n"))?;
            Ok(success(&input, output, "URL decoded.".to_string(), vec![]))
        }
        "hex-encode" => {
            let output = output_path(&input, &task.output_dir, "hex.txt")?;
            let bytes = fs::read(&input).map_err(|err| format!("Failed to read input file: {err}"))?;
            write_text(&output, &(hex_encode(&bytes) + "\n"))?;
            Ok(success(&input, output, "File encoded as hex.".to_string(), vec![]))
        }
        "hex-decode" => {
            let output = output_path(&input, &task.output_dir, "decoded")?;
            let bytes = hex_decode(&read_text(&input)?)?;
            fs::write(&output, bytes).map_err(|err| format!("Failed to write decoded output: {err}"))?;
            Ok(success(&input, output, "Hex decoded.".to_string(), vec![]))
        }
        "srt-to-vtt" => {
            let output = output_path(&input, &task.output_dir, "vtt")?;
            write_text(&output, &srt_to_vtt(&read_text(&input)?))?;
            Ok(success(&input, output, "SRT converted to VTT.".to_string(), vec![]))
        }
        "vtt-to-srt" => {
            let output = output_path(&input, &task.output_dir, "srt")?;
            write_text(&output, &(vtt_to_srt(&read_text(&input)?) + "\n"))?;
            Ok(success(&input, output, "VTT converted to SRT.".to_string(), vec![]))
        }
        "sha256" => {
            let output = output_path(&input, &task.output_dir, "sha256.txt")?;
            let bytes = fs::read(&input).map_err(|err| format!("Failed to read input file: {err}"))?;
            let digest = Sha256::digest(&bytes);
            let filename = input.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
            write_text(&output, &format!("{:x}  {}\n", digest, filename))?;
            Ok(success(&input, output, "SHA-256 calculated.".to_string(), vec![]))
        }
        "md5" => {
            let output = output_path(&input, &task.output_dir, "md5.txt")?;
            let bytes = fs::read(&input).map_err(|err| format!("Failed to read input file: {err}"))?;
            let digest = md5::compute(&bytes);
            let filename = input.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
            write_text(&output, &format!("{:x}  {}\n", digest, filename))?;
            Ok(success(&input, output, "MD5 calculated.".to_string(), vec![]))
        }
        "image-to-png" | "image-to-jpg" | "image-to-webp" | "image-to-pdf" => {
            let suffix = match task.tool_id.as_str() {
                "image-to-png" => "png",
                "image-to-jpg" => "jpg",
                "image-to-pdf" => "pdf",
                _ => "webp",
            };
            let output = output_path(&input, &task.output_dir, suffix)?;
            let args = vec![input.to_string_lossy().to_string(), output.to_string_lossy().to_string()];
            let log = run_external("magick", &args)?;
            Ok(success(&input, output, format!("Image converted to {suffix}."), log))
        }
        "image-resize-1080" => {
            let output = output_path(&input, &task.output_dir, "1080.png")?;
            let args = vec![
                input.to_string_lossy().to_string(),
                "-resize".to_string(),
                "1080x1080>".to_string(),
                output.to_string_lossy().to_string(),
            ];
            let log = run_external("magick", &args)?;
            Ok(success(&input, output, "Image resized to fit 1080px.".to_string(), log))
        }
        "image-grayscale" => {
            let output = output_path(&input, &task.output_dir, "gray.png")?;
            let args = vec![
                input.to_string_lossy().to_string(),
                "-colorspace".to_string(),
                "Gray".to_string(),
                output.to_string_lossy().to_string(),
            ];
            let log = run_external("magick", &args)?;
            Ok(success(&input, output, "Image converted to grayscale.".to_string(), log))
        }
        "video-to-mp3" => {
            let output = output_path(&input, &task.output_dir, "mp3")?;
            let args = vec![
                "-y".to_string(),
                "-i".to_string(),
                input.to_string_lossy().to_string(),
                "-vn".to_string(),
                "-codec:a".to_string(),
                "libmp3lame".to_string(),
                "-q:a".to_string(),
                "2".to_string(),
                output.to_string_lossy().to_string(),
            ];
            let log = run_external("ffmpeg", &args)?;
            Ok(success(&input, output, "Video audio extracted to MP3.".to_string(), log))
        }
        "video-to-gif" => {
            let output = output_path(&input, &task.output_dir, "gif")?;
            let args = vec![
                "-y".to_string(),
                "-i".to_string(),
                input.to_string_lossy().to_string(),
                "-vf".to_string(),
                "fps=12,scale=720:-1:flags=lanczos".to_string(),
                output.to_string_lossy().to_string(),
            ];
            let log = run_external("ffmpeg", &args)?;
            Ok(success(&input, output, "Video converted to GIF.".to_string(), log))
        }
        "video-to-mp4" => {
            let output = output_path(&input, &task.output_dir, "mp4")?;
            let args = vec![
                "-y".to_string(),
                "-i".to_string(),
                input.to_string_lossy().to_string(),
                "-c:v".to_string(),
                "libx264".to_string(),
                "-c:a".to_string(),
                "aac".to_string(),
                output.to_string_lossy().to_string(),
            ];
            let log = run_external("ffmpeg", &args)?;
            Ok(success(&input, output, "Video converted to MP4.".to_string(), log))
        }
        "audio-to-wav" => {
            let output = output_path(&input, &task.output_dir, "wav")?;
            let args = vec!["-y".to_string(), "-i".to_string(), input.to_string_lossy().to_string(), output.to_string_lossy().to_string()];
            let log = run_external("ffmpeg", &args)?;
            Ok(success(&input, output, "Audio converted to WAV.".to_string(), log))
        }
        "audio-to-mp3" => {
            let output = output_path(&input, &task.output_dir, "mp3")?;
            let args = vec![
                "-y".to_string(),
                "-i".to_string(),
                input.to_string_lossy().to_string(),
                "-codec:a".to_string(),
                "libmp3lame".to_string(),
                "-q:a".to_string(),
                "2".to_string(),
                output.to_string_lossy().to_string(),
            ];
            let log = run_external("ffmpeg", &args)?;
            Ok(success(&input, output, "Audio converted to MP3.".to_string(), log))
        }
        "audio-to-ogg" => {
            let output = output_path(&input, &task.output_dir, "ogg")?;
            let args = vec!["-y".to_string(), "-i".to_string(), input.to_string_lossy().to_string(), output.to_string_lossy().to_string()];
            let log = run_external("ffmpeg", &args)?;
            Ok(success(&input, output, "Audio converted to OGG.".to_string(), log))
        }
        "video-frame-png" => {
            let output = output_path(&input, &task.output_dir, "frame.png")?;
            let args = vec![
                "-y".to_string(),
                "-i".to_string(),
                input.to_string_lossy().to_string(),
                "-frames:v".to_string(),
                "1".to_string(),
                output.to_string_lossy().to_string(),
            ];
            let log = run_external("ffmpeg", &args)?;
            Ok(success(&input, output, "Video first frame extracted.".to_string(), log))
        }
        "markdown-to-pdf" => {
            let dir = output_dir_for(&input, &task.output_dir)?;
            let output = output_path_with_stem(&dir, &base_name(&input), "pdf")?;
            let work_dir = temporary_work_dir("markdown-pdf")?;
            let result = (|| {
                let temp_md = temporary_output_path(&work_dir, "md");
                let temp_docx = temporary_output_path(&work_dir, "docx");
                let source_text = read_text(&input)?;
                write_text(&temp_md, &readable_markdown_from_text(&base_name(&input), &source_text))?;
                let mut pandoc_args = vec![
                    temp_md.to_string_lossy().to_string(),
                    "-o".to_string(),
                    temp_docx.to_string_lossy().to_string(),
                ];
                pandoc_args.extend(pandoc_docx_style_args());
                let mut log = run_external("pandoc", &pandoc_args)?;

                let before_pdf = snapshot_files_with_extension(&work_dir, "pdf");
                let soffice_args = vec![
                    "--headless".to_string(),
                    "--convert-to".to_string(),
                    "pdf".to_string(),
                    "--outdir".to_string(),
                    work_dir.to_string_lossy().to_string(),
                    temp_docx.to_string_lossy().to_string(),
                ];
                let mut soffice_log = run_external("soffice", &soffice_args)?;
                log.append(&mut soffice_log);

                let generated_pdf = find_generated_file(&work_dir, &temp_docx.with_extension("pdf"), &before_pdf, "pdf", "LibreOffice")?;
                finalize_generated_file(&generated_pdf, &output, "PDF")?;
                Ok(success(&input, output.clone(), "Markdown converted to PDF.".to_string(), log))
            })();
            cleanup_work_dir(&work_dir);
            result
        }
        "docx-to-pdf" => {
            let dir = output_dir_for(&input, &task.output_dir)?;
            let (output, log) = libreoffice_convert(&input, &dir, "pdf", "pdf")?;
            Ok(success(&input, output, "Document converted to PDF.".to_string(), log))
        }
        "office-to-docx" | "office-to-odt" | "office-to-rtf" | "pptx-to-pdf" | "pptx-to-html" | "pptx-to-odp" | "xlsx-to-pdf" | "xlsx-to-html" | "xlsx-to-csv" | "xlsx-to-ods" | "csv-to-xlsx" => {
            let dir = output_dir_for(&input, &task.output_dir)?;
            let (format, suffix, summary) = match task.tool_id.as_str() {
                "office-to-docx" => ("docx", "docx", "Document converted to DOCX."),
                "office-to-odt" => ("odt", "odt", "Document converted to ODT."),
                "office-to-rtf" => ("rtf", "rtf", "Document converted to RTF."),
                "pptx-to-pdf" => ("pdf", "pdf", "Presentation converted to PDF."),
                "pptx-to-html" => ("html", "html", "Presentation converted to HTML."),
                "pptx-to-odp" => ("odp", "odp", "Presentation converted to ODP."),
                "xlsx-to-pdf" => ("pdf", "pdf", "Spreadsheet converted to PDF."),
                "xlsx-to-html" => ("html", "html", "Spreadsheet converted to HTML."),
                "xlsx-to-csv" => ("csv", "csv", "Spreadsheet converted to CSV."),
                "xlsx-to-ods" => ("ods", "ods", "Spreadsheet converted to ODS."),
                "csv-to-xlsx" => ("xlsx", "xlsx", "CSV converted to XLSX."),
                _ => ("pdf", "pdf", "Office file converted."),
            };
            let (output, log) = libreoffice_convert(&input, &dir, format, suffix)?;
            Ok(success(&input, output, summary.to_string(), log))
        }
        "pdf-to-text" => {
            let output = output_path(&input, &task.output_dir, "txt")?;
            let args = vec![input.to_string_lossy().to_string(), output.to_string_lossy().to_string()];
            let log = run_external("pdftotext", &args)?;
            Ok(success(&input, output, "PDF text extracted.".to_string(), log))
        }
        "pdf-to-png" => {
            let dir = output_dir_for(&input, &task.output_dir)?;
            let prefix = dir.join(base_name(&input));
            let args = vec![
                "-png".to_string(),
                input.to_string_lossy().to_string(),
                prefix.to_string_lossy().to_string(),
            ];
            let log = run_external("pdftoppm", &args)?;
            Ok(success(&input, dir, "PDF rendered to PNG pages.".to_string(), log))
        }
        "pdf-to-jpg" => {
            let dir = output_dir_for(&input, &task.output_dir)?;
            let prefix = dir.join(base_name(&input));
            let args = vec![
                "-jpeg".to_string(),
                input.to_string_lossy().to_string(),
                prefix.to_string_lossy().to_string(),
            ];
            let log = run_external("pdftoppm", &args)?;
            Ok(success(&input, dir, "PDF rendered to JPG pages.".to_string(), log))
        }
        "pdf-to-svg" => {
            let dir = output_dir_for(&input, &task.output_dir)?;
            let prefix = dir.join(base_name(&input));
            let args = vec![
                "-svg".to_string(),
                input.to_string_lossy().to_string(),
                prefix.to_string_lossy().to_string(),
            ];
            let log = run_external("pdftocairo", &args)?;
            Ok(success(&input, dir, "PDF rendered to SVG pages.".to_string(), log))
        }
        "pdf-extract-images" => {
            let dir = output_dir_for(&input, &task.output_dir)?.join(format!("{}-images", base_name(&input)));
            fs::create_dir_all(&dir).map_err(|err| format!("Failed to create image extraction directory: {err}"))?;
            let prefix = dir.join(base_name(&input));
            let args = vec![
                "-all".to_string(),
                input.to_string_lossy().to_string(),
                prefix.to_string_lossy().to_string(),
            ];
            let log = run_external("pdfimages", &args)?;
            Ok(success(&input, dir, "PDF images extracted.".to_string(), log))
        }
        "pdf-to-html" => {
            let dir = output_dir_for(&input, &task.output_dir)?;
            let output = output_path_with_stem(&dir, &base_name(&input), "html")?;
            let work_dir = temporary_work_dir("pdf-html")?;
            let result = (|| {
                let temp_output = temporary_output_path(&work_dir, "html");
                let before_html = snapshot_files_with_extension(&work_dir, "html");
                let args = vec![
                    "-q".to_string(),
                    "-s".to_string(),
                    "-noframes".to_string(),
                    "-i".to_string(),
                    input.to_string_lossy().to_string(),
                    temp_output.to_string_lossy().to_string(),
                ];
                let log = run_external("pdftohtml", &args)?;
                let generated_html = find_generated_file(&work_dir, &temp_output, &before_html, "html", "pdftohtml")?;
                finalize_generated_file(&generated_html, &output, "HTML")?;
                polish_pdf_html(&output)?;
                Ok(success(&input, output.clone(), "PDF converted to HTML.".to_string(), log))
            })();
            cleanup_work_dir(&work_dir);
            result
        }
        "pdf-to-docx" => {
            let output = output_path(&input, &task.output_dir, "docx")?;
            let work_dir = temporary_work_dir("pdf-docx")?;
            let result = (|| {
                let temp_text = temporary_output_path(&work_dir, "txt");
                let temp_md = temporary_output_path(&work_dir, "md");
                let extract_args = vec![
                    "-layout".to_string(),
                    input.to_string_lossy().to_string(),
                    temp_text.to_string_lossy().to_string(),
                ];
                let mut log = run_external("pdftotext", &extract_args)?;
                let text = read_text(&temp_text)?;
                write_text(&temp_md, &readable_markdown_from_text(&base_name(&input), &text))?;
                let mut docx_args = vec![temp_md.to_string_lossy().to_string(), "-o".to_string(), output.to_string_lossy().to_string()];
                docx_args.extend(["--wrap=none".to_string()]);
                docx_args.extend(pandoc_docx_style_args());
                let mut docx_log = run_external("pandoc", &docx_args)?;
                log.append(&mut docx_log);
                Ok(success(&input, output.clone(), "PDF converted to readable DOCX.".to_string(), log))
            })();
            cleanup_work_dir(&work_dir);
            result
        }
        "pdf-to-epub" => {
            let output = output_path(&input, &task.output_dir, "epub")?;
            let args = vec![input.to_string_lossy().to_string(), output.to_string_lossy().to_string()];
            let log = run_external("ebook-convert", &args)?;
            Ok(success(&input, output, "PDF converted to epub.".to_string(), log))
        }
        "pdf-to-markdown" => {
            let output = output_path(&input, &task.output_dir, "md")?;
            let work_dir = temporary_work_dir("pdf-markdown")?;
            let result = (|| {
                let temp_text = temporary_output_path(&work_dir, "txt");
                let args = vec![input.to_string_lossy().to_string(), temp_text.to_string_lossy().to_string()];
                let log = run_external("pdftotext", &args)?;
                let text = read_text(&temp_text)?;
                write_text(&output, &readable_markdown_from_text(&base_name(&input), &text))?;
                Ok(success(&input, output.clone(), "PDF text extracted to Markdown.".to_string(), log))
            })();
            cleanup_work_dir(&work_dir);
            result
        }
        "ocr-image-to-text" => {
            let output = output_path(&input, &task.output_dir, "ocr.txt")?;
            let stem = output.with_extension("");
            let args = vec![
                input.to_string_lossy().to_string(),
                stem.to_string_lossy().to_string(),
                "-l".to_string(),
                "eng+chi_sim".to_string(),
            ];
            let log = run_external("tesseract", &args)?;
            Ok(success(&input, output, "OCR text extracted.".to_string(), log))
        }
        "ocr-image-to-docx" => {
            let dir = output_dir_for(&input, &task.output_dir)?;
            let text_output = output_path_with_stem(&dir, &format!("{}-ocr", base_name(&input)), "txt")?;
            let stem = text_output.with_extension("");
            let args = vec![
                input.to_string_lossy().to_string(),
                stem.to_string_lossy().to_string(),
                "-l".to_string(),
                "eng+chi_sim".to_string(),
            ];
            let mut log = run_external("tesseract", &args)?;
            let output = output_path_with_stem(&dir, &base_name(&input), "ocr.docx")?;
            let mut docx_log = text_to_docx(&text_output, &output)?;
            log.append(&mut docx_log);
            let _ = fs::remove_file(&text_output);
            Ok(success(&input, output, "OCR text extracted to DOCX.".to_string(), log))
        }
        "pdf-ocr-to-text" | "pdf-ocr-to-docx" => {
            let work_dir = temporary_work_dir("pdf-ocr")?;
            let result = (|| {
                let page_prefix = work_dir.join("page");
                let render_args = vec![
                    "-r".to_string(),
                    "200".to_string(),
                    "-png".to_string(),
                    input.to_string_lossy().to_string(),
                    page_prefix.to_string_lossy().to_string(),
                ];
                let mut log = run_external("pdftoppm", &render_args)?;
                let mut pages = fs::read_dir(&work_dir)
                    .map_err(|err| format!("Failed to read OCR pages: {err}"))?
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.extension().map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("png")).unwrap_or(false))
                    .collect::<Vec<_>>();
                pages.sort();
                if pages.is_empty() {
                    return Err("PDF OCR rendering produced no pages.".to_string());
                }

                let mut text = String::new();
                for (index, page) in pages.iter().enumerate() {
                    let page_stem = work_dir.join(format!("ocr-page-{}", index + 1));
                    let ocr_args = vec![
                        page.to_string_lossy().to_string(),
                        page_stem.to_string_lossy().to_string(),
                        "-l".to_string(),
                        "eng+chi_sim".to_string(),
                    ];
                    let mut ocr_log = run_external("tesseract", &ocr_args)?;
                    log.append(&mut ocr_log);
                    let page_text_path = page_stem.with_extension("txt");
                    let page_text = read_text(&page_text_path)?;
                    text.push_str(&format!("## Page {}\n\n{}\n\n", index + 1, page_text.trim()));
                }

                if task.tool_id == "pdf-ocr-to-text" {
                    let output = output_path(&input, &task.output_dir, "ocr.txt")?;
                    write_text(&output, &text)?;
                    Ok(success(&input, output, "Scanned PDF OCR text extracted.".to_string(), log))
                } else {
                    let text_output = work_dir.join("ocr.md");
                    write_text(&text_output, &format!("# {}\n\n{}", base_name(&input), text.trim()))?;
                    let output = output_path(&input, &task.output_dir, "ocr.docx")?;
                    let mut docx_log = text_to_docx(&text_output, &output)?;
                    log.append(&mut docx_log);
                    Ok(success(&input, output, "Scanned PDF OCR text extracted to DOCX.".to_string(), log))
                }
            })();
            cleanup_work_dir(&work_dir);
            result
        }
        "ebook-to-epub" | "ebook-to-pdf" => {
            let suffix = if task.tool_id == "ebook-to-epub" { "epub" } else { "pdf" };
            let output = output_path(&input, &task.output_dir, suffix)?;
            let args = vec![input.to_string_lossy().to_string(), output.to_string_lossy().to_string()];
            let log = run_external("ebook-convert", &args)?;
            Ok(success(&input, output, format!("Ebook converted to {suffix}."), log))
        }
        "archive-list" => {
            let output = output_path(&input, &task.output_dir, "archive-list.txt")?;
            let args = vec!["l".to_string(), input.to_string_lossy().to_string()];
            let log = run_external("7z", &args)?;
            write_text(&output, &format!("{}\n", log.join("\n")))?;
            Ok(success(&input, output, "Archive file list exported.".to_string(), vec![]))
        }
        "archive-to-zip" | "archive-to-7z" => {
            let (suffix, format, summary) = if task.tool_id == "archive-to-zip" {
                ("zip", "zip", "Folder compressed to ZIP.")
            } else {
                ("7z", "7z", "Folder compressed to 7Z.")
            };
            let output = output_path(&input, &task.output_dir, suffix)?;
            if output.exists() {
                fs::remove_file(&output).map_err(|err| format!("Failed to replace old archive output: {err}"))?;
            }
            let args = vec![
                "a".to_string(),
                format!("-t{format}"),
                output.to_string_lossy().to_string(),
                input.to_string_lossy().to_string(),
                "-y".to_string(),
            ];
            let log = run_external("7z", &args)?;
            Ok(success(&input, output, summary.to_string(), log))
        }
        "archive-extract" => {
            let dir = output_dir_for(&input, &task.output_dir)?.join(format!("{}-extracted", base_name(&input)));
            fs::create_dir_all(&dir).map_err(|err| format!("Failed to create extract directory: {err}"))?;
            let args = vec!["x".to_string(), input.to_string_lossy().to_string(), format!("-o{}", dir.to_string_lossy()), "-y".to_string()];
            let log = run_external("7z", &args)?;
            Ok(success(&input, dir, "Archive extracted.".to_string(), log))
        }
        other => Err(format!("Unsupported tool id: {other}")),
    }
}

#[tauri::command]
fn get_engine_statuses() -> Vec<EngineStatus> {
    engine_definitions().into_iter().map(probe_engine).collect()
}

#[tauri::command]
fn get_tool_catalog() -> Vec<ToolSpec> {
    tool_catalog()
}

#[tauri::command]
fn analyze_file_path(path: String) -> FileAnalysis {
    let path_ref = Path::new(&path);
    let file_name = path_ref
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.clone());
    let ext = extension(path_ref);
    let metadata = fs::metadata(path_ref).ok();
    let is_directory = metadata.as_ref().map(|meta| meta.is_dir()).unwrap_or(false);
    let size_bytes = metadata.as_ref().map(|meta| meta.len());
    let suggested_tool_ids = if is_directory {
        vec!["archive-to-zip", "archive-to-7z"]
    } else {
        tool_catalog()
            .into_iter()
            .filter(|tool| tool.input_exts.is_empty() || tool.input_exts.iter().any(|item| *item == ext))
            .map(|tool| tool.id)
            .collect()
    };

    let mut warnings = Vec::new();
    if ext.is_empty() {
        warnings.push("No file extension detected.".to_string());
    }
    if !path_ref.exists() {
        warnings.push("Path does not exist on disk; analysis used the file name only.".to_string());
    }

    FileAnalysis {
        file_name,
        extension: ext,
        is_directory,
        size_bytes,
        suggested_tool_ids,
        warnings,
    }
}

#[tauri::command]
async fn run_desktop_task(task: DesktopTaskInput) -> DesktopTaskResult {
    tauri::async_runtime::spawn_blocking(move || execute_task(task))
        .await
        .unwrap_or_else(|err| failure("<background-task>", format!("后台转换任务异常结束：{err}")))
}

#[tauri::command]
async fn run_batch_tasks(tasks: Vec<DesktopTaskInput>) -> Vec<DesktopTaskResult> {
    tauri::async_runtime::spawn_blocking(move || tasks.into_iter().map(execute_task).collect())
        .await
        .unwrap_or_else(|_| Vec::new())
}

#[tauri::command]
fn reset_conversion_cancel() {
    CANCEL_REQUESTED.store(false, Ordering::SeqCst);
}

#[tauri::command]
fn cancel_conversions() -> String {
    CANCEL_REQUESTED.store(true, Ordering::SeqCst);
    let killed = terminate_active_children();
    format!("已请求紧急停止，终止 {killed} 个正在运行的工具进程。")
}

#[tauri::command]
fn reveal_path(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err("Output path does not exist.".to_string());
    }

    if target.is_dir() {
        Command::new("explorer")
            .arg(target.to_string_lossy().to_string())
            .spawn()
            .map_err(|err| format!("Failed to open folder: {err}"))?;
    } else {
        Command::new("explorer")
            .arg(format!("/select,{}", target.to_string_lossy()))
            .spawn()
            .map_err(|err| format!("Failed to reveal file: {err}"))?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_engine_statuses,
            get_tool_catalog,
            analyze_file_path,
            run_desktop_task,
            run_batch_tasks,
            reset_conversion_cancel,
            cancel_conversions,
            reveal_path
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_workspace(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be available")
            .as_millis();
        let dir = std::env::temp_dir().join(format!("openformat-{name}-{stamp}"));
        fs::create_dir_all(&dir).expect("temp dir should be created");
        dir
    }

    fn run_tool(dir: &Path, file_name: &str, content: &[u8], tool_id: &str) -> DesktopTaskResult {
        let input = dir.join(file_name);
        fs::write(&input, content).expect("input should be written");
        let output_dir = dir.join("out");
        fs::create_dir_all(&output_dir).expect("output dir should be created");
        execute_task(DesktopTaskInput {
            input_path: input.to_string_lossy().to_string(),
            output_dir: Some(output_dir.to_string_lossy().to_string()),
            tool_id: tool_id.to_string(),
        })
    }

    fn desktop_fixture_pdf() -> Option<PathBuf> {
        let user_profile = std::env::var("USERPROFILE").ok()?;
        [
            PathBuf::from(&user_profile).join("Desktop").join("老师参考资料_概念学习与调研讨论稿_大二易懂版.pdf"),
            PathBuf::from(&user_profile).join("Desktop").join("广域围猎多机协同_概念学习与调研交流稿.pdf"),
        ]
        .into_iter()
        .find(|path| path.exists())
    }

    #[derive(Deserialize)]
    struct FullSmokeManifest {
        output_root: String,
        tasks: Vec<FullSmokeTask>,
    }

    #[derive(Deserialize)]
    struct FullSmokeTask {
        name: String,
        input_path: String,
        tool_id: String,
    }

    #[test]
    fn full_conversion_smoke_from_manifest() {
        let Ok(manifest_path) = std::env::var("OPENFORMAT_FULL_SMOKE_MANIFEST") else {
            return;
        };
        let manifest_text = fs::read_to_string(&manifest_path).expect("full smoke manifest should be readable");
        let manifest_text = manifest_text.trim_start_matches('\u{feff}');
        let manifest: FullSmokeManifest = serde_json::from_str(&manifest_text).expect("full smoke manifest should be valid");
        let output_root = PathBuf::from(&manifest.output_root);
        fs::create_dir_all(&output_root).expect("full smoke output root should be created");

        let mut failures = Vec::new();
        let mut report_items = Vec::new();

        for task in manifest.tasks {
            let task_output_dir = output_root.join(safe_output_stem(&task.name));
            fs::create_dir_all(&task_output_dir).expect("task output dir should be created");
            let result = execute_task(DesktopTaskInput {
                input_path: task.input_path.clone(),
                output_dir: Some(task_output_dir.to_string_lossy().to_string()),
                tool_id: task.tool_id.clone(),
            });
            let output_exists = result
                .output_path
                .as_ref()
                .map(|path| Path::new(path).exists())
                .unwrap_or(false);
            let output_len = result
                .output_path
                .as_ref()
                .and_then(|path| fs::metadata(path).ok())
                .map(|metadata| metadata.len());
            let mut checks = Vec::new();

            if task.tool_id == "pdf-to-html" {
                if let Some(path) = &result.output_path {
                    if let Ok(html) = fs::read_to_string(path) {
                        checks.push(serde_json::json!({
                            "name": "pdf_html_is_light",
                            "ok": !html.to_ascii_lowercase().contains("bgcolor=\"#a0a0a0\"") && html.contains("background: #ffffff !important;")
                        }));
                        checks.push(serde_json::json!({
                            "name": "pdf_html_links_are_local",
                            "ok": !html.contains(".html#")
                        }));
                    }
                }
            }

            let ok = result.ok && output_exists;
            if !ok {
                failures.push(format!("{} / {} => {}", task.name, task.tool_id, result.summary));
            }

            report_items.push(serde_json::json!({
                "name": task.name,
                "tool_id": task.tool_id,
                "input_path": task.input_path,
                "ok": ok,
                "output_exists": output_exists,
                "output_len": output_len,
                "result": result,
                "checks": checks
            }));
        }

        let report = serde_json::json!({
            "ok": failures.is_empty(),
            "failure_count": failures.len(),
            "failures": failures,
            "items": report_items
        });
        let report_path = output_root.join("full-smoke-report.json");
        fs::write(&report_path, serde_json::to_string_pretty(&report).expect("report should serialize"))
            .expect("report should be written");

        assert!(failures.is_empty(), "full smoke failures written to {}", report_path.display());
    }

    #[test]
    fn catalog_is_ready_for_v1() {
        let catalog = tool_catalog();
        assert!(catalog.len() >= 56);
        assert!(catalog.iter().all(|tool| tool.implemented));
        assert!(catalog.iter().any(|tool| tool.id == "json-to-yaml"));
        assert!(catalog.iter().any(|tool| tool.id == "md5"));
    }

    #[test]
    fn output_file_names_are_stable_for_windows() {
        assert_eq!(safe_output_stem("通信原理实验报告"), "通信原理实验报告");
        assert_eq!(safe_output_stem("bad<name>:demo?.txt"), "bad_name__demo_.txt");
        assert_eq!(safe_output_stem("...   "), "output");
        assert_eq!("very-long-source-name-keeps-readable-output", safe_output_stem("very-long-source-name-keeps-readable-output"));
    }

    #[test]
    fn pdf_html_polish_makes_links_local_and_page_light() {
        let dir = temp_workspace("pdf-html");
        let output = dir.join("converted.html");
        write_text(
            &output,
            r##"<html><head><title>x</title></head><body bgcolor="#A0A0A0"><a href="openformat-1.html#7">Go</a><a href="#8">Stay</a><div id="page7-div"><a name="7"></a></div></body></html>"##,
        )
        .expect("fixture should be written");

        polish_pdf_html(&output).expect("html should be polished");
        let html = fs::read_to_string(&output).expect("html should be readable");

        assert!(!html.contains("bgcolor=\"#A0A0A0\""));
        assert!(html.contains("body {\n  background: #ffffff !important;"));
        assert!(html.contains("href=\"#7\""));
        assert!(html.contains("href=\"#8\""));

        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn pdf_html_finalize_finds_actual_generated_name() {
        let dir = temp_workspace("pdf-html-name");
        let expected = dir.join("openformat-temp.html");
        let actual = dir.join("openformat-temp-1.html");
        write_text(&expected, "old").expect("old html should be written");
        let before = snapshot_files_with_extension(&dir, "html");
        fs::remove_file(&expected).expect("old html should be removed");
        write_text(&actual, "new").expect("new html should be written");

        let found = find_generated_file(&dir, &expected, &before, "html", "test").expect("new html should be found");
        assert_eq!(found, actual);

        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn vocabulary_text_is_reflowed_into_readable_table() {
        let text = "define v. 下定义，定范围 statement n. 声明，陈述 definition n. 定义 identify v. 鉴定，识别 illustrate v. 说明 identity n. 身份 determine v. 决定 detail n. 细节 judge n. 法官 explanation n. 解释 behavior n. 举止 interpretation n. 解释 conduct v. 实施 performance n. 表演";
        let entries = detect_vocabulary_entries(text);
        assert!(entries.len() >= 10);
        assert_eq!(entries[0].term, "define");
        assert_eq!(entries[0].part_of_speech, "v.");
        assert!(entries[0].meaning.contains("下定义"));

        let markdown = readable_markdown_from_text("Unit 1", text);
        assert!(markdown.contains("| 单词/术语 | 词性 | 释义 |"));
        assert!(markdown.contains("| define | v. | 下定义"));

        let html = readable_html_from_text("Unit 1", text);
        assert!(html.contains("vocab-table"));
        assert!(html.contains("<td class=\"term\">define</td>"));
    }

    #[test]
    fn pipe_separated_vocabulary_is_reflowed_into_readable_table() {
        let text = "boycott | v. /n. | 抵制，拒绝参加 || relief | n. | 宽慰，减轻，解脱，救济 || alleviate | v. | 减轻，缓和 || carve | v. | 雕刻，切开 || twist | v. /n. | 捻，搓，扭转 || addicted | adj. | 上瘾的，入迷的 || jungle | n. | 丛林 || indulge | v. | 放任，沉溺，使满足";
        let entries = detect_vocabulary_entries(text);
        assert!(entries.len() >= 8);
        assert_eq!(entries[0].term, "boycott");
        assert_eq!(entries[0].part_of_speech, "v.");
        assert!(entries[0].meaning.contains("抵制"));

        let markdown = readable_markdown_from_text("Unit 2", text);
        assert!(markdown.contains("| boycott | v. | 抵制"));
        assert!(markdown.contains("| addicted | adj. | 上瘾"));
        assert!(!markdown.contains("||"));
    }

    #[test]
    fn long_chinese_text_is_split_into_readable_paragraphs() {
        let text = "通信系统通常由信源、发送设备、信道、接收设备和信宿组成。信源产生需要传输的信息，发送设备负责将信息变换成适合信道传输的信号；信道会引入噪声、衰减和失真，因此接收端需要完成滤波、同步、解调和判决等处理。实际工程中还需要考虑带宽、信噪比、误码率、功耗和实时性。";
        let markdown = readable_markdown_from_text("通信原理", text);
        assert!(markdown.contains("# 通信原理"));
        assert!(markdown.matches("\n\n").count() >= 2);
        assert!(!markdown.contains("| 单词/术语 |"));
    }

    #[test]
    fn gb18030_text_is_decoded_without_mojibake() {
        let (bytes, _, _) = GB18030.encode("通信原理：信道、调制、解调、误码率。");
        let decoded = decode_text_bytes(&bytes);
        assert!(decoded.contains("通信原理"));
        assert!(decoded.contains("误码率"));
        assert!(!decoded.contains('\u{fffd}'));
    }

    #[test]
    fn bundled_pdf_to_html_output_is_polished_when_fixture_exists() {
        let Some(input) = desktop_fixture_pdf() else {
            return;
        };
        let resolved = resolve_binary("pdftohtml");
        if resolved == "pdftohtml" && !Path::new(&resolved).exists() {
            return;
        }

        let dir = temp_workspace("pdf-html-real");
        let result = execute_task(DesktopTaskInput {
            input_path: input.to_string_lossy().to_string(),
            output_dir: Some(dir.to_string_lossy().to_string()),
            tool_id: "pdf-to-html".to_string(),
        });

        assert!(result.ok, "{}", result.summary);
        let output = result.output_path.expect("output path should be present");
        let html = fs::read_to_string(&output).expect("html should be readable");
        assert!(!html.to_ascii_lowercase().contains("bgcolor=\"#a0a0a0\""));
        assert!(!html.contains(".html#"));
        assert!(html.contains("background: #ffffff !important;"));

        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn internal_data_conversions_write_outputs() {
        let dir = temp_workspace("data");

        let csv = run_tool(&dir, "scores.csv", b"name,score\nLi,98\n", "csv-to-json");
        assert!(csv.ok, "{}", csv.summary);
        let csv_output = fs::read_to_string(csv.output_path.unwrap()).expect("csv output should exist");
        assert!(csv_output.contains("\"name\": \"Li\""));

        let json = run_tool(&dir, "items.json", br#"[{"name":"Li","score":98}]"#, "json-to-csv");
        assert!(json.ok, "{}", json.summary);
        let json_output = fs::read_to_string(json.output_path.unwrap()).expect("json output should exist");
        assert!(json_output.contains("name,score"));

        let yaml = run_tool(&dir, "config.json", br#"{"name":"OpenFormat","ok":true}"#, "json-to-yaml");
        assert!(yaml.ok, "{}", yaml.summary);
        let yaml_output = fs::read_to_string(yaml.output_path.unwrap()).expect("yaml output should exist");
        assert!(yaml_output.contains("name: OpenFormat"));

        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn internal_text_and_encoding_tools_write_outputs() {
        let dir = temp_workspace("text");

        let lines = run_tool(&dir, "notes.txt", b"b\na\nb\n", "text-dedupe-lines");
        assert!(lines.ok, "{}", lines.summary);
        let lines_output = fs::read_to_string(lines.output_path.unwrap()).expect("dedupe output should exist");
        assert_eq!(lines_output.trim(), "b\na");

        let slug = run_tool(&dir, "title.txt", b"Hello, V1 Tool!", "slugify-text");
        assert!(slug.ok, "{}", slug.summary);
        let slug_output = fs::read_to_string(slug.output_path.unwrap()).expect("slug output should exist");
        assert_eq!(slug_output.trim(), "hello-v1-tool");

        let trimmed = run_tool(&dir, "space.txt", b"  a  \n b\n", "text-trim-lines");
        assert!(trimmed.ok, "{}", trimmed.summary);
        let trimmed_output = fs::read_to_string(trimmed.output_path.unwrap()).expect("trim output should exist");
        assert_eq!(trimmed_output.trim(), "a\nb");

        let base64 = run_tool(&dir, "raw.bin", b"hello", "base64-encode");
        assert!(base64.ok, "{}", base64.summary);
        let base64_output = fs::read_to_string(base64.output_path.unwrap()).expect("base64 output should exist");
        assert_eq!(base64_output.trim(), "aGVsbG8=");

        let hex = run_tool(&dir, "raw.bin", b"Hi", "hex-encode");
        assert!(hex.ok, "{}", hex.summary);
        let hex_output = fs::read_to_string(hex.output_path.unwrap()).expect("hex output should exist");
        assert_eq!(hex_output.trim(), "4869");

        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn checksums_are_stable() {
        let dir = temp_workspace("hash");

        let sha = run_tool(&dir, "hello.txt", b"hello", "sha256");
        assert!(sha.ok, "{}", sha.summary);
        let sha_output = fs::read_to_string(sha.output_path.unwrap()).expect("sha output should exist");
        assert!(sha_output.starts_with("2cf24dba5fb0a30e26e83b2ac5b9e29e"));

        let md5_result = run_tool(&dir, "hello.txt", b"hello", "md5");
        assert!(md5_result.ok, "{}", md5_result.summary);
        let md5_output = fs::read_to_string(md5_result.output_path.unwrap()).expect("md5 output should exist");
        assert!(md5_output.starts_with("5d41402abc4b2a76b9719d911017c592"));

        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn directories_are_rejected_for_file_only_tools() {
        let dir = temp_workspace("directory-file-tool");
        let input_dir = dir.join("archive-source");
        fs::create_dir_all(&input_dir).expect("input directory should be created");
        fs::write(input_dir.join("hello.txt"), b"hello").expect("fixture should be written");

        let result = execute_task(DesktopTaskInput {
            input_path: input_dir.to_string_lossy().to_string(),
            output_dir: Some(dir.to_string_lossy().to_string()),
            tool_id: "sha256".to_string(),
        });

        assert!(!result.ok);
        assert!(result.summary.contains("当前输入是文件夹"));

        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn directory_can_be_compressed_to_zip() {
        let dir = temp_workspace("directory-zip");
        let input_dir = dir.join("archive-source");
        fs::create_dir_all(&input_dir).expect("input directory should be created");
        fs::write(input_dir.join("hello.txt"), b"hello").expect("fixture should be written");

        let result = execute_task(DesktopTaskInput {
            input_path: input_dir.to_string_lossy().to_string(),
            output_dir: Some(dir.to_string_lossy().to_string()),
            tool_id: "archive-to-zip".to_string(),
        });

        assert!(result.ok, "{}", result.summary);
        let output = result.output_path.expect("zip output should be present");
        assert!(Path::new(&output).exists());
        assert!(output.ends_with("archive-source.zip"));

        fs::remove_dir_all(dir).ok();
    }
}
