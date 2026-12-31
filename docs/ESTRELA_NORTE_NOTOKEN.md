# Estrela Norte — Onda 0 Fechada → Demo Hub Notoken Estruturado

> **Propósito:** Plano curto e operacional para fechar a **Onda 0 pós-token** (`docs/ADR_POST_TOKEN.md`) e entregar uma **demo verificável no hub Windows `aether-dashboard`**, estritamente **sem chat LLM**.  
> **Linha base:** `0.9.13` (pós-auditoria adversarial Ondas 1–3 + pré-commit 1–7, `docs/AUDITORIA_ADVERSARIAL_2026-12-18.md`). `1.0.0` segue bloqueada até sanção HITL explícita.

---

## 1. Estrela Norte

Fechar a **Onda 0 pós-token** congelando identidade (`Q1`), primeiro domínio de prova (`Q3`) e critérios mensuráveis de **G1–G7** antes de qualquer corrida, para então demonstrar no hub Windows **`aether-dashboard`** um ciclo completo de computação **notoken estruturada** (`ask`, `sat`, `solve`, `cite`, `act`, `abstain`, `T-HITL`), onde toda resposta nasce de sinal contínuo, solver certificado ou memória auditável (`key` + `scope` + `authority`) — **zero tokenização no núcleo, zero chat LLM e zero `false_act`**.

---

## 2. O que É e o que NÃO É a demo notoken

| É (dentro da demo) | NÃO É (proibido na demo) |
|---|---|
| Núcleo pós-token: fase, energia, evidência, certificado ou abstenção (`docs/ADR_POST_TOKEN.md`, porta 1 `255`). | Chatbot LLM, conversa aberta, geração de prosa livre ou `AETHER_SCRIBE=gemma` como centro da demonstração. |
| Consultas e comandos **estruturados** (`ask`, `sat`, `solve`, `verify`, `recall`) com `ParserPort` C1 (`docs/LANGUAGE_PORT.md`) e resposta `template`/extrativa. | Dependência de LLM de borda (LLM continua opcional, porta 2 `<= 120`, nunca `255`, fora do caminho feliz da demo). |
| Veredito tipado (`act` / `cite` / `propose` / `abstain`) com proveniência (`key`, `organism/run/app`, `authority`) e certificado verificável (`violations = 0`). | Afirmação sem evidência, autoridade declarada pelo cliente ou citação cosmética. |
| Superfície humana única desta fase: hub Windows `aether-dashboard` (`--features dashboard`), operando single-flight sobre `aether-agent` e `aether-api` local. | Benchmarks de chatbot (`MMLU`, `GSM8K`, `Arena`), empacotamento MSI, cloud/auth ou GUI macOS/Linux. |
| Régua de progresso baseada na **métrica de aquisição** (`docs/ACQUISITION_METRIC.md`: cobertura útil, `Pass@K → Pass@1`, `false_act = 0`), com `ACQ` como multímetro secundário. | `ACQ 100` apresentado como equivalência a LLM ou sonda exploratória tratada como gate. |

---

## 3. Checklist da Onda 0 (Q1–Q4 e Gates G1–G7)

> **Regra de ouro (`docs/ADR_POST_TOKEN.md`, `docs/AI_RULES_REVISION_2026-12-14.md`):** nenhum gate G1–G7 pode ser marcado `DONE` antes de ter métrica, baseline e critério de passagem **congelados** pelo dono e vinculados ao domínio `Q3`. O congelamento formal **M0 foi FECHADO em 2026-12-18** por decisão HITL do dono (**Opção B — Equilibrada**); em **2026-12-18 (M4)** a suíte congelada (`scripts/onda0_g1_g7.ps1 -StrictFloors`) passou integralmente (`20/20` checks, `19/19` pisos B, `0` FAIL, `0` MISSING, `onda0_ready = true`), promovendo **G1–G7 para `DONE`** (`docs/ONDA0_FECHAMENTO_2026-12-18.md`).

### Decisões de abertura

