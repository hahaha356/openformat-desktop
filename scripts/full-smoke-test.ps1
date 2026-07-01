param(
  [string]$Root = "$PSScriptRoot\..\test-artifacts\full-smoke"
)

$ErrorActionPreference = 'Stop'

function Resolve-RepoPath([string]$Path) {
  [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot "..\$Path"))
}

$repoRoot = Resolve-RepoPath "."
$srcTaUri = Join-Path $repoRoot 'src-tauri'
$inputs = Join-Path $Root 'inputs'
$outputs = Join-Path $Root 'outputs'
$manifestPath = Join-Path $Root 'full-smoke-manifest.json'
$summaryPath = Join-Path $Root 'summary.txt'

if (Test-Path -LiteralPath $Root) {
  Remove-Item -LiteralPath $Root -Recurse -Force
}
[System.IO.Directory]::CreateDirectory($inputs) | Out-Null
[System.IO.Directory]::CreateDirectory($outputs) | Out-Null

function Tool([string]$Relative) {
  Join-Path $repoRoot $Relative
}

$ffmpeg = Tool 'tools\ffmpeg\bin\ffmpeg.exe'
$magick = Tool 'tools\imagemagick\magick.exe'
$magickHome = Tool 'tools\imagemagick'
$pandoc = Tool 'tools\pandoc\pandoc.exe'
$soffice = Tool 'tools\libreoffice\program\soffice.exe'
$sevenZip = Tool 'tools\7zip\7z.exe'
$ebookConvert = Tool 'tools\calibre\Calibre\ebook-convert.exe'

function Add-Task([System.Collections.Generic.List[object]]$Tasks, [string]$Name, [string]$InputPath, [string]$ToolId) {
  $Tasks.Add([ordered]@{
    name = $Name
    input_path = $InputPath
    tool_id = $ToolId
  })
}

Set-Content -LiteralPath (Join-Path $inputs 'test.json') -Encoding UTF8 -Value @'
[
  {"name":"Li Lei","score":98,"major":"通信工程"},
  {"name":"Han Mei","score":91,"major":"电子信息"}
]
'@
Set-Content -LiteralPath (Join-Path $inputs 'object.json') -Encoding UTF8 -Value '{"project":"OpenFormat","ok":true,"count":3}'
Set-Content -LiteralPath (Join-Path $inputs 'test.csv') -Encoding UTF8 -Value "name,score,note`nLi Lei,98,通信`nHan Mei,91,signal"
Set-Content -LiteralPath (Join-Path $inputs 'test.tsv') -Encoding UTF8 -Value "name`tscore`nLi Lei`t98`nHan Mei`t91"
Set-Content -LiteralPath (Join-Path $inputs 'test.ndjson') -Encoding UTF8 -Value "{`"name`":`"Li Lei`",`"score`":98}`n{`"name`":`"Han Mei`",`"score`":91}"
Set-Content -LiteralPath (Join-Path $inputs 'test.xml') -Encoding UTF8 -Value '<root><title>OpenFormat</title><item>通信测试</item></root>'
Set-Content -LiteralPath (Join-Path $inputs 'test.txt') -Encoding UTF8 -Value "banana`napple`nbanana`n  通信原理  "
Set-Content -LiteralPath (Join-Path $inputs 'url.txt') -Encoding UTF8 -Value 'a b/中文?x=1'
Set-Content -LiteralPath (Join-Path $inputs 'base64.txt') -Encoding UTF8 -Value 'aGVsbG8='
Set-Content -LiteralPath (Join-Path $inputs 'hex.txt') -Encoding UTF8 -Value '4869'
Set-Content -LiteralPath (Join-Path $inputs 'test.md') -Encoding UTF8 -Value "# OpenFormat 测试`n`n- Markdown`n- PDF`n`n公式示例：y = ax + b"
Set-Content -LiteralPath (Join-Path $inputs 'test.html') -Encoding UTF8 -Value '<html><body><h1>OpenFormat</h1><p>HTML 中文测试</p></body></html>'
Set-Content -LiteralPath (Join-Path $inputs 'test.srt') -Encoding UTF8 -Value "1`n00:00:01,000 --> 00:00:02,000`nHello OpenFormat`n"
Set-Content -LiteralPath (Join-Path $inputs 'test.vtt') -Encoding UTF8 -Value "WEBVTT`n`n00:00:01.000 --> 00:00:02.000`nHello OpenFormat`n"
Set-Content -LiteralPath (Join-Path $inputs 'raw.bin') -Encoding Byte -Value ([byte[]](0x48,0x65,0x6c,0x6c,0x6f))

