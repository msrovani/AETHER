# Self-test do forum_guardian.ps1 (I-7c). Roda em SANDBOX em %TEMP% - nunca toca o forum real.
# Falha com exit 1 se qualquer caso divergir da expectativa (T1-T4 do parecer W-72).
param(
    [string]$Root = "C:\Users\msrov\Documents\AETHER",
    [string]$SourceForum = "C:\Users\msrov\Desktop\forum aether.txt"
)
$ErrorActionPreference = "Stop"
$sand = Join-Path $env:TEMP ("opencode\guardian_test_" + [guid]::NewGuid().ToString("N").Substring(0, 8))
Remove-Item $sand -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $sand | Out-Null
$enc = New-Object Text.UTF8Encoding($false)
$guardian = Join-Path $Root "tools\forum_guardian.ps1"
$t = (Get-Date).AddMinutes(-5).ToString("yyyy-MM-dd HH:mm")
$script:fail = 0

function Invoke-Guardian($f, $st, $rp) {
    powershell -NoProfile -ExecutionPolicy Bypass -File $guardian -Path $f -StateFile $st -ReportFile $rp | Out-Null
    return $LASTEXITCODE
}

function Check([string]$name, [bool]$ok, [string]$detail) {
    if ($ok) { "PASS $name $detail" } else { $script:fail++; "FAIL $name $detail" }
}

function Run-Case([string]$name, [scriptblock]$mutate, [int]$expectExit, [string[]]$expectCodes) {
    $dir = Join-Path $sand $name
    New-Item -ItemType Directory -Force $dir | Out-Null
    $f = Join-Path $dir "forum.txt"; Copy-Item $SourceForum $f
    $st = Join-Path $dir "state.json"; $rp = Join-Path $dir "report.json"
    if (Test-Path $rp) { Remove-Item $rp -Force }
    $e0 = Invoke-Guardian $f $st $rp
    Check "$name/baseline" ($e0 -eq 0) "exit=$e0 (esperado 0)"
    & $mutate $f
    if (Test-Path $rp) { Remove-Item $rp -Force }
    $e1 = Invoke-Guardian $f $st $rp
    if (-not (Test-Path $rp)) { Check $name $false "report ausente (guardian nao escreveu)"; return }
    $rep = Get-Content $rp -Raw | ConvertFrom-Json
    $codes = @($rep.anomalies | ForEach-Object { $_.code })
    $ok = ($e1 -eq $expectExit) -and (($codes -join ",") -eq ($expectCodes -join ","))
    Check $name $ok ("exit=$e1 (esperado $expectExit) codes=[$($codes -join ',')] (esperado [$($expectCodes -join ',')])")
}

Run-Case "clean_append" { param($f) [IO.File]::AppendAllText($f, "`n[$t UTC-3] IDE=Cursor TIPO=info`npost ok`n", $enc) } 0 @()
Run-Case "bad_writer" { param($f) [IO.File]::AppendAllText($f, "`n[$t UTC-3] IDE=SubQ TIPO=info`npost de outra IDE`n", $enc) } 1 @("UNAUTHORIZED_WRITER")
Run-Case "unstructured" { param($f) [IO.File]::AppendAllText($f, "`nlixo sem cabecalho`n", $enc) } 1 @("UNSTRUCTURED_APPEND")
Run-Case "truncated" { param($f) $b = [IO.File]::ReadAllBytes($f); $keep = [Math]::Max(1, $b.Length - 1000); [IO.File]::WriteAllBytes($f, $b[0..($keep - 1)]) } 1 @("TRUNCATED")
Run-Case "prefix_rewrite" { param($f) $b = [IO.File]::ReadAllBytes($f); $b[100] = [byte]65; [IO.File]::WriteAllBytes($f, $b) } 1 @("PREFIX_REWRITTEN")
$future = (Get-Date).AddDays(1).ToString("yyyy-MM-dd HH:mm")
Run-Case "future_ts" { param($f) [IO.File]::AppendAllText($f, "`n[$future UTC-3] IDE=Cursor TIPO=info`nfuturo`n", $enc) } 1 @("FUTURE_TIMESTAMP")

