# Pré-registro — E2 laço len=4 Antes/Depois — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Sem conf. Sem hunting E1.
> Extensão do laço len=3 (`e2_loop_before_after`) sob carga mais dura.

## Hipótese

Com cadeias `len=4` / depth=4, verify-first ainda comprime candidatos (≥1,30×)
com `pass_after >= pass_before` e fa=0 — ou falha de forma honesta (SONDA_NOGO).

## Protocolo

- 5 seeds `0x4E36_1101..05`; 12 tarefas/seed (espaço depth-4 maior); `OOB_LIB`.
- Antes = busca fria iso; Depois = verify-first (mesmo `run_e2_loop_before_after`).
- Sem conf / dual-τ.

## GO sonda

≥3/5 seeds com fa=0 ∧ pass_after≥pass_before ∧ (evals×1,30 ≤ antes **ou** pass_after>pass_before).

**Stop:** afrouxar; declarar GO_E1; misturar conf.

## Artefato

- `data/e2_loop_len4_2026-12-24.json`
- probe: `examples/e2_loop_len4_probe.rs`
