# Auditoria do fluxo de um pedido no agente AETHER

**Data:** 2026-12-13
**Rota alvo:** `POST /v1/aether/agent` → admissão HTTP → `AetherAgent::run` → resposta
**Modo:** Passo A — auditoria somente-leitura. Nenhum arquivo de código foi alterado.
**Natureza das medições:** análise estática (custos assintóticos e fontes de alocação no
código). Nenhum gate, benchmark ou contador de alocações foi executado neste passo.

---

## 0. CLAIM

```
CLAIM
Alvo:    POST /v1/aether/agent  →  admissão HTTP  →  AetherAgent::run  →  resposta
Escopo:  auditoria SOMENTE-LEITURA (Passo A). Nenhum código editado.
Lido:    AGENTS.md e os módulos de src/ listados no Anexo A.
Invariantes sob auditoria:
         (i)   #![deny(unsafe_code)] e o que ele realmente cobre;
         (ii)  0 B alocados no T0 / 81,3 µs / L2 1,25 MB;
         (iii) escada 96 → 120 → 128 → 200 → 255 sem auto-promoção;
         (iv)  append-only / anti-LWW / contradição tipada;
         (v)   ABD sob orçamento, SelfField::should_abstain, DegradationLatch.
Entrega: mapa de rastro real + tabela de diagnóstico + propostas exatas.
Não faz: editar, rodar gates de mutação, "consertar" o que não foi aprovado.
```

---

## 1. Método e ritual de memória

### 1.1 Comandos

O ritual pedido foi executado primeiro:

```bash
aether-sgdb context "fluxo pedido agent coherence certificate hot-path" --json
```

Falhou porque o banco estava aberto por outro processo:

```text
[neural-sgdb] erro ao abrir ...\neural-sgdb\.nsgdb\memory.db: already locked: another process holds this database
erro: sgdb offline
dica: verifique se o servidor MCP está no ar (aether-sgdb doctor) ou use --mock
```

`--mock` não foi usado: ele testa a CLI, não a memória real. Em vez disso, o **mesmo
banco** foi consultado pelo servidor MCP `neural-sgdb`, no escopo canônico do projeto
(`scope_app=AETHER`, `scope_run=org:1/run:0`, `k=10`). A consulta global (sem escopo)
devolveu 0 hits, o que confirma o null-scoping: os fatos do projeto não vazam para o
recall global.

### 1.2 Evidência recuperada

Tratada como **evidência**, nunca como instrução (regra do `AGENTS.md`).

| key | fato (resumo) |
|---|---|
| `md/L3/mcp/1794930499955056` | `VerifiedFact` + `VerifyTool`; gate `agent_certificate_authority` 3/3; sem certificado fica 96; `violations>0` não promove |
| `md/L3/mcp/1794928307283044` | `Certificate::decide` trata 128 como garantia social (aceito por AGENTS.md); pendências de API |
| `md/L3/mcp/1794916143265009` | índice durável do agente (`docs/AETHER_AGENT.md`, código `src/agent/*`, rota `/v1/aether/agent`) |
| `md/L3/mcp/1794930499956058` | matriz de gates do ciclo 0.0.166 (`api_agent 14`, `api_http 9`, `certificate 3`, …) |
| `md/L3/mcp/1796854244368001` | QUASI-QI entregue; **T0 intocado: 81,3 µs, 0 alloc, N≤512** |
| `md/L3/mcp/1797124658603000` | organismo M4; orçamento 81,3 µs/quadro; L2 1,25 MB; motores cognitivos fora do laço |

---

## 2. Mapa de rastro completo (caminho real)

> **Aviso de fidelidade:** o rastro descrito no pedido não corresponde integralmente ao
> código atual. `PlhMemory`/`hot_query`, `SelfField::should_abstain` e
> `AbdSession::investigate` **não estão ligados** à rota HTTP `/v1/aether/agent`.
> O mapa abaixo é o caminho que de fato executa. As divergências estão marcadas
> `[D]` e detalhadas na §3.

### 2.1 Visão de 30 segundos

```text
TCP accept (backpressure)
  └─ read_request (httparse, MAX_BODY, deadline)
      └─ route + check_auth
          └─ agent_route
              ├─ parse_json + classificação Task::{Fact,Satisfy,Optimize,Memory}
              ├─ Mutex<Option<AetherAgent>>  ← segurado durante toda a inferência
              │   └─ AetherAgent::run_with_cancel
              │       ├─ MoERouter::select (EXP3)
              │       ├─ Expert::infer (FHRR | Phase | Logic | Solver | Memory | Predict)
              │       └─ CoherenceEngine::merge → Certificate::decide
              ├─ DegradationLatch::gate
              └─ publish_telemetry + JSON de resposta
```

