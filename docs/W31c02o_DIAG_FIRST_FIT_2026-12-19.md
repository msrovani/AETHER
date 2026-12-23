# C-02o · Implementação do diag test-free (default-off, 2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02o
> **Worktree:** `subq-p6-ood` · Claim: `md/L3/mcp:1797714811036630`
> **Regra:** N6 NOGO; r6/E2/E3 não autorizados; nada promovido.

## 1. O que foi implementado (`src/quasi_qi/n6_ood.rs`)

| Item | Linha | Descrição |
|---|---|---|
| `TaskDiag.space_size` | `:280` | `space.len()` do espaço vigente |
| `TaskDiag.first_fit` | `:282` | 1ª posição (1-based) de programa que explica **todos** os pares de treino+validação; `space_size` se nenhum |
| `TaskDiag.first_bound` | `:284` | 1ª posição em que a melhor massa MDL vista supera `(N−k)·2^{−c_min}`; `space_size` se nunca |
| `op_cost` | `:299` | custo MDL existente: 16 bits por primitiva, 24 para `ColorSwap` (regra de `arena.rs`), held-out = `MACRO_OP_BITS` |
| `test_free_positions` | `:307` | varredura que **não** referencia `task.test`, `test.0` nem `test.1` |
| preenchimento no diag | `:562` | `e1_per_task_diag` grava `space_size`/`first_fit`/`first_bound` |

O modo diag continua **default-off** (`AETHER_N6_DIAG=1` no exemplo); o caminho de
certificado de produção (`run_e1` / `search_n6_with_stop`) **não** foi alterado.

## 2. Custo MDL

Não foi inventado número: `op_cost` reusa a regra existente do N5
(`src/quasi_qi/arena.rs`, `Program::cost`: 16 por primitiva, 24 para par de cores) e a
constante `MACRO_OP_BITS = 16` já declarada neste módulo para os operadores held-out.
`c_min` = menor custo no espaço. **Nada BLOCKED.**

## 3. Teste (item 6)

`first_fit_e_first_bound_nao_leem_o_teste` (`n6_ood.rs:1255`):

- permutar `test.0` ↔ `test.1` não muda `first_fit` nem `first_bound`;
- substituir o teste por grades arbitrárias também não muda.

Comando: `cargo +nightly-x86_64-pc-windows-gnu test --lib quasi_qi::n6_ood`
(no target do **worktree**) → **20 passed; 0 failed**; `rustfmt --check` exit 0.

## 4. Não feito (respeitando a missão)

- `examples/n6_oof_probe.rs` **não** foi rodado; nenhuma seed N6 foi executada.
- O JSON do diag ainda não emite os campos novos (só `TaskDiag` os carrega); emitir é
  ticket futuro, sem corrida.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
