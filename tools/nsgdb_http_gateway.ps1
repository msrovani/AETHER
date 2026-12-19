# Sobe ou consulta o gateway HTTP do nsgdb (único writer do DB AETHER).
# Uso:
#   powershell -NoProfile -File tools/nsgdb_http_gateway.ps1
#   powershell -NoProfile -File tools/nsgdb_http_gateway.ps1 -Status
param(
    [switch]$Status,
    [string]$BindHost = "127.0.0.1",
    [int]$Port = 8090
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Py = Join-Path $Root "tools\nsgdb_http_gateway.py"
$Health = "http://${BindHost}:${Port}/health"

function Get-GatewayHealth {
    try {
        return Invoke-RestMethod -Uri $Health -TimeoutSec 2
    } catch {
        return $null
    }
}

$now = Get-GatewayHealth
if ($Status) {
    if ($null -eq $now) {
        Write-Output "offline $Health"
        exit 1
    }
    $now | ConvertTo-Json -Compress
    exit 0
}

if ($null -ne $now -and $now.ok) {
    Write-Output ("already-up pid={0} db={1}" -f $now.backend_pid, $now.db)
    exit 0
}

$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) {
    Write-Error "python nao encontrado no PATH"
}

New-Item -ItemType Directory -Force -Path (Join-Path $Root "target") | Out-Null
Start-Process -FilePath $python.Source -ArgumentList @("-u", $Py, "--host", $BindHost, "--port", "$Port") `
    -WorkingDirectory $Root -WindowStyle Hidden

$deadline = (Get-Date).AddSeconds(15)
do {
    Start-Sleep -Milliseconds 250
    $now = Get-GatewayHealth
    if ($null -ne $now -and $now.ok) {
        Write-Output ("up pid={0} db={1}" -f $now.backend_pid, $now.db)
        exit 0
    }
} while ((Get-Date) -lt $deadline)

Write-Error "gateway nao ficou saudavel em 15s; veja target\nsgdb_http_gateway.log"
