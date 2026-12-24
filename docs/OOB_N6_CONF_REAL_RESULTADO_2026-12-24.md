# Resultado — confiança N6 real — 2026-12-24

> Pré-reg: `docs/W31_OOB_N6_CONF_REAL_PREREG_2026-12-24.md`
> Score: `n6_ranked_output_groups` (massa por grupo de saída / Σ).
> `promotes_gate: false`. Corte E1 intacto.
> nsgdb: `md/L3/mcp/1798122384374086`.

## Antes → Depois

| Métrica | Antes (cosmético) | Depois (grupos) |
|---|---|---|
| Score | `winner_confidence` | `n6_ranked_output_groups` |
| E3 ECE | ~0,999 | **0,000** (5/5) |
| E3 fa | 0 | 0 |
| E3 veredito | SONDA_NOGO | **SONDA_GO** |
| Dual-τ | SONDA_NOGO | **SONDA_GO** 5/5 |
| Posterior | cov=0 NOGO | **cov=1,0 GO** fa=0 |

## Artefatos

- `data/oob03_e3_conf_real_2026-12-24.json`
- `data/oob10_dual_tau_conf_real_2026-12-24.json`
- `data/oob13_posterior_conf_real_2026-12-24.json`

## Código

- `src/quasi_qi/n6_oob.rs` — `n6_ranked_output_groups`, `E3Row`/`acted_at`, `e3_seed_verdict`
- `examples/oob_n6_conf_real_probe.rs`

## Honestidade

Nesta suíte lab (50% F-UNSAT / 50% cadeia curta), o top grupo solúvel tende a `conf=1` e insolúveis a `conf=0` → τ quantil pode ficar em **0** com ECE 0. Isso **valida o score** (discrimina) vs cosmético ECE~1; **não** promove gate E3 de produto (lote 200, profundidade real). Próximo stress: mais tarefas ambíguas multi-grupo.

Sem commit/push/.env/255 sem pedido.
