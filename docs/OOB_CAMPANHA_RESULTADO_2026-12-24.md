# Resultado campanha OOB — 2026-12-24

> Sondas apenas (`promotes_gate: false`). Corte E1 intacto. Autoridade ≤ 120.
> Pré-reg: `docs/W31_OOB_CAMPANHA_PREREG_2026-12-24.md`.
> nsgdb: prereg `md/L3/mcp/1798121428332085` · resultado `md/L3/mcp/1798121424103084`.

## Tabela

| ID | Veredito | Artefato | Nota |
|---|---|---|---|
| OOB-03 E2 | SONDA_NOGO | `data/oob03_e2_2026-12-24.json` | transferência iso não bateu mediana ≥1,30 |
| OOB-03 E3 | SONDA_NOGO | `data/oob03_e3_2026-12-24.json` | ECE~1 (confiança mal calibrada no espaço N6 curto) |
| OOB-02 | SONDA_NOGO | `data/oob02_antimacro_2026-12-24.json` | poda anti-macro sem redução ≥20% |
| OOB-01 | SONDA_NOGO | `data/oob01_cert_2026-12-24.json` | testemunho sem ratio ≥1,30 estável |
| OOB-05 | SONDA_GO | `data/oob05_hybrid_2026-12-24.json` | propose@96 scriptado + verify |
| OOB-04 | SONDA_GO | `data/oob04_formalizer_2026-12-24.json` | `chain:Op` tipado; OOD abstém |
| OOB-07 | SONDA_GO | `data/oob07_fastj_2026-12-24.json` | Fast-J registry ganho ≠ identidade 5/5 |
| OOB-06 | SONDA_GO | `data/oob06_glaw_2026-12-24.json` | G-LAW held-out &lt;0,04 em 5/5 |
| OOB-08 | SONDA_GO | `data/oob08_alexnot_2026-12-24.json` | piso simbólico fa=0 |
| OOB-14 | SONDA_GO | `data/oob14_extract_gate_2026-12-24.json` | gate N0=10 produz macros |
| OOB-10 | SONDA_NOGO | `data/oob10_dual_tau_2026-12-24.json` | dual-τ herda ECE ruim do E3 |
| OOB-09 | SONDA_GO | `data/oob09_mdl_decomp_2026-12-24.json` | proxy partes/mono ≤0,70 |
| OOB-13 | SONDA_NOGO | `data/oob13_posterior_2026-12-24.json` | cobertura/ fa não fecharam |
| OOB-12 | SONDA_GO | `data/oob12_proof_log_2026-12-24.json` | replay 5/5 |
| OOB-11 | SONDA_NOGO | `data/oob11_joint_abs_2026-12-24.json` | blob≥2 só 1/5 seeds |

## Contagem

- **SONDA_GO:** 8 (04,05,06,07,08,09,12,14)
- **SONDA_NOGO:** 7 (01,02,03e2,03e3,10,11,13)
- **UNKNOWN:** 0 nesta corrida

## Código

- Lab: `src/quasi_qi/n6_oob.rs`
- Runner N6: `examples/oob_campaign_probe.rs`
- G-LAW / Fast-J: `examples/oob06_glaw_probe.rs`, `examples/oob07_fastj_probe.rs`

## Próximo

Não reabrir hunting GO_E1. Priorizar calibração de confiança N6 (E3/OOB-10/13) ou formalizer+híbrido na borda. Sem commit/push/.env/255 sem pedido.
