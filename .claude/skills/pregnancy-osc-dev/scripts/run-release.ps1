# One-line release for run_in_terminal: checks the notes file, then runs scripts\release.ps1.
#   powershell -ExecutionPolicy Bypass -File ".claude\skills\pregnancy-osc-dev\scripts\run-release.ps1" -Version 0.20.0 -NotesFile "C:\...\release-notes-0.20.0.txt"
param(
  [Parameter(Mandatory)][string]$Version,
  [Parameter(Mandatory)][string]$NotesFile,
  [switch]$CheckOnly   # only check the notes and the version, release nothing
)
. (Join-Path $PSScriptRoot "common.ps1")

if (-not (Test-Path $NotesFile)) { throw "Notes file not found: $NotesFile" }
$notes = (Get-Content -Raw -Encoding UTF8 $NotesFile).Trim() -replace "`r`n", "`n"
$lines = $notes -split "`n"

# What's new expects: a title line, a blank line, then "- " bullets.
$bad = @()
if ($lines.Count -lt 3) { $bad += "needs a title, a blank line and at least one bullet" }
elseif ($lines[0] -match '^\s*-' -or -not $lines[0].Trim()) { $bad += "line 1 must be the title" }
elseif ($lines[1].Trim()) { $bad += "line 2 must be blank" }
else {
  for ($i = 2; $i -lt $lines.Count; $i++) {
    $l = $lines[$i]
    if ($l.Trim() -and $l -notmatch '^- ' -and $l -notmatch '^\s{2,}\S') { $bad += "line $($i+1) isn't a '- ' bullet: $l" }
  }
}
if ($bad) { $bad | ForEach-Object { Write-Host $_ -ForegroundColor Red }; throw "Fix the notes first." }

if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version must look like 1.2.3" }
if (git tag -l "v$Version") { throw "v$Version already exists." }
$last = (git describe --tags --abbrev=0) 2>$null
if ($last -and [version]$Version -le [version]($last.TrimStart('v'))) { throw "v$Version isn't newer than $last" }

if ($CheckOnly) { Write-Host "NOTES OK for v$Version (after $last):`n" -ForegroundColor Green; Write-Host $notes; exit 0 }
Write-Host "Releasing v$Version with these notes:`n" -ForegroundColor Cyan
Write-Host $notes
&(Join-Path $Repo "scripts\release.ps1") -Version $Version -Notes $notes
