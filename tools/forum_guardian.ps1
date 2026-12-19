<#
forum_guardian.ps1 - append-only guardian for the AETHER forum (I-7).
Owner: SubQ-Savant-1.4-free. Zero cargo (pure PowerShell).

Detects, on each run:
  TRUNCATED           file shrank since last baseline
  PREFIX_REWRITTEN    bytes before the previous length changed (history rewritten)
  INVALID_UTF8        appended chunk is not strict UTF-8
  NUL_BYTE            appended chunk contains NUL
  LINE_SPLIT          append starts mid-line (previous byte not LF and chunk not starting with LF)
  UNSTRUCTURED_APPEND appended text without a post header
  UNAUTHORIZED_WRITER header writer not in -AllowedWriters
  FUTURE_TIMESTAMP    header timestamp beyond now + tolerance
  DUPLICATE_APPEND    identical append hash seen recently

Never writes to the forum. State: target/forum_guardian_state.json
Report: target/forum_guardian.json
Exit: 0 = OK/baseline, 1 = anomaly, 2 = read error.
Usage:
  powershell -NoProfile -ExecutionPolicy Bypass -File tools/forum_guardian.ps1
  powershell ... -File tools/forum_guardian.ps1 -Path <file> -StateFile <s> -ReportFile <r> -AllowedWriters Cursor
#>
param(
    [string]$Path = "C:\Users\msrov\Desktop\forum aether.txt",
    [string]$StateFile = "target/forum_guardian_state.json",
    [string]$ReportFile = "target/forum_guardian.json",
    [string[]]$AllowedWriters = @("Cursor"),
    [int]$FutureToleranceMinutes = 5,
    [int]$RecentRing = 8
)

$ErrorActionPreference = "Stop"
$now = Get-Date

function Save-Report([hashtable]$report, [int]$code) {
    $dir = Split-Path -Parent $ReportFile
    if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    ($report | ConvertTo-Json -Depth 6) | Set-Content -LiteralPath $ReportFile -Encoding UTF8
    exit $code
}

$report = [ordered]@{
    schema = "aether.forum_guardian/1"
    path = $Path
    checked_at = $now.ToString("o")
    prev_bytes = 0
    now_bytes = 0
    delta = 0
    prefix_ok = $true
    utf8_ok = $true
    writers_seen = @()
    anomalies = @()
    verdict = "OK"
    baseline_created = $false
}

if (-not (Test-Path -LiteralPath $Path)) {
    $report.anomalies = @(@{ code = "FILE_MISSING"; detail = $Path })
    $report.verdict = "ANOMALY"
    Save-Report $report 2
}

$bytes = [System.IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $Path).Path)
$len = $bytes.Length
$report.now_bytes = $len
$sha = [System.Security.Cryptography.SHA256]::Create()
$fullHash = ([BitConverter]::ToString($sha.ComputeHash($bytes))).Replace("-", "").ToLowerInvariant()

$state = $null
if (Test-Path -LiteralPath $StateFile) {
    $raw = Get-Content -LiteralPath $StateFile -Raw
    if ($raw.Trim().Length -gt 0) { $state = $raw | ConvertFrom-Json }
}

$anomalies = New-Object System.Collections.ArrayList

if ($null -eq $state) {
    $report.baseline_created = $true
}
else {
    $prev = [int]$state.bytes
    $report.prev_bytes = $prev
    $report.delta = $len - $prev
    if ($len -lt $prev) {
        [void]$anomalies.Add(@{ code = "TRUNCATED"; detail = "bytes went from $prev to $len" })
    }
    else {
        $prefix = New-Object byte[] $prev
        [Array]::Copy($bytes, $prefix, $prev)
        $prefixHash = ([BitConverter]::ToString($sha.ComputeHash($prefix))).Replace("-", "").ToLowerInvariant()
        if ($prefixHash -ne [string]$state.prefix_sha256) {
            $report.prefix_ok = $false
            [void]$anomalies.Add(@{ code = "PREFIX_REWRITTEN"; detail = "prefix hash changed" })
        }
        if ($len -gt $prev) {
            $chunkLen = $len - $prev
            $chunk = New-Object byte[] $chunkLen
            [Array]::Copy($bytes, $prev, $chunk, 0, $chunkLen)
            if ($prev -gt 0 -and $bytes[$prev - 1] -ne 10 -and $chunk[0] -ne 10) {
                [void]$anomalies.Add(@{ code = "LINE_SPLIT"; detail = "append starts mid-line" })
            }
            $strict = New-Object System.Text.UTF8Encoding($false, $true)
            $text = $null
            try { $text = $strict.GetString($chunk) }
            catch {
                $report.utf8_ok = $false
                [void]$anomalies.Add(@{ code = "INVALID_UTF8"; detail = "append is not strict UTF-8" })
            }
            if ($null -ne $text) {
                if ($text.Contains([char]0)) { [void]$anomalies.Add(@{ code = "NUL_BYTE"; detail = "append contains NUL" }) }
                $chunkHash = ([BitConverter]::ToString($sha.ComputeHash($chunk))).Replace("-", "").ToLowerInvariant()
                if (@($state.recent_append_sha256) -contains $chunkHash) {
                    [void]$anomalies.Add(@{ code = "DUPLICATE_APPEND"; detail = "identical append seen recently" })
                }
                $headers = [regex]::Matches($text, '(?m)^\[(\d{4}-\d{2}-\d{2}) (\d{2}:\d{2}) UTC-3\] (?:IDE|AUTOR)=([^\s]+)')
                $writers = @()
                foreach ($h in $headers) {
                    $w = $h.Groups[3].Value
                    $writers += $w
                    $ts = [datetime]::ParseExact($h.Groups[1].Value + " " + $h.Groups[2].Value, "yyyy-MM-dd HH:mm", [cultureinfo]::InvariantCulture)
                    if ($ts -gt $now.AddMinutes($FutureToleranceMinutes)) {
                        [void]$anomalies.Add(@{ code = "FUTURE_TIMESTAMP"; detail = $h.Value })
                    }
                    if ($AllowedWriters -notcontains $w) {
                        [void]$anomalies.Add(@{ code = "UNAUTHORIZED_WRITER"; detail = $w })
                    }
                }
                $report.writers_seen = $writers
                if ($text.Trim().Length -gt 0 -and $headers.Count -eq 0) {
                    [void]$anomalies.Add(@{ code = "UNSTRUCTURED_APPEND"; detail = "append without post header" })
                }
                if ($anomalies.Count -eq 0) {
                    $ring = @($chunkHash) + @($state.recent_append_sha256)
                    $ring = @($ring | Select-Object -First $RecentRing)
                    $state | Add-Member -NotePropertyName recent_append_sha256 -NotePropertyValue $ring -Force
                }
            }
        }
    }
}

$report.anomalies = @($anomalies)
if ($anomalies.Count -gt 0) { $report.verdict = "ANOMALY" }

if ($anomalies.Count -eq 0 -or $report.baseline_created) {
    $newState = [ordered]@{
        schema = "aether.forum_guardian_state/1"
        path = $Path
        bytes = $len
        prefix_sha256 = $fullHash
        recent_append_sha256 = @($state.recent_append_sha256 | Where-Object { $_ })
        updated_at = $now.ToString("o")
    }
    $dir = Split-Path -Parent $StateFile
    if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    ($newState | ConvertTo-Json -Depth 5) | Set-Content -LiteralPath $StateFile -Encoding UTF8
}

if ($report.verdict -eq "OK") { Save-Report $report 0 } else { Save-Report $report 1 }