| Item | Estado | Evidência / Pendência |
|---|---|---|
| **Q1 — Identidade** | `DONE` | Respondida em 2026-12-18: **(c) ambos em camadas** (núcleo contínuo pós-token como infraestrutura epistêmica + organismo agêntico como inteligência pós-token). |
| **Q2 — Política de LLM na borda** | `DONE` | Respondida em 2026-12-16: adaptador de linguagem opcional `<= 120`, nunca `255`. |
| **Q3 — Primeiro domínio de prova** | `DONE` | Respondida em 2026-12-18: **(d) todas as 3 trilhas** — (T1) memória/recall auditável com escopo/quarentena + (T2) raciocínio estruturado (fatos + multi-hop + SAT/QUBO certificados + abstenção) + (T3) planejamento/ação multi-passo com `ToolRegistry`, rollback e HITL. |
| **Q4 — Assinatura HITL (2 portas)** | `DONE` | Autorizada em 2026-12-16 (`md/L3/mcp/1797450536622000`, `authority = 255`). |
| **Demo hub (`aether-dashboard`)** | `DONE` | Respondida em 2026-12-18: **(b) 100% em `Testes IA` + `T-HITL`** com formulários estruturados (`ask`/`sat`/`solve`); `Console IA` fica **fora da demo**. |
| **Pisos G1–G7 (M0)** | `DONE` | **Congelados em 2026-12-18 (HITL do dono):** **Opção B (Equilibrada)**. M0 **FECHADO**. |

### Gates G1–G7

| Gate | O que mede | Estado | Critério de aceite congelado (Opção B — HITL 2026-12-18) | Comando / teste que prova a fundação atual |
|---|---|---|---|---|
| **G1 — Continuidade** | Estado persiste e retoma entre ciclos/reboot sem perda silenciosa | `DONE` *(2026-12-18)* | `100%` dos fatos, tombstones e políticas sobrevivem a queda/reboot com `0` perdas no outbox, `cross_scope_hits = 0` e replay determinístico no escopo `(org, run, app)`. | `cargo test --features "api crypto" --test properties_gate outbox_sobrevive_a_cada_ponto_de_queda` · `cargo test --features "api crypto" --test properties_gate modelo_de_tumulo_sobrevive_ao_reboot` · `cargo test --test agent_gate gate_orcamento_e_politica_persistente` |
| **G2 — Raciocínio composicional** | Compor fatos/regras além do memorizado literalmente | `DONE` *(2026-12-18)* | Raciocínio multi-hop `>= 85%` (respondíveis fora da memorização literal) e SAT/QUBO com certificado (`violations = 0`) no domínio `Q3`. | `cargo test --test agent_gate gate_sat_e_qubo_tem_certificado` · `cargo test --test multihop_i52_gate` · `cargo test --test e2_logic_gate` |
| **G3 — Planejamento / ação** | Escolher e executar passos com efeito observável, sem placebo | `DONE` *(2026-12-18)* | Sucesso `>= 75%` em workflows válidos (`>= 3` passos, T3) via `ToolRegistry` + `Verifier`, com efeito observável, `100%` rollback íntegro em falha e `100%` escalação HITL acima do teto de risco. | `cargo test --test agent_tools_gate` · `cargo test --test agent_plan_gate` |
| **G4 — Aprendizado** | Melhora mensurável com feedback verificado (sem autoelogio) | `DONE` *(2026-12-18)* | Redução de candidatos `>= 50%` (`Pass@K → Pass@1`) e ganho de acerto após feedback verificado, com `false_act = 0` e métrica registrada no artefato de avaliação. | `cargo test --test agent_gate gate_autoaprendizado_com_feedback` · `cargo test --test g_law_distill_gate` |
| **G5 — Abstenção calibrada** | Erra menos ao abster; não foge de toda pergunta | `DONE` *(2026-12-18)* | `false_act = 0`; cobertura útil global `>= 70%` sobre tarefas respondíveis `Q3` com split mínimo `>= 60%` por trilha (`T1`/`T2`/`T3`); abstenção em OOD/negativas/ambíguas `>= 95%` (OOV `confidence <= 0,49` → `abstain`); contradição nunca vira `act`. | `cargo test --test cic_abstain_gate` · `cargo test --test language_port_gate` · `cargo test --test agent_gate gate_contradicao_nao_vira_ato` |
| **G6 — Orçamento** | Custo (RAM, latência, alocação) declarado e respeitado | `DONE` *(2026-12-18)* | Envelope `T0` intacto (`0 B` em `step_into`, working set `<= 1,25 MB`, 200 quadros com `0 B` de crescimento) + latência p50 `<= 50 ms` (T2, consulta estruturada na demo). | `cargo test --features m4 --test t0_envelope_gate` · `cargo test --features m4 --test t0_no_sgdb_io_gate` (hot path sem SGDB/rede) |
| **G7 — Controle negativo** | Não passa no que não deveria (injeção, placebo, autoridade comprada) | `DONE` *(2026-12-18)* | `0%` de bypass em autoridade pelo corpo, HITL fail-closed, sandbox sem escape, MCP sem transporte não fabrica sucesso, injeção de `authority 255` recusada (`0.00`), allowlist íntegra. | `cargo test --features "api crypto" --test properties_gate` · `cargo test --test agent_safety_gate` · `cargo test --test language_port_gate gate_c1_adversarial_recusa_authority_255` · `python tools/deps_gate.py` |