if (Test-Path -LiteralPath $magick) {
  $env:PATH = "$magickHome;$env:PATH"
  $env:MAGICK_HOME = $magickHome
  $env:MAGICK_CONFIGURE_PATH = $magickHome
  $env:MAGICK_CODER_MODULE_PATH = Join-Path $magickHome 'modules\coders'
  & $magick -size 320x180 xc:white -fill '#146c94' -draw 'rectangle 20,20 300,160' -fill white -pointsize 24 -gravity center -annotate 0 'OpenFormat OCR 123' (Join-Path $inputs 'test.png')
  & $magick (Join-Path $inputs 'test.png') (Join-Path $inputs 'test.jpg')
  & $magick (Join-Path $inputs 'test.png') (Join-Path $inputs 'test.webp')
  & $magick (Join-Path $inputs 'test.png') (Join-Path $inputs 'test.bmp')
  & $magick (Join-Path $inputs 'test.png') (Join-Path $inputs 'test.tiff')
}

if (Test-Path -LiteralPath $ffmpeg) {
  & $ffmpeg -y -f lavfi -i testsrc=size=320x180:rate=15 -f lavfi -i sine=frequency=880:sample_rate=44100 -t 2 -pix_fmt yuv420p -c:v libx264 -c:a aac (Join-Path $inputs 'test.mp4') | Out-Null
  & $ffmpeg -y -f lavfi -i sine=frequency=440:sample_rate=44100 -t 2 -c:a libmp3lame (Join-Path $inputs 'test.mp3') | Out-Null
  & $ffmpeg -y -f lavfi -i sine=frequency=330:sample_rate=44100 -t 2 (Join-Path $inputs 'test.wav') | Out-Null
  & $ffmpeg -y -f lavfi -i sine=frequency=220:sample_rate=44100 -t 2 (Join-Path $inputs 'test.flac') | Out-Null
}

if (Test-Path -LiteralPath $pandoc) {
  & $pandoc (Join-Path $inputs 'test.md') -o (Join-Path $inputs 'test.docx')
  & $pandoc (Join-Path $inputs 'test.md') -o (Join-Path $inputs 'test.odt')
  & $pandoc (Join-Path $inputs 'test.md') -o (Join-Path $inputs 'test.rtf')
  & $pandoc (Join-Path $inputs 'test.md') -o (Join-Path $inputs 'test.pptx')
}

if (!(Test-Path -LiteralPath (Join-Path $inputs 'test.pdf')) -and (Test-Path -LiteralPath $soffice) -and (Test-Path -LiteralPath (Join-Path $inputs 'test.docx'))) {
  & $soffice --headless --convert-to pdf --outdir $inputs (Join-Path $inputs 'test.docx') | Out-Null
  Get-Process | Where-Object { $_.ProcessName -like '*soffice*' -or $_.ProcessName -like '*soffice.bin*' } | Stop-Process -Force -ErrorAction SilentlyContinue
}

if ((Test-Path -LiteralPath $soffice) -and (Test-Path -LiteralPath (Join-Path $inputs 'test.csv'))) {
  Copy-Item -LiteralPath (Join-Path $inputs 'test.csv') -Destination (Join-Path $inputs 'test-for-sheet.csv') -Force
  & $soffice --headless --convert-to xlsx --outdir $inputs (Join-Path $inputs 'test-for-sheet.csv') | Out-Null
  $generatedSheet = Join-Path $inputs 'test-for-sheet.xlsx'
  if (Test-Path -LiteralPath $generatedSheet) {
    Move-Item -LiteralPath $generatedSheet -Destination (Join-Path $inputs 'test.xlsx') -Force
  }
  Get-Process | Where-Object { $_.ProcessName -like '*soffice*' -or $_.ProcessName -like '*soffice.bin*' } | Stop-Process -Force -ErrorAction SilentlyContinue
}