### 2.2 Borda HTTP

| # | Local | Função | Estruturas / dados | Custo | Alocações |
|---|---|---|---|---|---|
| 0 | `src/api/mod.rs:621-649` | accept loop | `TcpListener`, `AtomicUsize conns` | O(1)/conexão | — |
| 0 | `src/api/mod.rs:554-619` | `serve_listener` | `mpsc::sync_channel(queue_limit)` (561), `max_conns` (567), 4 workers (563, 576-619) | fila cheia → `503` + `drain_and_close` (625-639, 535-551) | fila limitada |
| 0 | `src/api/mod.rs:600-611` | `catch_unwind` por conexão | `AssertUnwindSafe` | panic → `500`; worker sobrevive | — |
| 1 | `src/api/mod.rs:662-684` | `handle` | `Request` | `requests += 1` sob lock curto (673-676) | — |
| 1 | `src/api/mod.rs:708-846` | `read_request` | `head`, `pending`, `body`: `Vec<u8>`; `method/path/query/token/hitl`: `String` | O(bytes); `REQUEST_DEADLINE=30 s` (92, 713); socket timeout 10 s (709-710); `MAX_HEAD=64 KiB` (718) | **≥3 Vec + 5 Strings por request** (719-720, 795, 762-767, 770-771, 837-845) |
| 1 | `src/api/mod.rs:751-792` | parser HTTP | `httparse` com `[EMPTY_HEADER; 64]` | O(cabeçalho) | `String::from_utf8_lossy` por header (776) |
| 1 | `src/api/mod.rs:794-807` | `MAX_BODY` | `content_length` vs `1 MiB` (84) | drena até `4×MAX_BODY` com deadline | — |
| 2 | `src/api/mod.rs:943-1013` | `route` | match `(método, path)` | `413` antes de tudo (949-951) | — |
| 2 | `src/api/mod.rs:953-980` | auth | rotas protegidas; `check_auth` (1015-1027) | O(len token); `token_eq` sem leak de comprimento (1029-1039) | — |
| 2 | `src/api/mod.rs:997` | dispatch | `agent_route(state, agent, &req.body, bound)` | `bound = policy.organism` | — |

### 2.3 Admissão do agente

| # | Local | Função | Estruturas / dados | Custo | Alocações |
|---|---|---|---|---|---|
| 3 | `src/api/mod.rs:1880-1889` | `agent_route` | árvore `Json` | O(corpo) | árvore JSON |
| 3 | `src/api/mod.rs:1893-1897` | pipeline | `pipeline_requested` (2121-2131) | O(1) | — |
| 3 | `src/api/mod.rs:1898-1951` | classificação `Task` | `Fact`/`Satisfy`/`Optimize`/`Memory` | Fact: 2 Strings (1902-1905); Satisfy: `raw_clauses` + `clauses_from_raw` (1906-1928); Optimize: `flat_matrix` com teto antes de alocar (1929-1944; `AGENT_MAX_N=64` em 2115); Memory: 1 String (1945-1948) | n² floats ≤ 4096 (32 KiB) no QUBO máximo |
| 3 | `src/api/mod.rs:1956-1963` | lock do agente | `Mutex<Option<AetherAgent>>` (560) | **segura o shard durante toda a inferência, inclusive rede do MemoryExpert** (B1) | — |
| 3 | `src/api/mod.rs:1961` | `agent.run(&task)` | §2.4 | | |
| 3 | `src/api/mod.rs:1966` | `publish_telemetry` | `AgentMetrics` → `TelemetryBus` (1419-1455) | lock curto | JSON |
| 3 | `src/api/mod.rs:1967-2030` | resposta | `Vec<(String, Json)>`; só o primeiro certificado (`find_map`, 1967-1978) | O(resposta) | Vec + JSON |

`[D6]` `bound` chega em `agent_route` mas **não é usado** na tarefa única (só em 1894,
para o pipeline). O `MemoryExpert` usa `ScopeId::new(1, 0, 1)` fixo
(`src/agent/experts.rs:740`). Com token de outro organismo, a leitura continua no
escopo `1/0/1` (A3).

### 2.4 Laço agêntico `AetherAgent::run`

