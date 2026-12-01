# Checks before a commit or release. Exit 0 = all good.
#   -Quick   skip cargo test / npm test (docs-only changes)
param([switch]$Quick)
. (Join-Path $PSScriptRoot "common.ps1")
$problems = @()

if (-not $Quick) {
  try { Step "Rust tests" { cargo test --workspace --quiet } } catch { $problems += "Rust tests failed" }
  try { Step "UI tests" { npm test --silent } } catch { $problems += "UI tests failed" }
}
try { Step "svelte-check" { npx svelte-check --tsconfig ./tsconfig.json --threshold error } } catch { $problems += "svelte-check found errors" }

# Every Rust command needs a twin in src/lib/mock.ts (the browser preview).
Write-Host "`n== Mock twins" -ForegroundColor Cyan
$tauriOnly = @("write_file")   # save dialogs: the browser downloads instead
$lib = Get-Content -Raw "src-tauri\src\lib.rs"
$m = [regex]::Match($lib, 'generate_handler!\[(.*?)\]', 'Singleline')
$cmds = $m.Groups[1].Value -split "," | ForEach-Object { ($_.Trim() -split "::")[-1] } | Where-Object { $_ }
$mock = Get-Content -Raw "src\lib\mock.ts"
$missing = $cmds | Where-Object { $tauriOnly -notcontains $_ -and $mock -notmatch "\b$_\b" }
if ($missing) { $problems += "No mock.ts twin for: $($missing -join ', ')"; Write-Host "missing: $($missing -join ', ')" -ForegroundColor Red }
else { Write-Host "$($cmds.Count) commands, all have twins" }

# The repo is public: no personal identifiers in what's about to be committed.
Write-Host "`n== Personal details" -ForegroundColor Cyan
$needles = @()
if ($env:USERNAME.Length -ge 3) { $needles += $env:USERNAME }
$email = (git config user.email) 2>$null
if ($email) { $needles += $email }
$needles += $env:USERPROFILE, ($env:USERPROFILE -replace '\\', '/')
$changed = @(git diff HEAD --name-only) + @(git ls-files --others --exclude-standard) | Sort-Object -Unique
$hits = @()
foreach ($f in $changed) {
  if (-not (Test-Path $f -PathType Leaf)) { continue }
  if ($f -match '\.(png|jpg|jpeg|gif|ico|icns|exe|dll|woff2?)$') { continue }
  $text = Get-Content -Raw -ErrorAction SilentlyContinue $f
  if (-not $text) { continue }
  foreach ($n in $needles) { if ($text.IndexOf($n, [StringComparison]::OrdinalIgnoreCase) -ge 0) { $hits += $f; break } }
}
if ($hits) { $problems += "Personal details (user name, email or home path) in: $($hits -join ', ')"; Write-Host "found in: $($hits -join ', ')" -ForegroundColor Red }
else { Write-Host "$($changed.Count) changed files, clean" }

Write-Host "`n== Changed files" -ForegroundColor Cyan
git status --short

if ($problems) {
  Write-Host "`nPREFLIGHT FAILED" -ForegroundColor Red
  $problems | ForEach-Object { Write-Host " - $_" -ForegroundColor Red }
  exit 1
}
Write-Host "`nPREFLIGHT OK" -ForegroundColor Green