if ((Test-Path -LiteralPath $ebookConvert) -and (Test-Path -LiteralPath (Join-Path $inputs 'test.html'))) {
  & $ebookConvert (Join-Path $inputs 'test.html') (Join-Path $inputs 'test.epub') | Out-Null
}

if (Test-Path -LiteralPath $sevenZip) {
  $archiveSource = Join-Path $inputs 'archive-source'
  [System.IO.Directory]::CreateDirectory($archiveSource) | Out-Null
  Set-Content -LiteralPath (Join-Path $archiveSource 'inside.txt') -Encoding UTF8 -Value 'archive smoke test'
  & $sevenZip a -tzip (Join-Path $inputs 'test.zip') (Join-Path $archiveSource '*') | Out-Null
  & $sevenZip a -t7z (Join-Path $inputs 'test.7z') (Join-Path $archiveSource '*') | Out-Null
}

$tasks = [System.Collections.Generic.List[object]]::new()
$json = Join-Path $inputs 'test.json'
$objectJson = Join-Path $inputs 'object.json'
$csv = Join-Path $inputs 'test.csv'
$tsv = Join-Path $inputs 'test.tsv'
$ndjson = Join-Path $inputs 'test.ndjson'
$xml = Join-Path $inputs 'test.xml'
$txt = Join-Path $inputs 'test.txt'
$urlTxt = Join-Path $inputs 'url.txt'
$b64 = Join-Path $inputs 'base64.txt'
$hex = Join-Path $inputs 'hex.txt'
$md = Join-Path $inputs 'test.md'
$html = Join-Path $inputs 'test.html'
$srt = Join-Path $inputs 'test.srt'
$vtt = Join-Path $inputs 'test.vtt'
$raw = Join-Path $inputs 'raw.bin'

Add-Task $tasks 'json-pretty' $json 'json-pretty'
Add-Task $tasks 'json-minify' $json 'json-minify'
Add-Task $tasks 'csv-to-json' $csv 'csv-to-json'
Add-Task $tasks 'json-to-csv' $json 'json-to-csv'
Add-Task $tasks 'csv-to-tsv' $csv 'csv-to-tsv'
Add-Task $tasks 'tsv-to-csv' $tsv 'tsv-to-csv'
Add-Task $tasks 'json-to-ndjson' $json 'json-to-ndjson'
Add-Task $tasks 'ndjson-to-json' $ndjson 'ndjson-to-json'
Add-Task $tasks 'json-to-yaml' $objectJson 'json-to-yaml'
Add-Task $tasks 'json-to-xml' $objectJson 'json-to-xml'
Add-Task $tasks 'xml-to-text' $xml 'xml-to-text'
Add-Task $tasks 'markdown-to-html' $md 'markdown-to-html'
Add-Task $tasks 'markdown-to-docx' $md 'markdown-to-docx'
Add-Task $tasks 'markdown-to-odt' $md 'markdown-to-odt'
Add-Task $tasks 'markdown-to-rtf' $md 'markdown-to-rtf'
Add-Task $tasks 'markdown-to-epub' $md 'markdown-to-epub'
Add-Task $tasks 'markdown-to-pptx' $md 'markdown-to-pptx'
Add-Task $tasks 'text-to-html' $txt 'text-to-html'
Add-Task $tasks 'text-to-docx' $txt 'text-to-docx'
Add-Task $tasks 'html-to-text' $html 'html-to-text'
Add-Task $tasks 'html-to-markdown' $html 'html-to-markdown'
Add-Task $tasks 'html-to-docx' $html 'html-to-docx'
foreach ($tool in @('text-to-lines','text-sort-asc','text-dedupe-lines','text-word-count','text-uppercase','text-lowercase','text-trim-lines','text-reverse-lines','slugify-text')) {
  Add-Task $tasks $tool $txt $tool
}
Add-Task $tasks 'base64-encode' $raw 'base64-encode'
Add-Task $tasks 'base64-decode' $b64 'base64-decode'
Add-Task $tasks 'url-encode' $urlTxt 'url-encode'
Add-Task $tasks 'url-decode' $urlTxt 'url-decode'
Add-Task $tasks 'hex-encode' $raw 'hex-encode'
Add-Task $tasks 'hex-decode' $hex 'hex-decode'
Add-Task $tasks 'srt-to-vtt' $srt 'srt-to-vtt'
Add-Task $tasks 'vtt-to-srt' $vtt 'vtt-to-srt'
Add-Task $tasks 'sha256' $raw 'sha256'
Add-Task $tasks 'md5' $raw 'md5'

