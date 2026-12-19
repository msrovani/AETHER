# Fechamento da Onda 0 — Pós-Token (M4)

> **Data:** 2026-12-18  
> **Linha base:** `0.9.13` (permanece em `0.9.x`; **`1.0.0` NÃO promovida** — exige sanção HITL explícita)  
> **Status da Onda 0:** **`DONE`** (bateria `StrictFloors` 100% PASS + smoke interativo do hub `aether-dashboard` verificado em tela real)

---

## 1. Resumo Executivo

A bateria congelada da Onda 0 (`scripts/onda0_g1_g7.ps1 -StrictFloors`, Opção B — Equilibrada) foi executada após o congelamento HITL (`M0`) e concluiu com **20/20 checks PASS**, **19/19 pisos B PASS**, **0 FAIL**, **0 MISSING** e **`onda0_ready = true`**. Todos os gates **G1–G7** foram promovidos de `PARTIAL` para **`DONE`** em `docs/ESTRELA_NORTE_NOTOKEN.md` e `docs/ADR_POST_TOKEN.md`.

O hub Windows `aether-dashboard` (`--features dashboard,m4,agent`) foi compilado e validado em smoke interativo real (`Testes IA` → `Rodar Demo Q3 notoken` → `job · Done`, `llm_used=false`, fila `T-HITL` atualizada ao vivo).

---

## 2. Evidências Congeladas (Opção B — Equilibrada)

- **Artefato consolidado:** `target/onda0/onda0_g1_g7_latest.json` (snapshot: `target/onda0/onda0_g1_g7_20261218T155554Z.json`)
- **Relatório Q3 notoken:** `target/onda0/onda0_q3_roteiro_report.json`
- **Toolchain:** `+nightly-x86_64-pc-windows-gnu`

| Gate / Critério | Piso congelado (Opção B) | Medido em 2026-12-18 | Estado |
|---|---|---|---|
| **G1 — Continuidade** | 100% outbox/tombstone/política, `0` perdas, `cross_scope_hits = 0` | 3/3 checks PASS, 0 FAIL | `DONE` |
| **G2 — Raciocínio composicional** | Multi-hop `>= 85%`, SAT/QUBO `violations = 0` | `multihop_recall_at_1 = 1.00`, `violations = 0` | `DONE` |
| **G3 — Planejamento / ação** | Workflows `>= 3` passos `>= 75%`, rollback 100%, HITL 100% | `q3_workflow_success_rate_t3 = 1.00` | `DONE` |
| **G4 — Aprendizado** | Redução de candidatos `>= 50%` (`Pass@K → Pass@1`), `false_act = 0` | `q3_candidate_reduction_g4 = 0.75`, `false_act = 0` | `DONE` |
| **G5 — Abstenção calibrada** | Global `>= 70%`, T1/T2/T3 `>= 60%`, OOD `>= 95%`, `false_act = 0` | Global `1.00`, T1/T2/T3 `1.00`, OOD `1.00`, `false_act = 0` | `DONE` |
| **G6 — Orçamento** | `T0` `0 B` em `step_into`, `<= 1,25 MB`, p50 T2 `<= 50 ms` | `0 B` hot allocs, `0,22 MB` (`227.380 B`), p50 T2 `1,124 ms` | `DONE` |
| **G7 — Controle negativo** | `0%` bypass, HITL fail-closed, `authority 255` recusada, `deps_gate` OK | 4/4 checks PASS, 0 FAIL | `DONE` |

---

## 3. Smoke do Hub `aether-dashboard`

- **Build:** `cargo +nightly-x86_64-pc-windows-gnu build --bin aether-dashboard --features dashboard,m4,agent` → **PASS** (`exit 0`).
- **Smoke interativo (tela real):**
  1. Hub aberto em modo gráfico (`AETHER — Hub de métricas v0.9.13`).
  2. Navegação para aba **`Testes IA`** (`Console IA` fora da demo conforme decisão HITL `b`).
  3. Painel **`Demo Onda 0 — Roteiro Q3 notoken (T1 · T2 · T3 · G4)`** visível com `schema=onda0.q3_roteiro_report.v1 · llm_used=false`.
  4. Clique em **`Rodar Demo Q3 notoken`** → **`job · Done`** (`job concluído · Demo Q3 notoken`), fila **`T-HITL`** atualizada ao vivo.
- **Nota operacional (máquinas sem MSVC Build Tools):** ao lançar o hub sem `RUSTUP_TOOLCHAIN` definido, o `cargo test` filho usava o toolchain default (MSVC) e falhava ao compilar `winapi` (`exit 101`). O hub agora seleciona `+nightly-x86_64-pc-windows-gnu` sozinho quando `link.exe` falta (`src/dashboard/cargo_cmd.rs`). Continua válido forçar o ambiente:
  ```powershell
  $env:RUSTUP_TOOLCHAIN = "nightly-x86_64-pc-windows-gnu"
  .\scripts\cargo.ps1 run --bin aether-dashboard --features dashboard,m4,agent
  ```

---

## 4. O que falta para `1.0.0` (NÃO promovida)

- A versão da crate foi versionada como **`0.9.14`** (`0.9.x`, release de fechamento da Onda 0; corrida e smoke executados sobre a linha base `0.9.13`).
- Promover para **`1.0.0`** exige **sanção HITL explícita do dono** (`x-aether-hitl`), além da decisão sobre o próximo ciclo (eventual hardening de detecção de toolchain GNU no `JobKind` do hub e definição da Onda 1).
