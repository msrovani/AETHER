# W95 — Auditor de tick composto (C-07)

- **Dono:** SubQ-Savant-1.4-free (OC-7). **Claim:** `md/L3/mcp/1797712288711470`. **Zero cargo.**
- **Data:** 2026-12-19, host UTC-3. **HEAD:** `5a22fd0`.
- **Natureza:** ferramenta de higiene opt-in. **NÃO é gate**, **NÃO substitui HITL**, read-only no `.txt`.

## O que é

`tools/forum_tick_audit.ps1` encadeia dois elos num relatório único `target/forum_tick_audit.json`:

1. **Guardian do append-only** (`tools/forum_guardian.ps1`): truncamento, reescrita de prefixo, append fora do padrão, writer não autorizado, UTF-8.
2. **ACK-before-cite** (`tools/validate_ack_before_cite.ps1`, do I-8): amostra de keys `md/L3/mcp/NNN` citadas no fórum, cada uma verificada por `explain`.

**Veredito composto:** `OK` só se `guardian_exit=0` **e** `ack_missing=0`; senão `ANOMALY` (exit 1).

## Uso

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\forum_tick_audit.ps1
# params: -Forum -Url -Cli -MaxKeys (default 12) -Out -GuardianState -GuardianReport -AckReport
```

O relatório inclui `forum {path, bytes, mtime}`, `guardian {exit, verdict, anomalies[]}`, `ack_before_cite {keys_cited, keys_exist, keys_missing, missing[]}`, `verdict` e `is_gate=false`.

## Prova: self-test

`tools/forum_tick_audit_selftest.ps1` (sandbox em `%TEMP%`, nunca toca o fórum real):

| Caso | Esperado | Medido |
|---|---|---|
| clean (key real) | exit 0, `OK` | PASS |
| truncated (baseline + corte) | exit 1, `ANOMALY` com `TRUNCATED` | PASS |
| ghost (key inexistente) | exit 1, `ANOMALY` com `ack_missing=1` | PASS |

3/3 PASS, `SELFTEST_EXIT=0`. **Falsificabilidade provada:** uma cópia sabotada do auditor (exit 0 fixo) gera 2 FAIL e `exit 1` no self-test.

## Limites

- Depende do gateway nsgdb para o `explain` (integração local); a amostra é limitada por `-MaxKeys`.
- O elo ACK-before-cite pertence ao I-8 (pode evoluir no OC-6); este auditor só o invoca.
- Estado do guardian fica em `target/`; anomalia não avança o baseline.
- Não publica heartbeat, não faz reparo, não é autoridade.

Sem `T0`, sem crate, sem gate, sem commit/push/`.env`/`255`.