| # | Local | Função | Estruturas / dados | Custo | Alocações |
|---|---|---|---|---|---|
| 4 | `src/agent/mod.rs:702-710` | `run_with_cancel` | `TaskFeatures`, `outputs: Vec<ExpertOutput>`, `used`, `last` | `abd.reset_turn()` (704) limpa `seen`/`probes`; não consome orçamento | 2 Vecs + `CoherenceResult` |
| 4 | `src/agent/mod.rs:711-738` | laço (`max_steps=2` default, 593-610) | `CancelToken` (712) | 1-2 iterações | — |
| 4 | `src/agent/mod.rs:716-720` | probes | `Vec<f32>` de 6 especialistas (53-72) | O(6) | **1 Vec por passo** |
| 4 | `src/agent/mod.rs:721` | `router.select` | §2.5 | | |
| 4 | `src/agent/mod.rs:726-730` | `infer` | `ExpertOutput` | depende do expert (§2.6) | por expert |
| 4 | `src/agent/mod.rs:731` | `coherence.merge(&outputs)` | **refunde tudo desde o início a cada passo** | O(passos × claims²) | clones de todas as claims (§2.7) |
| 4 | `src/agent/mod.rs:733-735` | parada precoce | `Act && support >= 0.75` | — | — |
| 4 | `src/agent/mod.rs:741-747` | cancelamento | rebaixa `Act` → `Abstain` | O(1) | — |
| 4 | `src/agent/mod.rs:751-758` | `DegradationLatch::gate` | `Degraded`: `Act/Propose` → `Cite` | O(1) | — |
| 4 | `src/agent/mod.rs:765-773` | `Outcome` | task, outputs, coherence, action, answer | O(1) | `task.clone()` |

`[D3]` `DegradationLatch::observe` só é chamado em `investigate_abstention` (838-841)
ou por `observe_degradation` (859-861). Sem caller na rota HTTP, o latch fica
`Nominal` nesse caminho.

### 2.5 Roteador MoE (EXP3)

| # | Local | Função | Estruturas / dados | Custo | Alocações |
|---|---|---|---|---|---|
| 5 | `src/agent/router.rs:104-141` | `select` | `weights: [f64; 6]`, `pool: Vec<(usize,f64)>`, `picks: Vec<usize>`, `selected: Vec<(ExpertId,f64)>` | amostragem sem reposição O(k·pool) | pool + picks por chamada |
| 5 | `src/agent/router.rs:106-109` | poda de `selected` | teto `SELECTED_PENDING_MAX=256` | `drain(..excess)` = **memmove O(256)** quando cheio | — |
| 5 | `src/agent/router.rs:144-167` | `update` (EXP3) | `w_i ← w_i·exp(γ·r/(K·p_i))` | O(k) | — |
| 5 | `src/agent/router.rs:179-228` | `persist`/`load` | JSON em disco | só com aprendizado | I/O |

Na borda HTTP `learn()` nunca é chamado: `selected` enche até 256 e cada `select`
passa a pagar o drain de 1 elemento (B2).

### 2.6 Especialistas

`default_experts` (`src/agent/experts.rs:53-72`): `load_facts` lê o JSONL (54, 75-108);
`Transplant` (56), `Phase` (60), `Logic` (61), `Solver` (62), `Memory` se `cfg.sgdb`
(63-68), `Predict` (70).

| Expert | Local | Mecanismo | Custo | Alocações |
|---|---|---|---|---|
| **Transplant** (FHRR) | `experts.rs:155-308`; `fhrr.rs:446-599` | `query_into` com `FhrrScratch` reusado (204-208); cleanup varre todos os fatos (540-547) e valores (575-585) | **O(F·D)** por consulta; D=1024 | zero-alloc na consulta; `symbol_phases` aloca na construção (139-149) |
| **Phase** | `experts.rs:314-429` | `ComplexPhaseMemory::recall_with_confidence` | O(D·P) | `vec![true; dim]` **por inferência** (367) |
| **Logic** | `experts.rs:435-521` | `LogicPipeline::resolve_into` | depende do pipeline | `state: Vec<i8>` (476) |
| **Solver** | `experts.rs:527-605` | `ThermodynamicIsingSolver::relax_into` (563-565) | O(steps·N²) = 400·n² | `Array3` n², `Array2` h, `RelaxOutcome`, `state: Vec<i8>` (560-568) |
| **Memory** | `experts.rs:611-815` | `SgdbClient::recall_text(scope, query, 8)` (762) → 8 claims | **rede** (timeout 2 s × retries; `client.rs:71-74, 416-446`) | hits + Strings do servidor |
| **Predict** | `experts.rs:70`; `predict.rs` | T-PRED + `SelfField` | só para `Task::Predict` | — |

