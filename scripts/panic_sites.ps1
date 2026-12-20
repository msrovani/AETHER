# Ratchet de sítios de panic fora de #[cfg(test)] (Onda 2 da auditoria adversarial).
#
# Mede a lib do workspace com clippy e falha se o total subir acima de -Max.
# A baseline só desce: ao corrigir sítios, reduza o default junto.
# Testes inline não entram (cfg(test) não compila no build da lib).
#
# Uso: powershell -NoProfile -File scripts/panic_sites.ps1 [-Max 78]
param([int]$Max = 78)

$ErrorActionPreference = "Continue"
$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    $log = Join-Path $Root "target\panic_sites_clippy.log"
    New-Item -ItemType Directory -Force -Path (Split-Path $log) | Out-Null
    & cargo clippy --quiet --lib -- -W clippy::unwrap_used -W clippy::expect_used -W clippy::panic -W clippy::todo -W clippy::unimplemented 2>&1 |
        Set-Content $log
    $lines = Get-Content $log
    if ($lines -match 'error: could not compile|error\[E') {
        Write-Host "clippy falhou (build): veja $log"
        exit 2
    }
    $loc = $null
    $rows = @()
    foreach ($l in $lines) {
        if ($l -match '^\s*-->\s+(\S+?):(\d+):(\d+)') {
            $loc = "$($matches[1]):$($matches[2])"
        } elseif ($l -match '#(unwrap_used|expect_used|panic|todo|unimplemented)') {
            $rows += [pscustomobject]@{ Lint = $matches[1]; Site = $loc }
        }
    }
    Write-Host "--- por lint ---"
    $rows | Group-Object Lint | Sort-Object Count -Descending | ForEach-Object {
        Write-Host ("{0,4}  {1}" -f $_.Count, $_.Name)
    }
    Write-Host "--- por arquivo (top 15) ---"
    $rows |
        ForEach-Object { ($_.Site -split ':')[0] } |
        Group-Object |
        Sort-Object Count -Descending |
        Select-Object -First 15 |
        ForEach-Object {
            Write-Host ("{0,4}  {1}" -f $_.Count, $_.Name)
        }
    $n = $rows.Count
    Write-Host "panic-family fora de teste: $n (teto $Max)"
    if ($n -gt $Max) {
        Write-Host "RATCHET: subiu de $Max para $n"
        exit 1
    }
    exit 0
} finally {
    Pop-Location
}
