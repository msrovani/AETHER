# Pré-registro — G-LAW EnbPI-lite (janela deslizante) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. **Novo** critério — não reescreve o
> split-CP NOGO (`glaw_residual_cp`).

## Hipótese

O split-CP estático falhou por não-trocabilidade temporal (cal cedo vs test
tarde). Quantil **adaptativo** sobre os últimos `W` resíduos (EnbPI/SPCI-lite,
fit único em treino contíguo, **sem** bootstrap de linhas) recupera cobertura
≥ `1−α` mantendo `held_out` médio &lt; 0,04.

## Princípio web (quarentena)

- EnbPI / residual conformal em série temporal ([arxiv 2507.11739](https://arxiv.org/abs/2507.11739)) —
  só janela deslizante de scores; sem ensemble bootstrap no caminho GO.

## Protocolo

- Série 100 pts; train contíguo `[0..40)`; resíduos em `[40..100)`.
- Fit **uma** vez em train (`fit_law_point_residuals`).
- Para cada índice `i ≥ W` na faixa de resíduos: `q = Quantile(resid[i−W..i), 1−α)`;
  cobre se `resid[i] ≤ q`.
- `W=20`, `α=0,10`.

## Critérios sonda (5 seeds `0x4E36_0E01..05`)

GO se ≥3/5 seeds com:
1. lei não-vazia e média dos resíduos de eval &lt; 0,04
2. cobertura adaptativa ≥ 0,90

**Stop:** afrouxar pós-fato; bootstrap de linhas no GO; claim Fast-J→SINDy; reescrever artefato split-CP.

## Artefato

- `data/glaw_enbpi_lite_2026-12-24.json`
- probe: `examples/glaw_enbpi_lite_probe.rs` (`--features agent`)