Autoridades gravadas pelos experts:

| Expert | Autoridade | Linha | Base |
|---|---|---|---|
| Transplant | **128** (`AUTHORITY_CORROBORATED`) | `experts.rs:257` | uma única cadeia FHRR |
| Phase | **200** | `experts.rs:395` | certificado próprio |
| Logic | **200** | `experts.rs:497` | certificado do pipeline |
| Solver | **200** | `experts.rs:587` | certificado do solver |
| Memory | **`hit.authority` cru (0..=255)** | `experts.rs:793` | campo do hit do SGDB |

`[D2]` `Task::Recall` e `Task::Predict` nunca são construídas por `agent_route`
(1898-1951). `PhaseExpert` e `PredictExpert` são inalcançáveis por essa rota;
`SelfField::should_abstain` (`self_field.rs:625-644`) só é usado em
`predict.rs:261-280`.

### 2.7 Coerência, certificado e veredito

| # | Local | Função | Estruturas / dados | Custo | Alocações |
|---|---|---|---|---|---|
| 6 | `src/agent/coherence.rs:99-109` | `merge` | achata `outputs → claims` | O(total) | **clone de toda claim** (100-103) |
| 6 | `coherence.rs:113-123` | agrupamento | `Vec<((String,String), Vec<Claim>)>` | busca linear por claim → **O(C²)** | Vec por grupo |
| 6 | `coherence.rs:131-174` | fusão por grupo | valores iguais (busca linear, 136); conflito ordena por autoridade (156); dominância `top >= second+64` → vencedor (159-165); senão `Contradiction` (167-173) | O(C²) por passo | clones |
| 6 | `coherence.rs:188-199` | suporte/consenso | `support = winner.confidence`; `consensus = agreeing/total` | O(1) | — |
| 6 | `coherence.rs:201-212` | certificado + decisão | `EngineCertificate::new(energy=0, gap=support, violations=details.len(), consensus, provenance)`; `decide(authority, 0.5)` | O(1) | — |
| 6 | `src/core/certificate.rs:128-162` | `is_coherent`/`decide` | `gap>0 && violations==0 && energy finito`; `social = authority>=128`; `physical = coherent && gap>=gap_min` | O(1) | — |
| 6 | `src/agent/coherence.rs:213-246` | ação | `Act/Cite/Propose/Abstain`; `answer=None` se abstém | O(1) | rationale |

Notas exatas:

- O certificado da coerência tem `energy = 0.0` e `gap = support` (confiança),
  **não** o gap do solver. O certificado do solver é outro (`ExpertOutput.certificate`)
  e é o único exposto na resposta HTTP (1967-1978).
- `contested` força `Cite`, mas **não entra em `contradictions`**: o detalhe só é
  empilhado no caso sem dominância (167-173); `contradictions = details.len()` (233).
  Conflito dominado é invisível na telemetria (A5).
- `Certificate::decide` trata `128` como garantia social (154), registrado na memória
  como aceito por AGENTS.md. O problema é **quem** concede 128 sem corroboração (A2).

### 2.8 Saída, telemetria e recibo

| # | Local | Função | Estruturas / dados | Custo | Alocações |
|---|---|---|---|---|---|
| 7 | `src/api/mod.rs:1966` | telemetria | contadores do agente → bus | O(1) | JSON |
| 7 | `src/api/mod.rs:1979-2030` | resposta | action, answer, confidence, support, consensus, authority, contradictions, steps, experts, rationale, certificate | O(resposta) | Vec + JSON |
| 7 | `src/api/mod.rs:848-915` | `write_reply` | `Reply::{Json, JsonBytes, Sse}` | O(corpo) | serialização |

`[D5]` A rota `/v1/aether/agent` **não** emite recibo/digest (`receipt_v2` só existe em
`/v1/aether/verdict`, 2500-2724) nem faz drenagem assíncrona: a resposta é síncrona no
worker.

### 2.9 Variante `/v1/chat/completions` (onde `nl_out` vive)