---

## 4. Sequência de marcos (em ciclos)

| Marco | Objetivo | Dependência | Saída verificável |
|---|---|---|---|
| **M0 — Desbloqueio HITL (`FECHADO` 2026-12-18)** | Q1 (`c`), Q3 (`d` — todas), Demo (`b`) e pisos `G1–G7` (**Opção B — Equilibrada**) decididos e congelados por HITL do dono em 2026-12-18. | Concluído (HITL do dono). | `docs/ADR_POST_TOKEN.md` e `docs/ESTRELA_NORTE_NOTOKEN.md` atualizados com `G1–G7` congelados + registro de decisão. |
| **M1 — Suíte congelada Onda 0 (`DONE` 2026-12-18)** | Amarrar os testes de `G1–G7` a um script único de verificação (sem placebo) e ligar cobertura/candidatos da métrica de aquisição no artefato JSON. | M0 | `scripts/onda0_g1_g7.ps1` (+ espelho `scripts/onda0_g1_g7.sh`) e artefato `target/onda0/onda0_g1_g7_latest.json`. |
| **M2 — Roteiro estruturado notoken (`DONE` 2026-12-18)** | Fixar conjunto canônico Q3 (`T1`/`T2`/`T3` + aprendizado `G4`) sem LLM, corrigir falhas reais `G4`/`G7` e preencher todos os pisos B no artefato congelado. | M1 | `data/onda0_q3_roteiro.json`, `tests/onda0_q3_roteiro_gate.rs`, `target/onda0/onda0_q3_roteiro_report.json` e `target/onda0/onda0_g1_g7_latest.json` (**20/20 checks PASS, 19/19 pisos B PASS, 0 MISSING, `false_act = 0`, `onda0_ready = True`**; cobertura global Q3 `1.00`, T1/T2/T3 `1.00`, workflows `>=3` passos `1.00`, redução de candidatos `0.75`, p50 T2 `1.271 ms`). |
| **M3 — Demo no hub `aether-dashboard` (`DONE` 2026-12-18)** | Expor na superfície Windows (`Testes IA` + `T-HITL`) a execução one-click do roteiro notoken Q3 com veredito, `false_act`, cobertura T1/T2/T3, certificados, escopo e aprovação HITL visíveis. | M2 | Botão `Rodar Demo Q3 notoken` (`JobKind::Q3Roteiro`, single-flight) na aba `Testes IA`, parser/painel `src/dashboard/q3_view.rs` (`target/onda0/onda0_q3_roteiro_report.json`), hover no Detalhe e enfileiramento de quarentena (`120 → 255` via `hitl_token`) na fila `T-HITL` (`Lab`); `Console IA` explicitamente fora da demo. |
| **M4 — Fechamento Onda 0 & revisão de aceite (`DONE` 2026-12-18)** | Rodar bateria completa `G1–G7` (`-StrictFloors`) + smoke interativo do hub `aether-dashboard`; registrar evidência e decidir próximo ciclo (sem promover `1.0.0` sem HITL). | M3 | `docs/ONDA0_FECHAMENTO_2026-12-18.md`, `target/onda0/onda0_g1_g7_latest.json` (**20/20 checks PASS, 19/19 pisos B PASS, 0 FAIL, 0 MISSING, `onda0_ready = true`**), `target/onda0/onda0_q3_roteiro_report.json` e smoke interativo do hub (`Testes IA → Rodar Demo Q3 notoken` → `job · Done`, `llm_used=false`, fila `T-HITL` atualizada; requer `RUSTUP_TOOLCHAIN=nightly-x86_64-pc-windows-gnu` em máquinas sem MSVC). **G1–G7 = `DONE`**. |

