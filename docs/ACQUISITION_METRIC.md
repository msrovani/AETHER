# Métrica de aquisição (substitui o `ACQ 100` como manchete)

> Decisão de 2026-12-14. O `ACQ 100` continua útil como **multímetro de
> integridade** da suíte própria (12 dimensões), mas não mede progresso rumo à
> IA sem tokens. A régua de progresso passa a ser a aquisição.

## Definições

| Métrica | Fórmula | Onde é medida |
|---|---|---|
| **Cobertura útil** | tarefas com resposta não-abstida / tarefas | suíte do agente |
| **Candidatos por tarefa** | candidatos consumidos até resolver (média) | currículo (`law_distill`) e ablação híbrida |
| **`Pass@K → Pass@1`** | queda de candidatos entre o 1º e o 50º episódio | currículo |
| **Rendimento abdutivo** | tarefas resolvidas / sondas gastas | `AbdSession` |
| **Falso `act`** | respostas `Act` incorretas | todos os gates |

## Critérios

- `false_act = 0` é invariante, não meta.
- Cobertura deve subir do patamar de `0,030` **sem** aumentar `false_act`.
- Redução de candidatos `>= 30%` entre Q1 e Q5 (já superada: 84%).
- Rendimento abdutivo é registrado, sem teto arbitrário.

## O que a métrica não é

- Não é QI psicométrico, `MMLU`, `GSM8K` ou `Arena`.
- Não é o `ACQ 100` renomeado: `ACQ` mede consistência interna; aquisição mede
  quanto esforço externo o sistema deixa de precisar.

## Estado

- Já disponível: acurácia de ação, falso `act`, falso `abstain` (suíte do
  agente); redução de candidatos (currículo); sondas/resolvidas (`AbdSession`).
- Pendente de fiação: campos de cobertura e candidatos no relatório do
  `agent_eval_suite`/scorecard. O `ACQ` permanece no scorecard como secundário.
