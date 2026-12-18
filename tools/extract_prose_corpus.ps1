# Extrai prosa real do projeto (fórum em texto corrido + docs em frases) para o
# attach do vega-U. Sem linhas estruturadas KEY=VALUE — o guide do attach pede
# texto natural; "diverse beats big". Saída: data/vega_attach_corpus_prose.txt
param(
    [string]$Forum = "",
    [string]$SgdbRoot = ""
)
$ErrorActionPreference = "Stop"
$out = New-Object System.Collections.Generic.List[string]

if (-not $Forum) {
    $Forum = if ($env:AETHER_FORUM) { $env:AETHER_FORUM }
        elseif ($env:FORUM_PATH) { $env:FORUM_PATH }
        elseif ($env:FORUM) { $env:FORUM }
        else { Join-Path (Get-Location) "FORUM.txt" }
}
if (-not (Test-Path -LiteralPath $Forum)) {
    throw "FORUM.txt ausente: $Forum (passe -Forum ou defina AETHER_FORUM / FORUM_PATH)"
}

# 1) Fórum: linhas longas que NAO sao KEY=VALUE (prosa de relatorios/debates/notes)
$forumLines = Get-Content -LiteralPath $Forum -Encoding UTF8
foreach ($l in $forumLines) {
    $t = $l.Trim()
    if ($t.Length -ge 25 -and $t.Length -le 400 -and
        $t -notmatch '^[A-Z0-9_]+=' -and $t -notmatch '^===' -and
        ($t -split ' ').Count -ge 5) {
        $out.Add($t)
    }
}

# 2) Docs: paragrafos em frases (AETHER + neural-sgdb opcional via -SgdbRoot / AETHER_SGDB_ROOT)
if (-not $SgdbRoot -and $env:AETHER_SGDB_ROOT) { $SgdbRoot = $env:AETHER_SGDB_ROOT }
$roots = New-Object System.Collections.Generic.List[string]
$roots.Add("docs")
if ($SgdbRoot -and (Test-Path -LiteralPath $SgdbRoot)) {
    $sgdbDocs = Join-Path $SgdbRoot "docs"
    if (Test-Path -LiteralPath $sgdbDocs) { $roots.Add($sgdbDocs) }
    $roots.Add($SgdbRoot)
}
foreach ($root in $roots) {
    Get-ChildItem $root -Filter '*.md' -ErrorAction SilentlyContinue | ForEach-Object {
        $txt = (Get-Content $_.FullName -Encoding UTF8 -Raw)
        $txt = $txt -replace '```[\s\S]*?```', ' '
        $txt = $txt -replace '\|[^\n]*\|', ' '
        $txt = $txt -replace '[#*>\[\]`]', ' '
        $paras = $txt -split '\n' | Where-Object { $_.Trim().Length -ge 40 }
        foreach ($p in $paras) {
            $p.Trim() -split '(?<=[.!?])\s+' | ForEach-Object {
                $s = $_.Trim()
                if ($s.Length -ge 25 -and $s.Length -le 400 -and ($s -split ' ').Count -ge 5) {
                    $out.Add($s)
                }
            }
        }
    }
}

$uniq = $out | Select-Object -Unique
$uniq | Set-Content data\vega_attach_corpus_prose.txt -Encoding UTF8
Write-Output "prose_corpus=$($uniq.Count) linhas"
