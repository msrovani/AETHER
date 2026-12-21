#!/usr/bin/env pwsh
# Runner atômico de medição de um embedder num set congelado.
# Usage: .\tools\embed_measure.ps1 [-ModelId BAAI/bge-m3] [-Tag bge_m3] [-Set data/f4_v3_gate.jsonl] [-Port 8788]
#
# Sobe a ponte HTTP tools/embed_http.py (sentence-transformers no venv atual),
# espera /health, roda tools/embed_eval.py --run no set apontado e derruba a
# ponte no finally. O hash do set é calculado aqui e passado ao eval (o eval
# recusa se o dataset mudar depois do freeze).

param(
    [string]$ModelId = "BAAI/bge-m3",
    [string]$Tag = "bge_m3",
    [string]$Set = "data/f4_v3_gate.jsonl",
    [int]$Port = 8788
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$py = Join-Path $Root ".venv-mteb\Scripts\python.exe"
if (-not (Test-Path $py)) { $py = "python" }

$setSha = (Get-FileHash $Set -Algorithm SHA256).Hash.ToLower()
$log = "target\embed_measure_$Tag.log"
$srv = Start-Process -FilePath $py `
    -ArgumentList "tools\embed_http.py", "--model", $ModelId, "--port", $Port `
    -PassThru -WindowStyle Hidden `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"

try {
    $health = $false
    for ($i = 0; $i -lt 24; $i++) {
        Start-Sleep -Seconds 5
        try {
            $h = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/health" -UseBasicParsing -TimeoutSec 5
            $health = $true
            Write-Output "health: $($h.Content)"
            break
        } catch { }
    }
    if (-not $health) {
        Write-Output "falhou no startup da ponte"
        Get-Content "$log.err" -Tail 8 -ErrorAction SilentlyContinue
        exit 1
    }

    $env:AETHER_EVAL_SET = $Set
    $env:AETHER_EMBED_URL = "http://127.0.0.1:$Port"
    $out = Join-Path $Root "target\embed_eval_$Tag.json"
    & $py tools\embed_eval.py --run --sha256 $setSha --out $out
    $evalExit = $LASTEXITCODE

    if (Test-Path $out) {
        $d = Get-Content $out -Raw | ConvertFrom-Json
        $s = $d.systems
        Write-Output "PLACAR $Tag ($ModelId, dim $($d.dim))"
        Write-Output "  bm25    : $($s.lexical_bm25.hit5)"
        Write-Output "  embed   : $($s.embed_minilm.hit5)"
        Write-Output "  hibrido : $($s.hybrid_rrf60.hit5)"
        Write-Output "  gate    : embed=$($d.gate.embed_pass) hybrid=$($d.gate.hybrid_pass)"
    } else {
        Write-Output "sem artefato $out"
    }
    exit $evalExit
} finally {
    if ($srv -and !$srv.HasExited) { Stop-Process -Id $srv.Id -Force }
}
