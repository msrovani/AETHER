# ADR-E2-01 · Piso de suporte do E2 em instâncias externas

- **Data:** 2026-12-16
- **Status:** proposto (a decisão de mudar o default de produção exige o dono)
- **Escopo:** `AETHER` · `org:1/run:0`
- **Evidência:** `data/aether_e2_external.json` (run `718de2e6…`, SHA-256
  `96da2217…bf9f`), `docs/QUASI_QI_EXECUCAO_2026-12-09.md` §11.22,
  `docs/QUASI_QI_PLANO_2026-12-16.md` (N1)

## Contexto

`LAW_SUPPORT_MIN = 0,9` (`src/agent/law_pruning.rs:17`) filtra as leis que
entram na biblioteca de transferência. No corpus externo SATLIB `uf20-91`
(20 instâncias A, B isomórfico por permutação conhecida, controle de 20
distintas), a varredura medida foi:

| Suporte | Leis | Redução de nós | Falso-act | Veredito |
|---:|---:|---:|---:|---|
| **0,9** (default) | 0 | 0,0% | 0 | NO-GO |
| **0,5** | 12 | **51,2%** | 0 | GO |
| 0,0 | 40 | 54,7% | 0 | GO |

O mapa foi exato nos isomórficos e o controle não encontrou mapa, com 0
falso-act em todos os braços.

## Problema

O piso serve a dois fins que precisam ser separados:

1. **Segurança:** uma lei ruim podar a resposta certa.
2. **Compressão:** quanta estrutura a biblioteca precisa ter para valer a pena.

A segurança já é garantida por outro mecanismo: a **verificação por instância**
(`F ∧ ¬lei` UNSAT antes de podar). Logo o piso é, na prática, um botão de
compressão/precisão — e 0,9 bloqueia toda a transferência no regime externo
heterogêneo, onde a biblioteca é pequena e as instâncias variam.

## Decisão proposta

1. Adotar **0,5** como piso do caminho de **transferência externa
   heterogênea**, documentado e explícito (`measure_transfer_with_support`).
2. Manter **0,9** como perfil conservador disponível.
3. Mudar o **default de produção** só com sign-off do dono, porque isso
   re-mede todos os gates que dependem do default (E1, E2 e currículo).

## Alternativas

| Alternativa | Por que não (ou por que sim) |
|---|---|
| Manter 0,9 | Nenhuma transferência externa; o E2 externo fica permanentemente NO-GO por configuração, não por capacidade |
| Baixar para 0,0 | 54,7% vs 51,2% (ganho marginal) com 40 leis em vez de 12: mais superfície de erro sem prova de ganho |
| Só verificação por instância | É o que já garante soundness; o piso continua útil para não encher a biblioteca de leis frágeis |

## Consequências

- O caminho externo passa a medir a capacidade real de transferência.
- Todo gate que usa o default precisa ser reexecutado antes da mudança.
- O controle yoked e a verificação por instância continuam obrigatórios.

## Critério de reversão

Se 0,5 produzir **qualquer** falso-act em corpus novo com controle yoked, o
piso volta a 0,9 e o item vira NO-GO registrado.

## O que este ADR não decide

Não muda `LAW_SUPPORT_MIN` no código e não promove nenhuma autoridade. O
registro de decisão do dono é o que falta para fechar a N1.
