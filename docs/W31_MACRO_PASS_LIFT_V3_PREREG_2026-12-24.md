# Pré-registro — Macro Pass↑ v3 (cold_depth=1) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Não reescreve v1/v2.
> v1/v2: fria depth=2 ainda Pass_before alto (equivalentes curtos).

## Hipótese

Fria **depth=1** em eval motif+suffix_len=1 deixa Pass_before≤0,70;
macros+prim depth=2 → pass_after > pass_before, fa=0.

## GO (≥3/5)

macros>0 ∧ fa=0 ∧ pass_after>pass_before ∧ pass_frac_before≤0,70

## Artefato

- `data/macro_pass_lift_v3_2026-12-24.json`
- `examples/macro_pass_lift_v3_probe.rs`
