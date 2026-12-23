# C-02q · FIRST_FIT vs FIRST_BOUND — W93K item 2 (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02q
> **Worktree:** `subq-p6-ood` · Claim: `md/L3/mcp:1797719758362673`
> **Regra:** falsificar por teste, não por opinião; N6 NOGO; nada promovido.

## 1. Alegacao em teste (W93K / C-05k, item 2)

> "O `break` de `first_bound` em `n6_ood.rs:335-337` trunca `first_fit`."

## 2. Leitura do codigo (`src/quasi_qi/n6_ood.rs:307-344`)

| Linha | O que ocorre |
|---|---|
| `:320` | laço sobre o espaço |
| `:321-322` | `fits` = explica treino **e** validação |
| `:323-325` | `if !fits { continue; }` — o bound **não** é avaliado sem fit |
| `:326-328` | `first_fit = k + 1` (só se ainda não setado) — **antes** do bound |
| `:329-332` | massa MDL e `best_mass` |
| `:333-337` | `remaining`, `upper` e o `break` que seta `first_bound` |

## 3. Teste unitario (`n6_ood.rs`)

`bound_na_ultima_posicao_nao_trunca_first_fit`:

- espaço mínimo `[verdade, verdade, verdade]` (3 programas, todos explicam treino+validação);
- na última posição `remaining = 0` e `upper = 0`, logo `best_mass > 0 > upper`
  → o `break` **dispara** (`first_bound = 3`);
- asserções: `first_fit == 1`, `first_bound == 3`, `first_fit != space_size`,
  `first_fit <= first_bound`;
- o teste **não** lê `task.test` (usa só `train`/`validation`).

Comando: `cargo +nightly-x86_64-pc-windows-gnu test --lib bound_na_ultima_posicao_nao_trunca_first_fit`
(no target do worktree) → **1 passed; 0 failed**. `rustfmt --check` exit 0.

## 4. Veredito

**W93K item 2 e FALSO.** O `break` só ocorre depois de um fit (o `continue`
pula o bound nos não-fits) e `first_fit` já foi atribuído antes. O teste mostra o
break disparando e `first_fit` permanecendo `1`.

Ressalva honesta: com o modelo de massa atual (`best_mass` ≤ `2^{−c_min}`), o bound
só pode disparar na última posição — ele é quase inerte, mas **não** trunca
`first_fit`.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
