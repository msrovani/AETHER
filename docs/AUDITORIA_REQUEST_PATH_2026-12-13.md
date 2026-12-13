# Auditoria do caminho de requisição AETHER — 2026-12-13

> **CLAIM:** auditoria profunda e otimização cirúrgica de `POST /v1/aether/agent` e
> `POST /v1/aether/decision` (consulta incerta, certificado S0, emissão de resposta).
> **Invariantes respeitados:** hot-path `T0` sem alocação, escada de autoridade
> `96/120/128/200/255` sem inflação, resolução sem LWW, contratos binários
> `S0Snapshot` (80 B) e `GovernorState` (32 B) congelados.
> **Nenhum arquivo de `src/core/` foi alterado.**

## 0. Metodologia

1. **Fase 1 (rastro):** leitura dirigida de `src/api`, `src/agent`, `src/knowledge/sgdb`
   e dos módulos de `src/core` alcançáveis, com dois exploradores independentes para
   mapear (a) o caminho HTTP do agente e (b) a alcançabilidade do núcleo cognitivo.
   Todos os saltos abaixo citam `arquivo:linha` do estado final do código.
2. **Fase 2 (auditoria):** para cada salto, procura por alocações ocultas, I/O sob
   lock, recomputação, dead logic, brechas de autoridade e de abstenção.
3. **Fase 3 (correção):** apenas reformulações mínimas que preservam contratos;
   nenhuma dependência nova, nenhum `Cargo.toml` de dependências alterado.
4. **Fase 4 (prova):** sonda de medição `examples/request_path_probe.rs` (release,
   3 execuções intercaladas baseline × depois, mínimo de 3) + gates Rust.
   Baseline em worktree limpo do `HEAD`, removido ao final.

Ambiente: Windows x86-64, perfil `release` com `target-cpu=native`
(`.cargo/config.toml`).

## 1. Mapa de Rastro Completo (Fase 1)

`api` = `src/api/mod.rs`. Linhas no estado final.

### 1.1 Ingestão e borda

| # | Local | Função | Estruturas / dados | Custo e limites |
|---|---|---|---|---|
| 1.1 | `api:554` | `serve_listener` | `TcpListener`; `sync_channel(queue_limit)` (`:561`); `threads` workers (`:563`) | backpressure por `max_conns` (`:567`, `:621-645`); overload → `503` |
| 1.2 | `api:662` | `handle` | `Request` (`:699`); contador de requests (`:673-676`) | lock global curto; `catch_unwind` por conexão (`:600`) |
| 1.3 | `api:708` | `read_request` | `head: Vec<u8>` (`:716`), `httparse` (`:748`), `body: Vec<u8>` (`:792`) | deadline total 30 s (`:710`), 64 KiB de cabeçalho, 1 MiB de corpo |
| 1.4 | `api:943` | `route` | `Reply` (`:701`) | `check_auth` (`:1015`) só em POST; dispatch `/agent` `:1880`, `/decision` `:2917`, `/verdict` `:2725` |
| 1.5 | `api:1218` | `posture_view` | `S0Snapshot` 80 B + `GovernorState` 32 B | lê frame de 32 B (`:1220-1224`), barramento (`:1223`) ou S0 de 80 B (`:1230-1232`); **2 locks + I/O por request** |
| 1.6 | `api:2443` | `observe_cert` | `cert_window: VecDeque<(u64,String)>` (`:375`), `CERT_WINDOW = 16` (`:380`) | SHA-256 do certificado |
| 1.7 | `api:1047` | `hitl_authorized` | segredo do servidor × `x-aether-hitl`/token | comparação tempo-constante (`token_eq`) |
| 1.8 | `src/core/s0_snapshot.rs:62` | contrato `S0Snapshot v1` | 80 B, magic `AES0`, CRC-32 IEEE em `[0..76]` | `encode`/`decode` sem alocação; layout documentado em `:8-27` |
| 1.9 | `src/platform/state_bridge.rs:43` | contrato `GovernorState` | 32 B, CRC-32 IEEE em `[0..28]` | sem alocação; frame v2 combinado de 112 B em `:440-442` |

