import { useMemo, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useEffect } from 'react'
import './App.css'

type ToolId =
  | 'json-pretty'
  | 'json-minify'
  | 'csv-to-json'
  | 'json-to-csv'
  | 'csv-to-tsv'
  | 'tsv-to-csv'
  | 'json-to-ndjson'
  | 'ndjson-to-json'
  | 'json-to-yaml'
  | 'json-to-xml'
  | 'xml-to-text'
  | 'markdown-to-html'
  | 'markdown-to-docx'
  | 'markdown-to-odt'
  | 'markdown-to-rtf'
  | 'markdown-to-epub'
  | 'markdown-to-pptx'
  | 'text-to-html'
  | 'text-to-docx'
  | 'html-to-text'
  | 'html-to-markdown'
  | 'html-to-docx'
  | 'text-to-lines'
  | 'text-sort-asc'
  | 'text-dedupe-lines'
  | 'text-word-count'
  | 'text-uppercase'
  | 'text-lowercase'
  | 'text-trim-lines'
  | 'text-reverse-lines'
  | 'slugify-text'
  | 'base64-encode'
  | 'base64-decode'
  | 'url-encode'
  | 'url-decode'
  | 'hex-encode'
  | 'hex-decode'
  | 'srt-to-vtt'
  | 'vtt-to-srt'
  | 'sha256'
  | 'md5'
  | 'image-to-png'
  | 'image-to-jpg'
  | 'image-to-webp'
  | 'image-to-pdf'
  | 'image-resize-1080'
  | 'image-grayscale'
  | 'video-to-mp3'
  | 'video-to-gif'
  | 'video-to-mp4'
  | 'video-frame-png'
  | 'audio-to-wav'
  | 'audio-to-mp3'
  | 'audio-to-ogg'
  | 'markdown-to-pdf'
  | 'docx-to-pdf'
  | 'docx-to-html'
  | 'docx-to-markdown'
  | 'docx-to-text'
  | 'docx-to-epub'
  | 'pdf-to-text'
  | 'pdf-to-png'
  | 'pdf-to-jpg'
  | 'pdf-to-html'
  | 'pdf-to-docx'
  | 'pdf-to-epub'
  | 'pdf-to-markdown'
  | 'pdf-to-svg'
  | 'pdf-extract-images'
  | 'pdf-ocr-to-text'
  | 'pdf-ocr-to-docx'
  | 'ocr-image-to-text'
  | 'ocr-image-to-docx'
  | 'office-to-docx'
  | 'office-to-odt'
  | 'office-to-rtf'
  | 'pptx-to-pdf'
  | 'pptx-to-html'
  | 'pptx-to-odp'
  | 'xlsx-to-pdf'
  | 'xlsx-to-html'
  | 'xlsx-to-csv'
  | 'xlsx-to-ods'
  | 'csv-to-xlsx'
  | 'ebook-to-epub'
  | 'ebook-to-pdf'
  | 'archive-to-zip'
  | 'archive-to-7z'
  | 'archive-list'
  | 'archive-extract'

type Tool = {
  id: ToolId
  name: string
  category?: string
  accept: string
  output: string
  extensions: string[]
  engine: string
  description: string
}

type EngineStatus = {
  id: string
  name: string
  binary: string
  category: string
  installed: boolean
  version?: string
  install_hint: string
}

type FileAnalysis = {
  file_name: string
  extension: string
  is_directory: boolean
  size_bytes?: number
  suggested_tool_ids: ToolId[]
  warnings: string[]
}

type DesktopTaskResult = {
  ok: boolean
  input_path: string
  output_path?: string
  output_name?: string
  summary: string
  log: string[]
}

type BrowserResult = {
  id: number
  sourceName: string
  outputName: string
  mime: string
  content: string | Uint8Array
  summary: string
}

type QueueTask = {
  id: number
  mode: 'desktop' | 'browser'
  name: string
  size?: number
  inputPath?: string
  file?: File
  toolId: ToolId
  toolIds?: ToolId[]
  status: 'waiting' | 'running' | 'done' | 'error'
  message: string
  outputPath?: string
  outputPaths?: string[]
  outputDir?: string
  isDirectory?: boolean
  startedAt?: number
  finishedAt?: number
  progressCurrent?: number
  progressTotal?: number
}

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
const MAX_VISIBLE_LOG_LINES = 90
const MAX_TASK_LOG_LINES = 4
const MAX_LOG_LINE_LENGTH = 320
const DESKTOP_BATCH_CONCURRENCY = 1

function compactLogLine(line: string) {
  const normalized = line.replace(/\s+/g, ' ').trim()
  if (normalized.length <= MAX_LOG_LINE_LENGTH) return normalized
  return `${normalized.slice(0, MAX_LOG_LINE_LENGTH)}...`
}

function compactTaskLogs(lines: string[]) {
  const clean = lines.map(compactLogLine).filter(Boolean)
  if (clean.length <= MAX_TASK_LOG_LINES) return clean
  return [
    ...clean.slice(0, MAX_TASK_LOG_LINES - 1),
    `日志较长，已折叠 ${clean.length - MAX_TASK_LOG_LINES + 1} 行；完整结果请查看输出文件或重新导出报告。`,
  ]
}

function limitVisibleLogs(lines: string[]) {
  return lines.slice(0, MAX_VISIBLE_LOG_LINES)
}

