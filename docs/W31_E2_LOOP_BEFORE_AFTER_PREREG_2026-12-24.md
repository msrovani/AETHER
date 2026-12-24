# Pré-registro — E2 laço Antes/Depois (verify-first) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Sem conf. Sem hunting E1.

## Hipótese

Com cadeias OOF mais duras (`len=3`, depth=3), o prior verify-first no iso
aumenta Pass@1 ou reduz candidatos vs busca fria, com fa=0.

## Protocolo

- 5 seeds `0x4E36_1001..05`; 20 tarefas/seed; `OOB_LIB`; iso cores shift=3.
- **Antes:** `search_n6_with_stop` fria no iso.
- **Depois:** se prog fonte valida treino+val → 1 eval; senão busca com prior.
- Sem dual-τ / conf / remix Cascata D.

## GO sonda

≥3/5 seeds com:
1. `false_act == 0`
2. `pass_after >= pass_before`
3. `evals_after * 1.30 <= evals_before` (compressão ≥1,30×) **ou** `pass_after > pass_before`

**Stop:** afrouxar piso; usar conf; declarar GO_E1.

## Artefato

- `data/e2_loop_before_after_2026-12-24.json`
- probe: `examples/e2_loop_before_after_probe.rs`
