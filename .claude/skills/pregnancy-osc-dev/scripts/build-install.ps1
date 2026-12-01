# Builds the local installer (no update signing) and installs it silently.
#   -NoInstall   just build, print the installer path (to send to a tester)
param([switch]$NoInstall)
. (Join-Path $PSScriptRoot "common.ps1")

$version = AppVersion
Step "Build $version" { npx tauri build --config src-tauri/tauri.local.json }

$setup = Join-Path $Repo "target\release\bundle\nsis\Pregnancy OSC_${version}_x64-setup.exe"
if (-not (Test-Path $setup)) { throw "Installer not found: $setup" }

if ($NoInstall) {
  Write-Host "`nBUILT $version (not installed): $setup" -ForegroundColor Green
  exit 0
}

Write-Host "`n== Install (silent)" -ForegroundColor Cyan
$p = Start-Process -FilePath $setup -ArgumentList "/S" -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "Installer exited with $($p.ExitCode)" }
Write-Host "`nINSTALLED $version (not launched): $setup" -ForegroundColor Green