foreach ($file in @('test.jpg','test.png','test.webp','test.bmp','test.tiff')) {
  $path = Join-Path $inputs $file
  if (Test-Path -LiteralPath $path) {
    Add-Task $tasks "image-to-png-$file" $path 'image-to-png'
    Add-Task $tasks "image-to-jpg-$file" $path 'image-to-jpg'
    Add-Task $tasks "image-to-webp-$file" $path 'image-to-webp'
    Add-Task $tasks "image-to-pdf-$file" $path 'image-to-pdf'
    Add-Task $tasks "image-resize-1080-$file" $path 'image-resize-1080'
    Add-Task $tasks "image-grayscale-$file" $path 'image-grayscale'
  }
}

$mp4 = Join-Path $inputs 'test.mp4'
if (Test-Path -LiteralPath $mp4) {
  Add-Task $tasks 'video-to-mp3' $mp4 'video-to-mp3'
  Add-Task $tasks 'video-to-gif' $mp4 'video-to-gif'
  Add-Task $tasks 'video-to-mp4' $mp4 'video-to-mp4'
  Add-Task $tasks 'video-frame-png' $mp4 'video-frame-png'
}

foreach ($file in @('test.mp3','test.wav','test.flac')) {
  $path = Join-Path $inputs $file
  if (Test-Path -LiteralPath $path) {
    Add-Task $tasks "audio-to-wav-$file" $path 'audio-to-wav'
    Add-Task $tasks "audio-to-mp3-$file" $path 'audio-to-mp3'
    Add-Task $tasks "audio-to-ogg-$file" $path 'audio-to-ogg'
  }
}

$docx = Join-Path $inputs 'test.docx'
if (Test-Path -LiteralPath $docx) {
  Add-Task $tasks 'docx-to-pdf' $docx 'docx-to-pdf'
  Add-Task $tasks 'docx-to-html' $docx 'docx-to-html'
  Add-Task $tasks 'docx-to-markdown' $docx 'docx-to-markdown'
  Add-Task $tasks 'docx-to-text' $docx 'docx-to-text'
  Add-Task $tasks 'docx-to-epub' $docx 'docx-to-epub'
}
$odt = Join-Path $inputs 'test.odt'
if (Test-Path -LiteralPath $odt) {
  Add-Task $tasks 'office-to-docx-odt' $odt 'office-to-docx'
  Add-Task $tasks 'office-to-rtf-odt' $odt 'office-to-rtf'
}
$rtf = Join-Path $inputs 'test.rtf'
if (Test-Path -LiteralPath $rtf) {
  Add-Task $tasks 'office-to-docx-rtf' $rtf 'office-to-docx'
  Add-Task $tasks 'office-to-odt-rtf' $rtf 'office-to-odt'
}
$pptx = Join-Path $inputs 'test.pptx'
if (Test-Path -LiteralPath $pptx) {
  Add-Task $tasks 'pptx-to-pdf' $pptx 'pptx-to-pdf'
  Add-Task $tasks 'pptx-to-html' $pptx 'pptx-to-html'
  Add-Task $tasks 'pptx-to-odp' $pptx 'pptx-to-odp'
}
$xlsx = Join-Path $inputs 'test.xlsx'
if (Test-Path -LiteralPath $xlsx) {
  Add-Task $tasks 'xlsx-to-pdf' $xlsx 'xlsx-to-pdf'
  Add-Task $tasks 'xlsx-to-html' $xlsx 'xlsx-to-html'
  Add-Task $tasks 'xlsx-to-csv' $xlsx 'xlsx-to-csv'
  Add-Task $tasks 'xlsx-to-ods' $xlsx 'xlsx-to-ods'
}
if (Test-Path -LiteralPath $csv) {
  Add-Task $tasks 'csv-to-xlsx' $csv 'csv-to-xlsx'
}
if (Test-Path -LiteralPath $md) { Add-Task $tasks 'markdown-to-pdf' $md 'markdown-to-pdf' }
$pdf = Join-Path $inputs 'test.pdf'
if (Test-Path -LiteralPath $pdf) {
  Add-Task $tasks 'pdf-to-text' $pdf 'pdf-to-text'
  Add-Task $tasks 'pdf-to-png' $pdf 'pdf-to-png'
  Add-Task $tasks 'pdf-to-jpg' $pdf 'pdf-to-jpg'
  Add-Task $tasks 'pdf-to-html' $pdf 'pdf-to-html'
  Add-Task $tasks 'pdf-to-docx' $pdf 'pdf-to-docx'
  Add-Task $tasks 'pdf-to-epub' $pdf 'pdf-to-epub'
  Add-Task $tasks 'pdf-to-markdown' $pdf 'pdf-to-markdown'
  Add-Task $tasks 'pdf-to-svg' $pdf 'pdf-to-svg'
  Add-Task $tasks 'pdf-extract-images' $pdf 'pdf-extract-images'
  Add-Task $tasks 'pdf-ocr-to-text' $pdf 'pdf-ocr-to-text'
  Add-Task $tasks 'pdf-ocr-to-docx' $pdf 'pdf-ocr-to-docx'
}
$png = Join-Path $inputs 'test.png'
if (Test-Path -LiteralPath $png) {
  Add-Task $tasks 'ocr-image-to-text' $png 'ocr-image-to-text'
  Add-Task $tasks 'ocr-image-to-docx' $png 'ocr-image-to-docx'
}

