# C-02d · O diag usou o código de 17:31 ou o do r4 (17:27)?

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02d
> **Worktree:** `subq-p6-ood` · **Regra:** `UNKNOWN ≠ GO`.

## Resposta

**Usou o código de 17:31** (posterior ao r4), mas o `search_n6` é o **mesmo** do r4:
a edição das 17:31 só **acrescentou** `SearchStop`, `TaskDiag` e `e1_per_task_diag`,
sem mudar a semântica da busca.

## Evidência (mtime do host)

| Arquivo | mtime |
|---|---|
| `data/n6_oof_probe_2026-12-19_subq_r4.json` | **17:27:16** |
| `src/quasi_qi/n6_ood.rs` (última edição) | **17:31:00** |
| `examples/n6_oof_probe.rs` | **17:31:32** |
| `data/n6_seed_fail_diag_2026-12-19_oc2.json` | **17:32:14** |

O diag foi gerado às 17:32:14, depois do binário das 17:31. O r4 é das 17:27:16.

## Cross-check numérico

Soma de `solved` do r4 = 49 + 50 + 48 + 50 + 48 = **245** = `Certified` do diag
(245 de 250). Consistente: mesma configuração e mesma semântica de certificado.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
