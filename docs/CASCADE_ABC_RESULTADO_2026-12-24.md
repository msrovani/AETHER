# Resultado — Cascateamento A→B→C + web — 2026-12-24

> Sondas apenas. `promotes_gate: false`. Corte E1 intacto. Sem commit/push neste doc.

## Tabela

| Cascata | Decisão | Números | Artefato | Key nsgdb |
|---|---|---|---|---|
| **A** borda E2E | **SONDA_GO** | seeds 5/5; act=100; propose=0; fa=0; ood_act=0; ECE_act=0; reject 100% | [`data/cascade_a_borda_2026-12-24.json`](../data/cascade_a_borda_2026-12-24.json) | `md/L3/mcp/1798122827458087` |
| **B** extract+MDL+conf | **SONDA_GO** | b1 macros 5/5; b2 macros 0/5 → braço UNKNOWN; fa=0; ECE=0; `promotes_e1_product=false` | [`data/cascade_b_extract_conf_2026-12-24.json`](../data/cascade_b_extract_conf_2026-12-24.json) | `md/L3/mcp/1798122838739088` |
| **C** E-SINDy×Fast-J | **SONDA_NOGO** | lei bootstrap median_ok 0/5 (máscara 5/5); baseline OOB-06 5/5 (só diagnóstico); Fast-J 5/5; `claims_fastj_improves_sindy=false` | [`data/cascade_c_glaw_fastj_2026-12-24.json`](../data/cascade_c_glaw_fastj_2026-12-24.json) | `md/L3/mcp/1798122911634089` |

## O que destravou

- **A:** pipeline borda parse→verify→conf→Act/Propose/Abstain com OOD fail-closed (utilidade de borda, não E1).
- **B:** gate N0=10 produz macros>0 com fa=0 **sem** reivindicar GO_E1; filtro Stitch-lite (B2) zerou macros neste corpus → UNKNOWN honesto no braço.

## O que **não** destravou

- **C composição E-SINDy bootstrap:** resampling do treino destrói held-out (mediana ≫ 0,04) apesar de máscara estável e baseline OOB-06 intacto — princípio web transferido, planta atual não passa.
- **E2+conf / anti-macro (D/E):** fora da campanha (kill).
- **Hunting E1 / C-14..C-18:** continua suspenso.
- **B2 MDL estrito:** não gerou macros (usos≥2 ∧ benefício>custo) neste lote short-chain — não forçado a GO.

## Pré-regs

- [`docs/W31_CASCADE_A_BORDA_PREREG_2026-12-24.md`](W31_CASCADE_A_BORDA_PREREG_2026-12-24.md)
- [`docs/W31_CASCADE_B_EXTRACT_PREREG_2026-12-24.md`](W31_CASCADE_B_EXTRACT_PREREG_2026-12-24.md)
- [`docs/W31_CASCADE_C_GLAW_FASTJ_PREREG_2026-12-24.md`](W31_CASCADE_C_GLAW_FASTJ_PREREG_2026-12-24.md)

## Probes

- `examples/cascade_a_borda_probe.rs`
- `examples/cascade_b_extract_conf_probe.rs`
- `examples/cascade_c_glaw_fastj_probe.rs` (`--features agent`)
