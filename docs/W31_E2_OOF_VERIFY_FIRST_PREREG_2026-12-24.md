# Pré-registro — E2 OOF verify-first — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. **Não** remixa conf (kill Cascata D).
> Não reabre hunting E1.

## Hipótese

OOB-03 E2 NOGO (`mediana_ratio≈0,98`) veio do custo de busca: `search_n6_with_stop`
varre o espaço inteiro mesmo com programa transferido no prefixo. Com
**verify-first** (custo=1 se o programa fonte valida treino+val na tarefa iso),
a mediana do ratio cold/transfer ≥ 1,30 com fa=0. Controlo: transferência para
família OOF distinta (`E2_OOF_LIB`) não deve gerar falso-ato.

## Critérios (5 seeds `0x4E36_0F01..05`)

| Critério | GO |
|---|---|
| mediana(ratio) | ≥ 1,30 |
| false_act | 0 |
| yoked_bad / transfer OOF indevida | 0 |
| conf / dual-τ | **não usados** |

## Artefato

- `data/e2_oof_verify_first_2026-12-24.json`
- probe: `examples/e2_oof_verify_first_probe.rs`