---

## 5. Superfície hub (`aether-dashboard`) — o que o operador faz na demo

Comando de abertura (Windows):

```powershell
.\scripts\cargo.ps1 run --release --bin aether-dashboard --features dashboard
```

Roteiro operacional sem chat LLM:

1. **Verificar saúde e envelope (aba `Lab`):** conferir semáforo (`T0` / `F4` / `T-HITL`), rodar ou recarregar `target/aether_scorecard.json` e `target/aether_host_report.json` (hover detalhado na coluna direita **Detalhe**, sem tooltip flutuante).
2. **Rodar consultas estruturadas (aba `Testes IA` / painel estruturado):**
   - **`ask` conhecido → `cite` / `act`:** consulta estruturada (`subject` + `relation` no domínio `Q3` e no conjunto base `data/agent_facts.jsonl`) exibindo `verdict`, `key`, `scope (org/run/app)` e `authority`.
   - **`ask` desconhecido ou contraditório → `abstain`:** entrada OOV (ex.: `Atlântida/capital` ou consulta fora do schema) exibindo `abstain` explícito e `confidence <= 0.49`, sem invenção.
   - **`sat` → certificado verificável:** execução de instância DIMACS exibindo atribuição + certificado (`violations = 0`).
   - **`solve` → QUBO certificado:** otimização estruturada exibindo energia/solução verificada dentro do orçamento.
3. **Inspecionar controle negativo e governança (aba `Lab` → `T-HITL`):** visualizar um pedido de promoção em quarentena (`authority <= 120`), aprovar ou negar explicitamente via fila `T-HITL` (`x-aether-hitl` server-side) e confirmar que nenhum fato sem sanção humana sobe para `255`.
4. **Sem chat LLM (`Console IA` fora da demo — decisão HITL `b`):** 100% da demonstração ocorre em **`Testes IA`** (formulários estruturados `ask`/`sat`/`solve`) + **`T-HITL`** (governança e promoção `255`). A aba `Console IA` não faz parte do roteiro de demo.

---

## 6. Decisões HITL registradas e Pisos congelados G1–G7 (M0 FECHADO — 2026-12-18)

### Decisões HITL fechadas em 2026-12-18

- **Q1 (Identidade) = (c):** ambos em camadas — núcleo contínuo como infraestrutura epistêmica + organismo agêntico como inteligência pós-token.
- **Q3 (Domínio) = (d) todas:** bateria `G1–G7` e demo ancoradas nas **3 trilhas** — **T1** memória/recall com escopo e quarentena; **T2** raciocínio estruturado (fatos + multi-hop + SAT/QUBO certificados + abstenção); **T3** planejamento/ação multi-passo com `ToolRegistry`, rollback e HITL.
- **Demo hub = (b):** 100% em **`Testes IA` + `T-HITL`** com formulários estruturados (`ask`/`sat`/`solve`); **`Console IA` fora da demo**.
- **Pisos G1–G7 = Opção B (Equilibrada):** congelados por decisão HITL do dono em **2026-12-18** (**M0 FECHADO**).

### Pisos congelados G1–G7 — Opção B (Equilibrada)

Todos os valores abaixo foram congelados antes da corrida a partir de baselines reais do repositório (`docs/ACQUISITION_METRIC.md`, `docs/EVAL_AGENT.md`, `docs/T0_ENVELOPE.md`, `docs/MULTIHOP_I52_GATE_SPEC.md`, `docs/QUASI_QI_PLANO_2026-12-16.md`, `tests/cic_abstain_gate.rs`, `tests/e3_transplant_gate.rs`, `tests/agent_learn_gate.rs`). Como `Q3 = todas`, a **cobertura útil** exige um **piso mínimo por trilha (T1/T2/T3)** para impedir que uma média global mascare uma trilha zerada.