### 1.2 Classificação, roteamento e memória

| # | Local | Função | Dados | Custo |
|---|---|---|---|---|
| 2.1 | `api:1880` | `agent_route` | `Json` → `Task` (`:1898-1951`) | 1 parse do corpo; `Task::Fact/Memory/Satisfy/Optimize` |
| 2.2 | `api:1956-1964` | lock do agente | `Mutex<Option<AetherAgent>>` | guard limitado ao `run` (corrigido); serializa requests `/agent` |
| 2.3 | `src/agent/mod.rs:702` | `run_with_cancel` | `TaskFeatures` (`:703`, `:368`); `abd.reset_turn` (`:704`) | `max_steps = 2`, `top_k = 2` |
| 2.4 | `src/agent/mod.rs:716` | probes | `probes: Vec<f32>` | 1 alocação por passo; `probe` roda em todos os experts |
| 2.5 | `src/agent/router.rs:104` | `MoERouter::select` | `pool`, `picks`, `selected` | 2 alocações por passo; EXP3 amostrado sem reposição |
| 2.6 | `src/agent/mod.rs:727` | `experts[idx].infer` | `ExpertOutput` | dispatch dinâmico |
| 2.7 | `src/agent/experts.rs:762` | `MemoryExpert::infer` | `SgdbClient::recall_text` | **I/O de rede/pipe sob o lock do agente** |
| 2.8 | `src/agent/experts.rs:198` | `TransplantExpert::query` | `FhrrStore::query_into` (`src/core/fhrr.rs:446`) | zero-alloc por consulta (scratch/máscara reusados) |
| 2.9 | `src/agent/coherence.rs:99` | `CoherenceEngine::merge` | clona todas as claims | O(claims²); chamado a cada passo (`src/agent/mod.rs:708`, `:731`) |

### 1.3 Processamento cognitivo alcançável

| Módulo | /agent | /decision | Evidência |
|---|---|---|---|
| `core/fhrr.rs` | sim (Fact) | não | `experts.rs:205-208` |
| `core/presolve.rs` | sim (SAT) | não | `logic_pipeline.rs:1430` ← `experts.rs:478` |
| `core/thermodynamic_solver.rs` | sim (QUBO) | não | `experts.rs:562-565` |
| `core/certificate.rs` | sim (todo request) | não | `experts.rs:261` etc.; `coherence.rs:201` |
| `core/verdict.rs` | não | sim | `decision_port.rs:186` |
| `core/capgate.rs` | não | sim | `decision_port.rs:202` |
| `core/s0_snapshot.rs` | sim (telemetria) | sim (postura) | `api:1411`; `api:1232` |
| `core/system_posture.rs` | não | sim | `api:2921` |
| `core/wave_interference.rs` | **não** | **não** | só daemon/host transducer |
| `morphogenesis` / `morph_crystallize` | **não** | **não** | daemon/backbone |
| `core/renormalization.rs` | **não** | **não** | governador/grafo |
| `core/koopman_sindy.rs` | **não** | **não** | governador |
| `core/law_acceptance.rs` | **não** | **não** | backbone/quasi_qi |
| `thermodynamic_dreamer.rs` | **não** | **não** | daemon |
| `core/self_field.rs` | só pipeline HITL (`predict.series`) | não | `agent/predict.rs:280` |
| `core/active_inference.rs` | só pipeline HITL (`goal.propose`) | não | `agent/tools/predict.rs:165` |

O laço de `81,3 µs`/quadro do governador é **outro caminho**
(`src/bin/aether_governor.rs:231-366`: RG `:310-318`, Koopman `:289-291`,
inferência ativa `:293-295`, publicação S0/estado `:328-365`).

### 1.4 Abdução, coerência e decisão