$epub = Join-Path $inputs 'test.epub'
if (Test-Path -LiteralPath $epub) {
  Add-Task $tasks 'ebook-to-pdf' $epub 'ebook-to-pdf'
}
if (Test-Path -LiteralPath $html) {
  Add-Task $tasks 'ebook-to-epub' $html 'ebook-to-epub'
}

foreach ($file in @('test.zip','test.7z')) {
  $path = Join-Path $inputs $file
  if (Test-Path -LiteralPath $path) {
    Add-Task $tasks "archive-list-$file" $path 'archive-list'
    Add-Task $tasks "archive-extract-$file" $path 'archive-extract'
  }
}

$manifest = [ordered]@{
  output_root = $outputs
  tasks = $tasks
}
$manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $manifestPath -Encoding UTF8

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:OPENFORMAT_FULL_SMOKE_MANIFEST = $manifestPath
Push-Location $srcTaUri
try {
  & "$env:USERPROFILE\.cargo\bin\cargo.exe" test full_conversion_smoke_from_manifest --lib -- --nocapture
  $exitCode = $LASTEXITCODE
} finally {
  Pop-Location
  Remove-Item Env:\OPENFORMAT_FULL_SMOKE_MANIFEST -ErrorAction SilentlyContinue
}

$reportPath = Join-Path $outputs 'full-smoke-report.json'
$report = $null
if (Test-Path -LiteralPath $reportPath) {
  $report = Get-Content -LiteralPath $reportPath -Raw | ConvertFrom-Json
}

$summary = [System.Collections.Generic.List[string]]::new()
$summary.Add("OpenFormat Desktop full smoke test")
$summary.Add("Root: $Root")
$summary.Add("Inputs: $inputs")
$summary.Add("Outputs: $outputs")
$summary.Add("Manifest: $manifestPath")
$summary.Add("Task count: $($tasks.Count)")
if ($report) {
  $summary.Add("Failures: $($report.failure_count)")
  foreach ($failure in $report.failures) {
    $summary.Add("FAIL: $failure")
  }
}
$summary.Add("Cargo exit code: $exitCode")
$summary | Set-Content -LiteralPath $summaryPath -Encoding UTF8

Get-Content -LiteralPath $summaryPath
exit $exitCode