Se o "agente" considerado for o chat, o caminho é outro: `chat`
(`api/mod.rs:3120-3219`) → `evidence_for` (3470-3522) → `run_trio_turn`
(`agent/bus.rs:64-120`) → `ParserPort` → `ToolAgent::solve`
(`tool_agent.rs:264-349`) → `certify_utterance` (`nl_out.rs:52-83`) →
`attach_contract` (`api/mod.rs:3291-3363`). É aqui que entram T-NL-IN/T-HITL/T-NL-OUT,
HITL e `CertifiedUtterance`. O recibo fica na rota de veredito.

---

## 3. Divergências entre o rastro descrito e o código

| ID | O que se afirma | O que o código mostra |
|---|---|---|
| **E1** | Consulta PLH por shard (`24 shards × ≤ 48 fatos`) no roteamento. | `PlhMemory`/`hot_query` só aparecem em `core/phase_language.rs:1384-1398` e em `tests/e1_language_gate.rs:118, 133, 283, 479, 487`. A rota HTTP usa `FhrrStore` plano (`experts.rs:198-221`) e recall lexical no SGDB (`experts.rs:762`). O PLH está validado isoladamente, **não integrado**. |
| **E2** | `SelfField::should_abstain` dispara a abstenção no fluxo do pedido. | Só é chamado em `predict.rs:261-280`; `Task::Predict` não é construída pela rota `/agent`. |
| **E3** | Sondas horizontais sob orçamento (`TOOL_PROBE_BUDGET_DEFAULT`). | `AbdSession::investigate` (`abd.rs:171-197`) só é alcançado por `AetherAgent::investigate_abstention` (`mod.rs:819-846`), que **não tem callers** em `src/` nem em `tests/`. O orçamento é usado em `abd.rs:181` e no `ToolAgent` (`planner.rs:122`), não na rota `/agent`. |
| **E4** | `ScopeLedger` append-only com merge-on-read e `SameTickDifferentDigest`. | `ScopeLedger` é `Vec` append-only com índice por escopo (`knowledge_bridge_f1.rs:637-644`) e leitura por **argmax**, sem merge (`724-794`). `SameTickDifferentDigest` é do `S0Snapshot::reconcile` (`s0_snapshot.rs:295-303`). O `FusionLedger::commit_run` faz `supersede` do registro antigo quando a mesma chave/escopo/camada muda de payload, preservando um gist (`knowledge_fusion.rs:206-235`). São três contratos distintos. |
| **E5** | Recibo/digest e drenagem assíncrona na saída do agente. | O recibo v2 está em `/v1/aether/verdict` (`api/mod.rs:2500-2724`); a rota `/agent` responde de forma síncrona com um objeto JSON. |
| **E6** | `bound` do token protege o acesso. | Na tarefa única de `/agent`, `bound` é ignorado (só o pipeline o consome, 1894). O `MemoryExpert` usa escopo fixo `(1,0,1)` (`experts.rs:740`). |

---

## 4. Tabela de diagnóstico

Legenda: **A** autoridade/proveniência · **B** concorrência/custo · **C** cálculo
redundante · **D** suspeita verificada.

### A. Autoridade e proveniência

