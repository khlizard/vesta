<#
.SYNOPSIS
  Builds a development version of Vesta and delivers it to the developer's own PCs through
  Dropbox, without a GitHub release. Spec: docs/spec/update.md「開発用の更新元」

.DESCRIPTION
  1. Version: the patch of package.json plus one, and the UTC time of the build:
     0.1.1 -> 0.1.2-dev.20261203081450. Every build is above the one before, above the current
     release and below the next one; package.json does not have to change.
  2. scripts/build-exe.ps1 -Features dev-feed, with that version in VESTA_PACK_VERSION (shown by
     the app). dev-feed builds take their updates from the Dropbox folder below, not from GitHub.
  3. vpk pack --channel dev (Vesta-dev-Setup.exe, releases.dev.json, the full package)
  4. Empties <Dropbox>\.vesta\releases and puts the new files there; releases.dev.json last, so no
     PC reads a list whose package has not arrived yet. The folder itself is kept (Dropbox may hold
     it while it syncs).
  5. Installs it on this PC: closes Vesta (scripts/close-vesta.ps1) and runs Vesta-dev-Setup.exe
     --silent. Skipped with -NoInstall.

  The other PCs: run <Dropbox>\.vesta\releases\Vesta-dev-Setup.exe once. From then on they find
  each new build by themselves (20 seconds after start and every 10 minutes) and show the update
  button in the status bar.

  Never give these files to anyone: they are not the public build (see docs/development.md).

.EXAMPLE
  ./scripts/dist-dev.ps1
.EXAMPLE
  ./scripts/dist-dev.ps1 -NoInstall   # only put the package in Dropbox
#>
param([switch]$NoInstall)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$PackId = "Vesta"
$Channel = "dev"
$FeedDirName = ".vesta\releases"   # same as DEV_FEED_DIR in src-tauri/src/update.rs
$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
$Out = Join-Path $Root "build/velopack-dev"
$Publish = Join-Path $Out "publish"
$Packed = Join-Path $Out "releases"
$Installed = Join-Path $env:LOCALAPPDATA "Vesta\current\vesta.exe"

function Invoke-Native([string]$What, [scriptblock]$Block) {
  & $Block
  if ($LASTEXITCODE -ne 0) { throw "$What failed (exit code $LASTEXITCODE)" }
}

# The Dropbox folder of this PC: personal.path (else business.path) of the Dropbox app's
# info.json, which may start with a BOM. Same rule as dropbox_root in src-tauri/src/update.rs.
function Get-DropboxRoot {
  foreach ($base in @($env:LOCALAPPDATA, $env:APPDATA)) {
    if (-not $base) { continue }
    $file = Join-Path $base "Dropbox\info.json"
    if (-not (Test-Path $file)) { continue }
    try {
      $info = (Get-Content $file -Raw -Encoding utf8).TrimStart([char]0xFEFF) | ConvertFrom-Json
    } catch { continue }
    foreach ($kind in @("personal", "business")) {
      $entry = $info.PSObject.Properties[$kind]
      if ($entry -and $entry.Value.path -and (Test-Path $entry.Value.path)) { return $entry.Value.path }
    }
  }
  return $null
}

# Removes what is in $Dir but not $Dir itself; retries while Dropbox holds a file.
function Clear-Folder([string]$Dir) {
  foreach ($item in @(Get-ChildItem -LiteralPath $Dir -Force)) {
    for ($i = 0; ; $i++) {
      try { Remove-Item -LiteralPath $item.FullName -Recurse -Force; break }
      catch { if ($i -ge 20) { throw }; Start-Sleep -Milliseconds 250 }
    }
  }
}

Push-Location $Root
try {
  # ---- version
  $version = (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
  $pkgVersion = (Get-Content package.json -Raw | ConvertFrom-Json).version
  $cargoVersion = (Select-String -Path src-tauri/Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
  if ($pkgVersion -ne $version -or $cargoVersion -ne $version) {
    throw "Versions differ: tauri.conf.json $version, package.json $pkgVersion, Cargo.toml $cargoVersion"
  }
  if ($version -notmatch '^(\d+)\.(\d+)\.(\d+)$') { throw "The version $version is not <major>.<minor>.<patch>" }
  # The time as one number that starts with the year: semver forbids a leading 0 in a number.
  $stamp = [DateTime]::UtcNow.ToString("yyyyMMddHHmmss")
  $packVersion = "$($Matches[1]).$($Matches[2]).$([int]$Matches[3] + 1)-dev.$stamp"
  Write-Host "Vesta $packVersion"

  $dropbox = Get-DropboxRoot
  if (-not $dropbox) { throw "Dropbox was not found on this PC (no info.json under %LOCALAPPDATA%\Dropbox or %APPDATA%\Dropbox)" }
  $feed = Join-Path $dropbox $FeedDirName

  # ---- build vesta.exe (the version goes into the exe; cargo rebuilds when it changes)
  $oldVersion = $env:VESTA_PACK_VERSION
  $env:VESTA_PACK_VERSION = $packVersion
  try {
    $exe = & (Join-Path $PSScriptRoot "build-exe.ps1") -Features dev-feed
  } finally {
    $env:VESTA_PACK_VERSION = $oldVersion
  }

  # ---- pack
  Remove-Item $Out -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force $Publish, $Packed | Out-Null
  Copy-Item $exe $Publish
  Copy-Item (Join-Path $Root "LICENSE"), (Join-Path $Root "THIRD-PARTY-NOTICES.md") $Publish
  $vpk = Join-Path $PSScriptRoot "vpk.ps1"
  Invoke-Native "vpk pack" {
    & $vpk pack -u $PackId -v $packVersion -c $Channel -p $Publish -e vesta.exe -o $Packed -r win-x64 `
      --packTitle Vesta --packAuthors khlizard `
      -i (Join-Path $Root "src-tauri/icons/icon.ico") `
      --framework webview2 --delta None
  }

  # ---- put it in Dropbox: everything else first, the list (releases.dev.json) last
  New-Item -ItemType Directory -Force $feed | Out-Null
  Clear-Folder $feed
  $files = @(Get-ChildItem -LiteralPath $Packed -File)
  $isList = { param($f) $f.Name -like "releases.*.json" }
  foreach ($f in @($files | Where-Object { -not (& $isList $_) }) + @($files | Where-Object { & $isList $_ })) {
    Copy-Item -LiteralPath $f.FullName -Destination $feed
  }
  Write-Host "Put in ${feed}:"
  Get-ChildItem -LiteralPath $feed -File | Sort-Object Name | ForEach-Object {
    Write-Host ("  {0} ({1:N1} MB)" -f $_.Name, ($_.Length / 1MB))
  }

  # ---- install on this PC
  if ($NoInstall) { return }
  $setup = Join-Path $feed "$PackId-$Channel-Setup.exe"
  if (-not (Test-Path $setup)) { throw "Not found: $setup" }
  & (Join-Path $PSScriptRoot "close-vesta.ps1")
  Write-Host "Installing $setup"
  $p = Start-Process -FilePath $setup -ArgumentList "--silent" -PassThru -Wait
  if ($p.ExitCode -ne 0) { throw "Setup failed (exit code $($p.ExitCode))" }
  if (-not (Test-Path $Installed)) { throw "Not installed: $Installed" }
  Write-Host "Installed Vesta $packVersion ($Installed)"
} finally {
  Pop-Location
}
