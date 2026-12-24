# Contrato Propose — aether-lab

> Congelado L1. Autoridade ≤ 120. Zero Effect. Não promove gates.

## Envelope obrigatório (JSON)

| Campo | Tipo | Regra |
|---|---|---|
| `ok` | bool | resultado operacional |
| `action` | string | **sempre** `"propose"` |
| `authority` | u8 | **≤ 120** (cap duro) |
| `effect` | null | **sempre** `null` |
| `effect_allowed` | bool | **sempre** `false` |
| `lab` | string | `"aether-lab"` |
| `stack` | string | ex. `"pytorch-sidecar"` |
| `promotes_gate` | bool | **sempre** `false` |
| `metrics` | object | livre (números da sonda) |
| `ts_utc` | string | ISO-8601 |

## Cinto (fail-closed)

Pedidos que tentem `action=act`, `authority>120`, `effect != null` ou
`effect_allowed=true` são **recusados** (`ok=false`) e a saída ainda assim
sai no envelope Propose (nunca Act).

Implementação: `lab/contracts/envelope.py` + smoke `lab/sidecar/cinto_smoke.py`.

## Pré-registro (Anexo D)

Toda sonda `LAB_*` grava **antes** da corrida: `pergunta`, `hipotese`,
`medida`, `artefato`, `host`, `seed`, `versao`, `decisao` (`GO|NOGO|UNKNOWN`),
`justificativa`, `autoridade` (≤120). `UNKNOWN ≠ GO`.
