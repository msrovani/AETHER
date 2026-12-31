# Valida docs/EVIDENCE_TABLE.md contra artefato Onda 0 (F1 adequação Symthaea).
# Não roda a bateria G1–G7; só confere que a tabela e o JSON batem.
#
# Uso:
#   powershell -NoProfile -File scripts/evidence_table_check.ps1
#   powershell -NoProfile -File scripts/evidence_table_check.ps1 -RequireArtifact
#   powershell -NoProfile -File scripts/evidence_table_check.ps1 -Artifact path\to\onda0_g1_g7_latest.json

param(
    [switch]$RequireArtifact,
    [string]$Artifact = ""
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$TablePath = Join-Path $Root "docs\EVIDENCE_TABLE.md"
if (-not (Test-Path $TablePath)) {
    Write-Error "EVIDENCE_TABLE ausente: $TablePath"
    exit 1
}

$table = Get-Content -Path $TablePath -Raw -Encoding utf8
$requiredGates = @("G1", "G2", "G3", "G4", "G5", "G6", "G7")
$fail = 0
$warn = 0

foreach ($g in $requiredGates) {
    # Linha de claim: **G1 ...** | `DONE` | ... | `yes`
    $pat = '(?m)^\|\s*\*\*' + [regex]::Escape($g) + '\b[\s\S]*?\|\s*`DONE`\s*\|[\s\S]*?\|\s*`yes`\s*\|'
    if ($table -notmatch $pat) {
        Write-Host "FAIL: tabela sem linha DONE+Gate?=yes para $g"
        $fail++
    } else {
        Write-Host "OK: tabela $g DONE (gate=yes)"
    }
}

if ($table -notmatch "(?m)Probe.*gate|probe.*≠|Probe ≠ gate") {
    Write-Host "WARN: regra probe≠gate nao encontrada na tabela"
    $warn++
}

if (-not $Artifact) {
    $Artifact = Join-Path $Root "target\onda0\onda0_g1_g7_latest.json"
}

if (-not (Test-Path $Artifact)) {
    $msg = "artefato Onda 0 ausente: $Artifact (rode scripts/onda0_g1_g7.ps1)"
    if ($RequireArtifact) {
        Write-Host "FAIL: $msg"
        $fail++
    } else {
        Write-Host "WARN: $msg — pulando cruzamento JSON"
        $warn++
    }
} else {
    $json = Get-Content -Path $Artifact -Raw -Encoding utf8 | ConvertFrom-Json
    function SoftFail([string]$msg) {
        if ($RequireArtifact) {
            Write-Host "FAIL: $msg"
            return 1
        }
        Write-Host "WARN: $msg (soft; use -RequireArtifact para fail-closed)"
        return 0
    }

    if ($json.schema_version -ne "onda0.g1_g7.v1") {
        $fail += SoftFail ("schema_version inesperado: {0}" -f $json.schema_version)
        if (-not $RequireArtifact) { $warn++ }
    } else {
        Write-Host ("OK: schema {0}" -f $json.schema_version)
    }

    if (-not $json.summary.onda0_ready) {
        $n = SoftFail "summary.onda0_ready != true"
        $fail += $n
        if ($n -eq 0) { $warn++ }
    } else {
        Write-Host "OK: onda0_ready=true"
    }

    $gateIds = @($json.gates | ForEach-Object { $_.id })
    foreach ($g in $requiredGates) {
        if ($gateIds -notcontains $g) {
            $n = SoftFail "JSON sem gate $g"
            $fail += $n
            if ($n -eq 0) { $warn++ }
            continue
        }
        $row = @($json.gates | Where-Object { $_.id -eq $g })[0]
        if ($row.status -ne "PASS") {
            $n = SoftFail ("JSON {0}.status={1} (esperado PASS)" -f $g, $row.status)
            $fail += $n
            if ($n -eq 0) { $warn++ }
        } else {
            Write-Host ("OK: JSON {0}=PASS" -f $g)
        }
    }

    if ($null -ne $json.observed_metrics.false_act_total -and [int]$json.observed_metrics.false_act_total -ne 0) {
        $n = SoftFail ("false_act_total={0}" -f $json.observed_metrics.false_act_total)
        $fail += $n
        if ($n -eq 0) { $warn++ }
    }
    if ($null -ne $json.observed_metrics.t0_hot_allocs -and [int]$json.observed_metrics.t0_hot_allocs -ne 0) {
        $n = SoftFail ("t0_hot_allocs={0}" -f $json.observed_metrics.t0_hot_allocs)
        $fail += $n
        if ($n -eq 0) { $warn++ }
    }
}

Write-Host ""
Write-Host ("evidence_table_check: fail={0} warn={1}" -f $fail, $warn)
if ($fail -gt 0) { exit 1 }
exit 0
