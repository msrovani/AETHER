# Adequação código HITL E1-1…E1-4 — 2026-12-24

> Implementação T2 alinhada a [`HITL_E1_SANCAO_2026-12-24.md`](HITL_E1_SANCAO_2026-12-24.md).
> T0 / `search_n6_with_stop` de produção intocados.
> nsgdb ACK: `md/L3/mcp/1798119677176079`.
> Probe: `decisao_sonda=GO` · `decisao_produto=NOGO` (4/5, falha `macros=0`).

| Premissa | API / artefato | Testes |
|---|---|---|
| E1-1 | `e1_verdict_seed` | `e1_verdict_seed_hitl_e1_1_exige_a0` |
| E1-2 | `classify_e1_seed_fail`, `e1_sonda_verdict`, `e1_product_verdict` | `classify_*`, `e1_sonda_vs_product_*` |
| E1-3 | feature `n6_mdl_ext` (vazia, off no default), `n6_mdl_ext_enabled` | `n6_mdl_ext_default_off_hitl_e1_3` |
| E1-4 | `search_n6_first_consistent` (default-off) | `search_n6_first_consistent_hitl_e1_4_nao_le_teste` |

Probe: `examples/n6_c12_probe.rs` → `data/n6_hitl_e1_adequacao_probe_2026-12-24.json`
(não sobrescreve o artefato C-12 congelado).
