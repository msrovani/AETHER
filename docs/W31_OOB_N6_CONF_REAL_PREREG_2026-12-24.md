# Pré-registro — confiança N6 real (grupos de saída) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Não reabre GO_E1 / C-14..C-18.

## Hipótese

O ECE≈1 da OOB-03 E3 vinha do score cosmético `winner_confidence`
(massa do programa vs residual uniforme). Substituir por
`n6_ranked_output_groups` (massa por **grupo de saída** / Σ, espelho N5
`ranked_groups`) discrimina e permite τ calibrado em C.

## Critérios sonda

| Fatia | GO |
|---|---|
| E3 conf real | ECE_T≤0,10 ∧ fa_T=0 ∧ cov_T>0; τ só em C (quantil, fa_C=0 ∧ cov_C≥0,50) |
| Dual-τ | idem sob `q_act`; Propose = faixa `[q_prop,q_act)` |
| Posterior | fa=0 ∧ cobertura Act≥0,30 (conf≥0,5 ∧ ood&lt;0,5) |

## Artefatos

- `data/oob03_e3_conf_real_2026-12-24.json`
- `data/oob10_dual_tau_conf_real_2026-12-24.json`
- `data/oob13_posterior_conf_real_2026-12-24.json`
