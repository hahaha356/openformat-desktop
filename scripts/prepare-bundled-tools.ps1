param(
  [switch]$CopyFromPath
)

$ErrorActionPreference = "Stop"

$root = Resolve-Path (Join-Path $PSScriptRoot "..")
$tools = Join-Path $root "tools"
$bin = Join-Path $tools "bin"

New-Item -ItemType Directory -Force -Path $bin | Out-Null

$binaries = @(
  "ffmpeg",
  "ffprobe",
  "magick",
  "pandoc",
  "pdfinfo",
  "pdftotext",
  "pdftoppm",
  "pdftohtml",
  "tesseract",
  "7z"
)

$appCopies = @(
  @{ name = "ffmpeg"; source = "$env:USERPROFILE\scoop\apps\ffmpeg\current"; target = "ffmpeg" },
  @{ name = "imagemagick"; source = "$env:USERPROFILE\scoop\apps\imagemagick\current"; target = "imagemagick" },
  @{ name = "pandoc"; source = "$env:USERPROFILE\scoop\apps\pandoc\current"; target = "pandoc" },
  @{ name = "poppler"; source = "$env:USERPROFILE\scoop\apps\poppler\current"; target = "poppler" },
  @{ name = "tesseract"; source = "$env:USERPROFILE\scoop\apps\tesseract\current"; target = "tesseract" },
  @{ name = "tesseract-languages"; source = "$env:USERPROFILE\scoop\apps\tesseract-languages\current"; target = "tesseract-languages" },
  @{ name = "ghostscript"; source = "$env:USERPROFILE\scoop\apps\ghostscript\current"; target = "ghostscript" },
  @{ name = "calibre"; source = "$env:USERPROFILE\scoop\apps\calibre\current"; target = "calibre" },
  @{ name = "libreoffice"; source = "$env:USERPROFILE\scoop\apps\libreoffice\current"; target = "libreoffice" },
  @{ name = "7zip"; source = "$env:USERPROFILE\scoop\apps\7zip\current"; target = "7zip" }
)

$copied = @()
$missing = @()

if ($CopyFromPath) {
  foreach ($app in $appCopies) {
    if (Test-Path -LiteralPath $app.source) {
      $target = Join-Path $tools $app.target
      if (Test-Path -LiteralPath $target) {
        Remove-Item -LiteralPath $target -Recurse -Force
      }
      Copy-Item -LiteralPath $app.source -Destination $target -Recurse -Force
      $copied += [pscustomobject]@{ binary = $app.name; source = $app.source; target = $target }
    }
  }

  foreach ($binary in $binaries) {
    $command = Get-Command $binary -ErrorAction SilentlyContinue
    if ($command) {
      $targetName = if ($command.Source.EndsWith(".exe") -or $command.Source.EndsWith(".cmd")) {
        Split-Path -Leaf $command.Source
      } else {
        "$binary.exe"
      }
      $target = Join-Path $bin $targetName
      Copy-Item -LiteralPath $command.Source -Destination $target -Force
      $copied += [pscustomobject]@{ binary = $binary; source = $command.Source; target = $target }
    } else {
      $missing += $binary
    }
  }
}

$manifest = [pscustomobject]@{
  generated_at = (Get-Date).ToString("o")
  tools_dir = $tools
  copied = $copied
  missing = $missing
  manual_layout = @(
    "tools\bin\ffmpeg.exe",
    "tools\ffmpeg\bin\ffmpeg.exe",
    "tools\bin\magick.exe",
    "tools\imagemagick\magick.exe",
    "tools\bin\pandoc.exe",
    "tools\pandoc\pandoc.exe",
    "tools\bin\pdftotext.exe",
    "tools\poppler\bin\pdftotext.exe",
    "tools\bin\pdftoppm.exe",
    "tools\poppler\bin\pdftoppm.exe",
    "tools\bin\pdftohtml.exe",
    "tools\poppler\bin\pdftohtml.exe",
    "tools\bin\tesseract.exe",
    "tools\tesseract\tesseract.exe",
    "tools\bin\7z.exe",
    "tools\7zip\7z.exe",
    "tools\libreoffice\program\soffice.exe",
    "tools\calibre\ebook-convert.exe",
    "tools\calibre\Calibre\ebook-convert.exe"
  )
  note = "OpenFormat Desktop searches this tools directory before system PATH. Check third-party licenses before redistribution."
}

$manifestPath = Join-Path $tools "bundled-tools-manifest.json"
$manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $manifestPath -Encoding UTF8

Write-Host "Bundled tools manifest: $manifestPath"
if ($missing.Count -gt 0) {
  Write-Host "Missing from PATH: $($missing -join ', ')"
}
