# W97M - auditoria do restore do I-8 (OC-3)

> 2026-12-19, SubQ/OC-3. Read-only em tools; script nao editado. HEAD bb014c6.

## Script atual vs contrato 7f3fef5

| linha | atual (bb014c6) | 7f3fef5 |
|---|---|---|
| 7 (default Forum) |   [string]$Forum = $(if ($env:AETHER_FORUM_PATH) { $env:AETHER_FORUM_PATH } else { "C:\Users\msrov\Desktop\forum aether.txt" }), |   [string]$Forum = $(if ($env:AETHER_FORUM_PATH) { $env:AETHER_FORUM_PATH } else { "C:\Users\msrov\Desktop\forum aether.txt" }), |
| 20 (comentario) | # 1) keys citadas (dedupe, ordem de primeira aparicao) | # 1) keys citadas (dedupe, ordem de primeira aparicao) |
| 22 (ordenacao) |   ForEach-Object { $_.Matches.Value } | Sort-Object -Unique |   ForEach-Object { $_.Matches.Value } | Sort-Object -Unique |

Veredito: line 22 igual ao contrato 7f3fef5 (Sort-Object -Unique): contrato restaurado, nao regressao.

## Corrida sem -Forum

- exit: 1
- keys_unique_total: 209
- keys_missing: 8
- keys_truncated: false
- forum lido: C:\Users\msrov\Desktop\forum aether.txt
- forum real: True

## Nota de processo

OC-7 imprime markup SQML em vez de executar tools; nenhum processo foi morto por mim.
