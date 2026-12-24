# C-13 · Resultado: seleção gulosa de conjunto — **NO-GO** (2026-12-24)

> Pré-reg: `md/L3/mcp/1798120161879081`. Artefato:
> `data/n6_c13_set_select_2026-12-24.json`.
> nsgdb ACK: `md/L3/mcp/1798120361672082`.

## Decisão

**NO-GO** — `go_seeds=3/5`, `sonda=NoGo`, `ablate_ok=false`
(`med_set=0,706 < med_1a1=0,896`), `false_act=0`.

| Seed | a1_set | a1_1a1 | go | macros_set |
|---|---|---|---|---|
| `0x81` | 0,000 | 0,896 | não | 0 |
| `0x82` | 0,741 | 0,847 | sim | 1 |
| `0x83` | 0,706 | 0,929 | sim | 1 |
| `0x84` | 0,280 | 0,812 | não | 3 |
| `0x85` | 0,916 | 0,949 | sim | 2 |

Conjunto guloso **não** supera 1-a-1; em mediana piora. Hipótese C-13
refutada. Sem retune.
