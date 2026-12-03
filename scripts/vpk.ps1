<#
.SYNOPSIS
  Runs the Velopack CLI (vpk) pinned in dotnet-tools.json. Used by release.ps1 and dist-dev.ps1.

.DESCRIPTION
  vpk must be the same version as the velopack crate in src-tauri/Cargo.toml: the install and
  update hooks pass data between the two. A global vpk of another version (installed for another
  app) is not used. Stops when the two versions differ.

.EXAMPLE
  ./scripts/vpk.ps1 pack --help
#>
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
$tool = (Get-Content (Join-Path $Root "dotnet-tools.json") -Raw | ConvertFrom-Json).tools.vpk.version
$crate = (Select-String -Path (Join-Path $Root "src-tauri/Cargo.toml") -Pattern '^velopack\s*=\s*"=?([^"]+)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value
if ($tool -ne $crate) {
  throw "vpk in dotnet-tools.json ($tool) and the velopack crate in src-tauri/Cargo.toml ($crate) differ. Make them the same."
}

Push-Location $Root
try {
  dotnet tool restore | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "dotnet tool restore failed (exit code $LASTEXITCODE)" }
  dotnet vpk @args
} finally {
  Pop-Location
}
