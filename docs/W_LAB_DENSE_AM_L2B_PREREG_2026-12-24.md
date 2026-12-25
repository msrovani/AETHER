# Pré-registro — LAB DenseAM L2b (explicit_slots) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Não toca T0/CapGate.
> Artefato L2 original **intacto**: `data/lab_dense_am_2026-12-24.json` (auditoria).
> Artefato novo: `data/lab_dense_am_l2b_2026-12-24.json`.

## Pergunta

Com ruído escalado `σ/√D` (e réplicas SHopMemory), DenseAM por **slots
explícitos** (`K×D` f32, argmax cosseno) recupera padrões isotrópicos
aleatórios com cobertura útil e `false_act=0` sob portão de margem?

## Hipótese

- Em `σ=0,35` (`E[cos]≈0,944`), `hit@1≈1` é esperado (validação de
  encanamento) — **não** é o penhasco.
- O penhasco aparece em `σ∈{1,0; 1,5; 2,0}` e/ou corrupção 25% / ±π/4.
- Cleanup softmax **não** entra neste pré-reg (`beta: "inf_argmax"`).
- Superposição/Hebbian = **L2c** (fora deste artefato).

## Protocolo congelado (antes da corrida)

| Campo | Valor |
|---|---|
| `memory_kind` | `"explicit_slots"` |
| `pattern_dist` | `"isotropic_random"` |
| `noise_models` | `sigma_over_sqrt_d` com `σ∈{0.35,1.0,1.5,2.0}`; `angular_pm_pi4`; `corruption_25pct` |
| `D` | `{64, 160}` |
| `K` | `{32, 1024, 16384}` |
| `dtype` | f32 |
| `beta` | `"inf_argmax"` |
| `seeds` | 5 (base `0xA71B` + `0..4`) |
| `median_cos_input` | limpo↔ruidoso **antes** da consulta |
| `median_cos_retrieved` | limpo↔vencedor **depois** da consulta |
| abstenção | `abstain ⇔ (top1−top2) < 0,05` |
| `false_act` | erros entre **não-abstidos** (pred≠true) |
| `coverage` | `1 − n_abstain/K` |
| GO sonda (por célula) | `median(hit@1)≥0,90` **e** `false_act==0` **e** `median(coverage)≥0,50` em σ=0,35; demais σ = curva (não GO forçado) |
| GO agregado L2b | encanamento OK em σ=0,35 / D∈{64,160} / K∈{32,1024} com critérios acima; curva de penhasco **reportada** (não escondida) |

## Medida

Por célula `(D,K,noise_model,σ?)`: mediana e pior hit@1, coverage, false_act,
median_cos_input, median_cos_retrieved, wall_ms_query_p50, bytes_bank,
across seeds.

## Decisão

A preencher pós-corrida: `GO | NOGO | UNKNOWN` no JSON raiz
(`decisao` + `justificativa`). `UNKNOWN ≠ GO`.

## Fora de escopo

- T0 / CapGate / `src/core/`
- L2c Hebbian / teto `0,4·D`
- Commit / push / `.env` / `authority 255`
