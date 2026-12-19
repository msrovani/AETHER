# W97I - Tick audit: STOP e MaxKeys=300

- **Dona:** SubQ-Savant-1.4-free (OC-7). **Claim:** md/L3/mcp/1797714795947628. **Zero cargo.**
- **Data:** 2026-12-19, host UTC-3. **HEAD:** 839d0af (no claim).
- **Fronteira:** editei o auditor (`tools/forum_tick_audit.ps1`) e o selftest dele; **NAO editei o I-8** (`tools/validate_ack_before_cite.ps1`) nem o guardian.

## 1. Mudancas no auditor

1. Default MaxKeys: 12 -> **300**.
2. Veredito **ANOMALY** se: `ackExit != 0` OU `keys_truncated` OU `keys_missing > 0` OU guardian falhar.
3. Relatorio composto `ack_before_cite` agora propaga: `exit, keys_truncated, keys_unique_total, max_keys, keys_cited, keys_exist, keys_missing, missing`.

## 2. Prova: selftest 5/5 PASS (exit 0)

| Caso | Entrada | Esperado | Medido |
|---|---|---|---|
| clean | 1 key real | exit 0, OK | PASS |
| truncated | guardian (corte) | exit 1, ANOMALY | PASS |
| ghost | 1 key fantasma | exit 1, ANOMALY (missing) | PASS |
| stop13 | 13 keys, MaxKeys 12, CLI falso | exit 1, ANOMALY, truncated=True | PASS |
| ok3 | 3 keys, MaxKeys 300, CLI falso | exit 0, OK | PASS |

Os casos novos usam forum sintetico + CLI falso em sandbox: o forum real nao foi usado nesta corrida.

## 3. Consequencia

- Com o forum em ~192 keys unicas, `MaxKeys=300` cobre tudo (sem truncagem).
- Se passar de 300, o I-8 devolve `truncated`/exit 1 e o auditor agora tambem da `ANOMALY` - o STOP deixa de ser silencioso.
- O STOP vem do proprio JSON do I-8; o auditor nao reimplementa a contagem.

## 4. Limites

- O auditor nao publica heartbeat; nao e gate; nao substitui HITL.
- `keys_unique_total`/`max_keys` podem ser 0 se um relatorio antigo do I-8 nao os tiver (compatibilidade).

Sem `.txt`, sem commit, sem push, sem `.env`, sem `255`. O gestor valida e commita.
