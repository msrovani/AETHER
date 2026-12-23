# C-06 · Pré-registro: macros vs primitivas mais profundas (2026-12-23)

> Escrito ANTES da implementação e da corrida. `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Worktree `subq-p6-ood`. Default-off; nenhuma busca de produção muda.

## Pergunta

No C-05 as macros certificaram 46 tarefas que as primitivas em depth 3 não
certificaram. Isso vem da biblioteca, ou basta buscar primitivas mais fundo?

## Braços (todos com a poda do C-05)

- **M:** 12 primitivas + macros aprendidas na própria seed, depth 3 em átomos.
- **P3, P4, P5, P6:** só as 12 primitivas, depth 3 a 6.
- **Y (descritivo):** como M, mas com as macros que a seed seguinte (circular)
  tinha no mesmo índice de tarefa. Conteúdo errado, tamanho parecido.

## Config

- Seeds **novas**: `0x4E360011..15`. As do C-05 já são conhecidas e ficam fora.
- 50 tarefas/seed, rampa, treino 8, validação 3, extração a cada 10 tarefas.
- Teto por busca: 1,5 GiB lógicos de estados + assinaturas. Se estourar, a parada
  é `OverBudget`, conta como não certificada e é reportada.
- Verificação de viabilidade antes da corrida só com a seed `0x51`, não registrada.

## Medidas

- **Acerto:** `Certified` e saída correta em `test.1`. **Falso-ato:** `Certified` e errada.
- **Custo:** candidatos gerados, incluindo duplicados.
- **Tempo:** parede por busca, um processo, sem cargo concorrente.
- **Memória:** pico lógico de bytes guardados (células + assinaturas), não RSS.
- **d\*:** menor d em {3,4,5,6} com acertos totais de Pd ≥ acertos totais de M.
  Se nenhum alcançar, d\* = 6 e isso é reportado como vantagem de alcance.
- **Custo iterativo (ID):** gerados até o menor depth cuja parada não é
  `Exhausted`, ou até o maior depth. M usa depth 1 a 3; P usa 1 a 6. É o
  controle mais forte: a primitiva só paga profundidade quando precisa.

## Critério congelado

- **G1:** gerados(M) / gerados(Pd\*) ≤ 0,50 em ≥ 4/5 seeds.
- **G2:** gerados_ID(M) / gerados_ID(P) < 1,00 em ≥ 4/5 seeds **e** acertos_ID(M) ≥
  acertos_ID(P) no total.
- **G3:** falso-ato de M = 0, em depth fixo e em ID.
- **G4:** tempo total(M) ≤ tempo total(Pd\*) em ≥ 4/5 seeds.
- **GO_C06 = G1 ∧ G2 ∧ G3 ∧ G4.** Caso contrário, NO-GO.

Leitura fixada antes do dado: se G1 passa e G2 falha, a biblioteca só vence
profundidade fixa e aprofundar sob demanda a substitui.

GO_C06 **não** promove E1/N6 nem prova transferência: na rampa, as tarefas de uma
seed são prefixos da mesma cadeia. Se Y igualar M, o ganho não vem do conteúdo
aprendido, mesmo com GO.

Uma corrida, sem ajuste depois do dado.
Artefato: `data/n6_c06_macros_vs_depth_2026-12-23.json`.
