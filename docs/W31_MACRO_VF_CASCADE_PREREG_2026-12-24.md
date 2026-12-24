# Pré-registro — Cascata macro×verify-first (NOGO raiz macros=0) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. **Não** é C-14 / GO_E1 produto.
> Sem conf. E1 hunting continua cortado.

## Hipótese

Corpus com motif `[HFlip,Rot90]` repetido (≥ N0 provas) desbloqueia
`extract_macros` (MDL usos≥5 p/ len=2). Prior verify-first dessas macros no
iso (eval motif+suffix) comprime evals (≥1,30×) ou sobe Pass, com fa=0.

## Protocolo

- Seeds `0x4E36_1201..05`; N0=10; n_eval=12; suffix_len=1 (cadeia 3).
- Biblioteca: motif puro → proofs → `extract_macros`.
- Eval: Antes fria vs Depois verify-first (macro → prog → busca c/ prior).

## GO sonda

≥3/5 seeds com:
1. `macros > 0`
2. `false_act == 0`
3. `pass_after >= pass_before` **e** (`evals_after * 1.30 <= evals_before` **ou** `pass_after > pass_before`)

**Stop:** rotular GO_E1; afrouxar MDL; remix conf.

## Artefato

- `data/macro_vf_cascade_2026-12-24.json`
- probe: `examples/macro_vf_cascade_probe.rs`
