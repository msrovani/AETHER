# C-02e · Callers de `search_n6` (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02e
> **Worktree:** `subq-p6-ood` · **Regra:** read-only; `UNKNOWN ≠ GO`.

## Chamadores no worktree (`grep search_n6`)

| Local | Tipo | Uso |
|---|---|---|
| `src/quasi_qi/n6_ood.rs:287` | delegação interna | `search_n6` → `search_n6_with_stop` |
| `src/quasi_qi/n6_ood.rs:446` | produção (E1) | `run_e1` usa o certificado para o relatório |
| `src/quasi_qi/n6_ood.rs:497` | produção (diag) | `e1_per_task_diag` usa a versão com motivo de parada |
| `src/quasi_qi/n6_ood.rs:1174` | teste | `busca_certifica_por_grupo_de_saida` (mesma saída) |
| `src/quasi_qi/n6_ood.rs:1180` | teste | `busca_certifica_por_grupo_de_saida` (saídas distintas) |

## Fora do módulo

- `examples/`, `tests/` e o main tree: **zero** chamadores (o módulo só existe no worktree).

## Leitura

A superfície é fechada: 2 caminhos de produção (currículo e diagnóstico) e 2 testes.
Mudar a assinatura de `search_n6` afeta só esses 4 pontos; `search_n6_with_stop` é o
contrato usado pelo diagnóstico.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
