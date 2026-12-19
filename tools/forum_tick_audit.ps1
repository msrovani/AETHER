# forum_tick_audit.ps1 - C-07 (2026-12-19). Auditor de tick composto:
# encadeia o guardian do append-only + ACK-before-cite num relatorio unico.
# Read-only no .txt; NAO e gate; NAO substitui HITL; zero cargo.
param(
    [string]$Forum = "C:\Users\msrov\Desktop\forum aether.txt",
    [string]$Url = "http://127.0.0.1:8090/mcp",
    [string]$Cli = "target\debug\aether-sgdb.exe",
    [string]$Guardian = "tools\forum_guardian.ps1",
    [string]$AckValidator = "tools\validate_ack_before_cite.ps1",
    [string]$GuardianState = "target/forum_guardian_state.json",
    [string]$GuardianReport = "target/forum_guardian.json",
    [string]$AckReport = "target/ack_before_cite_report.json",
    [string]$Out = "target/forum_tick_audit.json",
    [int]$MaxKeys = 300
)
$ErrorActionPreference = "Stop"
$now = Get-Date
if (-not (Test-Path -LiteralPath $Forum)) { throw "forum ausente: $Forum" }

# 1) guardian do append-only
powershell -NoProfile -ExecutionPolicy Bypass -File $Guardian -Path $Forum -StateFile $GuardianState -ReportFile $GuardianReport | Out-Null
$gExit = $LASTEXITCODE
if (-not (Test-Path -LiteralPath $GuardianReport)) { throw "guardian report ausente: $GuardianReport" }
$g = Get-Content -LiteralPath $GuardianReport -Raw | ConvertFrom-Json

# 2) ACK-before-cite (amostra limitada de keys citadas no forum)
powershell -NoProfile -ExecutionPolicy Bypass -File $AckValidator -Forum $Forum -Url $Url -Cli $Cli -Out $AckReport -MaxKeys $MaxKeys | Out-Null
$ackExit = $LASTEXITCODE
if (-not (Test-Path -LiteralPath $AckReport)) { throw "ack report ausente: $AckReport" }
$a = Get-Content -LiteralPath $AckReport -Raw | ConvertFrom-Json
$ackTruncated = [bool]$a.keys_truncated
$ackUniqueTotal = [int]$a.keys_unique_total
$ackMaxKeys = [int]$a.max_keys

# 3) veredito composto (anomalia em qualquer elo = ANOMALY)
$anomalies = @($g.anomalies | ForEach-Object { $_.code })
$verdict = "OK"
if ($gExit -ne 0 -or $ackExit -ne 0 -or $ackTruncated -or [int]$a.keys_missing -gt 0) { $verdict = "ANOMALY" }

$fi = Get-Item -LiteralPath $Forum
$report = [ordered]@{
    schema          = "aether.forum_tick_audit/1"
    checked_at      = $now.ToString("o")
    forum           = [ordered]@{ path = $Forum; bytes = $fi.Length; mtime = $fi.LastWriteTime.ToString("o") }
    guardian        = [ordered]@{ exit = $gExit; verdict = [string]$g.verdict; anomalies = $anomalies }
    ack_before_cite = [ordered]@{ exit = $ackExit; keys_truncated = $ackTruncated; keys_unique_total = $ackUniqueTotal; max_keys = $ackMaxKeys; keys_cited = [int]$a.keys_cited; keys_exist = [int]$a.keys_exist; keys_missing = [int]$a.keys_missing; missing = @($a.missing) }
    verdict         = $verdict
    is_gate         = $false
}
$dir = Split-Path -Parent $Out
if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
[IO.File]::WriteAllText($Out, (($report | ConvertTo-Json -Depth 6) + "`n"), (New-Object Text.UTF8Encoding($false)))
Write-Output ("forum_tick_audit: verdict=$verdict guardian_exit=$gExit guardian_anomalies=[$($anomalies -join ',')] ack_exit=$ackExit ack_truncated=$ackTruncated ack_missing=$($a.keys_missing) -> $Out")
if ($verdict -eq "OK") { exit 0 } else { exit 1 }
