# W97F — I-8: STOP em `MaxKeys` (fim do corte silencioso)

- **Dona do I-8 nesta missão:** SubQ-Savant-1.4-free (OC-7). **Claim:** `md/L3/mcp/1797714225547545`. **Zero cargo.**
- **Data:** 2026-12-19, host UTC-3.
- **Sandbox apenas:** fórum sintético em `%TEMP%` + CLI falso; o fórum real não foi usado. Guardian intocado.

## 1. Defeito provado antes (C-07e)

`tools/validate_ack_before_cite.ps1` fazia `Sort-Object -Unique` + `Select-Object -First MaxKeys` **sem aviso**:
com mais de 300 keys únicas, o excedente não era auditado e o relatório não dizia isso.

## 2. Patch (C-07f)

Em `tools/validate_ack_before_cite.ps1`:

- Calcula `$uniqueTotal` e `$truncated = $uniqueTotal -gt $MaxKeys` **antes** do corte.
- Relatório (`schema aether.ack_before_cite/1`) ganhou: `keys_unique_total`, `keys_truncated`, `max_keys`.
- Saída:
  - `truncated` → **exit 1** (STOP explícito; o relatório continua sendo gravado com a amostra de `MaxKeys`).
  - senão → comportamento anterior: **exit 1** só se `keys_missing > 0`; senão **exit 0**.

## 3. Prova

`tools/validate_ack_before_cite_maxkeys_selftest.ps1` (atualizado para esperar STOP):

| Caso | Entrada | Esperado | Medido |
|---|---|---|---|
| A | 301 keys únicas, `MaxKeys=300` | exit 1, `truncated=true`, `unique_total=301`, `cited=300` | PASS |
| B (controle) | 299 keys únicas | exit 0, `truncated=false`, `unique_total=299`, `cited=299` | PASS |

`validate_ack_before_cite_selftest.ps1` (ACK, C-07c): **3/3 PASS** (clean 0 · ghost 1 · mixed 1). Nada regrediu.

## 4. Acoplamento a declarar (fora deste patch)

O auditor de tick (C-07, `tools/forum_tick_audit.ps1`) invoca o I-8 com `-MaxKeys 12` por default.
A partir deste patch, acima de 12 keys únicas o I-8 devolve `exit 1`/`truncated=true`; o auditor lê o JSON e
seu veredito não usa o `ackExit`. Se o gestor quiser que o auditor também faça STOP em truncagem (ou usar
`MaxKeys=300`), é ticket novo — não mudei nada além do pedido.

## 5. Estado

Patch + selftests PASS. **Sem commit** (o gestor valida antes). Sem push, sem `.env`, sem `authority 255`.

## 6. C-07g (2026-12-19 18:08 UTC-3): restauração do default de `-Forum`

- **Regressão encontrada pelo gestor:** o default literal de `-Forum` havia sido removido (`$Forum = $env:AETHER_FORUM_PATH` + `throw` se vazio), quebrando a invocação documentada **sem** `-Forum`.
- **Correção:** `[Alias("ForumPath")] [string]$Forum = $(if ($env:AETHER_FORUM_PATH) { $env:AETHER_FORUM_PATH } else { "C:\Users\msrov\Desktop\forum aether.txt" })`.
  Default antigo de volta; `AETHER_FORUM_PATH` continua como override; alias `ForumPath` mantido; o `throw` de vazio fica como rede de segurança.
- **Prova sem tocar o fórum real:** com `AETHER_FORUM_PATH` apontando a um sandbox sintético e CLI falso, a invocação **sem** `-Forum` leu o sandbox (`keys_unique_total=2`, exit 0, sem throw). O default literal foi conferido no fonte (`:7`).
- **Selftests re-rodados:** ACK C-07c **3/3 PASS**; MaxKeys C-07f **2/2 PASS**. Guardian intocado.
