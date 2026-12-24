# Pré-registro — Macro×VF Pass↑ (depth-gap) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. `promotes_e1_product: false`.
> Sem conf. Sem hunting E1. Critério **Pass↑**, não só compressão.

## Hipótese

Com eval `motif+suffix` (len=3) e busca fria **depth=2**, Pass_before fica
baixo (motivo de 2 ops não cabe como 2 átomos + suffix). Depois: macros MDL
como átomos (ou verify-first) em depth=2 → **pass_after > pass_before**, fa=0.

## Protocolo

- Seeds `0x4E36_1401..05`; N0=10 motif puro; n_eval=16; suffix_len=1.
- Antes: `n6_space(prim, 2)` fria no iso.
- Depois: verify-first macros; senão `n6_space(macro_atoms∪prim, 2)`.

## GO

≥3/5 seeds com:
1. macros > 0
2. false_act == 0
3. **pass_after > pass_before**
4. pass_before / eval_pairs ≤ 0,70 (lote realmente duro)

**Stop:** afrouxar para só compressão; GO_E1; conf.

## Artefato

- `data/macro_pass_lift_2026-12-24.json`
- `examples/macro_pass_lift_probe.rs`
