# Pré-registro — Cascata Macro×Borda×VF — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. `promotes_e1_product: false`.
> Compõe GOs: Cascata A (parse/verify), macro_vf (extract MDL), E2 verify-first.
> Sem conf. Sem hunting E1.

## Hipótese

Laço único: (1) biblioteca motif → macros MDL; (2) spec `chain:…` parse+verify;
(3) eval iso Antes fria vs Depois prior macro/prog verify-first — macros>0,
fa=0, compressão ≥1,30× (ou Pass↑).

## Seeds

`0x4E36_1301..05` · N0=10 · n_eval=12 · suffix_len=1

## GO

≥3/5: macros>0 ∧ parse_ok=n_eval ∧ fa=0 ∧ pass_after≥pass_before ∧
(evals×1,30≤antes ∨ pass_after>pass_before)

**Stop:** GO_E1; conf remix; Act em OOD.

## Artefato

- `data/cascade_macro_borda_2026-12-24.json`
- `examples/cascade_macro_borda_probe.rs`
