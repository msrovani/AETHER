# C-13 · Pré-registro: seleção gulosa de conjunto (2026-12-24)

> Escrito **ANTES** da implementação e da corrida. `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Default-off. Spec §5.2 HITL-E1-1/2. Não afrouxa 0,50. Não promove N6 pleno.
> Última fatia de hunting E1 antes do corte formal do eixo (doc separado).
> nsgdb ACK: `md/L3/mcp/1798120161879081`.

## Pergunta

Seleção gulosa de até `B_max=4` macros (ganância por queda de mediana
`norm` no holdout, early-stop se ganho &lt; `ε=0,02`) supera a seleção 1-a-1
(C-12) e fecha `GO_sonda` (≥4/5) com ablação `comp_set > comp_1a1`?

## Mecanismo

1. Candidatas = `extract_macros` (MDL estrito).
2. Loop: adiciona a candidata que mais reduz `med(norm)` no holdout
   `[i−period, i)`; para se ganho &lt; ε ou `|lib|=B_max`.
3. Braços: A0; A1_set (guloso); A1_1a1 (ablación); A2 = macros set da seed
   vizinha (corpos intactos).
4. Métrica: C-12 (norm+bloco K=10).

## Seeds / currículo

`0x4E360081..85` · 50 tarefas · 4 motivos · train8/val3 · depth3 · period10.

## Critério

Por seed `GO_seed` = forma HITL-E1-1.
**GO_C13_sonda** = ≥4/5 `GO_seed` com A1_set **e** mediana(`comp` A1_set) >
mediana(`comp` A1_1a1) nas 5 seeds **e** false_act=0 **e** falhas
classificadas.
**Produto** = 5/5 (reportado, não é meta desta fatia).

Artefato: `data/n6_c13_set_select_2026-12-24.json`.
Smoke: `AETHER_N6_C13_SMOKE=1`.

Sem commit, sem push, sem `.env`, sem `authority 255`.