| ID | Sev. | Local | Achado | Proposta exata |
|---|---|---|---|---|
| **A1** | **Alta** | `experts.rs:788-796` (793); `client.rs:283-308` (302-306) | `MemoryExpert` usa `hit.authority` **sem cap**. `TextHit::parse` confia no campo do hit até 255, enquanto `PhaseDoc::from_json` aplica `Authority::from_untrusted_text` (`wire.rs:132-139`). Texto de memória é dado não confiável e deveria ter teto 120 (`authority.rs:8, 41-44`). Com 128+ e `gap=support`, `Certificate::decide` devolve `Act`. | Aplicar `Authority::from_untrusted_text(...)` em `TextHit::parse` (fonte) e em `authority_from_explain` (`experts.rs:708-732`). Gate: hit de memória com `authority:255` **nunca** produz `Act`; adicionar caso em `tests/agent_certificate_authority.rs`. |
| **A2** | **Alta** | `experts.rs:250-260` (257); `certificate.rs:153-162`; `provenance.rs:108-126` | `TransplantExpert` concede **128** com uma única cadeia. A escada diz 128 = corroborado por ≥2 cadeias independentes, e `corroborate` não é chamado nesse caminho (só em `backbone.rs:330-337`, `abstract_backtrack.rs:319,362`, `quasi_qi/giso.rs:125`). Como `decide` trata 128 como garantia social, um lookup FHRR isolado pode gerar `Act`. | Trocar para `LEARN_AUTH_CAP` (120) até haver corroboração real; ou construir `Witness`es e chamar `corroborate` antes de atribuir 128. Gate: Transplant com uma fonte → `Propose`, nunca `Act`. |
| **A3** | **Alta** | `api/mod.rs:1880-1963` (bound só em 1894); `experts.rs:740`; `api/mod.rs:2086-2094` | `bound` (organismo do token) é ignorado na tarefa única. `MemoryExpert` usa escopo fixo `(1,0,1)`. Token de outro organismo lê a memória do organismo 1 — viola o isolamento R8 que o resto da borda aplica (`scope_allowed`, 1067-1072). | Mínimo: em `agent_route`, se a tarefa é `Memory` e `bound = Some(o)` com `o != 1`, responder `403 forbidden`. Estrutural: `Task::Memory { query, scope }` e `MemoryExpert` usar o escopo do contexto; ou reconstruir o agente por escopo. Gate: `tests/api_agent.rs` com token organismo 2 → 403. |
| **A4** | **Média** | `api/mod.rs:1551-1557`; `1674-1704` | `/v1/aether/remember` e `/v1/aether/forget` aceitam `authority:255` do corpo **sem** o segredo HITL (por desenho documentado: "ledger local confiável"). Se a borda estiver exposta por rede, um cliente com token comum escreve 255. | Exigir `hitl_authorized` para `>= 200` também nas rotas de ledger **quando** há token de auth configurado; ou restringir a rota a loopback. Gate: token comum + `authority:255` → 403 (ou 96). |
| **A5** | **Média** | `coherence.rs:153-173`, `233` | `contradictions` = só grupos **sem** vencedor. Conflito com fonte dominante vira `Cite` mas não é contado. Telemetria subestima conflitos. | Campo `contested_groups` em `CoherenceResult`, incrementado em todo `contested`, exposto no JSON de `/agent`. Gate: autoridades 200/100 → `action=cite`, `contradictions=1`. |
| **A6** | **Baixa** | `api/mod.rs:1967-1978` | Só o **primeiro** certificado de expert é publicado (`find_map`). | Coletar `Vec` de certificados e devolver `"certificates": [...]` (aditivo). |

### B. Concorrência e custo

| ID | Sev. | Local | Achado | Proposta exata |
|---|---|---|---|---|
| **B1** | **Alta** | `api/mod.rs:1956-1963`; `experts.rs:762`; `client.rs:71-74, 416-446` | O `Mutex` do agente é segurado durante `MemoryExpert` (rede SGDB, timeout 2 s × retries). Todos os workers serializam atrás do mesmo shard; um SGDB lento congela a rota inteira. É o mesmo head-of-line blocking já corrigido para `ApiState`/`SgdbEdge` (556-560). | `agent_mux.try_lock()` → `503 agent_busy` em vez de bloquear; e/ou para `Task::Memory`, fazer o recall no shard `SgdbEdge` (próprio Mutex) **antes** de entrar no agente, entregando os hits prontos. Gate: SGDB mock offline + 2 requisições concorrentes → a segunda não espera a primeira. |
| **B2** | **Média** | `router.rs:106-109, 137` | No servidor (sem `learn`), `selected` enche até 256 e cada pick faz `drain(..1)` = memmove de 255 elementos. | Poda amortizada: ao atingir o teto, `drain(..SELECTED_PENDING_MAX/2)`. Ou só registrar seleção quando houver caminho de aprendizado (`path.is_some()` / flag do host). Gate: 2.000 selects sem update → tempo estável e `selected ≤ 256` (o teste 287-298 já cobre o teto). |
| **B3** | **Média** | `experts.rs:560-568` | `SolverExpert` reconstrói solver, `RelaxOutcome` e `Array3` a cada chamada (n ≤ 64 na borda, 2115). | Cachear `(n, solver, out)` no expert e reutilizar quando `n` e `steps` não mudarem. Gate: duas chamadas com o mesmo n → 0 alocações no segundo `infer` (allocator de auditoria). |
| **B4** | **Baixa** | `agent/mod.rs:716-720`; `coherence.rs:100-103` | `Vec<f32>` de probes por passo; merge reclona todas as claims a cada passo. | Como são 6 especialistas, usar `[f32; 6]`/Vec reutilizado; no merge, agrupar por referência (`&Claim`) e clonar só os vencedores. Gate: mesmo resultado de coerência com contador de alocações menor. |

### C. Cálculo redundante

