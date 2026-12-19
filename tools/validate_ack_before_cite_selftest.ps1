# validate_ack_before_cite_selftest.ps1 - C-07c. Sandbox em %TEMP%; nunca toca o forum real.
# Falha com exit 1 se qualquer caso divergir da expectativa.
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot),
    [string]$Url = "http://127.0.0.1:8090/mcp",
    [string]$RealKey = "md/L3/mcp/1797711842206446"
)
$ErrorActionPreference = "Stop"
$sand = Join-Path $env:TEMP ("opencode\ack_test_" + [guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Force $sand | Out-Null
$enc = New-Object Text.UTF8Encoding($false)
$tool = Join-Path $Root "tools\validate_ack_before_cite.ps1"
$cli = Join-Path $Root "target\debug\aether-sgdb.exe"
$script:fail = 0

function Check([string]$n, [bool]$ok, [string]$d) {
    if ($ok) { "PASS $n $d" } else { $script:fail++; "FAIL $n $d" }
}

function Run-Case([string]$name, [string]$forumText, [int]$expectExit, [int]$expectMissing) {
    $dir = Join-Path $sand $name
    New-Item -ItemType Directory -Force $dir | Out-Null
    $f = Join-Path $dir "forum.txt"
    $out = Join-Path $dir "ack.json"
    [IO.File]::WriteAllText($f, $forumText, $enc)
    powershell -NoProfile -ExecutionPolicy Bypass -File $tool -Forum $f -Url $Url -Cli $cli -Out $out -MaxKeys 5 | Out-Null
    $e = $LASTEXITCODE
    if (-not (Test-Path $out)) { Check $name $false "sem relatorio"; return }
    $j = Get-Content $out -Raw | ConvertFrom-Json
    Check $name (($e -eq $expectExit) -and ([int]$j.keys_missing -eq $expectMissing)) "exit=$e (esperado $expectExit) keys_missing=$($j.keys_missing) (esperado $expectMissing) exist=$($j.keys_exist)"
}

# 1) só key real -> exit 0
Run-Case "clean" "[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info`nkey $RealKey`n" 0 0
# 2) só key fantasma -> exit 1
Run-Case "ghost" "[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info`nkey md/L3/mcp/0000000000000000`n" 1 1
# 3) real + fantasma -> exit 1 com 1 ausente
Run-Case "mixed" "[2026-12-19 17:00 UTC-3] IDE=Cursor TIPO=info`nkey $RealKey`nkey md/L3/mcp/0000000000000000`n" 1 1

if ($script:fail -gt 0) { "SELFTEST: $script:fail caso(s) divergente(s)"; exit 1 }
"SELFTEST: PASS (todas as expectativas)"
exit 0
