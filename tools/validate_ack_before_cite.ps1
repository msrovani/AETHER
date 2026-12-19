# validate_ack_before_cite.ps1 - I-8 (2026-12-19)
# Valida ACK-before-cite no forum: toda key md/L3/mcp/NNN citada no .txt deve
# EXISTIR no DB de referencia. Read-only: nao escreve no .txt, nao grava memoria,
# nao roda cargo. Usa a CLI como cliente do gateway (--url).
param(
  [string]$Forum = "C:\Users\msrov\Desktop\forum aether.txt",
  [string]$Url = "http://127.0.0.1:8090/mcp",
  [string]$Cli = "target\debug\aether-sgdb.exe",
  [string]$Out = "target/ack_before_cite_report.json",
  [int]$MaxKeys = 300
)
$ErrorActionPreference = "Stop"
if (-not (Test-Path $Forum)) { throw "forum ausente: $Forum" }
if (-not (Test-Path $Cli)) { throw "CLI ausente: $Cli" }

# 1) keys citadas (dedupe, ordem de primeira aparicao)
$raw = Select-String -Path $Forum -Pattern 'md/L3/mcp/\d+' -AllMatches |
  ForEach-Object { $_.Matches.Value } | Sort-Object -Unique
$keys = @($raw | Select-Object -First $MaxKeys)

# 2) existencia por explain (oraculo individual; changes_since NAO serve)
$exists = @(); $missing = @()
foreach ($k in $keys) {
  $text = & $Cli explain $k --url $Url 2>&1 | Out-String
  if ($LASTEXITCODE -eq 0 -and $text -notmatch 'no memory at key') {
    $exists += $k
  } else {
    $missing += $k
  }
}

# 3) relatorio
$report = [ordered]@{
  schema = "aether.ack_before_cite/1"
  generated = (Get-Date).ToString("o")
  forum = $Forum
  forum_mtime = (Get-Item $Forum).LastWriteTime.ToString("o")
  url = $Url
  keys_cited = $keys.Count
  keys_exist = $exists.Count
  keys_missing = $missing.Count
  missing = $missing
}
$dir = Split-Path -Parent $Out
if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir | Out-Null }
$report | ConvertTo-Json -Depth 4 | Set-Content -Path $Out -Encoding UTF8
$report | ConvertTo-Json -Depth 4

# C-07c: propaga o veredito no exit code (0 = todas as keys existem; 1 = ha keys ausentes).
if ($missing.Count -gt 0) { exit 1 }
exit 0
