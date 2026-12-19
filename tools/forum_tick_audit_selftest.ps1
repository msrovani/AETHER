# forum_tick_audit_selftest.ps1 - C-07. Sandbox em %TEMP%; nunca toca o forum real.
# Falha com exit 1 se qualquer caso divergir da expectativa (mesmo rigor do I-7c).
param(
    [string]$Root = "C:\Users\msrov\Documents\AETHER",
    [string]$Url = "http://127.0.0.1:8090/mcp",
    [string]$RealKey = "md/L3/mcp/1797711842206446"
)
$ErrorActionPreference = "Stop"
$sand = Join-Path $env:TEMP "opencode\tick_audit_test"
Remove-Item $sand -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $sand | Out-Null
$enc = New-Object Text.UTF8Encoding($false)
$audit = Join-Path $Root "tools\forum_tick_audit.ps1"
$guardian = Join-Path $Root "tools\forum_guardian.ps1"
$cli = Join-Path $Root "target\debug\aether-sgdb.exe"
$fakeCli = Join-Path $sand "fake-cli.cmd"
[IO.File]::WriteAllText($fakeCli, "@echo off`r`necho ok`r`nexit /b 0`r`n", $enc)
$script:fail = 0

function Check([string]$n, [bool]$ok, [string]$d) {
    if ($ok) { "PASS $n $d" } else { $script:fail++; "FAIL $n $d" }
}

function Run-Audit([string]$dir, [int]$expectExit, [string]$expectVerdict, [int]$maxKeys = 5, [string]$cliPath = $cli, [string]$url = $Url, $expectTruncated = $null) {
    $out = Join-Path $dir "audit.json"
    powershell -NoProfile -ExecutionPolicy Bypass -File $audit -Forum (Join-Path $dir "forum.txt") -Url $url -Cli $cliPath `
        -GuardianState (Join-Path $dir "gstate.json") -GuardianReport (Join-Path $dir "g.json") `
        -AckReport (Join-Path $dir "ack.json") -Out $out -MaxKeys $maxKeys | Out-Null
    $e = $LASTEXITCODE
    if (-not (Test-Path $out)) { Check (Split-Path $dir -Leaf) $false "audit sem relatorio"; return }
    $j = Get-Content $out -Raw | ConvertFrom-Json
    $truncOk = $true
    if ($null -ne $expectTruncated) { $truncOk = ([bool]$j.ack_before_cite.keys_truncated -eq [bool]$expectTruncated) }
    Check (Split-Path $dir -Leaf) (($e -eq $expectExit) -and ($j.verdict -eq $expectVerdict) -and $truncOk) `
    ("exit=$e (esperado $expectExit) verdict=$($j.verdict) (esperado $expectVerdict) truncated=$($j.ack_before_cite.keys_truncated) guardian=[$($j.guardian.anomalies -join ',')] ack_missing=$($j.ack_before_cite.keys_missing)")
}

# caso 1: limpo (key real existe)
$d1 = Join-Path $sand "clean"; New-Item -ItemType Directory -Force $d1 | Out-Null
[IO.File]::WriteAllText((Join-Path $d1 "forum.txt"), "[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info`nkey $RealKey`n", $enc)
Run-Audit $d1 0 "OK"

# caso 2: guardian detecta truncamento (baseline antes)
$d2 = Join-Path $sand "truncated"; New-Item -ItemType Directory -Force $d2 | Out-Null
$f2 = Join-Path $d2 "forum.txt"
[IO.File]::WriteAllText($f2, "[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info`nkey $RealKey`npost 2`n", $enc)
powershell -NoProfile -ExecutionPolicy Bypass -File $guardian -Path $f2 -StateFile (Join-Path $d2 "gstate.json") -ReportFile (Join-Path $d2 "g0.json") | Out-Null
$b = [IO.File]::ReadAllBytes($f2)
[IO.File]::WriteAllBytes($f2, $b[0..($b.Length - 8)])
Run-Audit $d2 1 "ANOMALY"

# caso 3: key fantasma no forum
$d3 = Join-Path $sand "ghost"; New-Item -ItemType Directory -Force $d3 | Out-Null
[IO.File]::WriteAllText((Join-Path $d3 "forum.txt"), "[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info`nkey md/L3/mcp/0000000000000000`n", $enc)
Run-Audit $d3 1 "ANOMALY"

# caso 4: 13 keys unicas, MaxKeys 12 -> auditor DEVE falhar (STOP do I-8 propagado)
$d4 = Join-Path $sand "stop13"; New-Item -ItemType Directory -Force $d4 | Out-Null
$l4 = @("[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info")
for ($i = 1; $i -le 13; $i++) { $l4 += ("md/L3/mcp/" + (3000000000000000 + $i)) }
[IO.File]::WriteAllText((Join-Path $d4 "forum.txt"), (($l4 -join "`n") + "`n"), $enc)
Run-Audit $d4 1 "ANOMALY" 12 $fakeCli "http://127.0.0.1:1/mcp" $true

# caso 5: 3 keys existentes, MaxKeys default 300 -> auditor PASSA
$d5 = Join-Path $sand "ok3"; New-Item -ItemType Directory -Force $d5 | Out-Null
$l5 = @("[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info")
for ($i = 1; $i -le 3; $i++) { $l5 += ("md/L3/mcp/" + (3000000000000000 + $i)) }
[IO.File]::WriteAllText((Join-Path $d5 "forum.txt"), (($l5 -join "`n") + "`n"), $enc)
Run-Audit $d5 0 "OK" 300 $fakeCli "http://127.0.0.1:1/mcp" $false

if ($script:fail -gt 0) { "SELFTEST: $script:fail caso(s) divergente(s)"; exit 1 }
"SELFTEST: PASS (todas as expectativas)"
exit 0
