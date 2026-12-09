# One-line release for run_in_terminal: checks the notes file, then runs scripts\release.ps1.
#   powershell -ExecutionPolicy Bypass -File ".claude\skills\pregnancy-osc-dev\scripts\run-release.ps1" -Version 0.20.0 -NotesFile "C:\...\release-notes-0.20.0.txt"
# A beta: add -Beta, with no -Version for the next one (0.20.0-beta.1 after 0.19.x,
# 0.20.0-beta.2 after 0.20.0-beta.1), or -Version 0.20.0 for that version's next beta.
# The beta coming out for everyone is a normal release: -Version 0.20.0, no -Beta.
param(
  [string]$Version,
  [switch]$Beta,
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

# Versions as [major, minor, patch, beta] (beta 0 = a release, which comes after its betas).
function Parse-Ver([string]$v) {
  if ($v.TrimStart('v') -notmatch '^(\d+)\.(\d+)\.(\d+)(?:-beta\.(\d+))?$') { return $null }
  $b = if ($Matches[4]) { [int]$Matches[4] } else { [int]::MaxValue }
  return @([int]$Matches[1], [int]$Matches[2], [int]$Matches[3], $b)
}
function Compare-Ver($a, $b) { for ($i = 0; $i -lt 4; $i++) { if ($a[$i] -ne $b[$i]) { return [math]::Sign($a[$i] - $b[$i]) } }; 0 }

$tags = @(git tag -l "v*" | Where-Object { Parse-Ver $_ } | Sort-Object { $v = Parse-Ver $_; '{0:D6}{1:D6}{2:D6}{3:D10}' -f $v[0], $v[1], $v[2], $v[3] })
$last = $tags | Select-Object -Last 1
if ($Beta) {
  $base = $Version
  if (-not $base) {
    $p = Parse-Ver $last
    $base = if ($p -and $p[3] -ne [int]::MaxValue) { "$($p[0]).$($p[1]).$($p[2])" } else { "$($p[0]).$([int]$p[1] + 1).0" }
  }
  if ($base -notmatch '^\d+\.\d+\.\d+$') { throw "With -Beta, -Version is the version it's a beta of, like 0.20.0" }
  if (git tag -l "v$base") { throw "v$base is already out as a release; pick a newer version for the beta." }
  $n = 1
  while (git tag -l "v$base-beta.$n") { $n++ }
  $Version = "$base-beta.$n"
}
if (-not $Version) { throw "Give -Version (or -Beta)." }
if ($Version -notmatch '^\d+\.\d+\.\d+(-beta\.\d+)?$') { throw "Version must look like 1.2.3 (or use -Beta)" }
if (git tag -l "v$Version") { throw "v$Version already exists." }
if ($last -and (Compare-Ver (Parse-Ver $Version) (Parse-Ver $last)) -le 0) { throw "v$Version isn't newer than $last" }
if ($Version -match '-beta' -and $lines[0] -notmatch '(?i)beta') { throw "A beta's title line should say it's a beta, e.g. 'Beta 0.20.0: Bigger belly, smoother'." }

if ($CheckOnly) { Write-Host "NOTES OK for v$Version (after $last):`n" -ForegroundColor Green; Write-Host $notes; exit 0 }
Write-Host "Releasing v$Version with these notes:`n" -ForegroundColor Cyan
Write-Host $notes
&(Join-Path $Repo "scripts\release.ps1") -Version $Version -Notes $notes
