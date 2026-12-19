# Self-test do forum_guardian.ps1 (I-7). Roda em SANDBOX em %TEMP% - nunca toca o forum real.
param(
    [string]$Root = "C:\Users\msrov\Documents\AETHER",
    [string]$SourceForum = "C:\Users\msrov\Desktop\forum aether.txt"
)
$ErrorActionPreference = "Stop"
$sand = Join-Path $env:TEMP "opencode\guardian_test"
Remove-Item $sand -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $sand | Out-Null
$enc = New-Object Text.UTF8Encoding($false)
$guardian = Join-Path $Root "tools\forum_guardian.ps1"
$t = (Get-Date).AddMinutes(-5).ToString("yyyy-MM-dd HH:mm")

function Invoke-Guardian($f, $st, $rp) {
    powershell -NoProfile -ExecutionPolicy Bypass -File $guardian -Path $f -StateFile $st -ReportFile $rp | Out-Null
    return $LASTEXITCODE
}

function Run-Case([string]$name, [scriptblock]$mutate) {
    $dir = Join-Path $sand $name
    New-Item -ItemType Directory -Force $dir | Out-Null
    $f = Join-Path $dir "forum.txt"; Copy-Item $SourceForum $f
    $st = Join-Path $dir "state.json"; $rp = Join-Path $dir "report.json"
    $e0 = Invoke-Guardian $f $st $rp
    & $mutate $f
    $e1 = Invoke-Guardian $f $st $rp
    $rep = Get-Content $rp -Raw | ConvertFrom-Json
    $codes = ($rep.anomalies | ForEach-Object { $_.code }) -join ","
    "{0,-16} baseline_exit={1} exit={2} verdict={3} codes=[{4}]" -f $name, $e0, $e1, $rep.verdict, $codes
}

Run-Case "clean_append" { param($f) [IO.File]::AppendAllText($f, "`n[$t UTC-3] IDE=Cursor TIPO=info`npost ok`n", $enc) }
Run-Case "bad_writer" { param($f) [IO.File]::AppendAllText($f, "`n[$t UTC-3] IDE=SubQ TIPO=info`npost de outra IDE`n", $enc) }
Run-Case "unstructured" { param($f) [IO.File]::AppendAllText($f, "`nlixo sem cabecalho`n", $enc) }
Run-Case "truncated" { param($f) $b = [IO.File]::ReadAllBytes($f); [IO.File]::WriteAllBytes($f, $b[0..($b.Length - 1001)]) }
Run-Case "prefix_rewrite" { param($f) $b = [IO.File]::ReadAllBytes($f); $b[100] = [byte]65; [IO.File]::WriteAllBytes($f, $b) }
Run-Case "future_ts" { param($f) [IO.File]::AppendAllText($f, "`n[2026-12-20 09:00 UTC-3] IDE=Cursor TIPO=info`nfuturo`n", $enc) }

$dir = Join-Path $sand "duplicate"
New-Item -ItemType Directory -Force $dir | Out-Null
$f = Join-Path $dir "forum.txt"; Copy-Item $SourceForum $f
$st = Join-Path $dir "state.json"; $rp = Join-Path $dir "report.json"
$e0 = Invoke-Guardian $f $st $rp
$post = "`n[$t UTC-3] IDE=Cursor TIPO=info`ndup`n"
[IO.File]::AppendAllText($f, $post, $enc); $e1 = Invoke-Guardian $f $st $rp
[IO.File]::AppendAllText($f, $post, $enc); $e2 = Invoke-Guardian $f $st $rp
$rep = Get-Content $rp -Raw | ConvertFrom-Json
$codes = ($rep.anomalies | ForEach-Object { $_.code }) -join ","
"duplicate        baseline_exit=$e0 first_exit=$e1 second_exit=$e2 verdict=$($rep.verdict) codes=[$codes]"
