# C-10 · Pré-registro: piso MDL soft para motivos de 3 ops (2026-12-24)

> Escrito ANTES da implementação e da corrida. `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Default-off; nenhuma busca de produção muda. Não promove E1/N5/N6 pleno.
> Segue C-09 NO-GO (`md/L3/mcp/1798117695664068`): anti-atalho refutado;
> resta o diagnóstico C-08 item (2) — piso MDL/`uses`.
> nsgdb ACK: `md/L3/mcp/1798117761723069`.

## Pergunta

No extrator atual, um corpo de 3 ops só passa o MDL de duas partes se
`benefício > custo`, o que exige efetivamente `uses ≥ 3` (com
`MACRO_OP_BITS=16`, `MACRO_USE_BITS=8`). Motivos que aparecem 2 vezes nas
provas de treino são cortados. Aceitar corpos de **3 ops** com
`uses ≥ 2` **sem** o teste `benefício > custo` (janelas de 2 ops
permanecem no MDL estrito) recupera alcance vs o extrator estrito?

## Mecanismo (`extract_macros_soft`, default-off)

- Contagem de janelas 2..=3 igual a `extract_macros`.
- **len == 3:** aceita se `uses ≥ 2` (sem crivo benefício/custo).
- **len == 2:** mesmo critério MDL estrito de `extract_macros`
  (`uses ≥ 2` ∧ `benefício > custo`).
- Ordenação determinística idêntica (maior benefício primeiro; desempate
  lexicográfico do corpo).
- `extract_macros` de produção **intocado**.

## Geração e braços

- **Seeds novas:** `0x4E360051..5A` (10). Sem overlap C-08/C-09.
- Mesmo gerador C-08/C-09: 4 motivos × 3 ops; treino 20 cadeias de 4 ops;
  teste pares de motivos (≥ 8/seed).
- Braços (iterativo + poda C-05; teto 1 GiB lógico):
  - **P:** primitivas, depth 1..6.
  - **T_mdl:** `extract_macros` estrito, depth 1..3.
  - **T_soft:** `extract_macros_soft`, depth 1..3.
  - **U_soft:** macros soft da seed seguinte (circular), depth 1..3.
  - **O:** 4 motivos verdadeiros (descritivo), depth 1..3.

## Critério congelado

Acerto = `Certified` e saída correta em `test.1`.

- **G1:** acertos(T_soft) > acertos(U_soft) em ≥ 8/10 seeds.
- **G2:** (gen_treino + gen_T_soft) / gen_P ≤ 0,50 em ≥ 8/10 seeds.
- **G3:** acertos totais(T_soft) ≥ acertos totais(P) **e**
  acertos totais(T_soft) > acertos totais(T_mdl).
- **G4:** falsos-atos(T_soft) = 0.
- **GO_C10 = G1 ∧ G2 ∧ G3 ∧ G4.** &lt;10 seeds válidas ou `OverBudget` ⇒
  `UNKNOWN`. Caso contrário, NO-GO.

Uma corrida, sem retunar após o dado. Smoke: `AETHER_N6_C10_SMOKE=1`
(seeds `0x54`/`0x55`, sem gravar artefato).

Artefato: `data/n6_c10_mdl_soft_2026-12-24.json`.

Sem commit, sem push, sem `.env`, sem `authority 255`.
