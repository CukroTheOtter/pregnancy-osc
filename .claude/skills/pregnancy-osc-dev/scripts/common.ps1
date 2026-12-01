# Shared setup for this skill's scripts: repo root, PATH for cargo and node, a step runner.
$ErrorActionPreference = "Stop"
$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
Set-Location $Repo

$extra = @((Join-Path $env:USERPROFILE ".cargo\bin"), "C:\Program Files\nodejs")
foreach ($p in $extra) {
  if ((Test-Path $p) -and -not (($env:Path -split ";") -contains $p)) { $env:Path = "$p;$env:Path" }
}

function Step([string]$what, [scriptblock]$cmd) {
  Write-Host "`n== $what" -ForegroundColor Cyan
  & $cmd
  if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" }
}

function AppVersion {
  (Get-Content -Raw (Join-Path $Repo "src-tauri\tauri.conf.json") | ConvertFrom-Json).version
}

$TestExe = Join-Path $Repo "target\release\pregsys-companion.exe"
