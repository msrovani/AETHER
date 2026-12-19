# validate_ack_before_cite_maxkeys_selftest.ps1 - C-07e (2026-12-19)
# Prova o CORTE SILENCIOSO do I-8 quando keys unicas > MaxKeys (Sort-Object -Unique + Select -First).
# Sandbox em %TEMP% com forum SINTETICO e CLI falso (isola o corte do oraculo explain).
# Canario: exit 1 se o corte silencioso NAO for detectado (ex.: se o I-8 for corrigido, atualize este teste).
param(
    [string]$Root = "C:\Users\msrov\Documents\AETHER",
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

# CLI falso: responde como "key existe" sem tocar o gateway (o corte e o que se prova).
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
    $dropped = $nKeys - [int]$j.keys_cited
    $silent = ($dropped -gt 0) -and (-not ($j.PSObject.Properties.Name -contains "keys_truncated"))
    return [pscustomobject]@{ exit = $e; cited = [int]$j.keys_cited; unique = $nKeys; dropped = $dropped; silent = $silent }
}

# caso A: 301 keys, MaxKeys 300 -> corte silencioso ESPERADO
$a = Run-Case "over" ($MaxKeys + $Over)
Check "over/deteccao" (($a.cited -eq $MaxKeys) -and ($a.dropped -eq $Over) -and $a.silent) `
    "unique=$($a.unique) cited=$($a.cited) dropped=$($a.dropped) silent=$($a.silent) (esperado cited=$MaxKeys dropped=$Over silent=True)"

# caso B (controle): 299 keys, MaxKeys 300 -> SEM corte
$b = Run-Case "under" ($MaxKeys - 1)
Check "under/controle" (($b.cited -eq ($MaxKeys - 1)) -and ($b.dropped -eq 0) -and (-not $b.silent)) `
    "unique=$($b.unique) cited=$($b.cited) dropped=$($b.dropped) silent=$($b.silent) (esperado cited=$($MaxKeys - 1) dropped=0 silent=False)"

if ($script:fail -gt 0) { "SELFTEST: $($script:fail) caso(s) divergente(s) - corte silencioso NAO detectado como esperado"; exit 1 }
"SELFTEST: PASS (corte silencioso reproduzido e controle ok)"
exit 0
