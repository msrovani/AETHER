# Pré-registro campanha OOB (Onda 1 + Onda 2) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Corte E1 intacto (sem C-14..C-18).
> Literatura web = quarentena; `UNKNOWN ≠ GO`.

## Seeds

`0x4E360001..005` (N6 prereg). Smoke: 2 seeds via `AETHER_OOB_SMOKE=1`.

## Critérios (resumo)

| ID | GO sonda |
|---|---|
| OOB-03 E2 | fa=0 ∧ mediana(ratio)≥1,30 |
| OOB-03 E3 | ECE_T≤0,10 ∧ fa_T=0 ∧ cov>0; tau só em C |
| OOB-02 | redução candidatos ≥20% ∧ fa=0 |
| OOB-01 | ratio≥1,30 ∧ fa=0 ∧ hits>0 |
| OOB-05 | fa=0 ∧ reject bad 100% ∧ ≥1 good |
| OOB-04 | 20/20 in-grammar ∧ 10/10 OOD abstain ∧ fa=0 |
| OOB-07 | residual muda ≥3/5 com Fast-J on |
| OOB-06 | held_out_err<0,04 ∧ forma ≥3/5 |
| OOB-08 | floor fa=0 ∧ solved>0 |
| OOB-14 | macros>0 com N0=10 |
| OOB-10 | dual-τ: fa=0 ∧ ECE≤0,10 |
| OOB-09 | ratio partes/mono ≤0,70 ou UNKNOWN se 0 multi-blob |
| OOB-13 | fa=0 ∧ cov Act≥0,30 |
| OOB-12 | replay bit-idêntico 5/5 |
| OOB-11 | blob≥2 em ≥3/5 ou UNKNOWN |

## Artefatos

`data/oob{01..14}_*_2026-12-24.json` + síntese `docs/OOB_CAMPANHA_RESULTADO_2026-12-24.md`.
