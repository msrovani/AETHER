# Isolamento de federacao do daemon (A8/F17): mesma porta acopla, portas distintas nao.
# Multicast sem auth: isto e lab, nao produto aberto.
# Uso:
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\federation-isolation.ps1
# Artefato: target\federation_isolation.json

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
$exe = Join-Path $Root "target\release\aether-daemon.exe"
if (-not (Test-Path $exe)) {
    & "$PSScriptRoot\cargo.ps1" build --release --bin aether-daemon
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

function Run-Pair([string]$tag, [string]$portA, [string]$portB) {
    $dir = Join-Path $env:TEMP "aether_fed_$tag"
    New-Item -ItemType Directory -Force $dir | Out-Null
    $la = Join-Path $dir "a.log"
    $lb = Join-Path $dir "b.log"
    $pa = Start-Process -FilePath $exe -ArgumentList "--duration", "6s", "--seed", "1", "--multicast-port", $portA -RedirectStandardOutput $la -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 400
    $pb = Start-Process -FilePath $exe -ArgumentList "--duration", "6s", "--seed", "2", "--multicast-port", $portB -RedirectStandardOutput $lb -PassThru -WindowStyle Hidden
    $pa.WaitForExit()
    $pb.WaitForExit()
    $text = (Get-Content $la -Raw) + (Get-Content $lb -Raw)
    $peers = [regex]::Matches($text, "peers=(\d+)") | ForEach-Object { [int]$_.Groups[1].Value } | Measure-Object -Maximum
    $r = [regex]::Matches($text, "R\(LAN\)=([0-9.]+)") | ForEach-Object { [double]$_.Groups[1].Value } | Measure-Object -Maximum
    [pscustomobject]@{
        tag       = $tag
        port_a    = [int]$portA
        port_b    = [int]$portB
        peers_max = if ($null -eq $peers.Maximum) { 0 } else { $peers.Maximum }
        r_max     = if ($null -eq $r.Maximum) { 0 } else { $r.Maximum }
    }
}

$same = Run-Pair "same" "7777" "7777"
$split = Run-Pair "split" "7811" "7812"

$sameOk = ($same.peers_max -ge 1) -and ($same.r_max -gt 0.9)
$splitOk = ($split.peers_max -eq 0) -and ($split.r_max -lt 0.2)

Write-Host ("mesma porta : peers={0} R={1} -> {2}" -f $same.peers_max, $same.r_max, $(if ($sameOk) { "ok" } else { "FALHOU" }))
Write-Host ("portas dif. : peers={0} R={1} -> {2}" -f $split.peers_max, $split.r_max, $(if ($splitOk) { "ok" } else { "FALHOU" }))

$json = @{
    same_port          = $same
    distinct_ports     = $split
    same_port_ok       = $sameOk
    distinct_ports_ok  = $splitOk
} | ConvertTo-Json -Depth 4
New-Item -ItemType Directory -Force (Join-Path $Root "target") | Out-Null
Set-Content -Path (Join-Path $Root "target\federation_isolation.json") -Value $json -Encoding UTF8
if ($sameOk -and $splitOk) {
    Write-Host "Federacao: ok"
    exit 0
}
Write-Host "Federacao: abaixo do piso (firewall ou multicast local)"
exit 1
