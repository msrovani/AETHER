# Smoke da adequação Symthaea→AETHER (F1/F2 lab). Não promove gates.
# Uso: powershell -NoProfile -File scripts/symthaea_adapt_smoke.ps1

$ErrorActionPreference = "Continue"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$fail = 0

Write-Host "=== evidence_table_check ==="
& powershell -NoProfile -File (Join-Path $Root "scripts\evidence_table_check.ps1")
if ($LASTEXITCODE -ne 0) { $fail++ }

Write-Host ""
Write-Host "=== t0_no_sgdb_io_gate ==="
$Cargo = if ($env:CARGO) { $env:CARGO } else { "cargo" }
$Toolchain = @()
if ($env:AETHER_CARGO_TOOLCHAIN) {
    $Toolchain = @("+$($env:AETHER_CARGO_TOOLCHAIN)")
} elseif (-not (Get-Command "link.exe" -ErrorAction SilentlyContinue)) {
    $Toolchain = @("+stable-x86_64-pc-windows-gnu")
}
& $Cargo @Toolchain test --features m4 --test t0_no_sgdb_io_gate -- --nocapture
if ($LASTEXITCODE -ne 0) { $fail++ }

Write-Host ""
Write-Host "=== lab hdc_fhrr_interop ==="
python (Join-Path $Root "lab\sim\hdc_fhrr_interop.py") --out (Join-Path $Root "data\lab_hdc_fhrr_interop.json")
if ($LASTEXITCODE -ne 0) { $fail++ }

Write-Host ""
Write-Host "=== lab zkp_transition_attest (F2 stub) ==="
python (Join-Path $Root "lab\sim\zkp_transition_attest.py") --out (Join-Path $Root "data\lab_zkp_transition_attest.json")
if ($LASTEXITCODE -ne 0) { $fail++ }

Write-Host ""
Write-Host ("symthaea_adapt_smoke: fail={0}" -f $fail)
if ($fail -gt 0) { exit 1 }
exit 0