| # | Local | Função | Dados | Limite |
|---|---|---|---|---|
| 4.1 | `src/agent/abd.rs:171` | `AbdSession::investigate` | `seen: Vec<(String,String)>` | coalescing (`:176`), 3 sondas/turno (`:36`), teto 120 (`:33`, `:134`) |
| 4.2 | `src/agent/epistemic_budget.rs:53` | `try_probe` | `AtomicU64` `BUDGET`/`USED` | CAS: tentativa recusada não consome |
| 4.3 | `src/agent/mod.rs:819` | `investigate_abstention` | `ProbeRequest` ← `Task` | **sem chamador em `src/`** |
| 4.4 | `src/api/decision_port.rs:255` | `decide` | `Vec<(&str, QuestionSpec)>` (`:269`) | 1 parse por pergunta |
| 4.5 | `src/api/decision_port.rs:151` | `judge` | `&QuestionSpec` | sem parse duplicado |
| 4.6 | `src/api/decision_port.rs:240` | `effective_authority` | `declared_authority`, `has_cert` | 120 sem certificado, 200 com certificado, 255 só HITL |
| 4.7 | `src/core/verdict.rs:201` | `derive` | `VerdictInput` | `Copy`, zero-alloc |
| 4.8 | `src/api/decision_port.rs:195` | `DegradationLatch::gate` | `Action` | fail-closed |
| 4.9 | `api:2917` | `decision_route` | `DecisionRequest` | autoridade do **servidor** (`:2953-2959`) |
| 4.10 | `api:2725` | `verdict_route` | `VerdictRequest` | autoridade declarada no corpo (contrato "oráculo"); 255 exige segredo HITL |

### 1.5 Síntese de saída e telemetria

| # | Local | Custo |
|---|---|---|
| 5.1 | `api:1419` `publish_telemetry` | mede `Certificate::decide` 32× (`core/supervision.rs:122`, 1,8 µs) + lê S0 do disco; fora do lock do agente |
| 5.2 | `api:1980-2027` | `Vec<(String,Json)>`; clones de valor e rationale |
| 5.3 | `api:3012` `reset_degradation_requested` | parse do corpo só quando há HITL |
| 5.4 | `api:903` / `api:911` | `Json::to_text` + socket / corpo já serializado |
| 5.5 | `api:2500` `receipt_mac` | HMAC-SHA256 |
| 5.6 | `api:2567` `receipt_v2` | spawn de `openssl` + arquivo temporário quando há chave de assinatura |
| 5.7 | `src/knowledge/sgdb/worker.rs:67` `T2Worker` | anel SPSC em thread própria (organismo/daemon); a borda HTTP usa o cliente SGDB síncrono |

## 2. Auditoria por etapa (Fase 2)

Severidade: **P0** quebra de invariante/política; **P1** custo ou brecha relevante;
**P2** custo menor ou dívida; **P3** cosmético.

