# Pré-registro — Cascata C E-SINDy-lite × Fast-J — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Sem claim causal Fast-J→SINDy.

## Hipótese

Compor OOB-06 (`fit_law`) e OOB-07 (`fast_j_gain_into`) no **mesmo** artefato
com eixos **separados**: lei estável sob bootstrap + Fast-J muda residual de fase.
Não fingir que Fast-J altera SINDy sem acoplamento.

## Princípio web (quarentena)

- E-SINDy + conformal residual; ensemble bootstrap de forma

## Eixos

1. **Lei:** 5 bootstraps; held-out err mediana <0,04 **e** máscara de termos
   (`structure_digest`) idêntica em ≥4/5 boots.
2. **Fast-J:** residual de fase muda vs identidade em ≥3/5 seeds.
3. **Composição:** `cascade_c_go ⇔ eixo_lei_ok ∧ eixo_fastj_ok`;
   `claims_fastj_improves_sindy: false`.

**Stop:** texto alegando causalidade Fast-J→SINDy → SONDA_NOGO.

## Artefato

- `data/cascade_c_glaw_fastj_2026-12-24.json`
- probe: `examples/cascade_c_glaw_fastj_probe.rs` (`--features agent`)
