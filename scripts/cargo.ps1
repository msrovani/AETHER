# Wrapper do cargo: garante MinGW no PATH e localiza o cargo mesmo sem o
# shim em ~/.cargo/bin (máquinas onde só os toolchains do rustup existem).
$ErrorActionPreference = "Stop"

# MinGW: opcional via AETHER_MINGW_BIN; senão usa o que já estiver no PATH.
if ($env:AETHER_MINGW_BIN -and (Test-Path $env:AETHER_MINGW_BIN) -and ($env:PATH -notlike "*$($env:AETHER_MINGW_BIN)*")) {
    $env:PATH = "$($env:AETHER_MINGW_BIN);$env:PATH"
}

function Find-Cargo {
    if ($env:CARGO -and (Test-Path $env:CARGO)) { return $env:CARGO }
    $shim = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
    if (Test-Path $shim) { return $shim }
    $fromPath = Get-Command cargo.exe -ErrorAction SilentlyContinue
    if ($fromPath) { return $fromPath.Source }
    $toolchains = Join-Path $env:USERPROFILE ".rustup\toolchains"
    if (Test-Path $toolchains) {
        foreach ($name in @("stable", "nightly")) {
            $c = Get-ChildItem $toolchains -Directory -Filter "$name-*" -ErrorAction SilentlyContinue |
                ForEach-Object { Join-Path $_.FullName "bin\cargo.exe" } |
                Where-Object { Test-Path $_ } | Select-Object -First 1
            if ($c) { return $c }
        }
        $any = Get-ChildItem $toolchains -Recurse -Filter cargo.exe -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($any) { return $any.FullName }
    }
    return $null
}

$cargo = Find-Cargo
if (-not $cargo) {
    Write-Error "cargo não encontrado (nem em ~/.cargo/bin, nem no PATH, nem em ~/.rustup/toolchains). Instale o Rust ou defina `$env:CARGO."
    exit 2
}

# Subcomandos (cargo-fmt, cargo-clippy) são resolvidos pelo PATH a partir do cargo.
$cargoDir = Split-Path -Parent $cargo
if ($env:PATH -notlike "*$cargoDir*") { $env:PATH = "$cargoDir;$env:PATH" }

$env:CARGO_TERM_COLOR = "never"
& $cargo @args
exit $LASTEXITCODE