| ID | Etapa | Achado | Evidência | Sev. | Status |
|---|---|---|---|---|---|
| A1 | 4 | **G-ABD não está ligado a nenhum caminho de request.** A "consulta incerta → sonda" do cenário-alvo não existe via HTTP: só `abd.reset_turn()` roda. | `agent/mod.rs:819` é a única definição; grep em `src/` não acha chamador; `tests/agent_abd_gate.rs` exercita a classe direto | **P0 epistêmico** | **Reportado** — ligar exige uma fonte de sonda real (SGDB) no `agent_route`; não foi inventada |
| A2 | 2 | `MoERouter::selected` cresce sem limite num servidor que nunca chama `learn`. Medido: 20.000 entradas após 10.000 seleções. | `router.rs`: `select` empilha (`:104`), só `update` drena (`:146`); `update` só via `learn` (`agent/mod.rs:798`), sem rota HTTP | **P0 memória** | **Corrigido** — janela de 256 + teste |
| A3 | 4 | O sinal de degradação só era lido da **1ª** pergunta; sinal em `q2..qn` nunca armava o latch. | `decision_port.rs` (antes): `find_map` parava no primeiro spec e só então lia `.signal` | P1 lógica | **Corrigido** + teste `sinal_da_segunda_pergunta_tambem_arma_o_latch` |
| A4 | 4 | Cada pergunta era parseada **duas vezes** (varredura de sinal + julgamento). | `decision_port.rs` (antes): `decide` e `judge` chamavam `QuestionSpec::parse` | P1 CPU/alocação | **Corrigido** — parse único (`:269`) |
| A5 | 4 | `/decision` parseava o corpo 2× e fazia `serialize → parse → serialize` da resposta. | `decision_route` (antes): `parse_json` + `serde_json::from_slice`; `to_vec` + `parse_json` | P1 CPU | **Corrigido** — `Reply::JsonBytes` (`api:851`, `:911`); **−36 µs p50/request** |
| A6 | 2 | O lock do agente era mantido durante telemetria (disco + 32 amostras) e montagem da resposta. | `api` (antes `:1936-2009`) | P1 concorrência | **Corrigido** — guard com escopo (`:1956-1964`) |
| A7 | 2 | I/O de rede SGDB sob o **único** lock do agente: SGDB lento (2 s × 3 tentativas) serializa todos os `/agent`. | `experts.rs:762` ← `api:1955` | P1 throughput | **Reportado** (arquitetural: pool de agentes ou I/O fora do lock) |
| A8 | 4 | `try_probe` consumia orçamento mesmo recusando. Medido: `used=2` com `budget=1`. | `epistemic_budget.rs` (antes): `fetch_add` + comparação | P1 correção | **Corrigido** — CAS (`:53-64`); medido `used=1` |
| A9 | 4 | Orçamento de sondas é global no processo e nada o reseta no servidor: após 16 sondas, G-ABD fica esgotado para sempre. | `reset_budget` sem chamador em `src/` | P1 latente | **Reportado** (mudar a semântica global é decisão de doutrina) |
| A10 | 4 | `evidence_chains` é documentado mas ignorado; a regra "128 com < 2 cadeias cai para 120" não existe. `chains` é sempre 0/1. | docs `decision_port.rs:30,51` × `:240-251`; `api_decision_gate` congela `chains == 1` | P2 contrato | **Reportado** (não alterado: o gate congela o contrato) |
| A11 | 1 | `posture_view` lê arquivos e trava o estado 2× por request. | `api:1218-1252`, `:2443` | P2 | Reportado |
| A12 | 2 | `publish_telemetry` roda benchmark de 32 amostras + lê S0 a cada `/agent`. | `api:1419`; `supervision.rs:122`; 1,8 µs medidos | P2 | Reportado (já fora do lock) |
| A13 | 2 | `CoherenceEngine::merge` recomputa tudo e clona claims a cada passo. | `coherence.rs:99-246`; `agent/mod.rs:708`, `:731` | P2 (limitado por `max_steps=2`) | Reportado |
| A14 | 2/5 | `Outcome` clona `Task` (QUBO 32 KiB) e `answer`; a API clona de novo. | `agent/mod.rs:766`, `:769`; `api:1980-2027` | P2 | Reportado |
| A15 | 2 | Pipeline HTTP cria `ToolAgent` por request e reaplica o journal de undo inteiro (append-only). | `agent_pipeline_route`; `undo_sgdb.rs:114`, `:180` | P2 | Reportado |
| A16 | 1/5 | Governador grava 3 arquivos por quadro (2 legados + v2 com fsync). | `bin/aether_governor.rs:338`, `:363`, `:365`; `state_bridge.rs:306`, `:410`, `:540` | P2 (syscalls no laço) | Reportado |
| A17 | 2 | `TransplantExpert::learn` usa `expected.same_value(expected)` — tautologia. | `experts.rs:294` | P3 | Reportado |
| A18 | 5 | `receipt_v2` faz spawn de `openssl` + arquivo temporário dentro do request. | `api:2567-2624` | P2 latência | Reportado |

### 2.1 Fronteira de autoridade

- `/decision`: a autoridade do **sujeito** vem do servidor (token → 120; segredo HITL →
  255) em `api:2953-2959`; a autoridade do **corpo** é só da evidência e é limitada a
  200 (`decision_port.rs:240-251`). O latch é monotônico e só HITL reabre.
- `/verdict`: a autoridade do corpo é o mandato declarado (contrato documentado de
  "oráculo"), 255 exige o segredo do servidor, a postura vem do S0 e o
  `cert_digest` precisa ser fresco (`api:2725-2882`). É o elo mais fraco da
  fronteira, mas é o contrato congelado pelos gates.
