# Pré-registro — Cascata A borda E2E — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Não reabre GO_E1 / C-14..C-18.

## Hipótese

Compor OOB-04 (`parse_chain_spec`) + OOB-05 (`verify_proposal`) + conf real
(`n6_ranked_output_groups`) + dual-τ + margem (set→Propose) entrega borda
ponta-a-ponta sem falso-ato em OOD.

## Princípio web (quarentena)

- Dual-threshold CP / CAP 3-regime **sem RL** → Act / Propose / Abstain
- Compositional conformal + VeriGuard propose→verify → `margin < 0,80` = Propose

## Critérios sonda (5 seeds `0x4E36_0A01..05`)

| Fatia | GO |
|---|---|
| 20 specs in-grammar | parse 100%; ≥1 Act; fa=0 |
| 10 OOD | 100% Abstain (zero Act) |
| proposals | reject noop/contradict = 100% |
| calibração | ECE só nas Act ≤0,10; Propose ≠ Act |
| autoridade | `donor_auth≤96`, `verify_auth≤120` |

**Stop:** Act em OOD, fa>0, ou Propose promovido a Act → SONDA_NOGO.

## Artefato

- `data/cascade_a_borda_2026-12-24.json`
- probe: `examples/cascade_a_borda_probe.rs`