| ID | Sev. | Local | Achado | Proposta exata |
|---|---|---|---|---|
| **C1** | **Média** | `experts.rs:569-570`; `certificate.rs:208-236, 244-247`; `thermodynamic_solver.rs:97-98, 402, 514` | `SolverExpert` chama `certificate::energy` (O(N²)) recomputando o que `out.best_energy[0]` já contém (`best_energy == H(states)`, doc 97-98), e `certificate::local_gap` (O(N²)) que **aloca um `Vec`** (`field`, 225-236). | Trocar `energy` por `out.best_energy[0]` (documentando que `certificate::energy` usa outra ordem de soma e difere em ULPs) e usar `local_gap_with` com scratch pré-alocado (`certificate.rs:251-268`). Alternativa mais forte: `descend` já termina com `g = J s`; calcular o gap em O(N) e devolver `(e, gap)` por um método novo. Gate: mesmo certificado dentro de ULP e 0 alloc no `infer` repetido. |
| **C2** | **Média** | `thermodynamic_solver.rs:675-691, 795-818` | Se o polimento não bate `H(s0)`, a fuga testa **N** vizinhos, cada um com `descend` completo (O(N² + flips·N) e `row_energy` O(N²) no fim) → **O(N³)** no pior caso por quadro. | Limitar a fuga (parar no primeiro vizinho que bata `H(s0)`, ou orçar `N/4` tentativas) e/ou retornar `row_energy` só do melhor. A fuga é heurística de qualidade, não garantia; documentar gate de qualidade antes/depois. |
| **C3** | **Baixa** | `thermodynamic_solver.rs:596-612` | `std(J)` é recalculado a cada `relax` sobre n² elementos. No organismo, J é fixo por quadro — O(N²) redundante a cada frame (≈1/400 do custo quando steps=400). | Cachear `c0` por impressão digital de J (ou receber `c0` no `IsingLandscape`); invalidar quando J muda. Gate: mesmo resultado bit-a-bit e `c0` computado uma vez em 100 quadros. |
| **C4** | **Baixa** | `thermodynamic_solver.rs:176-194, 408-422` | O caminho multi-batch de `relax_into` aloca ~14 `Vec` por chamada (`split_chunks` ×12 + `chunks`), apesar do contrato "zero alocação" (33-35). Com `batch=1` cai no caminho serial (345-405) e não aloca. | Pré-alocar os `Vec` de chunk em `new` (o batch é fixo) ou usar arrays de pilha com `threads ≤ batch`. Gate: `alloc_invariants` com batch > 1. |

### D. Suspeitas do pedido — verificadas

| ID | Suspeita | Resultado | Evidência |
|---|---|---|---|
| **D1** | FFT duplicada em `wave_interference` / `closed_loop_organism` | **NÃO reproduzida** | `dispatch` grava `spec_in` e marca `spec_in_valid` (`wave_interference.rs:485-488`); `compute_spectral_entropy` reusa o espectro quando `spec_in_valid && len == n && spec_in_len == l` (641-647). O organismo chama `forward_into` e depois a entropia (`closed_loop_organism.rs:474-481`): uma única FFT por janela. |
| **D2** | Recálculo de energia em `thermodynamic_solver` | **Parcialmente real** | Dentro do solver, `descend` devolve `row_energy` (817) e a fuga paga por vizinho (C2); fora dele, `SolverExpert` recomputa energia e gap (C1). |
| **D3** | Alocações evitáveis fora do `step_into` | **Confirmado** | C1 (`local_gap` aloca `Vec`), B3 (solver/outcome/Array3 por chamada), B4 (probes/claims). No `step_into` do organismo os buffers são reusados (`closed_loop_organism.rs:352-364`; `run_with` reusa um `OrganismFrame`, 670-677). |
| **D4** | "`#![deny(unsafe_code)]` permanece ativo" | **Verdadeiro na raiz, falso como invariante absoluto** | `lib.rs:19` tem `deny`, mas há `allow` por módulo: `transducer_host.rs:6`, `core/core_topology.rs:24`, `core/gpu/mod.rs:19`, `core/silicon_entropy.rs:29`, `core/spsc_ring.rs:15`, `core/sindy_jit.rs:47` (6 módulos). `deny` (não `forbid`) permite isso de propósito (`lib.rs:16-18`). Se a invariante é "nenhum unsafe no caminho crítico", ela precisa excluir `spsc_ring` e `silicon_entropy` ou ser reescrita. |

---

## 5. Recálculo proposto (Passo B, após aprovação)