- `/agent`: sondas teriam teto 120 (`abd.rs:33`); fatos do SGDB entram com a
  autoridade gravada; o transplante FHRR declara 128.
- **Nenhuma mudança desta auditoria elevou autoridade.** As correções só tornam o
  caminho mais estrito (sinal em qualquer pergunta; orçamento não superconsumido).

## 3. Correções aplicadas (Fase 3)

| Arquivo | Correção | Por que não quebra a arquitetura |
|---|---|---|
| `src/agent/router.rs` | `SELECTED_PENDING_MAX = 256`; `select` poda as seleções mais antigas depois de empilhar | `selected` é histórico efêmero para o update EXP3; o update normal (≤ poucos picks por turno) nunca chega ao teto. Teste `selecoes_sem_update_ficam_limitadas`. |
| `src/agent/epistemic_budget.rs` | `try_probe` troca `fetch_add` cego por CAS | Mesma semântica de teto, sem consumir em tentativa recusada; `Relaxed` mantido. |
| `src/api/decision_port.rs` | `QuestionSpec` parseado 1× por pergunta; `judge` recebe `&QuestionSpec`; sinal varre **todas** as perguntas | Só remove trabalho repetido; a semântica de latch (1 golpe por request) permanece. Teste novo com sinal na 2ª pergunta. |
| `src/api/mod.rs` | `Reply::JsonBytes` + `write_response_raw` para a resposta de decisão; parse do `Json` caseiro adiado para o caso HITL; guard do agente com escopo | Bytes da resposta são exatamente os de `serde_json::to_vec` (contrato JSON preservado); o lock do agente solta antes de telemetria/resposta. |

Nenhuma dependência externa foi adicionada e nenhuma versão de `Cargo.toml` mudou.

## 4. Prova empírica (Fase 4)

### 4.1 Sonda

`examples/request_path_probe.rs` (`cargo run --release --example request_path_probe
--features api`) mede:

- `AetherDecisionPort::decide` com 8 perguntas (p50/p99);
- `Json::parse` da resposta de decisão serializada (4.964 B);
- entradas retidas em `MoERouter::selected` após 10.000 seleções sem `update`;
- consumo de `try_probe` com `budget = 1`;
- `measure_invariant_proof_latency_us(32)`.

Mínimo de 3 execuções intercaladas baseline × depois, mesma máquina. As latências
variam com a carga concorrente da máquina (houve uma execução intermediária 2×
pior, inclusive para a função `Json::parse` que não mudou); por isso só o p50
pareado sustenta afirmação.

### 4.2 Antes × depois

| Métrica | Antes | Depois | Δ |
|---|---:|---:|---:|
| `decide` (8 perguntas) p50 | 21,5 µs | 20,4 µs | **−5,1%** |
| `decide` p99 | 32,5 µs | 35,8 µs | ruído — sem ganho comprovado |
| `Json::parse` da resposta p50 | 36,4 µs | 36,2 µs | função intocada; a rota **deixou de chamá-la** |
| Custo eliminado por `/decision` | — | — | **≈ 36 µs p50** (parse) + **≈ 1 µs** (`decide`) |
| `router.selected` após 10.000 seleções | 20.000 entradas | **256** | **−98,7%**, agora limitado |
| Orçamento usado (`budget=1`, 2 tentativas) | 2 | **1** | tentativa recusada não consome |
| `measure_invariant_proof_latency_us(32)` | 1,8 µs | 1,8–1,9 µs | inalterado |

### 4.3 Gates

