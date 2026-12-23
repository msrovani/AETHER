# C-02f · Wrappers `e1_*` chamados pelo probe (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02f
> **Worktree:** `subq-p6-ood` · **Sem corrida** · Claim: `md/L3/mcp/1797713443977505`
> **Regra:** `UNKNOWN ≠ GO`; N6 não promovido; τ não retunado.

## 1. Wrappers `e1_*` chamados por `examples/n6_oof_probe.rs`

| Wrapper | Linha no probe | Caminho interno (worktree) |
|---|---|---|
| `e1_per_task_diag` | **69** (só no modo `AETHER_N6_DIAG=1`) | laço próprio; **não** chama `run_e1` |
| `e1_curriculum_with_depth` | **92**, **118**, **119** | `n6_ood.rs:356` → `run_e1` |
| `e1_curriculum_ramp_with` | **95**, **105** | `n6_ood.rs:389` → `run_e1` |
| `e1_verdict` | **122** | avaliação pura do relatório |

A linha 9 é só o `use` (import), não chamada.

## 2. O r4 passou por `run_e1` ou só pelo diag?

**Passou por `run_e1`.** Evidência:

- O r4 foi gerado pelo caminho normal do probe (sem `AETHER_N6_DIAG`), isto é,
  linhas 92–119 → `e1_curriculum_with_depth`/`e1_curriculum_ramp_with` → `run_e1`
  (`n6_ood.rs:356`/`:389`).
- O artefato do r4 é de **17:27:16**; o modo diag (linha 69) só existiu a partir da
  edição de **17:31** e escreve outro arquivo (`n6_seed_fail_diag_...`) com `return`
  antecipado antes dos braços.
- As linhas do r4 trazem `a0_/a1_/a2_compression`, campos que só o caminho normal
  emite; o diag emite `task/evaluated/solved/stop/macros`.

O diag (17:32) usou `e1_per_task_diag` (laço próprio), mas compartilha o mesmo
`search_n6` do `run_e1` (C-02d: `md/L3/mcp/1797712944154487`).

## 3. Ressalva registrada

C-02e continua correto: o probe chama **wrappers**, não `search_n6` diretamente.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
