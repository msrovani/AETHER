# C-02p · JSON do diag emite FIRST_FIT (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02p
> **Worktree:** `subq-p6-ood` · Claim: `md/L3/mcp:1797714992304651`
> **Regra:** N6 NOGO; nenhuma seed N6 rodada; nada promovido.

## 1. O que mudou (`examples/n6_oof_probe.rs`)

| Item | Linha | Descrição |
|---|---|---|
| Modo diag (default-off) | `:65` | só com `AETHER_N6_DIAG=1` |
| Linha do JSON | `:71` | passa a emitir `space_size`, `first_fit`, `first_bound` (além de `evaluated/solved/stop/macros`) |
| Valores | `:77–79` | vêm de `TaskDiag` (C-02o, `n6_ood.rs:280/282/284`) |

Default continua **off**: sem a variável, o probe segue o caminho normal (sem esses
campos), e o caminho de certificado de produção não foi alterado.

## 2. Verificação

- `rustfmt --check --edition 2021 examples/n6_oof_probe.rs` → exit 0.
- `cargo +nightly-x86_64-pc-windows-gnu check --example n6_oof_probe` (target do
  **worktree**) → `Finished dev profile ... in 75m 42s` (contenção da máquina; compile OK).
- **Nenhum teste unitário de serialização**: não há harness de serialização para essa
  linha (é `format!` inline). Pela missão ("no máximo um teste unitário se já houver
  harness"), nada foi adicionado.

## 3. Não feito (respeitando a missão)

- Nenhuma seed N6 rodada; o JSON do diag não foi regenerado (corrida não autorizada).
- Nada no main tree.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
