if ($env:AETHER_MINGW_BIN -and (Test-Path $env:AETHER_MINGW_BIN) -and ($env:PATH -notlike "*$($env:AETHER_MINGW_BIN)*")) {
    $env:PATH = "$($env:AETHER_MINGW_BIN);$env:PATH"
}
$env:CARGO_TERM_COLOR = "never"
