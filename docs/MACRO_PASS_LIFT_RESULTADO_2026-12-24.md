# Resultado — Macro Pass↑ (v1→v3) — 2026-12-24

> `promotes_gate: false`. `promotes_e1_product: false`.

## Tabela

| Versão | Decisão | Pass Antes→Depois | hard | Nota |
|---|---|---|---|---|
| v1 suffix=1 cold=2 | **SONDA_NOGO** | 72→72 | 0/5 | lote não duro |
| v2 suffix=2 cold=2 | **SONDA_NOGO** | 66→66 | 0/5 | equivalentes curtos |
| **v3 suffix=1 cold=1** | **SONDA_GO** | **26→68** | **5/5** | Pass↑ real, fa=0 |

## Artefatos

- `data/macro_pass_lift_2026-12-24.json`
- `data/macro_pass_lift_v2_2026-12-24.json`
- `data/macro_pass_lift_v3_2026-12-24.json`

## Leitura

Avanço finalístico de **cobertura**: macros reabrem alcance quando a fria está
capada (depth=1). Compressão sozinha (cascata anterior) não bastava; o gap de
depth era a alavanca.
