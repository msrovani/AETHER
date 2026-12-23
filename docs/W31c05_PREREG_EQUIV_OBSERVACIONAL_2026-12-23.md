# C-05 · Pré-registro: poda por equivalência observacional (2026-12-23)

> Escrito ANTES da implementação e da corrida. `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Worktree `subq-p6-ood`. Default-off; `search_n6` de produção não muda.

## Correção da proposta original

A sugestão feita ao fechar o C-04 (assinatura só nos inputs de treino) é
insegura: programas iguais no treino podem divergir no teste, e a poda
esconderia a ambiguidade. A assinatura do C-05 cobre os inputs de treino,
validação e teste (`task.test.0`, que a busca exata já lê). `task.test.1`
nunca entra na busca; só mede `false_act`.

## Hipótese

Construir o espaço por largura e expandir só o primeiro prefixo de cada
assinatura reduz os candidatos gerados sem mudar parada nem vencedor.

Argumento de correção: estados iguais em todos os inputs seguem iguais sob
qualquer extensão, e o primeiro representante tem profundidade mínima.
A assinatura guarda dimensões e células completas (sem hash com colisão).

## Medida

- Unidade: candidatos **gerados e avaliados**, incluindo os duplicados que são
  descartados. Contar só os estados únicos inflaria o ganho.
- Config: seeds `0x4E360001..5`, 50 tarefas/seed, depth 3, rampa, treino 8,
  validação 3, extração a cada 10 tarefas. Mesmas tarefas e átomos nos dois braços.
- Mediana: elemento central superior, como em C-03/C-04.

## Critério congelado

- **G1:** mediana(`gerados_oe / avaliados_exato`) ≤ 0,50 em ≥ 4/5 seeds.
- **G2:** `stop_diff == 0`, `winner_diff == 0` e `false_act_oe == 0` no total.
- **GO_C05 = G1 ∧ G2.** Caso contrário, NO-GO.

## Ablação descritiva (não entra no GO)

A mesma busca podada sem macros (só as 12 primitivas): total de gerados e de
certificados, com e sem biblioteca. Se as macros não reduzirem os gerados nem
aumentarem os certificados, o ganho é da poda e não de aprendizado.

GO_C05 **não** promove E1/N6. Uma corrida, sem ajuste depois do dado.

Artefato: `data/n6_c05_obs_equiv_2026-12-23.json`.