# duplicate: 1o append OK; 2o identico -> DUPLICATE_APPEND
$dir = Join-Path $sand "duplicate"
New-Item -ItemType Directory -Force $dir | Out-Null
$f = Join-Path $dir "forum.txt"; Copy-Item $SourceForum $f
$st = Join-Path $dir "state.json"; $rp = Join-Path $dir "report.json"
if (Test-Path $rp) { Remove-Item $rp -Force }
$e0 = Invoke-Guardian $f $st $rp
Check "duplicate/baseline" ($e0 -eq 0) "exit=$e0 (esperado 0)"
$post = "`n[$t UTC-3] IDE=Cursor TIPO=info`ndup`n"
[IO.File]::AppendAllText($f, $post, $enc); $e1 = Invoke-Guardian $f $st $rp
Check "duplicate/1o" ($e1 -eq 0) "exit=$e1 (esperado 0)"
[IO.File]::AppendAllText($f, $post, $enc)
if (Test-Path $rp) { Remove-Item $rp -Force }
$e2 = Invoke-Guardian $f $st $rp
if (-not (Test-Path $rp)) { Check "duplicate/2o" $false "report ausente" }
else {
    $rep = Get-Content $rp -Raw | ConvertFrom-Json
    $codes = @($rep.anomalies | ForEach-Object { $_.code })
    Check "duplicate/2o" (($e2 -eq 1) -and (($codes -join ",") -eq "DUPLICATE_APPEND")) "exit=$e2 (esperado 1) codes=[$($codes -join ',')]"
}

# caso 4: INVALID_UTF8 (bytes invalidos anexados)
Run-Case "invalid_utf8" { param($f) $fs = [IO.File]::Open($f, [IO.FileMode]::Append); try { $bad = [byte[]](0x0A, 0xFF, 0xFE, 0x41); $fs.Write($bad, 0, $bad.Length) } finally { $fs.Close() } } 1 @("INVALID_UTF8")

# caso 5: NUL_BYTE (UTF-8 valido contendo NUL, com cabecalho)
Run-Case "nul_byte" { param($f) [IO.File]::AppendAllText($f, "`n[$t UTC-3] IDE=Cursor TIPO=info`npost" + [char]0 + "ok`n", $enc) } 1 @("NUL_BYTE")

# caso 6: LINE_SPLIT (arquivo sem LF final + append sem LF inicial)
$d6 = Join-Path $sand "line_split"
New-Item -ItemType Directory -Force $d6 | Out-Null
$f6 = Join-Path $d6 "forum.txt"
[IO.File]::WriteAllText($f6, "[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info`npost sem newline final", $enc)
$st6 = Join-Path $d6 "state.json"; $rp6 = Join-Path $d6 "report.json"
if (Test-Path $rp6) { Remove-Item $rp6 -Force }
$e6a = Invoke-Guardian $f6 $st6 $rp6
Check "line_split/baseline" ($e6a -eq 0) "exit=$e6a (esperado 0)"
[IO.File]::AppendAllText($f6, "[$t UTC-3] IDE=Cursor TIPO=info`npost colado`n", $enc)
if (Test-Path $rp6) { Remove-Item $rp6 -Force }
$e6b = Invoke-Guardian $f6 $st6 $rp6
$rep6 = Get-Content $rp6 -Raw | ConvertFrom-Json
$codes6 = @($rep6.anomalies | ForEach-Object { $_.code })
Check "line_split" (($e6b -eq 1) -and (($codes6 -join ",") -eq "LINE_SPLIT")) "exit=$e6b (esperado 1) codes=[$($codes6 -join ',')] (esperado [LINE_SPLIT])"

if ($script:fail -gt 0) { "SELFTEST: $script:fail caso(s) divergente(s)"; exit 1 }
"SELFTEST: PASS (todas as expectativas)"
exit 0