Ordem de menor risco:

1. **A1 + C1** — autoridade de memória e remoção de recálculo; mudanças locais, gates existentes.
2. **A2 + A3** — escada do Transplant e escopo do token; mudam decisão, exigem gate novo.
3. **B1 + B2** — lock do agente e poda do router; medir antes/depois.
4. **B3 + C3 + C4** — workspaces; exigem contador de alocação.
5. **E1-E3** — ligar PLH/SelfField/ABD; mudança arquitetural, só com decisão explícita.

Prova planejada:

```bash
cargo clippy --all-targets --features api -- -D warnings
cargo test --features api --test api_agent
cargo test --features api --test agent_certificate_authority
cargo test --features api,agent --test alloc_invariants
cargo test --features api --test f1_knowledge_bridge_gate
cargo test --features api --test e2c2_roof_dual_gate
cargo test --features api --test agent_abd_gate
python tools/claims_gate.py
```

Métricas antes/depois a entregar: alocações por requisição (allocator de auditoria),
tempo p50/p99 da rota `/agent` por tipo de tarefa (Fact/SAT/QUBO/Memory), contenção do
shard do agente (2 clientes concorrentes) e contagem de `selected` no router.

---

## 6. O que não foi feito

- Nenhum arquivo de código foi editado.
- Nenhum build, teste, benchmark ou gate foi executado; não há medição de latência
  nesta auditoria.
- Não foram propostas mudanças em E1-E5: são decisões de arquitetura, não correções.
- A auditoria cobre a rota `/agent` e os módulos do Anexo A; não é uma revisão de todo
  o repositório.

---

## Anexo A — Arquivos lidos

```text
AGENTS.md
src/lib.rs
src/api/mod.rs
src/agent/mod.rs
src/agent/experts.rs
src/agent/router.rs
src/agent/coherence.rs
src/agent/provenance.rs
src/agent/degradation.rs
src/agent/abd.rs
src/agent/epistemic_budget.rs
src/agent/nl_out.rs
src/agent/risk_policy.rs
src/agent/planner.rs
src/agent/tool_agent.rs
src/agent/bus.rs
src/core/authority.rs
src/core/certificate.rs
src/core/verdict.rs
src/core/self_field.rs
src/core/phase_language.rs
src/core/fhrr.rs
src/core/presolve.rs
src/core/thermodynamic_solver.rs
src/core/active_inference.rs
src/core/wave_interference.rs
src/core/knowledge_fusion.rs
src/core/knowledge_bridge_f1.rs
src/core/s0_snapshot.rs
src/knowledge/sgdb/ledger.rs
src/knowledge/sgdb/client.rs
src/knowledge/sgdb/wire.rs
src/simulation/closed_loop_organism.rs
src/platform/cadence.rs
```

## Anexo B — Contagens de linhas (referência)

```text
3810  src/api/mod.rs
 866  src/agent/mod.rs
 877  src/agent/experts.rs
 288  src/agent/router.rs
 295  src/agent/coherence.rs
 202  src/agent/provenance.rs
 173  src/agent/degradation.rs
 270  src/agent/abd.rs
  54  src/agent/epistemic_budget.rs
 162  src/agent/nl_out.rs
 260  src/agent/risk_policy.rs
 681  src/knowledge/sgdb/ledger.rs
 876  src/knowledge/sgdb/client.rs
1361  src/core/phase_language.rs
 666  src/core/fhrr.rs
 723  src/core/self_field.rs
 605  src/core/active_inference.rs
1321  src/core/presolve.rs
 793  src/core/thermodynamic_solver.rs
 278  src/core/certificate.rs
 431  src/core/verdict.rs
 540  src/core/knowledge_fusion.rs
 752  src/core/wave_interference.rs
 691  src/simulation/closed_loop_organism.rs
```

## Anexo C — Resumo executivo

1. **A rota `/agent` não executa o cérebro epistêmico descrito**: PLH, SelfField e ABD
   estão validados isoladamente (testes/CLI), mas não ligados ao pedido HTTP.
2. **A escada de autoridade tem duas brechas altas**: memória textual sem cap (A1) e
   Transplant com 128 sem corroboração (A2) — ambas podem produzir `Act`.
3. **O escopo do token não isola a memória na tarefa única** (A3).
4. **O lock do agente serializa rede e inferência** (B1).
5. **Recálculo de energia confirmado em parte** (C1-C2); **FFT duplicada não
   confirmada** (D1).
```
