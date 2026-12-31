# Shorthand do operador (dono)

Registro 2026-12-30. Pedidos compactos no chat mapeiam para rituais git/ops.

| Macro | Expansão |
|---|---|
| `a/mm/d/v/c/p` | **a**dd → **m**ensagem → **d**iff → **v**erify → **c**ommit → **p**ush |

## Notas

- Commit/push só com pedido explícito do dono (esta macro conta como pedido).
- Não alterar `git config`; identidade via env do último commit se necessário.
- Não incluir segredos / `.env` / AUDIT não pedidos no stage.
- Verify típico desta linha Symthaea-adapt: `scripts/evidence_table_check.ps1` (soft) e/ou `scripts/symthaea_adapt_smoke.ps1`.

Ver também: [`ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md`](ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md), [`EVIDENCE_TABLE.md`](EVIDENCE_TABLE.md), [`AGENTS.md`](../AGENTS.md).
