# Starts the release exe from target/ on real data with --no-save (nothing changes on disk).
#   -Tray           also pass --tray
#   -Debug          open a CDP port (9222) to call commands: window.__TAURI_INTERNALS__.invoke
#   -StopInstalled  stop the installed app first (ask the user before using this)
#   -NoBuild        don't rebuild even if the source is newer
param([switch]$Tray, [switch]$Debug, [switch]$StopInstalled, [switch]$NoBuild)
. (Join-Path $PSScriptRoot "common.ps1")

# Rebuild when any source is newer than the exe.
if (-not $NoBuild) {
  $built = if (Test-Path $TestExe) { (Get-Item $TestExe).LastWriteTime } else { [datetime]::MinValue }
  $newer = Get-ChildItem -Recurse -File src, src-tauri\src, crates, config -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -notmatch '\\target\\' -and $_.LastWriteTime -gt $built } | Select-Object -First 1
  if ($newer -or -not (Test-Path $TestExe)) {
    Step "Build exe (source changed: $($newer.Name))" { npx tauri build --config src-tauri/tauri.local.json --no-bundle }
  } else { Write-Host "exe is up to date" }
}

$running = Get-Process pregsys-companion -ErrorAction SilentlyContinue
$mine = $running | Where-Object { $_.Path -and $_.Path.StartsWith($Repo, [StringComparison]::OrdinalIgnoreCase) }
$installed = $running | Where-Object { $_.Path -and -not $_.Path.StartsWith($Repo, [StringComparison]::OrdinalIgnoreCase) }

if ($installed -and -not $StopInstalled) {
  Write-Host "`nINSTALLED APP IS RUNNING (pid $($installed.Id -join ', ')): the test copy would hand over to it." -ForegroundColor Yellow
  Write-Host "Ask the user, then run again with -StopInstalled." -ForegroundColor Yellow
  exit 2
}
foreach ($p in @($mine) + @($installed | Where-Object { $StopInstalled })) {
  if ($p) { Write-Host "stopping pid $($p.Id) ($($p.Path))"; Stop-Process -Id $p.Id -Force -Confirm:$false }
}
Start-Sleep -Milliseconds 1500

$args_ = @("--no-save")
if ($Tray) { $args_ += "--tray" }
if ($Debug) { $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9222" }
$proc = Start-Process -FilePath $TestExe -ArgumentList $args_ -PassThru
Start-Sleep -Seconds 3
if ($proc.HasExited) { throw "It exited right away (code $($proc.ExitCode))" }
Write-Host "`nRUNNING --no-save (pid $($proc.Id)). Trace and pictures: $env:TEMP\pregnancy-osc-no-save" -ForegroundColor Green
if ($Debug) { Write-Host "CDP: http://127.0.0.1:9222/json" }
