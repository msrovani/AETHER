# validate_ack_before_cite_maxkeys_selftest.ps1 - C-07f (2026-12-19)
# Prova o STOP do I-8 quando keys unicas > MaxKeys (C-07f): keys_truncated=true,
# keys_unique_total=N e exit 1. Abaixo do teto, comportamento normal.
# Canario: exit 1 se o STOP NAO for detectado.
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot),
    [int]$MaxKeys = 300,
    [int]$Over = 1
)
$ErrorActionPreference = "Stop"
$sand = Join-Path $env:TEMP ("opencode\maxkeys_test_" + [guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Force $sand | Out-Null
$enc = New-Object Text.UTF8Encoding($false)
$tool = Join-Path $Root "tools\validate_ack_before_cite.ps1"
$script:fail = 0

function Check([string]$n, [bool]$ok, [string]$d) {
    if ($ok) { "PASS $n $d" } else { $script:fail++; "FAIL $n $d" }
}

# CLI falso: responde como "key existe" sem tocar o gateway (o STOP e o que se prova).
$fakeCli = Join-Path $sand "fake-cli.cmd"
[IO.File]::WriteAllText($fakeCli, "@echo off`r`necho ok`r`nexit /b 0`r`n", $enc)

function Run-Case([string]$name, [int]$nKeys) {
    $dir = Join-Path $sand $name
    New-Item -ItemType Directory -Force $dir | Out-Null
    $forum = Join-Path $dir "forum.txt"
    $lines = @("[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info")
    for ($i = 1; $i -le $nKeys; $i++) { $lines += ("md/L3/mcp/" + (2000000000000000 + $i)) }
    [IO.File]::WriteAllText($forum, (($lines -join "`n") + "`n"), $enc)
    $out = Join-Path $dir "ack.json"
    powershell -NoProfile -ExecutionPolicy Bypass -File $tool -Forum $forum -Url "http://127.0.0.1:1/mcp" -Cli $fakeCli -Out $out -MaxKeys $MaxKeys | Out-Null
    $e = $LASTEXITCODE
    $j = Get-Content $out -Raw | ConvertFrom-Json
    $truncated = [bool]$j.keys_truncated
    $uniqueTotal = [int]$j.keys_unique_total
    return [pscustomobject]@{ exit = $e; cited = [int]$j.keys_cited; unique = $nKeys; unique_total = $uniqueTotal; truncated = $truncated }
}

# caso A: 301 keys, MaxKeys 300 -> STOP ESPERADO
$a = Run-Case "over" ($MaxKeys + $Over)
Check "over/stop" (($a.exit -eq 1) -and $a.truncated -and ($a.unique_total -eq ($MaxKeys + $Over)) -and ($a.cited -eq $MaxKeys)) `
    "exit=$($a.exit) truncated=$($a.truncated) unique_total=$($a.unique_total) cited=$($a.cited) (esperado exit=1 truncated=True unique_total=$($MaxKeys + $Over) cited=$MaxKeys)"

# caso B (controle): 299 keys, MaxKeys 300 -> sem STOP e sem ausentes
$b = Run-Case "under" ($MaxKeys - 1)
Check "under/controle" (($b.exit -eq 0) -and (-not $b.truncated) -and ($b.unique_total -eq ($MaxKeys - 1)) -and ($b.cited -eq ($MaxKeys - 1))) `
    "exit=$($b.exit) truncated=$($b.truncated) unique_total=$($b.unique_total) cited=$($b.cited) (esperado exit=0 truncated=False unique_total=$($MaxKeys - 1) cited=$($MaxKeys - 1))"

if ($script:fail -gt 0) { "SELFTEST: $($script:fail) caso(s) divergente(s) - STOP nao detectado como esperado"; exit 1 }
"SELFTEST: PASS (STOP acima de MaxKeys e controle ok)"
exit 0
