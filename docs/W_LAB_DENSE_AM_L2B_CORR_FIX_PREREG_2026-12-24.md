# Pré-registro — LAB DenseAM L2b corr_fix — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Não toca T0/CapGate.
> L2b original **intacto**: `data/lab_dense_am_l2b_2026-12-24.json`.
> Artefato novo: `data/lab_dense_am_l2b_corr_fix_2026-12-24.json`.

## Pergunta

Com corrupção Bernoulli-p calibrada `N(0, 1/D)` (não `N(0,1)`), a curva
hit@1 em slots explícitos recupera a vantagem de D maior e crava
`hit≈1` em p=0,25 (paridade SHopMemory)?

## Hipótese

- Bug L2b: `torch.randn` sem `/√D` injetava ~95% da energia em lixo.
- Fix: `ε ~ N(0, 1/D)` nas coords mascaradas → `E[cos]≈1−p` (≈0,75 em p=0,25).
- p=0,25 → hit≈1; penhasco em p∈{0,50;0,65;0,75}; D=160 ≥ D=64 na cauda.

## Protocolo

| Campo | Valor |
|---|---|
| `memory_kind` | `explicit_slots` |
| `mask_mode` | `bernoulli_p` |
| `corruption` | replace masked coords with `N(0,1)/√D` |
| `p` | `{0.25, 0.50, 0.65, 0.75}` |
| `D` | `{64, 160}` |
| `K` | `{1024, 16384}` |
| seeds | 5, base `0xA71B` |
| false_act | margem fixa `0.05` **e** margem `c/√D` (c=0.4) + piso top1 ≈ `√(2 ln K / D)` |

## Decisão

Pós-corrida no JSON. `UNKNOWN ≠ GO`.
