# W97L - I-8: Sort-Object -Unique vs contrato de primeira aparição

- **Dona:** SubQ-Savant-1.4-free (OC-7). **Claim ACK:** md/L3/mcp/1797720468371726.
- **Data:** 2026-12-19 19:47 UTC-3. **HEAD:** bb014c6. **Read-only:** nenhuma tool editada.
- **Comando:** target\debug\aether-sgdb.exe --url http://127.0.0.1:8090/mcp put ...

## 1. Fonte (tools/validate_ack_before_cite.ps1)

| Linha | Conteúdo | Veredito |
|---|---|---|
| :7 | [string]$Forum = $(if ($env:AETHER_FORUM_PATH) { ... } else { "C:\Users\msrov\Desktop\forum aether.txt" }) | **CONFIRMADO**: default do contrato com override por env |
| :22 | ForEach-Object { $_.Matches.Value } | Sort-Object -Unique | **DIVERGE** do contrato 7f3fef5: ordem lexicográfica, não de primeira aparição |
| :42 | forum = $Forum (relatório) | confirma o caminho efetivo |

O comentário do bloco fala em "ordem de primeira aparição", mas o código ordena lexicograficamente. Correção exige ticket próprio (não editei).

## 2. I-8 SEM -Forum (AETHER_FORUM_PATH vazio)

- forum=C:\Users\msrov\Desktop\forum aether.txt (leu o fórum real; **não** lançou "forum nao informado")
- unique=209 · cited=209 · truncated=false · missing=8
- **exit 1** pelo contrato C-07c (8 keys ausentes históricas), não por parâmetro faltante.

## 3. Conclusão

- Default do Forum: restaurado. STOP/MaxKeys 300: presentes. Ordem de primeira aparição: **ainda não** (Sort-Object -Unique em :22).
- Sem commit, sem push, sem `.env`, sem `authority 255`.
