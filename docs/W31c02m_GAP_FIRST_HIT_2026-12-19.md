# C-02m · Gap para a métrica FIRST_HIT (read-only, 2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02m
> **Worktree:** `subq-p6-ood` · **Read-only: nada editado, nada corrido.**
> Claim: `md/L3/mcp/1797714605832595` · **Regra:** `UNKNOWN ≠ GO`; N6 NOGO.

## 1. Pergunta

O código atual grava **`first_hit`** ou **`space_size`**?

## 2. Resposta curta

**Nenhum dos dois.** `grep` no worktree: `first_hit` e `space_size` têm **zero** ocorrências em
`src/quasi_qi/n6_ood.rs`. O JSON do diag também não os emite.

## 3. Evidência (`arquivo:linha`)

| Item | Estado | Onde |
|---|---|---|
| `TaskDiag` | `index`, `evaluated`, `solved`, `stop`, `macros` — **sem** `first_hit`/`space_size` | `src/quasi_qi/n6_ood.rs:268` |
| `search_n6_with_stop` | acompanha `evaluated`, `winner`, `winner_out`; **não** guarda a posição da 1ª aparição de cada saída | `n6_ood.rs:292` |
| `run_e1` | calcula `space` e usa `search_n6` | `n6_ood.rs:445` |
| `e1_per_task_diag` | calcula `space` e **descarta** `space.len()` | `n6_ood.rs:468` / `:496` |
| Linha do diag no JSON | `seed, task, evaluated, solved, stop, macros` | `examples/n6_oof_probe.rs:71–72` |
| Braço yoked no modo diag | **não existe** (modo diag é braço único, `yoked=false`) | `examples/n6_oof_probe.rs:65–69` |

## 4. Gap para a corrida futura (C-02k)

1. **`space_size`**: adicionar campo a `TaskDiag` e preencher com `space.len()` em
   `n6_ood.rs:496`; emitir na linha do diag (`n6_oof_probe.rs:71`).
2. **`first_hit`**: em `search_n6_with_stop` (`:292`), guardar a posição da primeira ocorrência
   de cada saída distinta (mapa saída→posição) e resolvê-la ao final pelo vencedor; expor em
   `TaskDiag`.
3. **Braço yoked**: o critério C-02k exige `compressao_fh_yoked < 0,50`; o modo diag atual não
   tem yoked. Precisa de modo diag com braço yoked (ou emitir por tarefa também no caminho
   normal do probe).
4. **Artefato**: `data/n6_oof_probe_2026-12-19_subq_r6_firsthit.json`.

Nenhum destes é feito neste tick (sem autorização de edição/corrida).

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
