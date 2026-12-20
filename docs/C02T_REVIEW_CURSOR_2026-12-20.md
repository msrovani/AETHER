# C-02t · Revisao Cursor no worktree (2026-12-20)

> OC-2 encerrado. Revisao feita pelo gestor. Worktree `subq-p6-ood`.
> Sem merge no main. Sem 5 seeds. N6 NOGO.

## Confronto

- `BoundKind` em `src/quasi_qi/n6_ood.rs:308-312`
- default `test_free_positions` → `CountTimesMin` em `:316-317`
- `SuffixMass` soma sufixo `:337-340` e usa `suffix[k+1]` em `:361`
- testes `:1340` e `:1367` nao leem `task.test` no caminho SuffixMass (`:1367-1382`)

## Medida independente neste host (00:12)

```
rustfmt --check --edition 2021 src\quasi_qi\n6_ood.rs  → 0
cargo +nightly-x86_64-pc-windows-gnu test --lib quasi_qi::n6_ood::tests::bound_sufixo --offline
→ 2 passed; 0 failed
```

## Decisao

GO do patch isolado default-off no worktree. **Nao** entra no main: o ficheiro
`n6_ood.rs` nao existe em `cc77846`. Promover N6 ou correr 5 seeds continua
**nao** autorizado.

Evidencia OC-2: `docs/W31c02t_BOUND_SUFIXO_DEFAULT_OFF_2026-12-19.md` (worktree).
Errata C-04k: `docs/W93P_ERRATA_C04K_STALE_C02T_2026-12-20.md`.
