<#
.SYNOPSIS
  Closes the Vesta that runs from the install folder (%LocalAppData%\Vesta). Used by
  install-local.ps1 and dist-dev.ps1 before they replace it.

.DESCRIPTION
  The window is closed normally, so tabs and settings are saved; a Vesta that has not ended after
  10 seconds is stopped. A `tauri dev` instance (another folder) is left alone.
#>
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$InstallDir = Join-Path $env:LOCALAPPDATA "Vesta"
$running = @(Get-Process vesta -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -and $_.Path.StartsWith($InstallDir + "\", [StringComparison]::OrdinalIgnoreCase) })
foreach ($p in $running) {
  Write-Host "Closing Vesta (pid $($p.Id))"
  [void]$p.CloseMainWindow()
}
foreach ($p in $running) {
  if (-not $p.WaitForExit(10000)) {
    Write-Warning "Vesta (pid $($p.Id)) did not close; stopping it"
    Stop-Process -Id $p.Id -Force
    $p.WaitForExit(5000) | Out-Null
  }
}
