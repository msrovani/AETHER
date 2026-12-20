# C-01p — Assert fail-closed `kind` ↔ `expected` no exemplo C-01d

> 2026-12-19 · OC-1 (`ses_d7128899`) · patch **só** em `examples/multihop_join_probe_c01d.rs`.
> CLAIM: `md/L3/mcp/1797720467553723` (authority 120).
> Não corri o probe. W34 continua NO-GO 20/40. G6 intacto.

## 1. Patch (arquivo:linha)

| Linha | Conteúdo |
|---|---|
| `examples/multihop_join_probe_c01d.rs:17` | import `QuestionKind` |
| `:185` | `let manifest = build(&corpus);` (inalterado) |
| `:186–196` | assert fail-closed logo após o build |

Diff conceitual:

```diff
-use aether_engine::knowledge::multihop::{build, Corpus, R1, R2};
+use aether_engine::knowledge::multihop::{build, Corpus, QuestionKind, R1, R2};
     let manifest = build(&corpus);
+    // Fail-closed (C-01p): o esperado só existe em Answerable, e todo
+    // Answerable tem esperado. Espelha a premissa W93M §4 nos dados.
+    for e in &manifest.entries {
+        let answerable = e.kind == QuestionKind::Answerable;
+        assert_eq!(
+            answerable,
+            e.expected.is_some(),
+            "manifesto inconsistente: qid={} kind={:?} expected={:?}",
+            e.qid, e.kind, e.expected
+        );
+    }
```

## 2. Invariantes preservadas

- `run_b` / `run_a` **não** mudaram (assinaturas sem gate/expected).
- O gate **não** é lido antes dos braços: o assert só usa `manifest.entries`;
  `load_gate_answers` continua depois das fases 1/2.
- Nenhum outro ficheiro tocado; `examples/multihop_join_probe.rs` intocado.

## 3. Verificação

- `rustfmt --check --edition 2021 examples\multihop_join_probe_c01d.rs` → **EXIT 0**.
- `cargo check --example multihop_join_probe_c01d` → **PASS** (1,14 s, target principal livre).

## 4. Declaração

Não executei o probe (corrida C-01d NÃO autorizada). W34 NO-GO 20/40 permanece;
G6 não promovido. Sem commit, sem push, sem `.env`, sem `authority 255`; sem `.txt`.
