# I-8 · Comentario alinhado ao `Sort-Object -Unique`

> 2026-12-20 · Cursor. Ticket residual C-07m / W97L. Codigo **inalterado**.

## Antes

`tools/validate_ack_before_cite.ps1:20` dizia "ordem de primeira aparicao".
`:22` sempre foi `Sort-Object -Unique` (lexicografico), igual a `7f3fef5`.

## Depois

`:20-21` descrevem o contrato real: dedupe lexicografico; mudar a ordem altera
o recorte `MaxKeys`. `:22` intacto.

## Corrida 00:12 (sem `-Forum`)

- forum real `<FORUM_TXT>` (`$env:AETHER_FORUM_PATH`)
- `keys_unique_total=228` · `keys_missing=8` · `keys_truncated=false`
- exit 1 pelas 8 keys fantasma historicas, nao por falha do script

Nao reordenei as keys. First-appearance exigiria ticket proprio e novo pre-registro
porque muda quais keys entram quando `MaxKeys` corta.