const tools: Tool[] = [
  { id: 'json-pretty', name: 'JSON 美化', accept: '.json', output: '.pretty.json', extensions: ['json'], engine: 'internal', description: '读取 JSON 文件，缩进格式化后导出。' },
  { id: 'json-minify', name: 'JSON 压缩', accept: '.json', output: '.min.json', extensions: ['json'], engine: 'internal', description: '删除 JSON 中的空白字符，适合配置发布。' },
  { id: 'csv-to-json', name: 'CSV 转 JSON', accept: '.csv', output: '.json', extensions: ['csv'], engine: 'internal', description: '把第一行作为字段名，将 CSV 转成对象数组。' },
  { id: 'json-to-csv', name: 'JSON 转 CSV', accept: '.json', output: '.csv', extensions: ['json'], engine: 'internal', description: '把对象数组 JSON 转成 CSV 表格文本。' },
  { id: 'csv-to-tsv', name: 'CSV 转 TSV', accept: '.csv', output: '.tsv', extensions: ['csv'], engine: 'internal', description: '把 CSV 转成制表符分隔文本。' },
  { id: 'tsv-to-csv', name: 'TSV 转 CSV', accept: '.tsv', output: '.csv', extensions: ['tsv'], engine: 'internal', description: '把 TSV 转成 CSV。' },
  { id: 'json-to-ndjson', name: 'JSON 转 NDJSON', accept: '.json', output: '.ndjson', extensions: ['json'], engine: 'internal', description: '把 JSON 数组转成逐行 JSON。' },
  { id: 'ndjson-to-json', name: 'NDJSON 转 JSON', accept: '.ndjson/.jsonl', output: '.json', extensions: ['ndjson', 'jsonl'], engine: 'internal', description: '把逐行 JSON 转成 JSON 数组。' },
  { id: 'json-to-yaml', name: 'JSON 转 YAML', accept: '.json', output: '.yaml', extensions: ['json'], engine: 'internal', description: '把 JSON 转成更适合阅读的 YAML 风格文本。' },
  { id: 'json-to-xml', name: 'JSON 转 XML', accept: '.json', output: '.xml', extensions: ['json'], engine: 'internal', description: '把 JSON 转成简单 XML 文档。' },
  { id: 'xml-to-text', name: 'XML 转文本', accept: '.xml', output: '.txt', extensions: ['xml'], engine: 'internal', description: '从 XML 中提取可读文本。' },
  { id: 'markdown-to-html', name: 'Markdown 转 HTML', accept: '.md', output: '.html', extensions: ['md', 'markdown'], engine: 'internal', description: '支持标题、列表、段落、粗体和普通文本。' },
  { id: 'markdown-to-docx', name: 'Markdown 转 Word', category: 'Office/Markdown', accept: '.md/.markdown', output: '.docx', extensions: ['md', 'markdown'], engine: 'pandoc', description: '使用 Pandoc 将 Markdown 转为 Word DOCX。' },
  { id: 'markdown-to-odt', name: 'Markdown 转 ODT', category: 'Office/Markdown', accept: '.md/.markdown', output: '.odt', extensions: ['md', 'markdown'], engine: 'pandoc', description: '使用 Pandoc 将 Markdown 转为 ODT 文档。' },
  { id: 'markdown-to-rtf', name: 'Markdown 转 RTF', category: 'Office/Markdown', accept: '.md/.markdown', output: '.rtf', extensions: ['md', 'markdown'], engine: 'pandoc', description: '使用 Pandoc 将 Markdown 转为 RTF 文档。' },
  { id: 'markdown-to-epub', name: 'Markdown 转 EPUB', category: 'Office/Markdown', accept: '.md/.markdown', output: '.epub', extensions: ['md', 'markdown'], engine: 'pandoc', description: '使用 Pandoc 将 Markdown 转为 EPUB 电子书。' },
  { id: 'markdown-to-pptx', name: 'Markdown 转 PPT', category: 'Office/Markdown', accept: '.md/.markdown', output: '.pptx', extensions: ['md', 'markdown'], engine: 'pandoc', description: '使用 Pandoc 将 Markdown 转为 PowerPoint。' },
  { id: 'text-to-html', name: '文本转 HTML', accept: '.txt', output: '.html', extensions: ['txt', 'log'], engine: 'internal', description: '把普通文本转成可打开的 HTML 页面。' },
  { id: 'text-to-docx', name: '文本转 Word', category: 'Office/Markdown', accept: '.txt/.log', output: '.docx', extensions: ['txt', 'log'], engine: 'pandoc', description: '使用 Pandoc 将普通文本转为 Word DOCX。' },
  { id: 'html-to-text', name: 'HTML 转文本', accept: '.html/.htm', output: '.txt', extensions: ['html', 'htm'], engine: 'internal', description: '从简单 HTML 中提取可读文本。' },
  { id: 'html-to-markdown', name: 'HTML 转 Markdown', category: 'Office/Markdown', accept: '.html/.htm', output: '.md', extensions: ['html', 'htm'], engine: 'pandoc', description: '使用 Pandoc 将 HTML 转为 Markdown。' },
  { id: 'html-to-docx', name: 'HTML 转 Word', category: 'Office/Markdown', accept: '.html/.htm', output: '.docx', extensions: ['html', 'htm'], engine: 'pandoc', description: '使用 Pandoc 将 HTML 转为 Word DOCX。' },
  { id: 'text-to-lines', name: '文本加行号', accept: 'txt/log/md/csv/tsv', output: '.lines.txt', extensions: ['txt', 'log', 'md', 'markdown', 'csv', 'tsv'], engine: 'internal', description: '给文本每一行添加行号。' },
  { id: 'text-sort-asc', name: '文本行排序', accept: 'txt/log/csv/tsv', output: '.sorted.txt', extensions: ['txt', 'log', 'csv', 'tsv'], engine: 'internal', description: '按字典序升序排序文本行。' },
  { id: 'text-dedupe-lines', name: '文本去重行', accept: 'txt/log/csv/tsv', output: '.dedupe.txt', extensions: ['txt', 'log', 'csv', 'tsv'], engine: 'internal', description: '保留首次出现，删除重复行。' },
  { id: 'text-word-count', name: '文本统计', accept: 'txt/md/html/csv/json', output: '.stats.json', extensions: ['txt', 'log', 'md', 'markdown', 'html', 'htm', 'csv', 'tsv', 'json'], engine: 'internal', description: '统计行数、词数、字符数和字节数。' },
  { id: 'text-uppercase', name: '文本转大写', accept: 'txt/log/md/csv/tsv', output: '.upper.txt', extensions: ['txt', 'log', 'md', 'markdown', 'csv', 'tsv'], engine: 'internal', description: '把文本内容转换成大写。' },
  { id: 'text-lowercase', name: '文本转小写', accept: 'txt/log/md/csv/tsv', output: '.lower.txt', extensions: ['txt', 'log', 'md', 'markdown', 'csv', 'tsv'], engine: 'internal', description: '把文本内容转换成小写。' },
  { id: 'text-trim-lines', name: '文本行去空格', accept: 'txt/log/md/csv/tsv', output: '.trimmed.txt', extensions: ['txt', 'log', 'md', 'markdown', 'csv', 'tsv'], engine: 'internal', description: '清理每一行首尾空白字符。' },
  { id: 'text-reverse-lines', name: '文本行反转', accept: 'txt/log/md/csv/tsv', output: '.reversed.txt', extensions: ['txt', 'log', 'md', 'markdown', 'csv', 'tsv'], engine: 'internal', description: '倒序排列文本行。' },
  { id: 'slugify-text', name: '文本转 Slug', accept: 'txt/md', output: '.slug.txt', extensions: ['txt', 'md', 'markdown'], engine: 'internal', description: '生成适合文件名或链接的英文 slug。' },
  { id: 'base64-encode', name: 'Base64 编码', accept: '任意文件', output: '.base64.txt', extensions: [], engine: 'internal', description: '把任意文件编码成 Base64 文本。' },
  { id: 'base64-decode', name: 'Base64 解码', accept: '.b64/.base64/.txt', output: '.decoded', extensions: ['b64', 'base64', 'txt'], engine: 'internal', description: '把 Base64 文本解码成二进制文件。' },
  { id: 'url-encode', name: 'URL 编码', accept: '.txt/.url', output: '.urlencoded.txt', extensions: ['txt', 'url'], engine: 'internal', description: '把文本转换为 URL 百分号编码。' },
  { id: 'url-decode', name: 'URL 解码', accept: '.txt/.url', output: '.urldecoded.txt', extensions: ['txt', 'url'], engine: 'internal', description: '解码 URL 百分号编码文本。' },
  { id: 'hex-encode', name: 'Hex 编码', accept: '任意文件', output: '.hex.txt', extensions: [], engine: 'internal', description: '把文件字节转成十六进制文本。' },
  { id: 'hex-decode', name: 'Hex 解码', accept: '.hex/.txt', output: '.decoded', extensions: ['hex', 'txt'], engine: 'internal', description: '把十六进制文本还原为字节。' },
  { id: 'srt-to-vtt', name: 'SRT 转 VTT', accept: '.srt', output: '.vtt', extensions: ['srt'], engine: 'internal', description: '把 SRT 字幕转换成 WebVTT。' },
  { id: 'vtt-to-srt', name: 'VTT 转 SRT', accept: '.vtt', output: '.srt', extensions: ['vtt'], engine: 'internal', description: '把 WebVTT 字幕转换成 SRT。' },
  { id: 'sha256', name: 'SHA-256 校验', accept: '任意文件', output: '.sha256.txt', extensions: [], engine: 'internal', description: '计算文件哈希，用于校验下载文件或实验数据。' },
  { id: 'md5', name: 'MD5 校验', accept: '任意文件', output: '.md5.txt', extensions: [], engine: 'internal', description: '计算 MD5 哈希，便于兼容旧校验流程。' },
  { id: 'image-to-png', name: '图片转 PNG', accept: 'jpg/webp/bmp/tiff/svg', output: '.png', extensions: ['jpg', 'jpeg', 'webp', 'bmp', 'tiff', 'gif', 'svg'], engine: 'imagemagick', description: '使用 ImageMagick 转换图片为 PNG。' },
  { id: 'image-to-jpg', name: '图片转 JPG', accept: 'png/webp/bmp/tiff/svg', output: '.jpg', extensions: ['png', 'jpeg', 'webp', 'bmp', 'tiff', 'gif', 'svg'], engine: 'imagemagick', description: '使用 ImageMagick 转换图片为 JPG。' },
  { id: 'image-to-webp', name: '图片转 WebP', accept: 'png/jpg/bmp/tiff/svg', output: '.webp', extensions: ['png', 'jpg', 'jpeg', 'bmp', 'tiff', 'gif', 'svg'], engine: 'imagemagick', description: '使用 ImageMagick 转换图片为 WebP。' },
  { id: 'image-to-pdf', name: '图片转 PDF', accept: 'png/jpg/webp/bmp/tiff/svg', output: '.pdf', extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tiff', 'gif', 'svg'], engine: 'imagemagick', description: '使用 ImageMagick 将图片转成 PDF。' },
  { id: 'image-resize-1080', name: '图片缩放 1080', accept: 'png/jpg/webp/bmp/tiff', output: '.1080.png', extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tiff'], engine: 'imagemagick', description: '将图片等比缩放到 1080px 以内。' },
  { id: 'image-grayscale', name: '图片转灰度', accept: 'png/jpg/webp/bmp/tiff', output: '.gray.png', extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tiff'], engine: 'imagemagick', description: '使用 ImageMagick 输出灰度图片。' },
  { id: 'video-to-mp3', name: '视频提取 MP3', accept: 'mp4/mkv/mov/avi/webm', output: '.mp3', extensions: ['mp4', 'mkv', 'mov', 'avi', 'webm'], engine: 'ffmpeg', description: '使用 FFmpeg 从视频提取音频。' },
  { id: 'video-to-gif', name: '视频转 GIF', accept: 'mp4/mkv/mov/avi/webm', output: '.gif', extensions: ['mp4', 'mkv', 'mov', 'avi', 'webm'], engine: 'ffmpeg', description: '使用 FFmpeg 将视频转成 GIF。' },
  { id: 'video-to-mp4', name: '视频转 MP4', accept: 'mkv/mov/avi/webm', output: '.mp4', extensions: ['mkv', 'mov', 'avi', 'webm'], engine: 'ffmpeg', description: '使用 FFmpeg 将视频转成 MP4。' },
  { id: 'video-frame-png', name: '视频首帧 PNG', accept: 'mp4/mkv/mov/avi/webm', output: '.frame.png', extensions: ['mp4', 'mkv', 'mov', 'avi', 'webm'], engine: 'ffmpeg', description: '提取视频第一帧为 PNG 图片。' },
  { id: 'audio-to-wav', name: '音频转 WAV', accept: 'mp3/flac/aac/ogg/m4a', output: '.wav', extensions: ['mp3', 'flac', 'aac', 'ogg', 'm4a'], engine: 'ffmpeg', description: '使用 FFmpeg 转换音频为 WAV。' },
  { id: 'audio-to-mp3', name: '音频转 MP3', accept: 'wav/flac/aac/ogg/m4a', output: '.mp3', extensions: ['wav', 'flac', 'aac', 'ogg', 'm4a'], engine: 'ffmpeg', description: '使用 FFmpeg 转换音频为 MP3。' },
  { id: 'audio-to-ogg', name: '音频转 OGG', accept: 'wav/mp3/flac/aac/m4a', output: '.ogg', extensions: ['wav', 'mp3', 'flac', 'aac', 'm4a'], engine: 'ffmpeg', description: '使用 FFmpeg 转换音频为 OGG。' },
  { id: 'markdown-to-pdf', name: 'Markdown 转 PDF', category: 'Office/Markdown', accept: '.md', output: '.pdf', extensions: ['md', 'markdown'], engine: 'pandoc+libreoffice', description: '使用 Pandoc 和 LibreOffice 将 Markdown 导出为 PDF。' },
  { id: 'docx-to-pdf', name: 'Word/Office 转 PDF', category: 'Office/Markdown', accept: 'docx/odt/rtf', output: '.pdf', extensions: ['docx', 'odt', 'rtf'], engine: 'libreoffice', description: '使用 LibreOffice 转换 Word/ODT/RTF 为 PDF。' },
  { id: 'docx-to-html', name: 'Word 转 HTML', category: 'Office/Markdown', accept: 'docx/odt/rtf', output: '.html', extensions: ['docx', 'odt', 'rtf'], engine: 'pandoc', description: '使用 Pandoc 将 Word/ODT/RTF 转为 HTML。' },
  { id: 'docx-to-markdown', name: 'Word 转 Markdown', category: 'Office/Markdown', accept: 'docx/odt/rtf', output: '.md', extensions: ['docx', 'odt', 'rtf'], engine: 'pandoc', description: '使用 Pandoc 将 Word/ODT/RTF 转为 Markdown。' },
  { id: 'docx-to-text', name: 'Word 转文本', category: 'Office/Markdown', accept: 'docx/odt/rtf', output: '.txt', extensions: ['docx', 'odt', 'rtf'], engine: 'pandoc', description: '使用 Pandoc 将 Word/ODT/RTF 转为纯文本。' },
  { id: 'docx-to-epub', name: 'Word 转 EPUB', category: 'Office/Markdown', accept: 'docx/odt/rtf', output: '.epub', extensions: ['docx', 'odt', 'rtf'], engine: 'pandoc', description: '使用 Pandoc 将 Word/ODT/RTF 转为 EPUB。' },
  { id: 'office-to-docx', name: 'ODT/RTF 转 Word', category: 'Office/Markdown', accept: 'odt/rtf', output: '.docx', extensions: ['odt', 'rtf'], engine: 'libreoffice', description: '使用 LibreOffice 将 ODT/RTF 转为 DOCX。' },
  { id: 'office-to-odt', name: 'Word/RTF 转 ODT', category: 'Office/Markdown', accept: 'docx/rtf', output: '.odt', extensions: ['docx', 'rtf'], engine: 'libreoffice', description: '使用 LibreOffice 将 DOCX/RTF 转为 ODT。' },
  { id: 'office-to-rtf', name: 'Word/ODT 转 RTF', category: 'Office/Markdown', accept: 'docx/odt', output: '.rtf', extensions: ['docx', 'odt'], engine: 'libreoffice', description: '使用 LibreOffice 将 DOCX/ODT 转为 RTF。' },
  { id: 'pdf-to-text', name: 'PDF 提取文本', category: 'PDF', accept: '.pdf', output: '.txt', extensions: ['pdf'], engine: 'poppler', description: '使用 Poppler 提取 PDF 文本。' },
  { id: 'pdf-to-png', name: 'PDF 转 PNG', category: 'PDF', accept: '.pdf', output: '.png', extensions: ['pdf'], engine: 'poppler', description: '使用 Poppler 将 PDF 页面渲染为 PNG。' },
  { id: 'pdf-to-jpg', name: 'PDF 转 JPG', category: 'PDF', accept: '.pdf', output: '.jpg', extensions: ['pdf'], engine: 'poppler', description: '使用 Poppler 将 PDF 页面渲染为 JPG。' },
  { id: 'pdf-to-html', name: 'PDF 转 HTML', category: 'PDF', accept: '.pdf', output: '.html', extensions: ['pdf'], engine: 'poppler', description: '使用 Poppler 将 PDF 转成 HTML。' },
  { id: 'pdf-to-docx', name: 'PDF 转 Word', category: 'PDF', accept: '.pdf', output: '.docx', extensions: ['pdf'], engine: 'poppler+pandoc', description: '提取文本并整理排版，生成更可读的可编辑 Word。' },
  { id: 'pdf-to-epub', name: 'PDF 转 EPUB', category: 'PDF', accept: '.pdf', output: '.epub', extensions: ['pdf'], engine: 'calibre', description: '使用 Calibre 将 PDF 转为 EPUB。' },
  { id: 'pdf-to-markdown', name: 'PDF 转 Markdown', category: 'PDF', accept: '.pdf', output: '.md', extensions: ['pdf'], engine: 'poppler', description: '先提取 PDF 文本，再生成 Markdown。' },
  { id: 'pdf-to-svg', name: 'PDF 转 SVG', category: 'PDF', accept: '.pdf', output: '.svg', extensions: ['pdf'], engine: 'poppler', description: '使用 Poppler 将 PDF 页面渲染为 SVG。' },
  { id: 'pdf-extract-images', name: 'PDF 提取图片', category: 'PDF', accept: '.pdf', output: '图片文件夹', extensions: ['pdf'], engine: 'poppler', description: '提取 PDF 中嵌入的图片。' },
  { id: 'pdf-ocr-to-text', name: '扫描 PDF OCR 文本', category: 'PDF/OCR', accept: '.pdf', output: '.ocr.txt', extensions: ['pdf'], engine: 'tesseract', description: '将扫描 PDF 页面 OCR 成文本。' },
  { id: 'pdf-ocr-to-docx', name: '扫描 PDF OCR Word', category: 'PDF/OCR', accept: '.pdf', output: '.ocr.docx', extensions: ['pdf'], engine: 'tesseract+pandoc', description: '将扫描 PDF OCR 成可编辑 Word。' },
  { id: 'ocr-image-to-text', name: '图片 OCR', category: 'PDF/OCR', accept: 'png/jpg/webp/bmp/tiff', output: '.ocr.txt', extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tiff'], engine: 'tesseract', description: '使用 Tesseract 从图片提取文字。' },
  { id: 'ocr-image-to-docx', name: '图片 OCR 转 Word', category: 'PDF/OCR', accept: 'png/jpg/webp/bmp/tiff', output: '.ocr.docx', extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tiff'], engine: 'tesseract+pandoc', description: 'OCR 图片文字并导出 Word。' },
  { id: 'pptx-to-pdf', name: 'PPT 转 PDF', category: 'PPT/Excel', accept: 'pptx/ppt/odp', output: '.pdf', extensions: ['pptx', 'ppt', 'odp'], engine: 'libreoffice', description: '使用 LibreOffice 将 PPT/PPTX/ODP 转为 PDF。' },
  { id: 'pptx-to-html', name: 'PPT 转 HTML', category: 'PPT/Excel', accept: 'pptx/ppt/odp', output: '.html', extensions: ['pptx', 'ppt', 'odp'], engine: 'libreoffice', description: '使用 LibreOffice 将演示文稿导出为 HTML。' },
  { id: 'pptx-to-odp', name: 'PPT 转 ODP', category: 'PPT/Excel', accept: 'pptx/ppt', output: '.odp', extensions: ['pptx', 'ppt'], engine: 'libreoffice', description: '使用 LibreOffice 将 PowerPoint 转为 ODP。' },
  { id: 'xlsx-to-pdf', name: 'Excel 转 PDF', category: 'PPT/Excel', accept: 'xlsx/xls/ods/csv', output: '.pdf', extensions: ['xlsx', 'xls', 'ods', 'csv'], engine: 'libreoffice', description: '使用 LibreOffice 将表格转为 PDF。' },
  { id: 'xlsx-to-html', name: 'Excel 转 HTML', category: 'PPT/Excel', accept: 'xlsx/xls/ods/csv', output: '.html', extensions: ['xlsx', 'xls', 'ods', 'csv'], engine: 'libreoffice', description: '使用 LibreOffice 将表格导出为 HTML。' },
  { id: 'xlsx-to-csv', name: 'Excel 转 CSV', category: 'PPT/Excel', accept: 'xlsx/xls/ods', output: '.csv', extensions: ['xlsx', 'xls', 'ods'], engine: 'libreoffice', description: '使用 LibreOffice 将第一个工作表导出为 CSV。' },
  { id: 'xlsx-to-ods', name: 'Excel 转 ODS', category: 'PPT/Excel', accept: 'xlsx/xls/csv', output: '.ods', extensions: ['xlsx', 'xls', 'csv'], engine: 'libreoffice', description: '使用 LibreOffice 将表格转为 ODS。' },
  { id: 'csv-to-xlsx', name: 'CSV 转 Excel', category: 'PPT/Excel', accept: '.csv', output: '.xlsx', extensions: ['csv'], engine: 'libreoffice', description: '使用 LibreOffice 将 CSV 转为 XLSX。' },
  { id: 'ebook-to-epub', name: '电子书转 EPUB', accept: 'pdf/mobi/azw3/txt/html/docx', output: '.epub', extensions: ['pdf', 'mobi', 'azw3', 'txt', 'html', 'docx'], engine: 'calibre', description: '使用 Calibre 转换电子书为 EPUB。' },
  { id: 'ebook-to-pdf', name: '电子书转 PDF', accept: 'epub/mobi/azw3/txt/html/docx', output: '.pdf', extensions: ['epub', 'mobi', 'azw3', 'txt', 'html', 'docx'], engine: 'calibre', description: '使用 Calibre 转换电子书为 PDF。' },
  { id: 'archive-to-zip', name: '文件夹压缩 ZIP', accept: '文件夹', output: '.zip', extensions: [], engine: 'sevenzip', description: '使用 7-Zip 将文件夹压缩为 ZIP。' },
  { id: 'archive-to-7z', name: '文件夹压缩 7Z', accept: '文件夹', output: '.7z', extensions: [], engine: 'sevenzip', description: '使用 7-Zip 将文件夹压缩为 7Z。' },
  { id: 'archive-list', name: '压缩包目录导出', accept: 'zip/7z/rar/tar/gz', output: '.archive-list.txt', extensions: ['zip', '7z', 'rar', 'tar', 'gz'], engine: 'sevenzip', description: '使用 7-Zip 导出压缩包文件列表。' },
  { id: 'archive-extract', name: '解压压缩包', accept: 'zip/7z/rar/tar/gz', output: '文件夹', extensions: ['zip', '7z', 'rar', 'tar', 'gz'], engine: 'sevenzip', description: '使用 7-Zip 解压常见压缩包。' },
]

function getExtension(fileName: string) {
  const dot = fileName.lastIndexOf('.')
  return dot >= 0 ? fileName.slice(dot + 1).toLowerCase() : ''
}

function suggestToolByName(fileName: string): ToolId {
  const extension = getExtension(fileName)
  if (extension === 'csv') return 'csv-to-json'
  if (extension === 'tsv') return 'tsv-to-csv'
  if (extension === 'ndjson' || extension === 'jsonl') return 'ndjson-to-json'
  if (extension === 'md' || extension === 'markdown') return 'markdown-to-docx'
  if (extension === 'txt' || extension === 'log') return 'text-to-html'
  if (extension === 'html' || extension === 'htm') return 'html-to-text'
  if (extension === 'srt') return 'srt-to-vtt'
  if (extension === 'vtt') return 'vtt-to-srt'
  if (extension === 'hex') return 'hex-decode'
  if (extension === 'b64' || extension === 'base64') return 'base64-decode'
  if (extension === 'json') return 'json-pretty'
  if (['jpg', 'jpeg', 'webp', 'bmp', 'tiff', 'gif', 'svg'].includes(extension)) return 'image-to-png'
  if (['mp4', 'mkv', 'mov', 'avi', 'webm'].includes(extension)) return 'video-to-mp3'
  if (['mp3', 'flac', 'aac', 'ogg', 'm4a'].includes(extension)) return 'audio-to-wav'
  if (extension === 'pdf') return 'pdf-to-docx'
  if (['epub', 'mobi', 'azw3'].includes(extension)) return 'ebook-to-pdf'
  if (['docx', 'odt', 'rtf'].includes(extension)) return 'docx-to-pdf'
  if (['pptx', 'ppt', 'odp'].includes(extension)) return 'pptx-to-pdf'
  if (['xlsx', 'xls', 'ods'].includes(extension)) return 'xlsx-to-pdf'
  if (['zip', '7z', 'rar', 'tar', 'gz'].includes(extension)) return 'archive-extract'
  return 'sha256'
}

function hasDirectConversion(fileName: string, isDirectory = false) {
  if (isDirectory) return true
  const extension = getExtension(fileName)
  return tools.some((tool) => {
    if (tool.id === 'sha256' || tool.id === 'md5' || tool.id === 'base64-encode' || tool.id === 'hex-encode') return false
    if (tool.id === 'archive-to-zip' || tool.id === 'archive-to-7z') return false
    return tool.extensions.includes(extension)
  })
}

function toolsForName(fileName: string, isDirectory = false) {
  if (isDirectory) return tools.filter((tool) => tool.id === 'archive-to-zip' || tool.id === 'archive-to-7z')
  const extension = getExtension(fileName)
  return tools.filter((tool) => {
    if (tool.id === 'archive-to-zip' || tool.id === 'archive-to-7z') return false
    return tool.extensions.length === 0 || tool.extensions.includes(extension)
  })
}

function selectedToolIds(task: QueueTask) {
  return task.toolIds?.length ? task.toolIds : [task.toolId]
}

function toolName(toolId: ToolId) {
  return tools.find((tool) => tool.id === toolId)?.name ?? toolId
}

function toolCategory(tool: Tool) {
  if (tool.category) return tool.category
  if (tool.id.includes('json') || tool.id.includes('csv') || tool.id.includes('tsv') || tool.id.includes('xml') || tool.id.includes('ndjson')) return '数据'
  if (tool.id.includes('text') || tool.id.includes('slug') || tool.id.includes('html') || tool.id.includes('markdown')) return '文本/文档'
  if (tool.id.includes('base64') || tool.id.includes('url') || tool.id.includes('hex') || tool.id === 'sha256' || tool.id === 'md5') return '编码/校验'
  if (tool.id.includes('srt') || tool.id.includes('vtt')) return '字幕'
  if (tool.id.includes('image') || tool.id.includes('ocr')) return '图片/OCR'
  if (tool.id.includes('video') || tool.id.includes('audio')) return '音视频'
  if (tool.id.includes('pdf') || tool.id.includes('docx') || tool.id.includes('ebook')) return 'PDF/Office/电子书'
  if (tool.id.includes('archive')) return '压缩包'
  return '其他'
}

function formatBytes(bytes?: number) {
  if (bytes === undefined) return '未知'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}

function formatElapsed(ms?: number) {
  if (!ms || ms < 0) return '0 秒'
  const totalSeconds = Math.floor(ms / 1000)
  const minutes = Math.floor(totalSeconds / 60)
  const seconds = totalSeconds % 60
  if (minutes <= 0) return `${seconds} 秒`
  return `${minutes} 分 ${seconds} 秒`
}

function baseName(fileName: string) {
  const dot = fileName.lastIndexOf('.')
  return dot > 0 ? fileName.slice(0, dot) : fileName
}

function escapeHtml(value: string) {
  return value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;').replaceAll("'", '&#39;')
}

function parseCsv(text: string) {
  const rows: string[][] = []
  let cell = ''
  let row: string[] = []
  let inQuotes = false

  for (let index = 0; index < text.length; index += 1) {
    const char = text[index]
    const next = text[index + 1]
    if (char === '"' && inQuotes && next === '"') {
      cell += '"'
      index += 1
    } else if (char === '"') {
      inQuotes = !inQuotes
    } else if (char === ',' && !inQuotes) {
      row.push(cell)
      cell = ''
    } else if ((char === '\n' || char === '\r') && !inQuotes) {
      if (char === '\r' && next === '\n') index += 1
      row.push(cell)
      if (row.some((item) => item.length > 0)) rows.push(row)
      row = []
      cell = ''
    } else {
      cell += char
    }
  }

  row.push(cell)
  if (row.some((item) => item.length > 0)) rows.push(row)
  return rows
}

function csvToJson(text: string) {
  const rows = parseCsv(text)
  if (rows.length < 2) throw new Error('CSV 至少需要表头和一行数据。')
  const headers = rows[0].map((header, index) => header.trim() || `field_${index + 1}`)
  const data = rows.slice(1).map((row) => Object.fromEntries(headers.map((header, index) => [header, row[index] ?? ''])))
  return JSON.stringify(data, null, 2)
}

function jsonToCsv(text: string) {
  const parsed = JSON.parse(text) as unknown
  if (!Array.isArray(parsed)) throw new Error('JSON 必须是对象数组。')
  const objects = parsed as Array<Record<string, unknown>>
  const headers = Array.from(new Set(objects.flatMap((item) => Object.keys(item))))
  const escapeCsv = (value: unknown) => {
    const textValue = value === null || value === undefined ? '' : String(value)
    return /[",\r\n]/.test(textValue) ? `"${textValue.replaceAll('"', '""')}"` : textValue
  }
  return [headers.join(','), ...objects.map((item) => headers.map((key) => escapeCsv(item[key])).join(','))].join('\n')
}

function csvEscapeText(value: string) {
  return /[",\r\n]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value
}

function csvToTsv(text: string) {
  return parseCsv(text)
    .map((row) => row.map((cell) => cell.replaceAll('\t', ' ').replaceAll('\r', ' ').replaceAll('\n', ' ')).join('\t'))
    .join('\n')
}

function tsvToCsv(text: string) {
  return text
    .split(/\r?\n/)
    .filter((line) => line.length > 0)
    .map((line) => line.split('\t').map(csvEscapeText).join(','))
    .join('\n')
}

function jsonToNdjson(text: string) {
  const parsed = JSON.parse(text) as unknown
  if (!Array.isArray(parsed)) throw new Error('JSON 必须是数组。')
  return parsed.map((item) => JSON.stringify(item)).join('\n')
}

function ndjsonToJson(text: string) {
  const rows = text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => JSON.parse(line) as unknown)
  return JSON.stringify(rows, null, 2)
}

function yamlScalar(value: string) {
  return value === '' || /[:#\n]|^\s|\s$/.test(value) ? `"${value.replaceAll('"', '\\"')}"` : value
}

function valueToYaml(value: unknown, indent = 0): string {
  const pad = ' '.repeat(indent)
  if (value === null) return 'null'
  if (typeof value === 'boolean' || typeof value === 'number') return String(value)
  if (typeof value === 'string') return yamlScalar(value)
  if (Array.isArray(value)) {
    if (value.length === 0) return '[]'
    return value.map((item) => {
      const rendered = valueToYaml(item, indent + 2)
      return rendered.includes('\n') ? `${pad}- ${rendered.replace('\n', `\n${' '.repeat(indent + 2)}`)}` : `${pad}- ${rendered}`
    }).join('\n')
  }
  if (typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>)
    if (entries.length === 0) return '{}'
    return entries.map(([key, item]) => {
      const rendered = valueToYaml(item, indent + 2)
      return rendered.includes('\n') ? `${pad}${key}:\n${rendered}` : `${pad}${key}: ${rendered}`
    }).join('\n')
  }
  return yamlScalar(String(value))
}

function jsonToYaml(text: string) {
  return valueToYaml(JSON.parse(text))
}

function xmlTagName(value: string) {
  const clean = value.replace(/[^a-zA-Z0-9_-]/g, '_')
  return clean && !/^\d/.test(clean) ? clean : `item_${clean}`
}

function valueToXml(name: string, value: unknown, indent = 0): string {
  const pad = ' '.repeat(indent)
  const tag = xmlTagName(name)
  if (value === null || value === undefined) return `${pad}<${tag} />`
  if (typeof value !== 'object') return `${pad}<${tag}>${escapeHtml(String(value))}</${tag}>`
  if (Array.isArray(value)) return value.map((item) => valueToXml(tag, item, indent)).join('\n')
  const children = Object.entries(value as Record<string, unknown>).map(([key, item]) => valueToXml(key, item, indent + 2)).join('\n')
  return `${pad}<${tag}>\n${children}\n${pad}</${tag}>`
}

function jsonToXml(text: string) {
  return `<?xml version="1.0" encoding="UTF-8"?>\n${valueToXml('root', JSON.parse(text))}`
}

function htmlToText(text: string) {
  const doc = new DOMParser().parseFromString(text, 'text/html')
  return (doc.body.textContent ?? '')
    .replace(/\u00a0/g, ' ')
    .replace(/[ \t]+\n/g, '\n')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}

function srtToVtt(text: string) {
  const body = text.replaceAll(',', '.')
  return body.trimStart().startsWith('WEBVTT') ? body : `WEBVTT\n\n${body}`
}

function vttToSrt(text: string) {
  let counter = 1
  const output: string[] = []
  for (const block of text.replaceAll('\r\n', '\n').split('\n\n')) {
    const lines = block
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line && line !== 'WEBVTT' && !line.startsWith('NOTE'))
    if (lines.some((line) => line.includes('-->'))) {
      output.push(String(counter))
      counter += 1
      output.push(...lines.map((line) => line.replaceAll('.', ',')))
      output.push('')
    }
  }
  return output.join('\n')
}

function textToLines(text: string) {
  return text.split(/\r?\n/).map((line, index) => `${String(index + 1).padStart(6, ' ')}  ${line}`).join('\n')
}

function textSortAsc(text: string) {
  return text.split(/\r?\n/).sort((left, right) => left.localeCompare(right, 'zh-CN')).join('\n')
}

function textDedupeLines(text: string) {
  return Array.from(new Set(text.split(/\r?\n/))).join('\n')
}

function textReverseLines(text: string) {
  return text.split(/\r?\n/).reverse().join('\n')
}

function slugifyText(text: string) {
  return text.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '')
}

function textStats(text: string, bytes: number) {
  return JSON.stringify({
    lines: text.split(/\r?\n/).length,
    words: text.trim() ? text.trim().split(/\s+/).length : 0,
    characters: Array.from(text).length,
    bytes,
    non_empty_lines: text.split(/\r?\n/).filter((line) => line.trim()).length,
  }, null, 2)
}

function urlEncode(text: string) {
  return encodeURIComponent(text)
}

function urlDecode(text: string) {
  return decodeURIComponent(text.replaceAll('+', ' '))
}

function bytesToHex(bytes: Uint8Array) {
  return Array.from(bytes).map((byte) => byte.toString(16).padStart(2, '0')).join('')
}

function hexToBytes(text: string) {
  const clean = text.replace(/\s/g, '')
  if (clean.length % 2 !== 0) throw new Error('Hex 输入必须是偶数位。')
  const bytes = new Uint8Array(clean.length / 2)
  for (let index = 0; index < clean.length; index += 2) {
    bytes[index / 2] = Number.parseInt(clean.slice(index, index + 2), 16)
    if (Number.isNaN(bytes[index / 2])) throw new Error('Hex 输入包含非法字符。')
  }
  return bytes
}

function bytesToBase64(bytes: Uint8Array) {
  let binary = ''
  const chunkSize = 0x8000
  for (let index = 0; index < bytes.length; index += chunkSize) {
    binary += String.fromCharCode(...bytes.slice(index, index + chunkSize))
  }
  return btoa(binary)
}

function base64ToBytes(text: string) {
  const binary = atob(text.replace(/\s/g, ''))
  return Uint8Array.from(binary, (char) => char.charCodeAt(0))
}

function wrapHtml(body: string, title: string) {
  return `<!doctype html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <title>${escapeHtml(title)}</title>
  <style>body{max-width:860px;margin:40px auto;padding:0 24px;font-family:"Microsoft YaHei","Segoe UI",sans-serif;line-height:1.75;color:#17202a}code{background:#eef2f5;padding:2px 5px;border-radius:4px}</style>
</head>
<body>
${body}
</body>
</html>
`
}

function markdownToHtml(text: string) {
  const html = text.split(/\r?\n/).map((line) => {
    const trimmed = line.trim()
    if (trimmed.startsWith('# ')) return `<h1>${escapeHtml(trimmed.slice(2))}</h1>`
    if (trimmed.startsWith('## ')) return `<h2>${escapeHtml(trimmed.slice(3))}</h2>`
    if (trimmed.startsWith('- ') || trimmed.startsWith('* ')) return `<li>${escapeHtml(trimmed.slice(2))}</li>`
    if (!trimmed) return ''
    return `<p>${escapeHtml(trimmed)}</p>`
  }).join('\n')
  return wrapHtml(html, 'Markdown 导出')
}

async function sha256(file: File) {
  const buffer = await file.arrayBuffer()
  const hash = await crypto.subtle.digest('SHA-256', buffer)
  return Array.from(new Uint8Array(hash)).map((byte) => byte.toString(16).padStart(2, '0')).join('')
}

async function md5Browser(file: File) {
  const bytes = new Uint8Array(await file.arrayBuffer())
  let a = 0x67452301
  let b = 0xefcdab89
  let c = 0x98badcfe
  let d = 0x10325476
  const leftRotate = (value: number, amount: number) => (value << amount) | (value >>> (32 - amount))
  const originalBitLength = bytes.length * 8
  const paddedLength = (((bytes.length + 8) >> 6) + 1) * 64
  const padded = new Uint8Array(paddedLength)
  padded.set(bytes)
  padded[bytes.length] = 0x80
  new DataView(padded.buffer).setUint32(paddedLength - 8, originalBitLength, true)
  const shifts = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21]
  const table = Array.from({ length: 64 }, (_, index) => Math.floor(Math.abs(Math.sin(index + 1)) * 2 ** 32) >>> 0)
  const view = new DataView(padded.buffer)
  for (let offset = 0; offset < paddedLength; offset += 64) {
    let aa = a
    let bb = b
    let cc = c
    let dd = d
    const words = Array.from({ length: 16 }, (_, index) => view.getUint32(offset + index * 4, true))
    for (let index = 0; index < 64; index += 1) {
      let f = 0
      let g = 0
      if (index < 16) {
        f = (bb & cc) | (~bb & dd)
        g = index
      } else if (index < 32) {
        f = (dd & bb) | (~dd & cc)
        g = (5 * index + 1) % 16
      } else if (index < 48) {
        f = bb ^ cc ^ dd
        g = (3 * index + 5) % 16
      } else {
        f = cc ^ (bb | ~dd)
        g = (7 * index) % 16
      }
      const temp = dd
      dd = cc
      cc = bb
      bb = (bb + leftRotate((aa + f + table[index] + words[g]) >>> 0, shifts[Math.floor(index / 16) * 4 + (index % 4)])) >>> 0
      aa = temp
    }
    a = (a + aa) >>> 0
    b = (b + bb) >>> 0
    c = (c + cc) >>> 0
    d = (d + dd) >>> 0
  }
  return [a, b, c, d].map((word) => word.toString(16).padStart(8, '0').match(/../g)?.reverse().join('')).join('')
}

function decodedTextScore(text: string) {
  const replacements = (text.match(/\uFFFD/g) ?? []).length
  const controls = Array.from(text).filter((char) => {
    const code = char.charCodeAt(0)
    return code < 32 && char !== '\n' && char !== '\r' && char !== '\t'
  }).length
  return replacements * 100 + controls * 20
}

async function readBrowserText(file: File) {
  const buffer = await file.arrayBuffer()
  const bytes = new Uint8Array(buffer)
  const candidates: string[] = []
  const tryDecode = (label: string) => {
    try {
      candidates.push(new TextDecoder(label, { fatal: false }).decode(bytes).replace(/^\uFEFF/, ''))
    } catch {
      // Some WebView versions do not expose every legacy decoder.
    }
  }

  if (bytes[0] === 0xff && bytes[1] === 0xfe) tryDecode('utf-16le')
  if (bytes[0] === 0xfe && bytes[1] === 0xff) tryDecode('utf-16be')
  ;['utf-8', 'gb18030', 'gbk', 'big5', 'windows-1252'].forEach(tryDecode)
  return candidates.sort((a, b) => decodedTextScore(a) - decodedTextScore(b))[0] ?? await file.text()
}

async function processBrowserFile(file: File, toolId: ToolId): Promise<BrowserResult> {
  const name = baseName(file.name)
  if (toolId === 'sha256') {
    return {
      id: Date.now() + Math.random(),
      sourceName: file.name,
      outputName: `${file.name}.sha256.txt`,
      mime: 'text/plain;charset=utf-8',
      content: `${await sha256(file)}  ${file.name}\n`,
      summary: `已计算 ${file.name} 的 SHA-256。`,
    }
  }

  if (toolId === 'md5') {
    return {
      id: Date.now() + Math.random(),
      sourceName: file.name,
      outputName: `${file.name}.md5.txt`,
      mime: 'text/plain;charset=utf-8',
      content: `${await md5Browser(file)}  ${file.name}\n`,
      summary: `已计算 ${file.name} 的 MD5。`,
    }
  }

  if (toolId === 'base64-encode') {
    const bytes = new Uint8Array(await file.arrayBuffer())
    return browserResult(file.name, `${file.name}.base64.txt`, 'text/plain;charset=utf-8', `${bytesToBase64(bytes)}\n`, '已编码为 Base64。')
  }

  if (toolId === 'hex-encode') {
    const bytes = new Uint8Array(await file.arrayBuffer())
    return browserResult(file.name, `${file.name}.hex.txt`, 'text/plain;charset=utf-8', `${bytesToHex(bytes)}\n`, '已编码为 Hex。')
  }

  const text = await readBrowserText(file)
  if (toolId === 'json-pretty') return browserResult(file.name, `${name}.pretty.json`, 'application/json;charset=utf-8', `${JSON.stringify(JSON.parse(text), null, 2)}\n`, '已美化 JSON。')
  if (toolId === 'json-minify') return browserResult(file.name, `${name}.min.json`, 'application/json;charset=utf-8', JSON.stringify(JSON.parse(text)), '已压缩 JSON。')
  if (toolId === 'csv-to-json') return browserResult(file.name, `${name}.json`, 'application/json;charset=utf-8', `${csvToJson(text)}\n`, '已将 CSV 转为 JSON。')
  if (toolId === 'json-to-csv') return browserResult(file.name, `${name}.csv`, 'text/csv;charset=utf-8', jsonToCsv(text), '已将 JSON 转为 CSV。')
  if (toolId === 'csv-to-tsv') return browserResult(file.name, `${name}.tsv`, 'text/tab-separated-values;charset=utf-8', csvToTsv(text), '已将 CSV 转为 TSV。')
  if (toolId === 'tsv-to-csv') return browserResult(file.name, `${name}.csv`, 'text/csv;charset=utf-8', tsvToCsv(text), '已将 TSV 转为 CSV。')
  if (toolId === 'json-to-ndjson') return browserResult(file.name, `${name}.ndjson`, 'application/x-ndjson;charset=utf-8', jsonToNdjson(text), '已将 JSON 转为 NDJSON。')
  if (toolId === 'ndjson-to-json') return browserResult(file.name, `${name}.json`, 'application/json;charset=utf-8', `${ndjsonToJson(text)}\n`, '已将 NDJSON 转为 JSON。')
  if (toolId === 'json-to-yaml') return browserResult(file.name, `${name}.yaml`, 'text/yaml;charset=utf-8', `${jsonToYaml(text)}\n`, '已将 JSON 转为 YAML。')
  if (toolId === 'json-to-xml') return browserResult(file.name, `${name}.xml`, 'application/xml;charset=utf-8', `${jsonToXml(text)}\n`, '已将 JSON 转为 XML。')
  if (toolId === 'xml-to-text') return browserResult(file.name, `${name}.txt`, 'text/plain;charset=utf-8', `${htmlToText(text)}\n`, '已将 XML 转为文本。')
  if (toolId === 'markdown-to-html') return browserResult(file.name, `${name}.html`, 'text/html;charset=utf-8', markdownToHtml(text), '已将 Markdown 转为 HTML。')
  if (toolId === 'text-to-html') return browserResult(file.name, `${name}.html`, 'text/html;charset=utf-8', wrapHtml(`<pre>${escapeHtml(text)}</pre>`, '文本导出'), '已将文本转为 HTML。')
  if (toolId === 'html-to-text') return browserResult(file.name, `${name}.txt`, 'text/plain;charset=utf-8', `${htmlToText(text)}\n`, '已将 HTML 转为文本。')
  if (toolId === 'text-to-lines') return browserResult(file.name, `${name}.lines.txt`, 'text/plain;charset=utf-8', `${textToLines(text)}\n`, '已添加行号。')
  if (toolId === 'text-sort-asc') return browserResult(file.name, `${name}.sorted.txt`, 'text/plain;charset=utf-8', `${textSortAsc(text)}\n`, '已排序文本行。')
  if (toolId === 'text-dedupe-lines') return browserResult(file.name, `${name}.dedupe.txt`, 'text/plain;charset=utf-8', `${textDedupeLines(text)}\n`, '已去除重复行。')
  if (toolId === 'text-word-count') return browserResult(file.name, `${name}.stats.json`, 'application/json;charset=utf-8', `${textStats(text, file.size)}\n`, '已生成文本统计。')
  if (toolId === 'text-uppercase') return browserResult(file.name, `${name}.upper.txt`, 'text/plain;charset=utf-8', `${text.toUpperCase()}\n`, '已转为大写。')
  if (toolId === 'text-lowercase') return browserResult(file.name, `${name}.lower.txt`, 'text/plain;charset=utf-8', `${text.toLowerCase()}\n`, '已转为小写。')
  if (toolId === 'text-trim-lines') return browserResult(file.name, `${name}.trimmed.txt`, 'text/plain;charset=utf-8', `${text.split(/\r?\n/).map((line) => line.trim()).join('\n')}\n`, '已清理行首尾空白。')
  if (toolId === 'text-reverse-lines') return browserResult(file.name, `${name}.reversed.txt`, 'text/plain;charset=utf-8', `${textReverseLines(text)}\n`, '已反转文本行。')
  if (toolId === 'slugify-text') return browserResult(file.name, `${name}.slug.txt`, 'text/plain;charset=utf-8', `${slugifyText(text)}\n`, '已生成 Slug。')
  if (toolId === 'base64-decode') return browserResult(file.name, `${name}.decoded`, 'application/octet-stream', base64ToBytes(text), '已解码 Base64。')
  if (toolId === 'url-encode') return browserResult(file.name, `${name}.urlencoded.txt`, 'text/plain;charset=utf-8', `${urlEncode(text)}\n`, '已完成 URL 编码。')
  if (toolId === 'url-decode') return browserResult(file.name, `${name}.urldecoded.txt`, 'text/plain;charset=utf-8', `${urlDecode(text)}\n`, '已完成 URL 解码。')
  if (toolId === 'hex-decode') return browserResult(file.name, `${name}.decoded`, 'application/octet-stream', hexToBytes(text), '已解码 Hex。')
  if (toolId === 'srt-to-vtt') return browserResult(file.name, `${name}.vtt`, 'text/vtt;charset=utf-8', srtToVtt(text), '已将 SRT 转为 VTT。')
  if (toolId === 'vtt-to-srt') return browserResult(file.name, `${name}.srt`, 'text/plain;charset=utf-8', `${vttToSrt(text)}\n`, '已将 VTT 转为 SRT。')
  throw new Error('该功能需要在 Tauri 桌面模式下运行。')
}

function browserResult(sourceName: string, outputName: string, mime: string, content: string | Uint8Array, summary: string): BrowserResult {
  return { id: Date.now() + Math.random(), sourceName, outputName, mime, content, summary: `${summary} ${sourceName}` }
}

function downloadText(result: BrowserResult) {
  const blob = result.content instanceof Uint8Array
    ? (() => {
    const buffer = new ArrayBuffer(result.content.byteLength)
    new Uint8Array(buffer).set(result.content)
        return new Blob([buffer], { type: result.mime })
      })()
    : new Blob([result.content], { type: result.mime })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = result.outputName
  link.click()
  URL.revokeObjectURL(url)
}

function App() {
  const [tasks, setTasks] = useState<QueueTask[]>([])
  const [browserResults, setBrowserResults] = useState<BrowserResult[]>([])
  const [desktopResults, setDesktopResults] = useState<DesktopTaskResult[]>([])
  const [activeBrowserResultId, setActiveBrowserResultId] = useState<number | null>(null)
  const [outputDir, setOutputDir] = useState('')
  const [engines, setEngines] = useState<EngineStatus[]>([])
  const [toolQuery, setToolQuery] = useState('')
  const [activeCategory, setActiveCategory] = useState('全部')
  const [isDraggingFiles, setIsDraggingFiles] = useState(false)
  const [isBatchRunning, setIsBatchRunning] = useState(false)
  const [stopRequested, setStopRequested] = useState(false)
  const [now, setNow] = useState(Date.now())
  const [logLines, setLogLines] = useState<string[]>([
    isTauri ? '桌面模式已启用：可选择文件路径并把结果写入输出目录。' : '浏览器预览模式：支持内部文本/数据工具，外部引擎功能请在桌面模式使用。',
  ])
  const inputRef = useRef<HTMLInputElement | null>(null)
  const stopRequestedRef = useRef(false)

  function prependLogs(lines: string[]) {
    setLogLines((current) => limitVisibleLogs([...compactTaskLogs(lines), ...current]))
  }

  function prependLog(line: string) {
    prependLogs([line])
  }

  const activeBrowserResult = browserResults.find((item) => item.id === activeBrowserResultId) ?? browserResults[0] ?? null
  const completedDesktopResults = desktopResults.filter((item) => item.ok)
  const categories = useMemo(() => ['全部', ...Array.from(new Set(tools.map(toolCategory)))], [])
  const availableTools = useMemo(() => {
    const query = toolQuery.trim().toLowerCase()
    return tools.filter((tool) => {
      const categoryMatches = activeCategory === '全部' || toolCategory(tool) === activeCategory
      const queryMatches = !query || [tool.name, tool.id, tool.accept, tool.output, tool.engine, tool.description].some((value) => value.toLowerCase().includes(query))
      return categoryMatches && queryMatches
    })
  }, [activeCategory, toolQuery])
  const taskStats = useMemo(() => ({
    waiting: tasks.filter((task) => task.status === 'waiting').length,
    running: tasks.filter((task) => task.status === 'running').length,
    done: tasks.filter((task) => task.status === 'done').length,
    error: tasks.filter((task) => task.status === 'error').length,
  }), [tasks])
  const runnableTaskCount = taskStats.waiting + taskStats.error

  useEffect(() => {
    if (!isTauri) return
    let disposed = false
    let unlisten: (() => void) | undefined

    getCurrentWindow().onDragDropEvent((event) => {
      if (event.payload.type === 'enter' || event.payload.type === 'over') {
        setIsDraggingFiles(true)
      } else if (event.payload.type === 'leave') {
        setIsDraggingFiles(false)
      } else if (event.payload.type === 'drop') {
        setIsDraggingFiles(false)
        void addDesktopPaths(event.payload.paths)
      }
    }).then((handler) => {
      if (disposed) {
        handler()
      } else {
        unlisten = handler
      }
    }).catch((error) => {
      prependLog(`拖放监听启动失败：${String(error)}`)
    })

    return () => {
      disposed = true
      unlisten?.()
    }
  }, [])

  useEffect(() => {
    if (!tasks.some((task) => task.status === 'running')) return
    const timer = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(timer)
  }, [tasks])

  function addBrowserFiles(fileList: FileList | File[]) {
    const files = Array.from(fileList)
    if (files.length === 0) return
    setTasks((current) => [
      ...files.map((file) => ({
        id: Date.now() + Math.random(),
        mode: 'browser' as const,
        name: file.name,
        size: file.size,
        file,
        toolId: suggestToolByName(file.name),
        toolIds: [suggestToolByName(file.name)],
        status: 'waiting' as const,
        message: '已自动推荐功能。',
      })),
      ...current,
    ])
    prependLog(`已导入 ${files.length} 个浏览器文件。`)
  }

  async function addDesktopPaths(paths: string[]) {
    const files = paths.filter((path) => path.trim().length > 0)
    if (files.length === 0) return
    const analyzed = await Promise.all(files.map(async (path) => {
      try {
        const analysis = await invoke<FileAnalysis>('analyze_file_path', { path })
        return { path, analysis }
      } catch {
        return { path, analysis: null }
      }
    }))
    setTasks((current) => [
      ...analyzed.map(({ path, analysis }) => {
        const name = analysis?.file_name || path.split(/[\\/]/).pop() || path
        const isDirectory = analysis?.is_directory ?? false
        const suggested = analysis?.suggested_tool_ids.find((toolId) => tools.some((tool) => tool.id === toolId))
        const toolId = suggested || (isDirectory ? 'archive-to-zip' : suggestToolByName(path))
        const directConversion = hasDirectConversion(name, isDirectory)
        return {
          id: Date.now() + Math.random(),
          mode: 'desktop' as const,
          name,
          inputPath: path,
          size: isDirectory ? undefined : analysis?.size_bytes,
          toolId,
          toolIds: [toolId],
          status: 'waiting' as const,
          message: isDirectory
            ? '已识别为文件夹，推荐压缩为 ZIP。'
            : directConversion
              ? '已自动推荐功能。'
              : `暂未识别可转换格式（.${getExtension(name) || '无扩展名'}），当前仅推荐校验/编码类工具。`,
          isDirectory,
        }
      }),
      ...current,
    ])
    prependLog(`已添加 ${files.length} 个桌面文件。`)
  }

  async function addDesktopFiles() {
    try {
      const selected = await open({ multiple: true, directory: false })
      const paths = Array.isArray(selected) ? selected : selected ? [selected] : []
      await addDesktopPaths(paths)
    } catch (error) {
      prependLog(`选择文件失败：${String(error)}`)
    }
  }

  async function addDesktopFolder() {
    try {
      const selected = await open({ multiple: false, directory: true })
      const paths = Array.isArray(selected) ? selected : selected ? [selected] : []
      await addDesktopPaths(paths)
    } catch (error) {
      prependLog(`选择文件夹失败：${String(error)}`)
    }
  }

  async function chooseOutputDir() {
    try {
      const selected = await open({ multiple: false, directory: true })
      if (typeof selected === 'string') setOutputDir(selected)
    } catch (error) {
      prependLog(`选择输出目录失败：${String(error)}`)
    }
  }

  function resetOutputDir() {
    setOutputDir('')
    prependLog('输出位置已恢复为默认：生成在原文件所在文件夹。')
  }

  async function scanEngines() {
    if (!isTauri) {
      prependLog('浏览器模式不能扫描本机引擎，请在桌面模式使用。')
      return
    }
    const result = await invoke<EngineStatus[]>('get_engine_statuses')
    setEngines(result)
    prependLog(`引擎扫描完成：${result.filter((item) => item.installed).length}/${result.length} 可用。`)
  }

  function updateTaskTool(taskId: number, toolId: ToolId) {
    setTasks((current) => current.map((task) => task.id === taskId ? { ...task, toolId, toolIds: [toolId], status: 'waiting', message: '已切换为单一功能，等待执行。', outputPath: undefined, outputPaths: undefined } : task))
  }

  function toggleTaskTool(taskId: number, toolId: ToolId) {
    setTasks((current) => current.map((task) => {
      if (task.id !== taskId) return task
      const existing = selectedToolIds(task)
      const next = existing.includes(toolId)
        ? existing.filter((id) => id !== toolId)
        : [...existing, toolId]
      const normalized = next.length > 0 ? next : [task.toolId]
      return {
        ...task,
        toolId: normalized[0],
        toolIds: normalized,
        status: task.status === 'done' ? 'waiting' : task.status,
        message: normalized.length > 1 ? `已选择 ${normalized.length} 种输出格式，等待执行。` : '已更新输出格式，等待执行。',
        outputPath: undefined,
        outputPaths: undefined,
      }
    }))
  }

  function selectAllTaskTools(taskId: number) {
    setTasks((current) => current.map((task) => {
      if (task.id !== taskId) return task
      const ids = toolsForName(task.name, task.isDirectory).map((tool) => tool.id)
      return {
        ...task,
        toolId: ids[0] ?? task.toolId,
        toolIds: ids.length ? ids : [task.toolId],
        status: task.status === 'done' ? 'waiting' : task.status,
        message: ids.length > 1 ? `已选择 ${ids.length} 种输出格式，等待执行。` : '已选择当前可用格式。',
        outputPath: undefined,
        outputPaths: undefined,
      }
    }))
  }

  function selectRecommendedTaskTool(taskId: number) {
    setTasks((current) => current.map((task) => {
      if (task.id !== taskId) return task
      return {
        ...task,
        toolIds: [task.toolId],
        status: task.status === 'done' ? 'waiting' : task.status,
        message: '已恢复为推荐单格式，等待执行。',
        outputPath: undefined,
        outputPaths: undefined,
      }
    }))
  }

  async function chooseTaskOutputDir(taskId: number) {
    if (!isTauri) {
      prependLog('浏览器模式不能为单个文件选择本机输出目录。')
      return
    }
    try {
      const selected = await open({ multiple: false, directory: true })
      if (typeof selected !== 'string') return
      setTasks((current) => current.map((task) => task.id === taskId ? {
        ...task,
        outputDir: selected,
        status: task.status === 'done' ? 'waiting' : task.status,
        message: task.status === 'done' ? '已设置单独输出位置，等待重新执行。' : task.message,
      } : task))
      prependLog(`已为单个文件设置输出位置：${selected}`)
    } catch (error) {
      prependLog(`选择单文件输出目录失败：${String(error)}`)
    }
  }

  function resetTaskOutputDir(taskId: number) {
    setTasks((current) => current.map((task) => task.id === taskId ? {
      ...task,
      outputDir: undefined,
      status: task.status === 'done' ? 'waiting' : task.status,
      message: task.status === 'done' ? '已恢复使用全局/默认输出位置，等待重新执行。' : task.message,
    } : task))
  }

  function removeTask(taskId: number) {
    setTasks((current) => current.filter((task) => task.id !== taskId))
  }

function clearTasks() {
  setTasks([])
}

function clearDoneTasks() {
  setTasks((current) => current.filter((task) => task.status !== 'done'))
}

async function rerunFailed() {
  const failedTasks = tasks.filter((task) => task.status === 'error')
  await runTaskPool(failedTasks)
}

async function emergencyStop() {
  stopRequestedRef.current = true
  setStopRequested(true)
  setIsBatchRunning(false)
  setTasks((current) => current.map((task) => task.status === 'running' ? { ...task, status: 'error', message: '已紧急停止。' } : task))
  if (!isTauri) {
    prependLog('已停止浏览器队列。')
    return
  }
  try {
    const message = await invoke<string>('cancel_conversions')
    prependLog(message)
  } catch (error) {
    prependLog(`紧急停止失败：${String(error)}`)
  }
}

async function revealOutput(path?: string) {
  if (!path) return
  if (!isTauri) {
    prependLog('浏览器模式不能打开本机输出位置。')
    return
  }
  try {
    await invoke('reveal_path', { path })
    prependLog(`已打开输出位置：${path}`)
  } catch (error) {
    prependLog(`打开输出位置失败：${String(error)}`)
  }
}

function downloadJsonFile(name: string, data: unknown) {
  const blob = new Blob([`${JSON.stringify(data, null, 2)}\n`], { type: 'application/json;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = name
  link.click()
  URL.revokeObjectURL(url)
}

function exportRunReport() {
  downloadJsonFile(`openformat-run-report-${new Date().toISOString().replace(/[:.]/g, '-')}.json`, {
    app: 'OpenFormat Desktop',
    version: '1.0.0',
    generated_at: new Date().toISOString(),
    output_dir: outputDir || null,
    task_stats: taskStats,
    tasks: tasks.map(({ file: _file, ...task }) => task),
    desktop_results: desktopResults,
    browser_results: browserResults.map(({ content, ...result }) => ({
      ...result,
      content_preview: typeof content === 'string' ? content.slice(0, 500) : `binary:${content.byteLength}`,
    })),
    logs: logLines,
  })
  prependLog('已导出运行报告。')
}

function exportToolCatalog() {
  downloadJsonFile('openformat-tool-catalog-1.0.0.json', tools.map((tool) => ({ ...tool, category: toolCategory(tool) })))
  prependLog('已导出工具目录。')
}

async function runTask(task: QueueTask) {
    const toolIds = selectedToolIds(task)
    const startedAt = Date.now()
    setTasks((current) => current.map((item) => item.id === task.id ? {
      ...item,
      status: 'running',
      message: toolIds.length > 1 ? `准备执行 ${toolIds.length} 种输出...` : `准备执行：${toolName(toolIds[0])}`,
      startedAt,
      finishedAt: undefined,
      progressCurrent: 0,
      progressTotal: toolIds.length,
    } : item))
    try {
      if (task.mode === 'desktop') {
        const effectiveOutputDir = task.outputDir || outputDir || null
        const results: DesktopTaskResult[] = []
        for (const [index, toolId] of toolIds.entries()) {
          if (stopRequestedRef.current) throw new Error('转换已被紧急停止。')
          setTasks((current) => current.map((item) => item.id === task.id ? {
            ...item,
            status: 'running',
            message: `正在执行 ${index + 1}/${toolIds.length}：${toolName(toolId)}`,
            progressCurrent: index + 1,
            progressTotal: toolIds.length,
          } : item))
          const result = await invoke<DesktopTaskResult>('run_desktop_task', {
            task: { input_path: task.inputPath, output_dir: effectiveOutputDir, tool_id: toolId },
          })
          results.push(result)
          if (!result.ok) {
            throw new Error(`${toolName(toolId)} 失败：${result.summary}`)
          }
        }
        setDesktopResults((current) => [...results, ...current])
        const outputPaths = results.map((result) => result.output_path).filter((path): path is string => Boolean(path))
        const summary = toolIds.length > 1
            ? `已生成 ${outputPaths.length}/${toolIds.length} 种输出。`
            : results[0]?.summary ?? '转换完成。'
        setTasks((current) => current.map((item) => item.id === task.id ? {
          ...item,
          status: 'done',
          message: summary,
          outputPath: outputPaths[0],
          outputPaths,
          finishedAt: Date.now(),
          progressCurrent: toolIds.length,
          progressTotal: toolIds.length,
        } : item))
        prependLogs(results.flatMap((result) => result.log))
      } else if (task.file) {
        const results: BrowserResult[] = []
        for (const [index, toolId] of toolIds.entries()) {
          if (stopRequestedRef.current) throw new Error('转换已被紧急停止。')
          setTasks((current) => current.map((item) => item.id === task.id ? {
            ...item,
            status: 'running',
            message: `正在执行 ${index + 1}/${toolIds.length}：${toolName(toolId)}`,
            progressCurrent: index + 1,
            progressTotal: toolIds.length,
          } : item))
          results.push(await processBrowserFile(task.file, toolId))
        }
        setBrowserResults((current) => [...results, ...current])
        setActiveBrowserResultId(results[0]?.id ?? null)
        const summary = toolIds.length > 1 ? `已生成 ${results.length}/${toolIds.length} 种浏览器结果。` : results[0]?.summary ?? '转换完成。'
        setTasks((current) => current.map((item) => item.id === task.id ? {
          ...item,
          status: 'done',
          message: summary,
          outputPaths: results.map((result) => result.outputName),
          finishedAt: Date.now(),
          progressCurrent: toolIds.length,
          progressTotal: toolIds.length,
        } : item))
        prependLogs(results.map((result) => result.summary))
      }
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      setTasks((current) => current.map((item) => item.id === task.id ? { ...item, status: 'error', message, finishedAt: Date.now() } : item))
      prependLog(`执行失败：${task.name}，${message}`)
    }
  }

  async function runTaskPool(runnableTasks: QueueTask[]) {
    if (runnableTasks.length === 0) {
      prependLog('没有待执行或失败任务；已完成任务不会重复执行。')
      return
    }
    if (isBatchRunning) {
      prependLog('已有批量任务正在执行。')
      return
    }

    const concurrency = isTauri
      ? Math.min(DESKTOP_BATCH_CONCURRENCY, runnableTasks.length)
      : 1
    stopRequestedRef.current = false
    setStopRequested(false)
    if (isTauri) {
      await invoke('reset_conversion_cancel')
    }
    setIsBatchRunning(true)
    prependLog(`开始执行 ${runnableTasks.length} 个任务（${concurrency} 路并行）。`)
    try {
      let index = 0
      async function worker() {
        while (index < runnableTasks.length) {
          if (stopRequestedRef.current) return
          const task = runnableTasks[index]
          index += 1
          await runTask(task)
        }
      }
      await Promise.all(Array.from({ length: concurrency }, worker))
      prependLog(stopRequestedRef.current ? '批量执行已停止。' : `批量执行完成：共处理 ${runnableTasks.length} 个任务。`)
    } finally {
      setIsBatchRunning(false)
    }
  }

  async function runAll() {
    const runnableTasks = tasks.filter((task) => task.status === 'waiting' || task.status === 'error')
    await runTaskPool(runnableTasks)
  }

  return (
    <div className="app-shell">
      <header className="titlebar">
        <div className="brand">
          <div className="brand-mark">FX</div>
          <div>
            <strong>OpenFormat Desktop</strong>
            <span>{isTauri ? '桌面 V1.0' : '浏览器预览'} · 本地文件转换与批处理工作台</span>
          </div>
        </div>
        <div className="toolbar">
          <button type="button" onClick={isTauri ? addDesktopFiles : () => inputRef.current?.click()}>选择文件</button>
          <button type="button" onClick={addDesktopFolder} disabled={!isTauri}>选择文件夹</button>
          <button type="button" onClick={scanEngines} disabled={!isTauri}>扫描引擎</button>
          <button type="button" onClick={rerunFailed} disabled={isBatchRunning || !tasks.some((task) => task.status === 'error')}>重跑失败</button>
          <button type="button" onClick={clearDoneTasks} disabled={!tasks.some((task) => task.status === 'done')}>清理完成</button>
          <button type="button" onClick={exportRunReport} disabled={tasks.length === 0 && logLines.length === 0}>导出报告</button>
          <button type="button" onClick={clearTasks} disabled={tasks.length === 0}>清空队列</button>
          <button type="button" className="danger-button" onClick={emergencyStop} disabled={!isBatchRunning && !tasks.some((task) => task.status === 'running')}>紧急停止</button>
          <button type="button" className="primary" onClick={runAll} disabled={isBatchRunning || runnableTaskCount === 0}>{isBatchRunning ? '执行中...' : '执行全部'}</button>
        </div>
      </header>

      <div className="workspace">
        <aside className="panel left-panel">
          <section>
            <p className="section-title">转换能力</p>
            <input
              className="tool-search"
              value={toolQuery}
              onChange={(event) => setToolQuery(event.target.value)}
              placeholder="搜索功能、格式或引擎"
            />
            <div className="category-tabs">
              {categories.map((category) => (
                <button
                  type="button"
                  className={category === activeCategory ? 'active' : ''}
                  onClick={() => setActiveCategory(category)}
                  key={category}
                >
                  {category}
                </button>
              ))}
            </div>
            <button type="button" className="catalog-button" onClick={exportToolCatalog}>导出工具目录</button>
            {availableTools.map((tool) => (
              <div className="preset" key={tool.id}>
                <strong>{tool.name}</strong>
                <span>{toolCategory(tool)} · {tool.engine === 'internal' ? '内置' : tool.engine} · {tool.accept} -&gt; {tool.output}</span>
              </div>
            ))}
          </section>
        </aside>

        <main className="panel main-panel">
          <div className="main-head">
            <div>
              <h1>V1.0 转换中心</h1>
              <p>{isTauri ? '可设置全局输出位置，也可在队列里为单个文件单独设置；都不指定时生成在原文件所在文件夹。' : '浏览器模式下结果通过下载保存。'}</p>
            </div>
            <div className="summary">
              <strong>{tasks.length}</strong>
              <span>个任务</span>
            </div>
          </div>
          <div className="status-strip">
            <span>等待 {taskStats.waiting}</span>
            <span>执行中 {taskStats.running}</span>
            <span>完成 {taskStats.done}</span>
            <span>失败 {taskStats.error}</span>
            <span>可见工具 {availableTools.length}/{tools.length}</span>
            {stopRequested ? <span>停止中</span> : null}
            {isBatchRunning ? <span>并行 {DESKTOP_BATCH_CONCURRENCY} 路</span> : null}
          </div>

          <section className="output-panel">
            <div>
              <strong>输出位置</strong>
              <span>{isTauri ? (outputDir ? `全局：${outputDir}` : '全局默认：原文件所在文件夹；单文件设置会优先生效') : '浏览器模式：下载保存'}</span>
            </div>
            <div className="output-actions">
              <button type="button" onClick={chooseOutputDir} disabled={!isTauri}>选择目录</button>
              <button type="button" onClick={resetOutputDir} disabled={!isTauri || !outputDir}>恢复默认</button>
            </div>
          </section>

          <section
            className={`dropzone ${isDraggingFiles ? 'dragging' : ''}`}
            onDragEnter={(event) => {
              event.preventDefault()
              if (!isTauri) setIsDraggingFiles(true)
            }}
            onDragOver={(event) => {
              event.preventDefault()
              if (!isTauri) setIsDraggingFiles(true)
            }}
            onDragLeave={(event) => {
              event.preventDefault()
              if (!isTauri) setIsDraggingFiles(false)
            }}
            onDrop={(event) => {
              event.preventDefault()
              setIsDraggingFiles(false)
              if (!isTauri) addBrowserFiles(event.dataTransfer.files)
            }}
          >
            <input
              ref={inputRef}
              type="file"
              multiple
              className="hidden-input"
              onChange={(event) => {
                if (event.target.files) addBrowserFiles(event.target.files)
                event.currentTarget.value = ''
              }}
            />
            <div>
              <strong>拖入文件，或点击“选择文件”</strong>
              <span>导入后自动推荐功能；每个任务都可以单独切换功能、删除或执行。</span>
            </div>
            <button type="button" onClick={isTauri ? addDesktopFiles : () => inputRef.current?.click()}>添加文件</button>
          </section>

          <section className="queue">
            <div className="queue-row queue-header">
              <span>文件</span>
              <span>大小</span>
              <span>输出格式</span>
              <span>输出位置</span>
              <span>状态</span>
              <span>操作</span>
            </div>
            {tasks.map((task) => {
              const taskTools = toolsForName(task.name, task.isDirectory)
              const pickedToolIds = selectedToolIds(task)
              const elapsedLabel = task.status === 'running'
                ? formatElapsed(now - (task.startedAt ?? now))
                : task.finishedAt && task.startedAt
                  ? formatElapsed(task.finishedAt - task.startedAt)
                  : ''
              const progressTotal = task.progressTotal ?? pickedToolIds.length
              const progressCurrent = task.status === 'done' ? progressTotal : task.progressCurrent ?? 0
              const progressPercent = progressTotal > 0 ? Math.min(100, Math.round((progressCurrent / progressTotal) * 100)) : 0
              return (
                <div className="queue-row" key={task.id}>
                  <div className="file-cell">
                    <strong>{task.name}</strong>
                    <span>{task.outputPaths?.length ? `${task.message} 最近输出：${task.outputPaths[0]}` : task.outputPath ?? task.message}</span>
                    {task.status === 'running' || task.status === 'done' || task.status === 'error' ? (
                      <div className="task-progress">
                        <div className="task-progress-track">
                          <div className="task-progress-fill" style={{ width: `${task.status === 'error' ? Math.max(progressPercent, 8) : progressPercent}%` }} />
                        </div>
                        <span>{progressCurrent}/{progressTotal} · {elapsedLabel}</span>
                      </div>
                    ) : null}
                  </div>
                  <span>{formatBytes(task.size)}</span>
                  <div className="multi-tool-cell">
                    <select className="tool-select" value={task.toolId} onChange={(event) => updateTaskTool(task.id, event.target.value as ToolId)}>
                      {taskTools.map((tool) => (
                        <option value={tool.id} key={tool.id}>{tool.name}</option>
                      ))}
                    </select>
                    <div className="tool-picks">
                      {taskTools.map((tool) => (
                        <label className={`tool-pick ${pickedToolIds.includes(tool.id) ? 'selected' : ''}`} key={tool.id}>
                          <input
                            type="checkbox"
                            checked={pickedToolIds.includes(tool.id)}
                            onChange={() => toggleTaskTool(task.id, tool.id)}
                            disabled={task.status === 'running'}
                          />
                          <span>{tool.output}</span>
                        </label>
                      ))}
                    </div>
                    <div className="tool-pick-actions">
                      <button type="button" className="mini-button" onClick={() => selectAllTaskTools(task.id)} disabled={task.status === 'running'}>全选</button>
                      <button type="button" className="mini-button" onClick={() => selectRecommendedTaskTool(task.id)} disabled={task.status === 'running' || pickedToolIds.length === 1}>单选</button>
                      <span>{pickedToolIds.length} 种</span>
                    </div>
                  </div>
                  <div className="task-output-cell">
                    <span>{task.mode === 'desktop' ? (task.outputDir || outputDir || '默认：原文件旁') : '浏览器下载'}</span>
                    <div>
                      <button type="button" className="mini-button" onClick={() => chooseTaskOutputDir(task.id)} disabled={!isTauri || task.mode !== 'desktop'}>选择</button>
                      <button type="button" className="mini-button" onClick={() => resetTaskOutputDir(task.id)} disabled={!task.outputDir}>默认</button>
                    </div>
                  </div>
                  <span className={`pill ${task.status === 'done' ? 'ready' : task.status === 'error' ? 'warning' : 'planned'}`}>
                    {task.status === 'running' ? '执行中' : task.status === 'done' ? '已完成' : task.status === 'error' ? '失败' : '等待'}
                  </span>
                  <div className="row-actions">
                    <button type="button" className="text-button" onClick={() => runTask(task)} disabled={isBatchRunning || task.status === 'running' || task.status === 'done'}>执行</button>
                    <button type="button" className="text-button" onClick={() => revealOutput(task.outputPath)} disabled={!task.outputPath}>打开</button>
                    <button type="button" className="danger-button" onClick={() => removeTask(task.id)}>删除</button>
                  </div>
                </div>
              )
            })}
          </section>
        </main>

        <aside className="panel right-panel">
          <section className="control-card">
            <h2>结果管理</h2>
            <div className="field"><span>桌面成功结果</span><strong>{completedDesktopResults.length}</strong></div>
            <div className="field"><span>浏览器结果</span><strong>{browserResults.length}</strong></div>
            <div className="field"><span>引擎可用</span><strong>{engines.filter((item) => item.installed).length}/{engines.length || '-'}</strong></div>
          </section>

          <section className="control-card result-card">
            <h2>最近浏览器结果</h2>
            {activeBrowserResult ? (
              <>
                <p className="muted">{activeBrowserResult.summary}</p>
                <button type="button" className="primary result-button" onClick={() => downloadText(activeBrowserResult)}>
                  下载 {activeBrowserResult.outputName}
                </button>
                <pre className="preview">
                  {typeof activeBrowserResult.content === 'string'
                    ? activeBrowserResult.content.slice(0, 1800)
                    : `二进制结果：${activeBrowserResult.content.byteLength} 字节`}
                </pre>
              </>
            ) : (
              <p className="muted">桌面任务会直接写入输出目录；浏览器任务会在这里显示下载按钮。</p>
            )}
          </section>

          <section className="control-card log-card">
            <h2>任务日志</h2>
            <div className="log">
              {logLines.map((line, index) => (
                <p key={`${line}-${index}`}>[{String(index + 1).padStart(2, '0')}] {line}</p>
              ))}
            </div>
          </section>
        </aside>
      </div>
    </div>
  )
}

export default App

