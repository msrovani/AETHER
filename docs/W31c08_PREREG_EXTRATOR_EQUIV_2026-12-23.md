# C-08 · Pré-registro: extrator de macros por equivalência observacional (2026-12-23)

> Escrito ANTES da implementação e da corrida. `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Default-off; `extract_macros` e nenhuma busca de produção mudam.

## Pergunta

No C-07 (`md/L3/mcp/1798063949405020`), o extrator literal recuperou só 15/40
motivos e falhou o alcance (73 vs 93 de P). Agrupar subcadeias observacionalmente
equivalentes antes de contar usos recupera mais motivos e fecha o alcance?

## Mecanismo (`extract_macros_equiv`, default-off)

- 16 grades-sonda fixas e determinísticas (seed fixa `0xC08_50DA`, 4..8 × 4..8,
  3 cores), independentes de qualquer tarefa de treino ou teste (zero vazamento).
- Cada janela de 2..=3 operadores nas provas de treino é avaliada nas 16 sondas;
  janelas com a mesma saída completa em todas as 16 sondas entram na mesma classe
  de equivalência.
- Os usos são somados por classe; o representante canônico da classe é o mais
  curto (desempate lexicográfico).
- Mesmo critério MDL de duas partes (`usos >= 2` e `benefício > custo`) e mesma
  ordenação determinística de `extract_macros`.

## Geração e braços (mesmo protocolo do C-07, seeds novas)

- **Seeds novas:** `0x4E360031..3A` (10).
- 4 motivos de 3 ops (sem solução em depth ≤ 2); treino = 20 cadeias de 4 ops;
  teste = pares ordenados de motivos (6 ops) sem solução em depth ≤ 4 (≥ 8/seed).
- Braços (todos iterativos com poda C-05, teto 1 GiB lógico por busca):
  - **P:** primitivas, depth 1 a 6.
  - **T_lit:** `extract_macros` literal (baseline C-07), depth 1 a 3.
  - **T_eq:** `extract_macros_equiv` da própria seed, depth 1 a 3.
  - **U_eq:** `extract_macros_equiv` da seed seguinte (circular, controle negativo), depth 1 a 3.
  - **O (descritivo):** 4 motivos verdadeiros, depth 1 a 3.

## Critério congelado

Acerto = `Certified` e saída correta em `test.1`.

- **G1 (transferência):** acertos(T_eq) > acertos(U_eq) em ≥ 8/10 seeds.
- **G2 (custo com treino incluído):** (gerados treino + gerados T_eq no teste) /
  gerados P no teste ≤ 0,50 em ≥ 8/10 seeds.
- **G3 (alcance + ganho sobre literal):** acertos totais(T_eq) ≥ acertos totais(P)
  **e** acertos totais(T_eq) > acertos totais(T_lit).
- **G4:** falsos-atos(T_eq) = 0.
- **GO_C08 = G1 ∧ G2 ∧ G3 ∧ G4.** Menos de 10 seeds válidas ou qualquer `OverBudget`
  = `UNKNOWN`. Caso contrário, NO-GO.

GO_C08 **não** promove E1/N6 (motivos continuam plantados pelo gerador).
Seeds em paralelo via `std::thread::scope`. Smoke só nas seeds `0x54`/`0x55`.
Uma corrida, sem ajuste depois do dado.

Artefato: `data/n6_c08_equiv_extractor_2026-12-23.json`.
