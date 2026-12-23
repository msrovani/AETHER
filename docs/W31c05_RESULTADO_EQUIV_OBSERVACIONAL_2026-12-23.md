# C-05 · Resultado: poda por equivalência observacional (2026-12-23)

> Pré-registro: `docs/W31c05_PREREG_EQUIV_OBSERVACIONAL_2026-12-23.md`
> (`md/L3/mcp/1798062035623012`). Uma corrida, critério inalterado.
> Artefato: `data/n6_c05_obs_equiv_2026-12-23.json`. Autoridade ≤ 120.

## Veredito: GO_C05 (só da poda). E1/N6 segue NO-GO.

| Seed | Mediana gerados/exato | Exato | Podada | Podada sem macros | Certificadas com / sem macros |
|---|---|---|---|---|---|
| `0x4E360001` | 0,4481 | 163708 | 73272 | 43680 | 49 / 50 |
| `0x4E360002` | 0,4481 | 119750 | 53774 | 43428 | 50 / 50 |
| `0x4E360003` | 0,4650 | 176291 | 80692 | 44028 | 48 / 31 |
| `0x4E360004` | 0,4564 | 151080 | 68713 | 43764 | 50 / 50 |
| `0x4E360005` | 0,4398 | 194104 | 78022 | 43305 | 48 / 21 |
| Total | — | 804933 | 354473 | 218205 | 245 / 202 |

- **G1 PASS:** mediana ≤ 0,50 em 5/5 seeds (exigido 4/5).
- **G2 PASS:** `stop_diff = 0`, `winner_diff = 0`, `false_act_oe = 0` em 250 tarefas.
- Recontagem independente das 250 linhas em PowerShell: mesmos números.

## Ablação (descritiva, fora do GO)

- **Eficiência:** nas 199 tarefas certificadas pelos dois braços, as macros
  geraram 257326 candidatos contra 174084 sem macros (1,48×). Macros encarecem.
- **Alcance:** 46 tarefas só foram certificadas com macros (seeds 3 e 5);
  3 só sem macros, onde a busca com macros parou em `Ambiguous`.
- **Curva E1:** a mediana de gerados sobe da tarefa 1–10 para a 41–50 em todas
  as seeds (de 864–876 para 1302–2584). É o oposto da queda que E1 exige.

## Limites

- A unidade é contagem de candidatos. Tempo de parede e memória não foram
  medidos; a poda guarda estados e assinaturas, a busca exata não.
- O ganho de alcance não prova aprendizado: na rampa, todas as tarefas de uma
  seed são prefixos da mesma cadeia, e faltou o controle de primitivas com poda
  em profundidade maior.
- A igualdade vale para o espaço enumerado (depth 3 em átomos), não além dele.

## Mudança no teste após a primeira execução da suíte

O teste pareado exigia ao menos uma tarefa ambígua e nenhuma foi gerada. Foram
acrescentadas 12 tarefas com entradas uniformes. Isso ocorreu antes da corrida;
algoritmo e critério não mudaram. Suíte `quasi_qi::n6_ood`: 29/29.
