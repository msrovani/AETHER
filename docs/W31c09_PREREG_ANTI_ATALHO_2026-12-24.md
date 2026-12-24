# C-09 · Pré-registro: corpus anti-atalho (2026-12-24)

> Escrito ANTES da implementação e da corrida. `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Default-off; nenhuma busca de produção muda. Não promove E1/N5/N6 pleno.
> nsgdb ACK: `md/L3/mcp/1798117517146067`.

## Pergunta

No C-08 (`docs/W31c08_RESULTADO_EXTRATOR_EQUIV_2026-12-23.md`), T_eq ≡ T_lit
(56) e ambos &lt; P (96). Diagnóstico não medido: provas curtas de treino
(sem o motivo de 3 ops) entram no corpus e diluem a extração. Filtrar o
corpus a cadeias com `len ≥ 3` antes de `extract_macros` recupera alcance?

## Mecanismo (`proofs_min_len`, default-off)

- `proofs_min_len(proofs, min_len)` descarta cadeias com `len < min_len`.
- C-09 usa `min_len = 3` (motivos plantados têm 3 ops).
- Extração: só `extract_macros` literal (C-08 refutou ganho de equiv neste
  buscador).
- Nenhuma mudança em `search_n6*` de produção.

## Geração e braços

- **Seeds novas:** `0x4E360041..4A` (10). Sem overlap com C-08 (`031..03A`).
- Mesmo gerador C-08: 4 motivos × 3 ops (insolúveis em depth ≤ 2); treino =
  20 cadeias de 4 ops; teste = pares de motivos (≥ 8/seed, insolúveis em
  depth ≤ 4).
- Braços (iterativo + poda C-05; teto 1 GiB lógico):
  - **P:** primitivas, depth 1..6.
  - **T_all:** `extract_macros` em todas as provas de treino, depth 1..3.
  - **T_long:** `extract_macros` em `proofs_min_len(_, 3)`, depth 1..3.
  - **U_long:** macros T_long da seed seguinte (circular), depth 1..3.
  - **O:** 4 motivos verdadeiros (descritivo), depth 1..3.

## Critério congelado

Acerto = `Certified` e saída correta em `test.1`.

- **G1:** acertos(T_long) > acertos(U_long) em ≥ 8/10 seeds.
- **G2:** (gen_treino + gen_T_long) / gen_P ≤ 0,50 em ≥ 8/10 seeds.
- **G3:** acertos totais(T_long) ≥ acertos totais(P) **e**
  acertos totais(T_long) > acertos totais(T_all).
- **G4:** falsos-atos(T_long) = 0.
- **GO_C09 = G1 ∧ G2 ∧ G3 ∧ G4.** Menos de 10 seeds válidas ou qualquer
  `OverBudget` ⇒ `UNKNOWN`. Caso contrário, NO-GO.

Uma corrida, sem retunar após o dado. Smoke: `AETHER_N6_C09_SMOKE=1`
(seeds `0x54`/`0x55`, sem gravar artefato).

Artefato: `data/n6_c09_anti_atalho_2026-12-24.json`.

Sem commit, sem push, sem `.env`, sem `authority 255`.
