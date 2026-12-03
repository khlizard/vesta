<#
.SYNOPSIS
  Builds the release vesta.exe and overwrites the installed one, to try a change in the real
  environment. Spec: docs/spec/update.md「手元の確認用の上書き」

.DESCRIPTION
  1. scripts/build-exe.ps1 -Features dev-feed (npm run tauri build -- --no-bundle, without the
     user name in the exe). dev-feed: this PC keeps taking updates from the Dropbox folder that
     dist-dev.ps1 fills.
  2. Closes Vesta if it runs from %LocalAppData%\Vesta (scripts/close-vesta.ps1)
  3. Copies the exe over %LocalAppData%\Vesta\current\vesta.exe
  No Velopack package is made and the version is not changed. To bring a change to the other
  PCs as well, use scripts/dist-dev.ps1 instead.

.EXAMPLE
  ./scripts/install-local.ps1
.EXAMPLE
  ./scripts/install-local.ps1 -Start   # start the installed Vesta afterwards
#>
param([switch]$Start)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
$InstallDir = Join-Path $env:LOCALAPPDATA "Vesta"
$Installed = Join-Path $InstallDir "current\vesta.exe"

if (-not (Test-Path $Installed)) {
  throw "Vesta is not installed ($Installed). Install it once with scripts/dist-dev.ps1."
}

Push-Location $Root
try {
  # Builds without the Windows user name in the exe (see build-exe.ps1).
  $exe = & (Join-Path $PSScriptRoot "build-exe.ps1") -Features dev-feed

  & (Join-Path $PSScriptRoot "close-vesta.ps1")

  Copy-Item $exe $Installed -Force
  $info = Get-Item $Installed
  Write-Host "Installed $($info.FullName) ($($info.LastWriteTime.ToString('yyyy-MM-dd HH:mm')))"
  if ($Start) { Start-Process (Join-Path $InstallDir "Vesta.exe") }
} finally {
  Pop-Location
}
