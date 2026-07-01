param(
  [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$root = Resolve-Path (Join-Path $PSScriptRoot "..")
$npm = "C:\Program Files\nodejs\npm.cmd"
$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
$reportDir = Join-Path $root "release-reports"
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$reportPath = Join-Path $reportDir "openformat-v1.0-release-check-$stamp.json"
$toolsRoot = Join-Path $root "tools"

New-Item -ItemType Directory -Force -Path $reportDir | Out-Null

function Invoke-Step {
  param(
    [string]$Name,
    [scriptblock]$Script
  )
  $start = Get-Date
  $previousErrorActionPreference = $ErrorActionPreference
  try {
    $ErrorActionPreference = "Continue"
    $global:LASTEXITCODE = 0
    $output = & $Script 2>&1 | Out-String
    if ($global:LASTEXITCODE -ne 0) {
      throw "Command exited with code $global:LASTEXITCODE`n$output"
    }
    [pscustomobject]@{
      name = $Name
      ok = $true
      duration_seconds = [math]::Round(((Get-Date) - $start).TotalSeconds, 2)
      output = $output.Trim()
    }
  } catch {
    [pscustomobject]@{
      name = $Name
      ok = $false
      duration_seconds = [math]::Round(((Get-Date) - $start).TotalSeconds, 2)
      output = ($_ | Out-String).Trim()
    }
  } finally {
    $ErrorActionPreference = $previousErrorActionPreference
  }
}

$externalTools = @(
  @{ id = "ffmpeg"; binary = "ffmpeg"; features = @("video-to-mp3", "video-to-gif", "video-to-mp4", "video-frame-png", "audio-to-wav", "audio-to-mp3", "audio-to-ogg") },
  @{ id = "imagemagick"; binary = "magick"; features = @("image-to-png", "image-to-jpg", "image-to-webp", "image-to-pdf", "image-resize-1080", "image-grayscale") },
  @{ id = "pandoc"; binary = "pandoc"; features = @("markdown-to-pdf") },
  @{ id = "libreoffice"; binary = "soffice"; features = @("docx-to-pdf") },
  @{ id = "poppler-info"; binary = "pdfinfo"; features = @("engine-scan") },
  @{ id = "poppler-text"; binary = "pdftotext"; features = @("pdf-to-text") },
  @{ id = "poppler-png"; binary = "pdftoppm"; features = @("pdf-to-png") },
  @{ id = "poppler-html"; binary = "pdftohtml"; features = @("pdf-to-html") },
  @{ id = "tesseract"; binary = "tesseract"; features = @("ocr-image-to-text") },
  @{ id = "calibre"; binary = "ebook-convert"; features = @("ebook-to-epub", "ebook-to-pdf") },
  @{ id = "sevenzip"; binary = "7z"; features = @("archive-list", "archive-extract") }
)

$dependencyStatus = foreach ($tool in $externalTools) {
  $command = Get-Command $tool.binary -ErrorAction SilentlyContinue
  $fileName = if ($tool.binary.EndsWith(".exe") -or $tool.binary.EndsWith(".cmd")) { $tool.binary } else { "$($tool.binary).exe" }
  $bundledCandidates = @(
    (Join-Path $toolsRoot "ffmpeg\bin\$fileName"),
    (Join-Path $toolsRoot "imagemagick\$fileName"),
    (Join-Path $toolsRoot "poppler\Library\bin\$fileName"),
    (Join-Path $toolsRoot "poppler\bin\$fileName"),
    (Join-Path $toolsRoot "tesseract\$fileName"),
    (Join-Path $toolsRoot "ghostscript\bin\$fileName"),
    (Join-Path $toolsRoot "pandoc\$fileName"),
    (Join-Path $toolsRoot "calibre\Calibre\$fileName"),
    (Join-Path $toolsRoot "calibre\$fileName"),
    (Join-Path $toolsRoot "7zip\$fileName"),
    (Join-Path $toolsRoot "libreoffice\program\$fileName"),
    (Join-Path $toolsRoot "$($tool.binary)\$fileName"),
    (Join-Path $toolsRoot "bin\$fileName")
  )
  $bundled = $bundledCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
  [pscustomobject]@{
    id = $tool.id
    binary = $tool.binary
    available = [bool]$bundled -or [bool]$command
    source = if ($bundled) { "bundled" } elseif ($command) { "path" } else { "missing" }
    path = if ($bundled) { $bundled } elseif ($command) { $command.Source } else { $null }
    affected_features = $tool.features
  }
}

$steps = @()
$steps += Invoke-Step "npm test" { & $npm test --prefix $root }
$steps += Invoke-Step "npm run lint" { & $npm run lint --prefix $root }
$steps += Invoke-Step "npm run build" { & $npm run build --prefix $root }
$steps += Invoke-Step "cargo test --lib" {
  Push-Location (Join-Path $root "src-tauri")
  try {
    $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
    & $cargo test --lib --message-format short
  } finally {
    Pop-Location
  }
}

if (-not $SkipBuild) {
  $steps += Invoke-Step "tauri build" {
    $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
    & $npm run tauri build --prefix $root
  }
}

$exe = Join-Path $root "src-tauri\target\release\openformat-desktop.exe"
$nsis = Join-Path $root "src-tauri\target\release\bundle\nsis\OpenFormat Desktop_1.0.0_x64-setup.exe"
$msi = Join-Path $root "src-tauri\target\release\bundle\msi\OpenFormat Desktop_1.0.0_x64_en-US.msi"

$steps += Invoke-Step "release exe launch" {
  if (-not (Test-Path -LiteralPath $exe)) {
    throw "Missing release exe: $exe"
  }
  $process = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru
  Start-Sleep -Seconds 5
  $running = Get-Process -Id $process.Id -ErrorAction SilentlyContinue
  if (-not $running) {
    throw "Release exe exited early."
  }
  Stop-Process -Id $process.Id -Force
  "launch smoke passed"
}

$artifacts = @($exe, $nsis, $msi) | ForEach-Object {
  $item = Get-Item -LiteralPath $_ -ErrorAction SilentlyContinue
  [pscustomobject]@{
    path = $_
    exists = [bool]$item
    bytes = if ($item) { $item.Length } else { 0 }
  }
}

$internalFeatureCount = 33
$externalFeatureCount = 24
$missingExternalFeatures = @($dependencyStatus | Where-Object { -not $_.available } | ForEach-Object { $_.affected_features } | ForEach-Object { $_ })

$report = [pscustomobject]@{
  app = "OpenFormat Desktop"
  version = "1.0.0"
  generated_at = (Get-Date).ToString("o")
  overall_ok = (($steps | Where-Object { -not $_.ok }).Count -eq 0)
  direct_use_summary = [pscustomobject]@{
    installer_and_startup = (($steps | Where-Object { $_.name -eq "release exe launch" -and $_.ok }).Count -eq 1)
    internal_features_directly_usable = $internalFeatureCount
    external_features_total = $externalFeatureCount
    external_features_blocked_by_missing_tools = $missingExternalFeatures
  }
  artifacts = $artifacts
  external_dependencies = $dependencyStatus
  steps = $steps
}

$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $reportPath -Encoding UTF8

Write-Host "Release check report: $reportPath"
if (-not $report.overall_ok) {
  exit 1
}
