# Pré-registro — Macro Pass↑ v2 (len=4 / depth-gap) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Não reescreve v1 NOGO.
> v1 (`suffix=1`) teve pass_frac_before≈0,90 — lote não duro.

## Hipótese

Eval `motif+suffix_len=2` (cadeia 4) com fria depth=2 deixa Pass_before baixo;
macros como átomos em depth=2 → pass_after > pass_before, fa=0.

## GO (≥3/5)

macros>0 ∧ fa=0 ∧ pass_after>pass_before ∧ pass_frac_before≤0,70

## Artefato

- `data/macro_pass_lift_v2_2026-12-24.json`
- probe: `examples/macro_pass_lift_v2_probe.rs`
