# Reconciliação da auditoria adversarial — 2026-12-20

Trabalho feito na árvore sobre `76d429c`, com sessões concorrentes movendo o `HEAD`
(`9f5c10d → 8ee0ec8 → 4de51b8 → 76d429c`). Cada achado foi reconferido no código antes
de corrigir: três já estavam fechados e um era inválido.

## Veredito por achado

| # | Veredito | Evidência |
|---|---|---|
| 5.1 placebo `\|\| true` no gate do daemon | **Fechado em `9f5c10d`** | asserção passou a exigir `try_wait() == Ok(None)` |
| 5.2 dependência de `target/aether_scorecard.json` | **Corrigido** | U01 saiu de `usability_ai_usage_gate`; paridade roda em `cognitive_audit::assert_cognitive_parity`, no processo que produz os números |
| 5.3 gate de tempo em debug | **Corrigido/ampliado** | os 3 arquivos citados já tinham guarda; `u02_throughput_tail` falhava em debug (`p99.9=17811 µs`) e passou a seguir ADR-011 |
| 5.4 `N_ENT=64` | **Fechado em `76d429c` (A05, HITL)** | `N_ENT=464`; E1.G1 mede `working_set=1215 KB < 1,25 MB` e cobre as 452 entidades do corpus L2 |
| 5.5 `amplitude_x2` no OOD | **Fechado em `9f5c10d`** | classe removida do manifesto; restam 4 classes |
| 5.6 `semantic_match` casamento exato | **Corrigido (doc)** | nome mantido (tool `semantic.match`); limitação explícita no doc |
| 5.7 verificação circular do G-ISO | **Fechado** | `observe()` abstém sem CNF; `observe_episode()` verifica `F ∧ ¬lei` |
| 5.8 duplicação de tipos | **Citação inválida** | `LawCandidate` está em `core/law_acceptance.rs`; `docs/DIVERGENCE_CONTRACTS.md` não registra esse NO-GO |
| 5.9 código morto | **Não provado** | nenhum aviso `dead_code` na lib; não afirmo ausência |
| 6.1 precisão tautológica da ablação | **Corrigido de novo** | a correção anterior ainda usava `ans` para decidir agir; agora deriva só da memória. Mock: `act_prec 1.000 → 0.385`, `act_cov 0.025 → 0.065` |
| 6.4 sítios de panic | **Medido/parcial** | 578 brutos em `src/` reproduzidos; clippy fora de `#[cfg(test)]`: 78 no workspace (71 em `src/`), contra 95 antes; 8 `unwrap` de tools viraram erro tipado. Ver `scripts/panic_sites.ps1` |
| 6.5 canais sem timeout | **Não confirmado** | `worker.rs` usa `recv_timeout(2 s)`; `transport.rs` tem connect/read/write timeout e deadline |
| §7 otimização do `semantic_edge` | **Inválida** | o arquivo não tem laços de energia; é projeção/memória semântica |
| §9 CVE | **Fechado em `4de51b8` (A15, HITL)** | `lru` e `curve25519-dalek` corrigidos; `quick-xml 0.30` só no caminho GUI Linux do dashboard |

## Medições executadas

- `cargo test --test daemon_federation_gate`: 2 passed (inclui coexistência na mesma porta, que é o desenho do enxame local).
- `cargo test --test usability_ai_usage_gate`: falhava em debug; agora 1 passed.
- `cargo test --test cognitive_audit`: 12 passed em debug, com a paridade in-process.
- `cargo test --test e1_language_gate`: 4 passed, 1 ignored (latência só em release), `working_set=1215 KB`.
- `cargo test --lib agent::abstract_backtrack` / `knowledge::sgdb::client` / `plh`: verdes.
- `python tools/hybrid_ablation.py --generator mock --seeds 3`: braço AETHER com precisão honesta.
- `scripts/panic_sites.ps1`: 78/78 no teto; por lint 72 `expect_used` + 6 `unwrap_used`; nenhum `panic!/todo!/unimplemented!`.

## Não coberto

- A maioria dos ~230 arquivos de `src/` e dos ~180 de `tests/` não foi inspecionada linha a linha.
- Sem `cargo-audit`/`cargo-deny` instalados; a triagem CVE é a de A15, não uma nova varredura.
- WGSL `block_gibbs` (energia 3× por máscara) não foi alterado: sem adaptador GPU verificado, o teste de equivalência não roda e a mudança não seria medida.
- Nenhuma autoridade HITL (200/255) foi concedida nesta reconciliação; a versão segue `0.9.x`.
