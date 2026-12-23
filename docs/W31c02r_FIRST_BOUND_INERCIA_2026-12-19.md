# C-02r · Inércia do FIRST_BOUND sob o modelo atual (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02r
> **Worktree:** `subq-p6-ood` · Claim: `md/L3/mcp:1797720153332687`
> **Regra:** provar por teste, não por opinião; N6 NOGO; nada promovido.

## 1. Pergunta

`first_bound` pode disparar **antes** da última posição sob o modelo atual?

## 2. Resposta

**NÃO.** Demonstração curta sobre o código (`src/quasi_qi/n6_ood.rs:329-337`):

```text
best_mass = max{ 2^{-custo(p)} : p consistente visto }  <=  2^{-c_min}
upper     = remaining * 2^{-c_min}
best_mass > upper  =>  remaining * 2^{-c_min} < best_mass <= 2^{-c_min}
                   =>  remaining < 1  =>  remaining = 0  =>  k = n - 1
```

Ou seja, o `break` só é possível na **última** posição. Se o último programa não for
consistente, o bound nunca dispara e `first_bound` fica no sentinela `n`. Nos dois
casos: **`first_bound == space_size`**.

## 3. Teste (`n6_ood.rs`)

`first_bound_so_dispara_na_ultima_posicao`:

- 16 espaços variados (`depth` 1 e 2, seeds distintas, biblioteca N5);
- asserção central: `first_bound == space.len()` em todos;
- asserção auxiliar: `first_fit <= first_bound`;
- **não** lê `task.test` (só usa `train`/`validation`).

Comando: `cargo +nightly-x86_64-pc-windows-gnu test --lib first_bound_so_dispara_na_ultima_posicao`
(target do worktree) → **1 passed; 0 failed**. `rustfmt --check` → exit 0.

## 4. Consequência

O bound é **inerte** como parada antecipada sob o modelo de massa atual. Para ele ser
útil seria preciso um teto mais apertado (ex.: soma das massas dos candidatos restantes,
não contagem × massa máxima) ou busca ordenada. Isso seria experimento novo com
pré-registro; **não** foi feito.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
