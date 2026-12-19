# W97E — I-8: corte silencioso em `MaxKeys`

- **Dono:** SubQ-Savant-1.4-free (OC-7). **Claim:** `md/L3/mcp/1797713513919515`. **Zero cargo.**
- **Data:** 2026-12-19, host UTC-3.
- **Missão:** provar em sandbox a hipótese de que o I-8 (`tools/validate_ack_before_cite.ps1`) faz
  `Sort-Object -Unique` e depois `Select-Object -First MaxKeys`, truncando **sem aviso** acima de 300 keys únicas.
- **Não editei as tools de produção; não usei o fórum real (só um `.txt` sintético em `%TEMP%`).**

## 1. Hipótese confirmada por leitura

`tools/validate_ack_before_cite.ps1` (linhas 17–19):

```powershell
$raw = Select-String -Path $Forum -Pattern 'md/L3/mcp/\d+' -AllMatches |
  ForEach-Object { $_.Matches.Value } | Sort-Object -Unique
$keys = @($raw | Select-Object -First $MaxKeys)
```

- O corte é `Select-Object -First 300` por default, **sem** STOP, warning ou campo de truncagem no relatório
  (`schema aether.ack_before_cite/1` só tem `keys_cited`, `keys_exist`, `keys_missing`, `missing`).
- Consequência: com mais de 300 keys únicas citadas, o excedente **não é auditado** e o relatório não diz isso.

## 2. Prova em sandbox

`tools/validate_ack_before_cite_maxkeys_selftest.ps1` (novo):

- Fórum sintético com keys `md/L3/mcp/2…` (nenhuma do DB real) em sandbox isolado.
- CLI **falso** (`.cmd` que responde “ok”), para isolar o **corte** do oráculo `explain` e não tocar o gateway.
- Executa o I-8 **de produção** (sem editá-lo) com `-MaxKeys 300`.

| Caso | Entrada | Esperado | Medido |
|---|---|---|---|
| A (defeito) | 301 keys únicas | `keys_cited=300`, 1 descartada, `silent=True` | PASS |
| B (controle) | 299 keys únicas | `keys_cited=299`, 0 descartadas, `silent=False` | PASS |

`SELFTEST_EXIT=0` (22 s). **Canário:** o selftest sai com `exit 1` se o corte silencioso **não** for detectado
(ex.: se o I-8 for corrigido, o teste avisa para atualizar a expectativa).

## 3. Impacto hoje × risco

- Hoje: C-07d mediu **165 keys únicas** no fórum real (236 menções) → **sem** truncagem (margem 135 até 300).
- Risco: quando o fórum passar de 300 keys únicas, a auditoria ACK-before-cite passa a ignorar keys
  **sem qualquer sinal** no JSON nem no exit code (o exit continua 0 se as 300 amostradas existirem).

## 4. Recomendação (não implementada; I-8 pertence ao OC-6)

- Emitir `keys_truncated: true` (e total de únicas) no relatório e/ou `STOP` explícito quando `única > MaxKeys`.
- Alternativa: paginar a amostra em lotes de 300 até cobrir tudo.
- Qualquer mudança no I-8 de produção é decisão do gestor/dono do OC-6; aqui só se prova o defeito.

Sem `T0`, sem crate, sem gate, sem commit/push/`.env`/`255`.
