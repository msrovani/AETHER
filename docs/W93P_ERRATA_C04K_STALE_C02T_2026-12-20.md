# W93P · Errata C-04k / W93O stale vs C-02t

> 2026-12-20 00:13 UTC-3 · Cursor (OC encerrado; feito pelo gestor).
> Nao e gate. N6 NOGO. `UNKNOWN ≠ GO`. Sem 5 seeds.

## Fato

`docs/W93O_REDTEAM_C02S_2026-12-19.md` §2 diz que o teto novo **nao** foi implementado
e cita `n6_ood.rs:334` como unico `upper = remaining * 2^{-c_min}`.

Isso valia no instante da leitura C-04k. Depois, C-02t entrou no worktree
`subq-p6-ood`. Confronto 00:12:

| Linha worktree | Conteudo |
|---|---|
| `src/quasi_qi/n6_ood.rs:308-312` | `BoundKind::{CountTimesMin, SuffixMass}` |
| `:316-317` | `test_free_positions` delega `CountTimesMin` (default) |
| `:337-340` | sufixo so se `SuffixMass` |
| `:359-361` | `CountTimesMin` vs `suffix[k+1]` |
| `:1340` / `:1367` | testes `bound_sufixo_*` |

Main `cc77846`: `src/quasi_qi/n6_ood.rs` **nao existe**. C-02t nao esta no main.

## O que permanece de W93O

- §3: o default `CountTimesMin` continua inerte (`first_bound` so na ultima posicao).
- §4: denominador no mesmo conjunto de posicoes; `U` novo nunca maior.
- O1: o prereg C-02s nao nomeia o artefato de referencia do `false_act`.

## O que cai

- §2 "teto novo NAO implementado" — **stale**. O opt-in `SuffixMass` existe no worktree, default-off.

## Veredito

C-04k ACORDO sobre o prereg C-02s permanece. A frase de §2 nao descreve o worktree atual.
Corrida 5 seeds **nao** autorizada. N6 continua NOGO.