| Gate | Resultado |
|---|---|
| `cargo test --release --features api --test alloc_invariants` | **PASS** (5 testes; 0 alocações no solver, na onda e na ponte F1) |
| `--test agent_abd_gate` | **PASS** |
| `--test g_law_acceptance_gate` | **PASS** |
| `--test s0_snapshot_gate` | **PASS** (80 B, CRC, magic, escada) |
| `--test api_decision_gate` | **PASS** (8 testes) |
| `--test verdict_gate` | **PASS** (7 testes) |
| `--lib decision_port` / `--lib router` | **PASS** (16 / 4 testes) |
| `cargo fmt --check` nos arquivos tocados | **PASS** |
| `cargo clippy --all-targets --features api -- -D warnings` | **FALHA só por lints pré-existentes fora do diff** (`src/agent/law_pruning.rs:544`, `src/quasi_qi/*`); os meus arquivos não têm avisos |
| `python tools/claims_gate.py` | **FALHA pré-existente** — reproduzida idêntica em `HEAD` limpo (constantes `AUTHORITY_*` re-exportadas não são achadas pelo gate; doc cita autoridade abaixo do piso de 96) |
| `python tools/cycle_gate.py --fast` | **FALHA pré-existente** — reproduzida idêntica em `HEAD` limpo (`f5_t3` SHA diverge do freeze 0862; `a5_p0`/`a5_p2` `batch_not_ok`) |
| `cargo bench --bench throughput_tps` | **não rodado** — nenhum módulo de `src/core/` foi alterado |

## 5. Conformidade com os invariantes inegociáveis

| Invariante | Evidência |
|---|---|
| Hot-path `T0` sem alocação | `src/core/` intocado; `alloc_invariants` verde; nenhuma sonda/correção toca o laço de quadro |
| Núcleo `N=64`, `~81,3 µs`, L2 1,25 MB | não exercitado pelo caminho auditado; nenhuma alteração no governador além do que já existe |
| Escada de autoridade sem inflação | `/decision` usa autoridade do servidor; sondas com teto 120; nenhuma correção elevou autoridade |
| Sem LWW | `S0Snapshot::reconcile` e `ScopeLedger` não foram tocados |
| Contratos congelados | `s0_snapshot_gate` verde (80 B/CRC/magic/escada); `GovernorState` 32 B não tocado; `ChaCha8Rng`/determinismo não tocados |

## 6. Riscos abertos e prioridade

1. **P0 — G-ABD sem fiação (A1).** O caminho de incerteza não investiga: `Propose`/`Abstain`
   saem do agente sem sonda. Recomendação: ligar `investigate_abstention` num ponto que já
   tenha acesso ao SGDB (ex.: `ToolAgent` ou um `agent_route` com o shard SGDB), mantendo
   o teto 120 e o coalescing; o `agent_abd_gate` já cobre a classe.
2. **P1 — I/O sob o lock do agente (A7).** Um SGDB lento bloqueia todos os `/agent`.
   Recomendação: pool de agentes por worker ou buffer de requisição com I/O fora do guard.
3. **P1 — orçamento global sem reset (A9).** Recomendação: reset explícito por turno ou
   orçamento por sessão; decidir antes de ligar o G-ABD.
4. **P2 — A10 (evidence_chains).** Alinhar doc e código (ou implementar a corroboração
   mínima) numa rodada que aceite mudar o gate que hoje congela `chains == 1`.
5. **P2 — A11/A12/A13/A14/A16/A18.** Ganhos incrementais: cache de postura com
   invalidação por tick, telemetria amostrada, merge incremental, `Outcome` sem clonar a
   tarefa, escrita única do frame no governador, assinatura Ed25519 em processo.

## 7. Reprodução

```powershell
# sonda numérica
cargo run --release --example request_path_probe --features api

# gates Rust (compila os 6 binários de teste de uma vez)
cargo test --release --features api `
  --test api_decision_gate --test verdict_gate --test agent_abd_gate `
  --test alloc_invariants --test s0_snapshot_gate --test g_law_acceptance_gate

# unitários dos módulos corrigidos
cargo test --release --features api --lib decision_port
cargo test --release --features api --lib router
```

## 8. Arquivos alterados

```
 src/agent/epistemic_budget.rs | 15 +++++++--
 src/agent/router.rs           | 26 +++++++++++++++
 src/api/decision_port.rs      | 54 +++++++++++++++++++++++---------
 src/api/mod.rs                | 73 +++++++++++++++++++++++++++++--------------
 4 files changed, 129 insertions(+), 39 deletions(-)
 + examples/request_path_probe.rs (novo, sonda de medição)
```

Nenhum commit ou push foi feito.
