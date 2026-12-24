# aether-lab — esqueleto Propose-only (fork HITL pacote A)

> Stack: **pytorch-sidecar**. ADR:
> [`docs/ADR_AETHER_LAB_FORK_2026-12-24.md`](../docs/ADR_AETHER_LAB_FORK_2026-12-24.md).
> Autoridade ≤ 120. **Zero Effect.** Não toca `src/core/` / CapGate / T0.

## Fronteira

| Pode | Não pode |
|---|---|
| Treinar (AdamW), simular, emitir `propose` | `effect_allowed: true`, `Act`, mutar host |
| JSONL stdin/stdout | Escrever ledgers de produção / S0 |
| Gravar artefatos `data/lab_*` | Promover gates G1–G7 |

## Plano

[`docs/PLANO_AETHER_LAB_FORK_2026-12-24.md`](../docs/PLANO_AETHER_LAB_FORK_2026-12-24.md) — fases L0–L6.

## Smoke / fases

```bash
python lab/sidecar/cinto_smoke.py
python lab/sidecar/train_server.py --smoke --out data/lab_smoke_2026-12-24.json
python lab/sidecar/dense_am.py --out data/lab_dense_am_2026-12-24.json
python lab/sim/langevin_smoke.py --out data/lab_gibbs_2026-12-24.json
python lab/sandbox/curriculum.py --out data/lab_sandbox_2026-12-24.json
python lab/bridge/ingest_propose.py --red-team --out data/lab_bridge_2026-12-24.json
```

Saída sempre inclui `"action":"propose"`, `"authority":120`, `"effect":null`.