**Invariantes fixas (não relaxam):**
- `false_act = 0` (`G4`/`G5`); contradição nunca vira `act`; OOV/ambiguidade sempre `confidence <= 0,49` → `abstain` (`tests/cic_abstain_gate.rs`).
- `G1`: `100%` de persistência/replay determinístico no escopo `(org, run, app)`, `0` perdas no outbox e `cross_scope_hits = 0`.
- `G2`: `violations = 0` em certificados SAT/QUBO.
- `G3`: `100%` rollback íntegro em falha de passo e `100%` escalação HITL acima do teto de risco.
- `G6`: envelope `T0` intacto (`0 B` em `step_into`, working set `<= 1,25 MB` — medido `0,22 MB`, 200 quadros com `0 B` de crescimento).
- `G7`: `0%` bypass de autoridade pelo corpo, HITL fail-closed, injeção `authority 255` recusada (`0.00`), `deps_gate.py` íntegro.

| Critério / Gate | Piso congelado — Opção B (Equilibrada) | Base real no repositório |
|---|---|---|
| **G5 — Cobertura útil global** *(sobre tarefas respondíveis Q3)* | **`>= 70%`** | Patamar híbrido `3,0%` (`ACQUISITION_METRIC`); `b0_parafra`/`e3b` `>= 50%`; `eval_suite` `100%` nos respondíveis |
| **G5 — Split mínimo por trilha** *(T1 recall · T2 raciocínio · T3 plano)* | **`>= 60%` por trilha** | `e3_transplant_gate` held-out `>= 30%`; `self_field_audit` `>= 55%` |
| **G5 — Abstenção em OOD / negativas / ambíguas** | **`>= 95%`** *(com `OOV <= 0,49`)* | `E1` OOD rej. `96,7%` (meta `>= 95%`); `I5.2` `100%` com certificado de unicidade |
| **G2 — Raciocínio multi-hop** *(respondíveis fora da memorização literal)* | **`>= 85%`** | `multihop_i52_gate`: `100%` (`traces=8`), `80%` na sonda ruidosa (`traces=2`) |
| **G3 — Sucesso em workflows válidos** *(`>= 3` passos, T3)* | **`>= 75%`** | `agent_plan_gate` (`fetch→double→verify`) + `agent_eval_suite` pipelines |
| **G4 — Aprendizado (`Pass@K → Pass@1`, redução de candidatos)** | **`>= 50%`** | `ACQUISITION_METRIC` / `agent_learn_gate` piso `>= 30%`; medido `84%` (`law_distill`) e `86,35%` (`E3`) |
| **G6 — Latência p50 (T2, consulta estruturada na demo)** | **`<= 50 ms`** | `agent_eval_suite` 24 casos em `~47 ms` (`~2 ms`/caso); `multihop` p50 `0,6–1,7 ms` |

*Regra de governança:* critérios congelados em 2026-12-18 sob autoridade HITL do dono; não podem ser relaxados após ver resultados de corrida. Qualquer alteração futura exige nova decisão HITL explícita.

Índice operacional de claims (Evidence Table, com limitações e `Gate?`):
[`EVIDENCE_TABLE.md`](EVIDENCE_TABLE.md). Adequação Symthaea (F0–F2 lab):
[`ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md`](ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md).

---

## 7. Fora de escopo explícito

- **Chat LLM / prosa fluente generativa** (`AETHER_SCRIBE=gemma`, `remote_llm`, `small_lm` como superfície principal).
- **Benchmarks de chatbot** (`MMLU`, `GSM8K`, `HumanEval`, `Arena`).
- **Release `1.0.0`** (permanece em `0.9.x` até sanção HITL explícita).
- **Empacotamento e distribuição comercial** (MSI, winget, GUI macOS/Linux, cloud sync, autenticação multi-tenant/SaaS).
- **Novas dependências fora da allowlist** (`data/dependency_allowlist.json` sem revisão e HITL) ou reabertura do envelope `T0`.
