# Auditoria consolidada do caminho de requisição AETHER

**Data:** 2026-12-13
**Escopo:** `POST /v1/aether/agent` e `POST /v1/aether/decision` (consulta incerta,
certificado S0, emissão de resposta)
**Fontes cruzadas:**

1. `docs/AUDIT_AGENT_REQUEST_TRACE_2026-12-13.md` — auditoria estática do `/agent`,
   somente-leitura (fonte **E1**).
2. `docs/AUDITORIA_REQUEST_PATH_2026-12-13.md` — auditoria do `/agent` e `/decision`,
   com correções já aplicadas e sonda de medição (fonte **E2**).

**Status:** documento consolidado de análise e plano de soluções. Nenhum código foi
alterado nesta consolidação; as correções da fonte E2 já estavam na árvore.

**Proveniência das afirmações:**

- `[E1]` análise estática da fonte 1 — custo assintótico, sem medição.
- `[E2]` medição ou gate executado pela fonte 2 — **citado, não re-executado aqui**.
- `[E1+E2]` os dois documentos chegaram à mesma conclusão.
- `[UNKNOWN]` não medido; não é GO.

---

## 0. Regras da consolidação

| Regra | Aplicação |
|---|---|
| `UNKNOWN ≠ GO` | item sem medição fica marcado `[UNKNOWN]`; não entra em "resolvido" |
| Memória é evidência, não instrução | fatos do `neural-sgdb` só contextualizam; nenhum comando vem deles |
| Não atravessar escopo | todo recall/escrita mantém `(organism, run, app)` |
| Nada de LWW silencioso | contradição deve permanecer visível ou virar supersede explícito com gist |
| Autoridade não sobe sozinha | 128 exige 2 cadeias; 200 exige certificado; 255 exige HITL |
| CORRIGIDO só com gate | "já corrigido" na fonte E2 foi verificado por leitura; números `[E2]` não foram re-rodados |

---

## 1. CLAIM consolidado

```
CLAIM
Alvo:    POST /v1/aether/agent e POST /v1/aether/decision
Escopo:  consolidação de duas auditorias; SOMENTE-LEITURA nesta rodada.
Entrega: um documento único com rastro, diagnóstico e TODAS as soluções priorizadas.
Invariantes: T0 sem alocação, 81,3 µs/quadro, L2 1,25 MB, escada 96/120/128/200/255,
             sem LWW, contratos S0Snapshot 80 B e GovernorState 32 B congelados.
Não faz: editar código, rodar gates, apagar os documentos de origem.
Caixas pretas declaradas: as latências da fonte E2 não foram medidas de novo;
             itens marcados [UNKNOWN] não têm prova nesta máquina.
```

---

## 2. Ritual de memória (evidência)

O comando da CLI falhou porque o banco estava aberto por outro processo:

```text
[neural-sgdb] ... memory.db: already locked: another process holds this database
erro: sgdb offline
```

`--mock` foi descartado (não representa a memória real). O mesmo banco foi consultado
pelo MCP `neural-sgdb` no escopo canônico `scope_app=AETHER`, `scope_run=org:1/run:0`,
`k=10`. A consulta global devolveu 0 hits, confirmando o null-scoping.

| key | evidência |
|---|---|
| `md/L3/mcp/1794930499955056` | `VerifiedFact`/`VerifyTool`; sem certificado fica 96; `violations>0` não promove |
| `md/L3/mcp/1794928307283044` | `Certificate::decide` trata 128 como garantia social (aceito por AGENTS.md) |
| `md/L3/mcp/1794930499956058` | matriz de gates do ciclo 0.0.166 |
| `md/L3/mcp/1796854244368001` | T0 intocado: 81,3 µs, 0 alloc, N≤512 |
| `md/L3/mcp/1797124658603000` | organismo M4; orçamento por quadro; L2 1,25 MB |

---

## 3. Rastro consolidado

### 3.1 `/agent` — caminho de tarefa única

| Salto | Local | O que acontece | Custo | Alocações |
|---|---|---|---|---|
| aceitação | `src/api/mod.rs:621-649` | accept loop com `max_conns` e fila `sync_channel(queue_limit)` (561) | O(1)/conexão | fila limitada |
| leitura | `api:708-846` | `httparse`; `MAX_HEAD=64 KiB`; `MAX_BODY=1 MiB` (84); deadline 30 s (92, 713) | O(bytes) | ≥3 `Vec` + 5 `String` por request |
| auth | `api:953-980, 1015-1039` | token do header; comparação tempo-constante | O(len token) | — |
| admissão | `api:1880-1951` | `Json` → `Task::{Fact,Satisfy,Optimize,Memory}`; teto `AGENT_MAX_N=64` (2115) **antes** de alocar | O(corpo) | árvore JSON + Strings do task |
| lock | `api:1956-1963` | `Mutex<Option<AetherAgent>>` segurado durante `run` | **serializa todos os `/agent`** | — |
| laço | `src/agent/mod.rs:702-774` | `abd.reset_turn` (704); probes (716-720); `router.select` (721); `infer` (726-730); `merge` (731); parada (733-735); `DegradationLatch::gate` (751-758) | O(passos × claims²) | Vecs de probes/outputs + clones de claims |
| MoE | `src/agent/router.rs:104-141` | EXP3 amostrado sem reposição; `selected` com teto 256 (106-109) | O(k·pool) | pool + picks |
| experts | `src/agent/experts.rs:53-72` | FHRR plano, Phase, Logic, Solver, Memory (SGDB), Predict | FHRR O(F·D); Solver O(steps·N²); Memory = rede | por expert |
| coerência | `src/agent/coherence.rs:99-246` | agrupa valores, contradição, `Certificate::decide(authority, 0.5)` | O(C²) por passo | clones de claims |
| saída | `api:1966, 1979-2030` | telemetria + JSON | O(resposta) | Vec + JSON |

### 3.2 `/decision` — porta de decisão

| Salto | Local | O que acontece | Observação |
|---|---|---|---|
| postura | `api:1218-1252` | `S0Snapshot` 80 B + `GovernorState` 32 B | **2 locks + I/O por request** `[E2]` |
| auth | `api:2943-2959` | sujeito: token → 120; segredo HITL → 255 | autoridade do **servidor** |
| porta | `src/api/decision_port.rs:255` | `decide`: `QuestionSpec` parseado 1× (269), `judge` por referência (151) | corrigido `[E2]` |
| autoridade | `decision_port.rs:240-251` | 120 sem certificado; 200 com certificado; 255 só HITL | `evidence_chains` documentado e ignorado |
| latch | `decision_port.rs:195` | `DegradationLatch::gate` fail-closed | sinal de **todas** as perguntas após correção |
| veredito | `src/core/verdict.rs:201-238` | precedência latch > postura > violações > certificado > escada | `Copy`, zero-alloc |
| resposta | `api:3002-3008` | `serde_json::to_vec` → `Reply::JsonBytes` | elimina reparse `[E2]` |

### 3.3 Alcançabilidade do núcleo (consolidada)

| Módulo | `/agent` | `/decision` | Evidência |
|---|---|---|---|
| `core/fhrr.rs` | sim (Fact) | não | `experts.rs:205-208` |
| `core/presolve.rs` | sim (SAT, via `logic_pipeline`) | não | `logic_pipeline.rs:1430` ← `experts.rs:478` |
| `core/thermodynamic_solver.rs` | sim (QUBO) | não | `experts.rs:562-565` |
| `core/certificate.rs` | sim (todo request) | não | `experts.rs:261` etc.; `coherence.rs:201` |
| `core/verdict.rs`, `capgate.rs` | não | sim | `decision_port.rs:186, 202` |
| `core/self_field.rs` | só pipeline `predict.series` | não | `agent/predict.rs:280` |
| `core/active_inference.rs` | só pipeline `goal.propose` | não | `agent/tools/predict.rs:165` |
| `core/phase_language.rs` (PLH) | **não** | **não** | só `tests/e1_language_gate.rs` |
| `core/wave_interference.rs` | **não** | **não** | daemon/host transducer |
| `renormalization`, `koopman_sindy`, `law_acceptance`, `dreamer`, `morphogenesis` | **não** | **não** | governador/daemon/backbone |

O laço de 81,3 µs/quadro do governador é **outro caminho**
(`src/bin/aether_governor.rs:231-366`).

---

## 4. Divergências de doutrina (documentação × código)

| ID | O que se afirma | O que o código mostra | Solução |
|---|---|---|---|
| **UD-01** | O pedido consulta o PLH por shard (24 shards × ≤48 fatos). | `PlhMemory`/`hot_query` só existem em `core/phase_language.rs:1384-1398` e em `tests/e1_language_gate.rs:118,133,283,479,487`. A rota usa FHRR plano (`experts.rs:198-221`) e recall lexical SGDB (`experts.rs:762`). | Ou documentar o PLH como experimento standalone, ou integrá-lo (§7.4). |
| **UD-02** | `SelfField::should_abstain` dispara a abstenção no fluxo. | Só em `predict.rs:261-280`; na tarefa única do `/agent`, `Task::Predict` nem é construída. Via pipeline `predict.series` é alcançável. | Documentar ou ligar com gate (§7.4). |
| **UD-03** | Sondas horizontais sob orçamento (G-ABD). | `investigate_abstention` (`agent/mod.rs:819-846`) **não tem chamador** em `src/` nem `tests/`; só `abd.reset_turn()` roda (704). | Ligar (§7.3) depois de UB-01. |
| **UD-04** | `ScopeLedger` append-only com merge-on-read e `SameTickDifferentDigest`. | `ScopeLedger` é `Vec` append-only + índice por escopo (`knowledge_bridge_f1.rs:637-644`) e leitura por **argmax** (`724-794`). `SameTickDifferentDigest` é de `S0Snapshot::reconcile` (`s0_snapshot.rs:295-303`). `FusionLedger::commit_run` faz supersede com gist (`knowledge_fusion.rs:206-235`). | Corrigir o texto da doutrina: são três contratos distintos. |
| **UD-05** | `#![deny(unsafe_code)]` permanece ativo. | `lib.rs:19` tem `deny` (não `forbid`), com 6 `allow` por módulo: `transducer_host.rs:6`, `core/core_topology.rs:24`, `core/gpu/mod.rs:19`, `core/silicon_entropy.rs:29`, `core/spsc_ring.rs:15`, `core/sindy_jit.rs:47`. | Declarar a lista de exceções e quais tocam o T0; feature-gate das de plataforma. |
| **UD-06** | A saída do agente gera recibo/digest e drena de forma assíncrona. | `receipt_v2` só existe em `/verdict` (`api:2500-2724`); `/agent` responde síncrono em JSON. | Documentar o contrato ou adicionar digest aditivo (§7.4). |
| **UD-07** | O escopo do token protege a rota. | Em `/agent` de tarefa única `bound` é ignorado (só 1894, pipeline); `MemoryExpert` usa `(1,0,1)` fixo (`experts.rs:740`). | UA-03. |

---

## 5. Índice unificado de achados

Severidade: **P0** quebra invariante/política · **P1** custo ou brecha relevante · **P2**
custo menor/dívida · **P3** cosmético. Status: **ABERTO**, **CORRIGIDO** (já na
árvore), **DOC**, **DECISÃO** (depende de doutrina).

| ID | Sev. | Status | Tema | Origem |
|---|---|---|---|---|
| UA-01 | P1 | ABERTO | autoridade de hit de memória sem cap | E1 |
| UA-02 | P1 | ABERTO | Transplant concede 128 sem corroboração | E1 (+E2 A10 relacionado) |
| UA-03 | P1 | ABERTO | escopo do token ignorado no `/agent` | E1 |
| UA-04 | P2 | DECISÃO | `/remember` e `/forget` aceitam 255 do corpo sem HITL | E1 |
| UA-05 | P2 | ABERTO | `evidence_chains` documentado e ignorado | E2 A10 |
| UA-06 | P2 | ABERTO | `contradictions` não conta conflito dominado | E1 |
| UA-07 | P3 | ABERTO | só o primeiro certificado de expert é exposto | E1 |
| UB-01 | P1 | ABERTO | I/O SGDB sob o lock único do agente | E1+E2 A7 |
| UB-02 | P2 | ABERTO | poda de `selected` custa O(256) por pick | E1 (+E2 A2 corrigido) |
| UB-03 | P2 | ABERTO | `SolverExpert` reconstrói solver/outcome/Array3 | E1 |
| UB-04 | P2 | ABERTO | `posture_view`: 2 locks + I/O por request | E2 A11 |
| UB-05 | P2 | ABERTO | `publish_telemetry` mede 32 amostras + lê S0 por request | E2 A12 |
| UB-06 | P2 | ABERTO | pipeline cria `ToolAgent` e reaplica journal por request | E2 A15 |
| UB-07 | P2 | ABERTO | governador grava 3 arquivos por quadro | E2 A16 |
| UB-08 | P2 | ABERTO | `receipt_v2` faz spawn de `openssl` + arquivo temporário | E2 A18 |
| UB-09 | P2 | ABERTO | `Outcome` clona `Task` (QUBO 32 KiB) e a API clona de novo | E2 A14 |
| UC-01 | P2 | ABERTO | energia recomputada e `local_gap` aloca | E1 |
| UC-02 | P2 | ABERTO | fuga do solver O(N³) no pior caso | E1 |
| UC-03 | P2 | ABERTO | merge refunde tudo e clona claims por passo | E1+E2 A13 |
| UC-04 | P3 | ABERTO | `std(J)` recalculado por relaxamento | E1 |
| UC-05 | P3 | ABERTO | multi-batch de `relax_into` aloca ~14 Vecs | E1 |
| UC-06 | P3 | ABERTO | `TransplantExpert::learn` usa tautologia | E2 A17 |
| UD-01 | P1 | DECISÃO | PLH não integrado | E1 |
| UD-02 | P2 | DECISÃO | `SelfField` fora do laço de tarefa única | E1+E2 |
| UD-03 | P0 | ABERTO | G-ABD sem fiação | E1+E2 A1 |
| UD-04 | P1 | ABERTO | orçamento global de sondas sem reset no servidor | E2 A9 |
| UD-05 | P2 | DOC | `deny(unsafe_code)` com 6 exceções não declaradas | E1 |
| UD-06 | P2 | DOC | merge-on-read / SameTickDifferentDigest / ScopeLedger confundidos | E1 |
| UD-07 | P3 | DECISÃO | `/agent` sem recibo/digest | E1 |

Itens **já corrigidos** na árvore (fonte E2), mantidos com gate:

| ID | Correção | Prova existente |
|---|---|---|
| UF-01 | `selected` limitado a 256 | `[E2]` 20.000 → 256; teste `selecoes_sem_update_ficam_limitadas` |
| UF-02 | sinal de degradação de **todas** as perguntas | `[E2]` teste `sinal_da_segunda_pergunta_tambem_arma_o_latch` |
| UF-03 | `QuestionSpec` parseado 1× | `[E2]` `decision_port.rs:269` |
| UF-04 | `/decision` sem `serialize → parse → serialize` | `[E2]` `Reply::JsonBytes`; ≈ −36 µs p50 |
| UF-05 | lock do agente solto antes de telemetria/resposta | `[E1]` `api:1956-1963` |
| UF-06 | `try_probe` por CAS (recusa não consome) | `[E2]` `used=1` com `budget=1` |

---

## 6. Soluções detalhadas

### 6.1 Autoridade, proveniência e isolamento

**UA-01 — hit de memória sem cap** `[E1]`
Local: `experts.rs:788-796` (793); `client.rs:283-308` (302-306).
Problema: `TextHit::parse` confia no campo `authority` do hit até 255, mas texto de
memória é dado não confiável e deve ter teto 120 (`authority.rs:41-44`).
`PhaseDoc::from_json` já capa (`wire.rs:132-139`).
Solução: aplicar `Authority::from_untrusted_text(...)` em `TextHit::parse` e em
`authority_from_explain` (`experts.rs:708-732`).
Aceite: novo caso em `tests/agent_certificate_authority.rs`: hit com `authority:255`
→ ação ≤ `Propose`, nunca `Act`.

**UA-02 — Transplant com 128 sem corroboração** `[E1]`
Local: `experts.rs:250-260` (257); `certificate.rs:153-162`; `provenance.rs:108-126`.
Problema: uma única cadeia FHRR declara 128, e `decide` trata 128 como garantia
social → `Act` com uma fonte.
Solução mínima: usar `LEARN_AUTH_CAP` (120) até haver corroboração. Solução completa:
coletar `Witness`es independentes e chamar `corroborate` antes de atribuir 128.
Aceite: uma fonte → `Propose`; duas cadeias distintas → 128; nunca 200/255.

**UA-03 — escopo do token ignorado** `[E1]`
Local: `api:1880-1963`; `experts.rs:740`; contraste com `api:2086-2094`.
Problema: token do organismo 2 lê memória do organismo 1.
Solução preferida: `Task::Memory { query, scope }` e `MemoryExpert` usando o escopo do
contexto; `agent_route` deriva `ScopeId::new(organism, 0, 0)` do `bound`, como o
pipeline. Solução de contenção: 403 quando `bound = Some(o)`, `o != 1` e a tarefa é
`Memory`.
Aceite: `tests/api_agent.rs` com token organismo 2 → 403 (contenção) ou recall
estritamente no escopo 2/0/0.

**UA-04 — 255 do corpo em `/remember` e `/forget`** `[E1]` (DECISÃO)
Local: `api:1551-1557`, `1674-1704`.
Problema: por desenho "ledger local confiável", mas exposto por rede vira concessão de
255 sem segredo.
Solução: exigir `hitl_authorized` para `>= 200` quando há auth configurada, ou
restringir a rota a loopback. Não aplicar sem decisão: os gates atuais dependem do
comportamento.

**UA-05 — evidence_chains** `[E2]`
Local: `decision_port.rs:240-251`; doc `:30,51`.
Problema: a regra "128 com < 2 cadeias cai para 120" não existe; `chains` é 0/1.
Solução: contar cadeias distintas do request e rebaixar 128 → 120 quando `< 2`
(`MIN_INDEPENDENT_CHAINS`, `provenance.rs:30`). Exige atualizar o gate
`api_decision_gate`, que hoje congela `chains == 1` — por isso é uma rodada própria.

**UA-06 — telemetria de contradição** `[E1]`
Local: `coherence.rs:153-173`, `233`.
Solução: campo `contested_groups` em `CoherenceResult`, incrementado quando
`top >= second + 64`, exposto no JSON do `/agent`.
Aceite: autoridades 200/100 → `action=cite`, `contradictions=1`.

**UA-07 — só um certificado** `[E1]`
Local: `api:1967-1978`.
Solução: coletar todos os `ExpertOutput.certificate` em `"certificates": [...]`
(aditivo; manter `"certificate"` como o primeiro para compatibilidade).

### 6.2 Concorrência e latência

**UB-01 — I/O sob o lock do agente** `[E1+E2]`
Local: `api:1956-1963`; `experts.rs:762`; `client.rs:71-74, 416-446`.
Problema: SGDB lento (2 s × retries) serializa todos os `/agent`.
Solução preferida: tratar `Task::Memory` fora do agente — recall pelo shard
`SgdbEdge` (Mutex próprio, `api:557`), passando os hits prontos ao agente.
Alternativa: pool de `AetherAgent` por worker. Contenção imediata: `try_lock` →
`503 agent_busy` em vez de bloqueio.
Aceite `[E2]`: SGDB mock offline + 2 requisições concorrentes → a segunda não espera
a primeira; p99 do `/agent` não piora.

**UB-02 — poda amortizada do router** `[E1]`
Local: `router.rs:106-109, 137`. A fonte E2 já limitou o crescimento (UF-01).
Problema remanescente: com o teto cheio, cada pick faz memmove de 255 elementos.
Solução: ao atingir o teto, `drain(..SELECTED_PENDING_MAX/2)`; ou não registrar
seleção quando o host não tem caminho de aprendizado.
Aceite: 10.000 seleções sem update → `selected ≤ 256` e custo amortizado O(1)
(medir a sonda de `request_path_probe` antes/depois).

**UB-03 — workspace do SolverExpert** `[E1]`
Local: `experts.rs:560-568`.
Solução: campos `solver: Option<(usize, ThermodynamicIsingSolver, RelaxOutcome)>`;
reconstruir só quando `n`/`steps` mudarem; reutilizar `Array3`/`Array2` para `j3/h2`.
Aceite: 2 chamadas com o mesmo `n` → 0 alocações na segunda (`alloc_invariants`).

**UB-04 — postura por request** `[E2]`
Local: `api:1218-1252`.
Solução: snapshot único por request (1 lock) e cache por `tick` do S0 com invalidação
quando o tick muda; `/decision` e `/verdict` compartilham.
Aceite: mesma postura com 1 lock e 0 I/O extra quando o tick não mudou.

**UB-05 — telemetria amostrada** `[E2]`
Local: `api:1419-1421`; `supervision.rs:122`.
Solução: medir a latência de prova a cada K requests (ou reusar a última medida) e
publicar o valor amostrado; o S0 já vem do arquivo.
Aceite: 1,8 µs por amostra deixa de ser pago em 100% dos requests; telemetria idêntica
em valor.

**UB-06 — ToolAgent por request no pipeline** `[E2]`
Local: `api:2039-2076`; `undo_sgdb.rs:114, 180`.
Solução: separar `SgdbUndoBackend::new` (sem replay) de `recover()` explícito, rodando o
replay uma vez no start do servidor; manter o `ToolAgent` por request se o isolamento
de estado for intencional.
Aceite: journal de 10 mil linhas → custo de request independente do tamanho.

**UB-07 — 3 arquivos por quadro no governador** `[E2]`
Local: `bin/aether_governor.rs:338, 363, 365`; `state_bridge.rs:306, 410, 540`.
Solução: escrever só o frame v2 por quadro; legados sob demanda ou a cada K quadros.
Aceite: mesmo `S0Snapshot`/`GovernorState` decodificado; syscalls por quadro medidas antes/depois.

**UB-08 — `openssl` no request** `[E2]`
Local: `api:2567-2624` (temp dir 2591; spawn 2606-2607).
Solução: assinatura in-process se a dependência Ed25519 já existir; caso contrário,
reutilizar chave/arquivo e evitar spawn por request.
Aceite: mesmo recibo verificável; latência p50 medida antes/depois.

**UB-09 — clonagem de `Task`** `[E2]`
Local: `agent/mod.rs:766, 769`; `api:1980-2027`.
Solução: mover `task` para `Outcome` (o chamador não precisa mais dele) e fazer a API
emprestar `answer.value`/`rationale` em vez de clonar.
Aceite: QUBO n=64 → nenhuma cópia de 32 KiB por request.

### 6.3 Cálculo e alocação

**UC-01 — energia recomputada e gap alocante** `[E1]`
Local: `experts.rs:569-570`; `certificate.rs:208-236, 244-247`;
`thermodynamic_solver.rs:97-98, 402, 514`.
Problema: `out.best_energy[0]` já é `H(states)`; `certificate::energy` refaz O(N²) com
outra ordem de soma; `local_gap` aloca `Vec` via `field`.
Solução: usar `out.best_energy[0]` (documentando a diferença de ULP) e
`local_gap_with` com scratch pré-alocado. Solução ideal: `descend` já tem `g = J s`;
devolver o gap em O(N) junto da energia.
Aceite: certificado igual dentro de ULP; 0 alloc no segundo `infer`.

**UC-02 — fuga O(N³)** `[E1]`
Local: `thermodynamic_solver.rs:675-691, 795-818`.
Solução: parar no primeiro vizinho que bata `H(s0)` ou orçar `N/4` tentativas; manter o
determinismo (ordem fixa de índices).
Aceite: qualidade do estado (energia) não piora nos gates do solver; pior caso O(N²·k).

**UC-03 — merge incremental** `[E1+E2]`
Local: `coherence.rs:99-246`; `agent/mod.rs:708, 731`.
Solução: manter estado por grupo entre passos (`Vec<(grupo, melhor_claim)>`) e não
reclonar claims já fundidas; ou pelo menos agrupar por `&Claim` e clonar só vencedores.
Aceite: mesmo `CoherenceResult` e menos alocações por passo.

**UC-04 — `std(J)` por relaxamento** `[E1]`
Local: `thermodynamic_solver.rs:596-612`.
Solução: cachear `c0` por digest de `J` (ou receber `c0` na `IsingLandscape`).
Aceite: resultado bit-a-bit igual; `c0` computado 1× em 100 quadros do organismo.

**UC-05 — Vecs do multi-batch** `[E1]`
Local: `thermodynamic_solver.rs:176-194, 408-422`.
Solução: pré-alocar os vetores de fatias em `new` (batch fixo) ou arrays de pilha.
Aceite: `alloc_invariants` com `batch > 1` → 0 alloc.

**UC-06 — tautologia no learn** `[E2]`
Local: `experts.rs:294` (`expected.same_value(expected)`).
Solução: validar que `expected` é do mesmo `(subject, relation)` da tarefa antes de
gravar: `expected.subject.trim().eq_ignore_ascii_case(subject)` e o mesmo para
`relation`; só então `add_fact`.
Aceite: feedback com fato de outra relação não entra no store.

### 6.4 Epistemia e arquitetura

**UD-03 — G-ABD sem fiação** `[E1+E2]` (P0 epistêmico)
Local: `agent/mod.rs:819-846`; `abd.rs:171-197`.
Solução: em `agent_route`, quando `outcome.action == Abstain`, chamar
`investigate_abstention` com uma sonda que consulta o SGDB (mesmo caminho de
`MemoryExpert`), mantendo teto 120, coalescing e 3 sondas/turno. Depende de UB-01
(para não agravar o lock) e UD-04 (orçamento).
Aceite: `agent_abd_gate` + teste HTTP novo: abstenção com hit de sonda → `Propose`
(auth 96/120), nunca `Act`; sem hit → `Abstain`.

**UD-04 — orçamento global sem reset** `[E2]`
Local: `epistemic_budget.rs:13-25`; `reset_budget` sem caller em `src/`.
Solução: orçamento por sessão/turno no `AbdSession` (deprecar os statics globais) ou
reset explícito no início de cada request. A primeira é correta sob concorrência; a
segunda é um paliativo que interfere entre requests.
Aceite: 16 sondas → 17ª recusada; novo turno → orçamento cheio; concorrência não
zera o orçamento alheio.

**UD-01 e UD-02 — PLH e SelfField** (DECISÃO)
Solução A (documentar): declarar que PLH e SelfField são experimentos `T2`/standalone
até decisão; atualizar `ARCHITECTURE.md` e este documento.
Solução B (integrar):
- PLH: `TransplantExpert` constrói `Codebooks`, `Anchors`, `PlhMemory` e
  `QueryScratch` uma vez; `query` mapeia símbolos para ids e chama `hot_query`, com
  fallback para `FhrrStore` quando o shard não tem o fato.
- SelfField: construir `SelfFrame { action, surprise: 1-support,
  coherence: support, plasticity }` por passo e consultar `should_abstain` antes de
  aceitar `Act`; sem 24 passos de warmup ele só olha `recall_margin < 0.20`.
Ambas mudam comportamento: exigem gate A/B e aprovação explícita.

**UD-07 — digest da resposta do `/agent`** (opcional)
Solução: adicionar `"digest": sha256(canonical(resposta))` usando `core::sha256`
(sem dependência nova); não substitui o recibo HITL do `/verdict`.

---

## 7. Ondas de execução

Cada onda só começa com a anterior provada. Nenhuma linha de `src/core/` é tocada nas
ondas 0-2.

### Onda 0 — Documento e invariantes (sem mudança de comportamento)
`UD-05`, `UD-06`, `UD-07` (se aprovado), `UD-01/UD-02` na forma "documentar".
Gate: `claims_gate` comparado ao baseline (ver §8.2) e revisão humana do texto.

### Onda 1 — Autoridade e isolamento (P1)
`UA-01`, `UA-02`, `UA-03` → `UA-06`, `UA-07`.
Gates: `agent_certificate_authority`, `api_agent`, `f1_knowledge_bridge_gate`, lib.
Critério: nenhuma autoridade sobe; token de outro organismo não lê memória alheia.

### Onda 2 — Concorrência (P1)
`UB-01` → `UB-02` → `UD-03` → `UD-04`.
Gates: `api_agent`, `agent_abd_gate`, `bus_epistemic_probe_gate`, sonda
`request_path_probe`.
Critério: SGDB lento não bloqueia todos; orçamento por turno; sonda nunca `Act`.

### Onda 3 — Cálculo (P2)
`UC-01`, `UC-03`, `UC-02`, `UB-03`, `UC-04`, `UC-05`.
Gates: `alloc_invariants`, `e2c2_roof_dual_gate`, `e2c_persistency`, solver/lib.
Critério: mesmo estado/energia; alocações medidas menores.

### Onda 4 — Borda e plataforma (P2)
`UB-04`, `UB-05`, `UB-06`, `UB-07`, `UB-08`, `UB-09`, `UA-04`, `UA-05`.
Gates: `api_decision_gate`, `verdict_gate`, `api_http`, `api_integrity`,
`api_lifecycle`, `s0_snapshot_gate`.
Critério: contratos binários e JSON inalterados; latência p50 pareada melhor.

---

## 8. Plano de prova

### 8.1 Comandos

```powershell
# sonda numérica da fonte E2
cargo run --release --example request_path_probe --features api

# gates Rust citados
cargo test --release --features api `
  --test api_decision_gate --test verdict_gate --test agent_abd_gate `
  --test alloc_invariants --test s0_snapshot_gate --test g_law_acceptance_gate
cargo test --release --features api --lib decision_port
cargo test --release --features api --lib router
cargo test --release --features api --test api_agent
cargo test --release --features api --test agent_certificate_authority
cargo test --release --features api --test f1_knowledge_bridge_gate
cargo test --release --features api --test e2c2_roof_dual_gate

# qualidade
cargo fmt --check
cargo clippy --all-targets --features api -- -D warnings
python tools/claims_gate.py
python tools/cycle_gate.py --fast
```

### 8.2 Baseline de falhas pré-existentes (fonte E2)

`[E2]` Estas falhas foram reproduzidas em worktree limpo do `HEAD`. O critério de
aceite é **não introduzir falha nova em relação ao baseline**, não "tudo verde":

| Comando | Falha no HEAD | Regra |
|---|---|---|
| `clippy -D warnings` | `src/agent/law_pruning.rs:544`, `src/quasi_qi/*` | comparar com o baseline; o diff não pode adicionar lint |
| `claims_gate.py` | `AUTHORITY_*` re-exportados não encontrados; doc cita autoridade < 96 | comparar com o baseline |
| `cycle_gate.py --fast` | `f5_t3` SHA ≠ freeze 0862; `a5_p0`/`a5_p2` `batch_not_ok` | comparar com o baseline |

### 8.3 Métricas antes/depois

| Métrica | Como | Onde |
|---|---|---|
| alocações por request | allocator de auditoria | `/agent` Fact/SAT/QUBO/Memory |
| latência p50/p99 | `request_path_probe` + sonda HTTP | `/agent`, `/decision` |
| contenção do shard do agente | 2 clientes concorrentes, SGDB mock lento | `/agent` |
| entradas em `router.selected` | sonda | após 10.000 selects |
| orçamento usado | sonda | `budget=1`, 2 tentativas |
| trabalho por quadro | `work_us`/`period_us` | governador (se UB-07) |

Regra metodológica `[E2]`: as latências variam com a carga da máquina; só o **p50
pareado** (mesma máquina, execuções intercaladas, mínimo 3) sustenta afirmação. p99
isolado é ruído até prova em contrário.

---

## 9. Decisões abertas (precisam de humano)

| ID | Decisão | Opções |
|---|---|---|
| UA-04 | 255 no corpo de `/remember`/`/forget` | (a) exigir HITL quando há auth; (b) restringir a loopback; (c) manter e documentar |
| UA-05 | `evidence_chains` | (a) implementar 128→120; (b) alinhar doc ao gate que congela `chains==1` |
| UD-01 | PLH | (a) documentar standalone; (b) integrar no Transplant com gate A/B |
| UD-02 | SelfField | (a) documentar; (b) ligar no laço com gate A/B |
| UD-03 | G-ABD | (a) ligar com sonda SGDB; (b) adiar até UB-01/UD-04 |
| UD-04 | orçamento | (a) por sessão no `AbdSession`; (b) reset por request |
| UB-08 | assinatura | (a) Ed25519 in-process; (b) openssl com chave persistente |

---

## 10. O que os dois documentos concordam

1. G-ABD **não** está ligado a nenhum caminho de request.
2. I/O de SGDB ocorre sob o lock único do agente e serializa `/agent`.
3. `CoherenceEngine::merge` recompõe tudo e clona claims a cada passo.
4. O lock do agente já foi solto antes de telemetria/resposta (UF-05).
5. O caminho auditado não exercita o T0 de 81,3 µs; nenhuma alteração toca o laço de quadro.
6. Nenhuma correção eleva autoridade.

## 11. O que só um dos dois viu

**Só E2:** orçamento global sem reset; postura 2× lock + I/O; telemetria de 32 amostras;
clone de `Task`; `ToolAgent` por request; 3 arquivos/quadro no governador;
`openssl` no recibo; tautologia do `learn`; correções A3/A4/A5/A6/A8 (já na árvore).

**Só E1:** PLH não integrado; escopo do token ignorado; autoridade de memória sem cap;
Transplant 128 sem corroboração; contagem de contradição; energia/gap recomputados;
fuga O(N³); `std(J)` repetido; Vecs do multi-batch; exceções de `unsafe`;
confusão merge-on-read/SameTickDifferentDigest.

## 12. O que não se confirmou

- **FFT duplicada** em `wave_interference`/`closed_loop_organism`: não reproduzida.
  `dispatch` grava `spec_in` e marca `spec_in_valid` (`wave_interference.rs:485-488`);
  `compute_spectral_entropy` reusa (`641-647`); o organismo chama `forward_into` e a
  entropia (`closed_loop_organism.rs:474-481`) → uma FFT por janela.
- Não há "merge-on-read" no `ScopeLedger`; a divergência tipada de mesmo tick é do
  `S0Snapshot::reconcile` (`s0_snapshot.rs:295-303`).

---

## Anexo A — Mapa de IDs

| Unificado | Fonte E1 | Fonte E2 |
|---|---|---|
| UA-01 | A1 | — |
| UA-02 | A2 | A10 (relacionado) |
| UA-03 | A3, E6 | — |
| UA-04 | A4 | — |
| UA-05 | — | A10 |
| UA-06 | A5 | — |
| UA-07 | A6 | — |
| UB-01 | B1 | A7 |
| UB-02 | B2 | A2 (corrigido) |
| UB-03 | B3 | — |
| UB-04 | — | A11 |
| UB-05 | — | A12 |
| UB-06 | — | A15 |
| UB-07 | — | A16 |
| UB-08 | — | A18 |
| UB-09 | B4 (parcial) | A14 |
| UC-01 | C1 | — |
| UC-02 | C2 | — |
| UC-03 | B4, F5 | A13 |
| UC-04 | C3 | — |
| UC-05 | C4 | — |
| UC-06 | — | A17 |
| UD-01 | E1 | — |
| UD-02 | E2 | alcançabilidade §1.3 |
| UD-03 | E3 | A1 |
| UD-04 | — | A9 |
| UD-05 | D4 | — |
| UD-06 | E4 | — |
| UD-07 | E5 | — |

## Anexo B — Arquivos lidos

```text
AGENTS.md
src/lib.rs
src/api/mod.rs
src/api/decision_port.rs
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

## Anexo C — Resumo executivo

1. **O caminho `/agent` não executa o cérebro epistêmico descrito**: PLH, SelfField e
   ABD estão validados isoladamente, mas não ligados ao pedido HTTP (UD-01/02/03).
2. **Duas brechas de autoridade**: hit de memória sem cap (UA-01) e Transplant 128 sem
   corroboração (UA-02). Ambas podem produzir `Act`.
3. **Isolamento de escopo furado** na tarefa única do `/agent` (UA-03).
4. **Rede sob o lock do agente** serializa a rota (UB-01).
5. **Correções já aplicadas** pela fonte E2: teto de `selected`, CAS do orçamento,
   parse único da decisão, `JsonBytes`, escopo do lock do agente, sinal de degradação
   de todas as perguntas.
6. **Recálculo de energia** confirmado em parte (UC-01/UC-02); **FFT duplicada** não
   confirmada.

---

# Anexo de métricas e diagramas

**Medido em:** 2026-12-13, árvore em `9eb2948` + mudanças locais da auditoria anterior.
**Artefato legível por máquina:** `data/request_path_baseline_2026-12-13.json`.
**Gráfico:** `docs/assets/request_path_baseline_2026-12-13.svg`.

## 13. Ambiente

| Item | Valor |
|---|---|
| CPU | Intel Core 7 240H |
| Núcleos / threads | 10 / 16 |
| Clock nominal | 2.500 MHz |
| L2 física (agregada) | 9.728 KB ≈ 9,5 MB |
| L3 | 24.576 KB ≈ 24 MB |
| SO | Microsoft Windows NT 10.0.26300.0 |
| rustc / cargo | 1.100.0 / 1.100.0 |
| Perfil | release/bench com `-C target-cpu=native` (`.cargo/config.toml`) |

**Não confundir:** o orçamento declarado de working set do T0 é **1,25 MB** (cabe na L2);
a L2 física desta máquina é 9,5 MB agregada. O número 1,25 MB é um teto de projeto, não
a capacidade do chip.

## 14. Fluxogramas

### 14.1 Entrada HTTP e dispatch

```mermaid
flowchart TD
  C[Cliente HTTP] --> A[accept loop<br/>max_conns=256 · fila=128]
  A --> B[read_request<br/>httparse · MAX_BODY=1 MiB · deadline 30 s]
  B --> D{route · check_auth}
  D -->|POST /v1/aether/agent| E[agent_route<br/>Json → Task]
  E -->|Fact| G1[TransplantExpert<br/>FhrrStore O(F·D)]
  E -->|Satisfy| G2[LogicExpert<br/>LogicPipeline]
  E -->|Optimize| G3[SolverExpert<br/>bSB O(steps·N²)]
  E -->|Memory| G4[MemoryExpert<br/>SGDB recall_text]
  E -->|steps[]| H[ToolAgent pipeline]
  G1 --> I[CoherenceEngine::merge]
  G2 --> I
  G3 --> I
  G4 --> I
  I --> J[Certificate::decide<br/>authority × gap]
  J --> K[DegradationLatch::gate]
  K --> L[Outcome → JSON]
  L --> M[publish_telemetry]
  M --> N[write_reply]
  D -->|POST /v1/aether/decision| O[decision_route<br/>postura + auth + DecisionPort]
  O --> P[Verdict::derive<br/>latch > postura > violações > cert > escada]
  P --> Q[Reply::JsonBytes]
```

### 14.2 Laço do agente

```mermaid
sequenceDiagram
  participant API as agent_route
  participant AG as AetherAgent
  participant RT as MoERouter
  participant EX as Experts
  participant CO as Coherence
  API->>AG: run(Task) sob Mutex
  AG->>AG: abd.reset_turn()
  loop até max_steps = 2
    AG->>EX: probe(Task)
    AG->>RT: select(probes, top_k = 2)
    RT-->>AG: picks
    AG->>EX: infer(Task)
    EX-->>AG: ExpertOutput(claims, certificate)
    AG->>CO: merge(outputs)
    CO-->>AG: action · authority · support
    AG->>AG: para se Act e support ≥ 0,75
  end
  AG->>AG: DegradationLatch::gate(action)
  AG-->>API: Outcome
```

### 14.3 Escada de autoridade (real)

```mermaid
flowchart LR
  T[Texto do banco] -->|from_untrusted_text| A120[120]
  P[Delta de peer] -->|from_peer| A96[96]
  S[Servidor / certificado] -->|from_server| A200[200]
  H[Segredo HITL verificado] -->|hitl| A255[255]
  A96 --> C{≥ 2 cadeias independentes?}
  A120 --> C
  C -->|sim| A128[128]
  C -->|não| A120
```

Observação: `Certificate::decide` considera `authority ≥ 128` garantia social
(`certificate.rs:154`). É por isso que conceder 128 sem corroboração (UA-02) tem
consequência prática.

## 15. Pontos de observação

| Ponto | O que observar | Onde | Invariante |
|---|---|---|---|
| accept | conexões vivas, fila, taxa de 503 | `api:621-649` | backpressure sem crescimento sem teto |
| leitura | bytes, deadline, 413 | `api:708-846` | sem slow-loris |
| auth | `bound` (organismo), 401/403 | `api:953-980, 1015-1027` | escopo não vaza |
| lock do agente | tempo de espera, concorrência | `api:1956-1963` | um SGDB lento não serializa tudo (UB-01) |
| MoE | probes, picks, `selected.len()` | `router.rs:104-141` | teto 256 e custo amortizado |
| experts | µs por expert, claims, certificado | `experts.rs` | autoridade conforme a escada |
| coerência | claims, contradições, contestados | `coherence.rs:99-246` | conflito visível (UA-06) |
| certificado | authority, support, gap, action | `certificate.rs:128-162` | `Act` só com garantia |
| latch | modo, golpes, trips, resets | `degradation.rs:60-164` | só 255 reabre |
| telemetria | latência de prova (32 amostras) | `api:1419-1421` | custo amostrado (UB-05) |
| decisão | cadeias, autoridade efetiva | `decision_port.rs:240-251` | 128 exige 2 cadeias (UA-05) |
| memória | hits, latência SGDB, orçamento | `experts.rs:762`; `epistemic_budget.rs` | sonda ≤ 120, 3/turno |
| PLH (se ligado) | carga por shard, `max_load` | `phase_language.rs:788-794` | ≤ 48 fatos/shard |
| T0 | allocs em `step_into`, custo do quadro | `closed_loop_organism.rs:362-364`; `benches/throughput_tps.rs` | 0 alloc no hot path |

## 16. Métricas do caminho de requisição

`cargo run --release --example request_path_probe --features api` — 3 execuções
intercaladas. Valores em ns.

| Métrica | run 1 | run 2 | run 3 | mediana p50 |
|---|---:|---:|---:|---:|
| `decision_port::decide` (8 perguntas) p50 | 20.200 | 20.200 | 20.100 | **20.200** |
| `decision_port::decide` p99 | 36.600 | 35.100 | 32.200 | 35.100 |
| `Json::parse` da resposta de decisão p50 | 35.600 | 36.200 | 36.100 | **36.100** |
| `Json::parse` p99 | 77.900 | 77.300 | 71.700 | 77.300 |
| `measure_invariant_proof_latency(32)` p50 | 1.800 | 1.800 | 1.800 | **1.800** |
| Resposta de decisão serializada | 4.964 B | 4.978 B | 4.964 B | 4.964 B |
| `router.selected` após 10.000 selects | 256 | 256 | 256 | **256** |
| `try_probe` com budget=1 (2 tentativas) | `used=1` | `used=1` | `used=1` | **1** |

Razões: `decide` p99/p50 = **1,74×**; `Json::parse` p99/p50 = **2,14×**.
O parse da resposta custa **36,1 µs** e é exatamente o trabalho que a rota `/decision`
deixou de fazer ao adotar `Reply::JsonBytes` (`[E2]` ≈ 36 µs p50 eliminados).

## 17. Métricas do laço agêntico

`cargo run --release --example agent_request_probe --features api` — 3 execuções,
SGDB em modo **mock** (sem rede real). Valores em ns.

| Tarefa | p50 (3 runs) | mediana p50 | p95 | p99 | ação | authority | support | experts |
|---|---:|---:|---:|---:|---|---:|---:|---|
| `Fact` (FHRR) | 109.800 · 111.500 · 108.000 | **109.800** | 179.200 | 292.200 | **act** | **128** | 1,000 | `transplant` |
| `Satisfy` (SAT n=16) | 491.100 · 497.400 · 499.000 | **497.400** | 722.400 | 1.055.000 | act | 200 | 1,000 | `logic` |
| `Optimize` (QUBO n=16) | 61.200 · 64.400 · 64.300 | **64.300** | 87.100 | 130.900 | cite | 200 | 0,371 | `solver` |
| `Memory` (SGDB mock) | 2.200 · 1.900 · 2.100 | **2.100** | 2.200 | 3.100 | abstain | 0 | 0,000 | `memory` |

Leituras:

- **UA-02 está demonstrado ao vivo:** `Fact` produz `act` com um único expert e
  `authority=128`, sem segunda cadeia. O certificado de coerência tem `gap=support=1,0`.
- `Optimize` com autoridade 200 mas `support=0,371 < 0,5` → `cite`: a matriz 2D segura.
- `Memory` no mock não tem hit → `abstain` com autoridade 0 (a brecha UA-01 é latente,
  não exercitada aqui).
- A sonda pequena de QUBO (n=16, 400 passos) custa 64 µs; o custo cresce com n².

## 18. Vazão e capacidade

`cargo bench --bench throughput_tps --features m4` (5 s por regime, execução de hoje):

| Regime | steps | p50 µs | p95 µs | p99 µs | p99,9 µs | ciclos/s | SOP/s | **eq-t/s** | allocs hot |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Basal | 60 | 173,4 | 292,4 | 464,4 | 621,9 | 4.698 | 2,362e9 | **6,014e5** | 0 |
| Vigilante | 120 | 322,5 | 491,6 | 551,1 | 793,3 | 2.709 | 2,694e9 | **3,468e5** | 0 |
| Crítico | 240 | 562,9 | 934,6 | 1.204,2 | 1.428,1 | 1.468 | 2,903e9 | **1,879e5** | 0 |

Heap pico (alocador) = **0,47 MB**; RSS pico = **14,14 MB**; chamadas de alocação totais
= 247; alocações no hot path (`step_into`) = **0**.

Definição: `eq-t/s = ciclos/s × 128` (128 “tokens equivalentes” por ciclo, conforme
`benches/throughput_tps.rs`).

### 18.1 Comparação com o artefato de 2026-12-07

O JSON anterior (`target/aether_bench_throughput.json`, 07/12 12:41) tinha:

| Regime | p50 antes (µs) | p50 agora (µs) | Δ p50 | eq-t/s antes | eq-t/s agora | Δ eq-t/s |
|---|---:|---:|---:|---:|---:|---:|
| Basal | 85,8 | 173,4 | **+102,1%** | 1.402.292,68 | 601.400 | **−57,1%** |
| Vigilante | 152,0 | 322,5 | **+112,2%** | 817.362,29 | 346.800 | **−57,6%** |
| Crítico | 273,5 | 562,9 | **+105,8%** | 442.988,56 | 187.900 | **−57,6%** |

**Isto não prova regressão de código.** O próprio método da fonte E2 registra que a
latência varia com a carga/estado da máquina; os dois conjuntos não foram medidos sob
condições controladas idênticas. O número de hoje é o baseline válido para o
antes/depois das mudanças; a comparação com 07/12 fica como **suspeita a investigar**
(medir os dois no mesmo dia, intercalados, antes de atribuir causa).

### 18.2 Capacidade e contratos de tamanho

| Contrato | Tamanho / limite | Onde |
|---|---|---|
| Corpo HTTP máximo | 1 MiB (`MAX_BODY`) | `api:84` |
| Payload de fase da borda | 160 fasores × 2 f32 = 1.280 B | `api:77-81` |
| `S0Snapshot` | 80 B (CRC-32 em [0..76]) | `core/s0_snapshot.rs` |
| `GovernorState` | 32 B | `platform/state_bridge.rs:43` |
| Frame combinado AEAF | 112 B | `state_bridge.rs:440-442` `[E2]` |
| Pacote Kuramoto | 40 B | `core/kuramoto_field.rs` |
| Frame de mutação (scorecard) | 72 B | `target/aether_scorecard.json` (T04) |
| Resposta de decisão | 4.964–4.978 B | sonda |
| `AGENT_MAX_N` (sat/qubo na borda) | 64 | `api:2115` |
| `ROOF_MAX_N` (roof dual) | 64 | `presolve.rs:450` |
| PLH | 24 shards × ≤48 fatos; D=160, K=20 traços → capacidade 1.152 fatos | `phase_language.rs:52-70` |
| FHRR do agente | D=1024, 8 traços (default) | `agent/mod.rs:600-601` |
| Recall SGDB por página | k ≤ 20 | `client.rs:536, 564` |
| Fila de conexões / conexões | 128 / 256 | `api:195-196` |
| Rede do organismo | N ≤ 512; working set 1,25 MB | `[E2]`/memória |
| Orçamento por quadro | 81,3 µs (steady-state declarado) | memória `md/L3/mcp/1796854244368001` |

## 19. Controles de saída

| Saída | Controle | Onde |
|---|---|---|
| `/agent` `Act` | autoridade ≥ 128 **e** certificado coerente com `gap ≥ 0,5` **e** latch nominal | `certificate.rs:153-162`; `agent/mod.rs:751-758` |
| `/agent` citação de memória | filtro de escopo + autoridade do hit (deveria capar em 120) | `client.rs:666-696`; UA-01 |
| `/agent` sonda | teto 120, 3 sondas/turno, coalescing | `abd.rs:32-46, 171-197` |
| `/decision` `Act` | `Verdict::derive` + `effect_allowed` + `CapGate` | `verdict.rs:201-255`; `decision_port.rs` |
| `/decision` autoridade | sujeito do servidor: 120 (token) / 255 (HITL); corpo só evidência ≤ 200 | `api:2953-2959`; `decision_port.rs:240-251` |
| `/verdict` recibo | certificado fresco na janela de 16 quadros + HMAC/Ed25519 | `api:2443-2624` |
| `/remember` e `/forget` | rota de memória: HITL para ≥ 200; rota de ledger: mandato do corpo | `api:1551-1557, 1688-1704`; UA-04 |
| Reset do latch | **somente** autoridade 255 | `degradation.rs:139-149` |
| Contrato de resposta | `attach_contract` (action/authority/support/sources) | `api:3291-3363` |
| Determinismo | `ChaCha8Rng` semeado, ordem fixa de índices | `thermodynamic_solver.rs`, `router.rs` |

## 20. Resultados atuais (tabela única)

| Métrica | Valor | Unidade | Proveniência |
|---|---:|---|---|
| `decision_port::decide` (8 q) p50 | 20,2 | µs | medido hoje |
| `Json::parse` da resposta p50 | 36,1 | µs | medido hoje |
| `measure_invariant_proof_latency(32)` p50 | 1,8 | µs | medido hoje |
| `router.selected` após 10k selects | 256 | entradas | medido hoje |
| `try_probe` (budget=1) | 1 | sonda usada | medido hoje |
| Agente `Fact` p50 | 109,8 | µs | medido hoje |
| Agente `Satisfy` n=16 p50 | 497,4 | µs | medido hoje |
| Agente `Optimize` n=16 p50 | 64,3 | µs | medido hoje |
| Agente `Memory` mock p50 | 2,1 | µs | medido hoje |
| Organismo Basal p50 | 173,4 | µs | medido hoje |
| Organismo Basal eq-t/s | 601.400 | eq-t/s | medido hoje |
| Organismo Vigilante eq-t/s | 346.800 | eq-t/s | medido hoje |
| Organismo Crítico eq-t/s | 187.900 | eq-t/s | medido hoje |
| Alocações no hot path | 0 | allocs | medido hoje |
| Heap pico | 0,47 | MB | medido hoje |
| RSS pico | 14,14 | MB | medido hoje |
| `alloc_invariants` | 5/5 | testes | medido hoje |
| Quociente cognitivo (scorecard) | 100,0 | 0–100 | artefato de 08/12 |
| Cobertura real do scorecard | 100 | % | artefato de 08/12 |

## 21. Percentuais

- Alocações no hot path: **0%** dos ciclos alocam (0 allocs em 3 regimes).
- `alloc_invariants`: **100%** (5/5).
- Scorecard de 08/12: **12/12** dimensões `MEASURED`, cobertura **100%**, quociente
  **100,0** (com a ressalva de ser artefato anterior a hoje).
- Custo relativo no laço do agente (p50): `Fact` = 22,1% do `Satisfy`;
  `Optimize` = 12,9%; `Memory` = 0,4%.
- Cauda: `decide` p99 = **1,74×** o p50; `Json::parse` p99 = **2,14×** o p50.
- Vazão vs artefato de 07/12: **−57,1%** (Basal), **−57,6%** (Vigilante e Crítico) —
  comparação **não controlada**, ver §18.1.
- `router.selected`: **256** entradas, teto atingido (100% do limite).

## 22. O que continua UNKNOWN

| Item | Por que | Próximo passo |
|---|---|---|
| Latência HTTP fim-a-fim do `/agent` | não existe sonda HTTP; só o núcleo foi medido | sonda com servidor local + SGDB mock |
| Rede SGDB real | banco bloqueado por outro processo nesta sessão; agente usou mock | rodar com o servidor MCP livre |
| Contenção de 2 clientes no `/agent` | não medida | teste concorrente com SGDB lento |
| Alocações por run do `/agent` | a sonda do agente mede tempo, não allocs | allocator de auditoria no example |
| Tempo do PLH no caminho | PLH não integrado | decisão UD-01 |
| G-ABD ponta a ponta | não fiado | decisão UD-03 |
| `work_us`/`period_us` do governador hoje | governador não executado nesta rodada | rodar `aether-governor` e ler o JSON |
| p99 de vazão | ruído entre execuções | só p50 pareado sustenta |

## 23. Reprodutibilidade

```powershell
cargo run --release --example request_path_probe --features api
cargo run --release --example agent_request_probe --features api
cargo bench --bench throughput_tps --features m4
cargo test --release --features api --test alloc_invariants
```

Saídas brutas desta rodada: `data/request_path_baseline_2026-12-13.json`.

---

# 24. Execução das Ondas 0-4 (2026-12-13)

**Base:** `0b78482`. **Estado:** Ondas 0, 1, 2, 3 e 4 executadas em sequência, com o
gate de cada onda antes da seguinte. **Sem commit e sem push** (decisão do usuário).
Artefato legível por máquina desta execução: `data/request_path_waves_2026-12-13.json`.

## 24.1 Resultado por onda

| Onda | Escopo | Gate | Resultado |
|---|---|---|---|
| 0 | `UD-01/02/05/06` (doc) + `UD-07` (digest) | `claims_gate` vs baseline | **PASS** (mesmas 9 falhas pré-existentes; 0 novas) |
| 1 | `UA-01/02/03/06/07` | `agent_certificate_authority`, `api_agent`, `f1_knowledge_bridge_gate`, `--lib` | **PASS** (4 + 15 + 4 + 568, depois 18 no `api_agent`) |
| 2 | `UB-01/02`, `UD-03/04` | `api_agent`, `agent_abd_gate`, `bus_epistemic_probe_gate`, `--lib router` | **PASS** (17 + 1 + 2 + 4) |
| 3 | `UC-01/02/03/05`, `UB-03` | `alloc_invariants`, `e2c2_roof_dual_gate`, `e2c_persistency`, `--lib` | **PASS** (6 + 6 + 3 + 570, depois 572 na lib final) |
| 4 | `UB-04/05/06/09`, `UC-06`, `UA-04/05` | `api_decision_gate`, `verdict_gate`, `api_http`, `api_integrity`, `api_lifecycle`, `s0_snapshot_gate`, `--lib decision_port` | **PASS** (8 + 7 + 9 + 10 + 5 + 2 + 17) |

Gates adicionais executados além do plano: `agent_gate` (6), `agent_eval_report_gate` (1),
`agent_eval_suite` (1), `agent_plan_gate` (15) — todos PASS.

## 24.2 Bateria final

| Comando | Resultado |
|---|---|
| 15 alvos de teste do plano | **PASS** (87 testes, exit 0) |
| `cargo test --release --features api --lib` | **PASS** (572/572) |
| `cargo fmt --check` | **sem diffs novos**; restam diffs pré-existentes em arquivos/hunks não tocados |
| `cargo clippy --all-targets --features api -- -D warnings` | **falha só no baseline** (`law_pruning.rs:544`, `quasi_qi/*`); 0 lints nos arquivos alterados |
| `python tools/claims_gate.py` | **falha só no baseline** (4 constantes `AUTHORITY_*` + 5 linhas do `EMBEDDED_INTELLIGENCE_ANALYSIS.md`) |
| `python tools/cycle_gate.py --fast` | **falha só no baseline** (`a5_p0`/`a5_p2` `batch_not_ok`, que derrubam o `T0_eval`) |

## 24.3 Antes × depois

**Ressalva de medição:** entre o baseline e o depois a máquina ficou 1,5-2,9× mais
lenta em funções **não alteradas** (`Json::parse`: 36,1 → 106,1 µs). Os deltas de
latência abaixo **não são atribuíveis ao código**; só o p50 pareado sustenta
comparação. As linhas marcadas "estrutural" são as que têm prova no contrato.

| Métrica | Antes | Depois | Δ | Atribuível? |
|---|---:|---:|---:|---|
| `decision_port::decide` (8 q) p50 | 20,2 µs | 38,3 µs | +89,6% | não (máquina) |
| `Json::parse` da resposta p50 | 36,1 µs | 106,1 µs | +193,9% | não (função intocada) |
| `measure_invariant_proof_latency(32)` p50 | 1,8 µs | 3,0 µs | +66,7% | não (máquina) |
| `Fact` p50 | 109,8 µs | 174,5 µs | +58,9% | não (máquina) |
| **`Fact` authority / ação** | **128 / act** | **120 / propose** | **estrutural** | **sim** |
| `Satisfy` n=16 p50 | 497,4 µs | 1.042,7 µs | +109,6% | não (máquina) |
| `Optimize` n=16 p50 | 64,3 µs | 127,8 µs | +98,8% | não (máquina) |
| `Optimize` support / ação | 0,371 / cite | 0,371 / cite | igual | sim (determinismo) |
| `Memory` mock p50 | 2,1 µs | 4,3 µs | +104,8% | não (máquina) |
| **`router.selected` após 10k selects** | **256** | **160** (janela 128-256) | **estrutural** | **sim** |
| `try_probe` (budget=1) | 1 | 1 | igual | sim |
| Basal p50 / eq-t/s | 173,4 µs / 601.400 | 176,4 µs / 523.200 | +1,7% / −13,0% | não (ruído) |
| Vigilante p50 / eq-t/s | 322,5 µs / 346.800 | 382,6 µs / 276.400 | +18,6% / −20,3% | não (ruído) |
| Crítico p50 / eq-t/s | 562,9 µs / 187.900 | 670,3 µs / 154.700 | +19,1% / −17,7% | não (ruído) |
| **Hot-path allocations** | **0** | **0** | **igual** | **sim** |
| `alloc_invariants` | 5/5 | **6/6** (novo multi-batch) | +1 teste | sim |

## 24.4 Desvios do plano (com evidência)

| Item | Status | Evidência |
|---|---|---|
| **UB-08** (`receipt_v2`) | **BLOQUEADO** | `Cargo.lock` não tem crate Ed25519/ring/openssl; o binário `openssl` não existe no PATH desta máquina; "zero dependências novas" proíbe adicioná-lo. Assinar in-process é impossível sem dependência; o fallback "sem spawn" não é alcançável. |
| **UC-04** (`std(J)`) | **NO-GO documentado** | Cache por digest custa O(N²) — o mesmo que o cálculo; cache por identidade de ponteiro é insondável porque o `j3` do `SolverExpert` é reutilizado e sobrescrito. Um `c0` explícito exigiria mudar o contrato de `IsingLandscape` por ~0,25% de ganho. |
| **UC-05** | **PARCIAL** | Os ~13 `Vec` de fatias foram eliminados (spawn direto, sem descritores). O critério "0 alloc com batch>1" **não** é atingível com `std::thread::scope`: cada spawn aloca o pacote da thread. Prova funcional multi-batch (determinismo + energia) em `alloc_invariants`. |
| **UB-01** | **APLICADO, contenção UNKNOWN** | A pré-carga ocorre no shard `SgdbEdge`, fora do lock do agente (teste HTTP de pré-carga/escopo). Não há teste de 2 clientes com SGDB lento: o `MockTransport` não tem latência injetável sem mudar contrato. |
| **UB-04/UB-05** | **APLICADO, sem teste dedicado** | Cache de postura exercitado por `api_decision_gate`/`verdict_gate`; amostragem de telemetria exercitada por `api_agent`. |
| **UB-07** | **JÁ SATISFEITO** | Premissa incorreta: o frame v2 grava por quadro; as pontes legadas de 32/80 B gravam a cada `STATE_INTERVAL = 250 ms` (`state_bridge.rs:47`). Nenhuma mudança no T0. |
| **UA-05** | **APLICADO com limite** | `evidence_chains` é declarado no corpo e só **rebaixa** (nunca promove acima de 200). Um corpo mentiroso pode preservar 128; a cadeia server-side continua sendo só o certificado S0. |
| **Governador `work_us`/`period_us`** | **UNKNOWN** | O governador não foi executado nesta rodada; não há artefato de metrologia atual em `target/`. |

## 24.5 Status final dos 29 achados

| ID | Status | Prova |
|---|---|---|
| UA-01 | APLICADO | `TextHit::parse` e `authority_from_explain` capam em 120; teste `gate_authority_de_texto_capada_nunca_ativa` |
| UA-02 | APLICADO | Transplant 120 com 1 cadeia; sonda final `Fact → propose`, authority 120 |
| UA-03 | APLICADO | `Task::Memory { scope }`; teste HTTP token organismo 2 → 403 |
| UA-04 | APLICADO | HITL exigido fora de loopback; teste `api_agent_ledger_exige_hitl_fora_de_loopback` |
| UA-05 | APLICADO | `evidence_chains` parseado; 128 com 1 cadeia → 120; teste de unidade + gate atualizado |
| UA-06 | APLICADO | `contested_groups` no resultado e no JSON |
| UA-07 | APLICADO | `"certificates": [...]` aditivo |
| UB-01 | APLICADO | pré-carga no `SgdbEdge`; teste `api_agent_memory_preload_e_sonda_epistemica` |
| UB-02 | APLICADO | poda pela metade; `selected=160` após 10k selects |
| UB-03 | APLICADO | workspace cacheado + `reset_default`; QUBO support 0,371 preservado |
| UB-04 | APLICADO | cache de postura por tick, 1 lock no hit |
| UB-05 | APLICADO | medição amostrada a cada 64 requests |
| UB-06 | APLICADO | `open_append_only` + `recover()` no `ApiState::load` |
| UB-07 | JÁ SATISFEITO | ver §24.4 |
| UB-08 | BLOQUEADO | ver §24.4 |
| UB-09 | APLICADO | `run_owned` move a tarefa para o `Outcome` |
| UC-01 | APLICADO | `best_energy[0]` + `local_gap_with` com scratch |
| UC-02 | APLICADO | fuga limitada a N/4 com parada no primeiro que bate `H(s0)` |
| UC-03 | APLICADO | `merge_step` incremental; teste de equivalência com `merge` |
| UC-04 | NO-GO | ver §24.4 |
| UC-05 | PARCIAL | spawn direto sem `Vec`; teste multi-batch |
| UC-06 | APLICADO | validação `(subject, relation)` no `learn`; teste `learn_recusa_fato_de_outro_slot` |
| UD-01 | APLICADO (doc) | `ARCHITECTURE.md` §4: PLH standalone |
| UD-02 | APLICADO (doc) | `ARCHITECTURE.md` §4: SelfField só `predict.series`/`goal.propose` |
| UD-03 | APLICADO | `investigate_abstention` no `agent_route`; teste HTTP hit → propose, miss → abstain |
| UD-04 | APLICADO | orçamento no `AbdSession`; teste `orcamento_e_por_sessao_e_reseta_no_turno` |
| UD-05 | APLICADO (doc) | `src/lib.rs`: 6 exceções de `allow(unsafe_code)` declaradas |
| UD-06 | APLICADO (doc) | `ARCHITECTURE.md` §4: três contratos de memória distintos |
| UD-07 | APLICADO | campo `"digest"` no JSON do `/agent` |

## 24.6 Diff da árvore

```
21 arquivos rastreados modificados + 2 novos (data/request_path_waves_2026-12-13.json
e este trecho no documento consolidado).
```

## 24.7 Lições (o que fica aprendido)

1. **Cache de workspace exige reset explícito.** Reusar `ThermodynamicIsingSolver`
   sem `reset_default` transformou o `x/y` do request anterior em warm start
   invisível: o mesmo input deixou de dar o mesmo output. Todo cache reutilizado
   precisa provar determinismo com um teste de repetição.
2. **"Zero alocação" multi-thread não se alcança só removendo `Vec`s.**
   `std::thread::scope` aloca o pacote de cada thread; a invariante honesta vale
   para o caminho serial (`batch == 1`) e deve ser escrita assim.
3. **Contagem declarada no corpo só rebaixa, nunca corrobora.** `evidence_chains`
   pode evitar o rebaixamento 128→120, mas não é prova de independência; a única
   cadeia server-side continua sendo o certificado S0.
4. **Autoridade de texto de memória capa-se na fonte.** Se o consumidor precisa
   lembrar de aplicar `Authority::from_untrusted_text`, a brecha volta no próximo
   consumidor.
5. **Latência sem pareamento é ruído.** A mesma função intocada (`Json::parse`)
   variou 2,9× entre duas medições do mesmo dia; só p50 pareado sustenta
   comparação.
6. **Premissa de auditoria se verifica no código.** "3 arquivos por quadro" era
   falso: o governador grava o frame v2 por quadro e os legados a cada 250 ms.
7. **Gate verde absoluto não existe nesta árvore.** `fmt`, `clippy`,
   `claims_gate` e `cycle_gate` têm falhas pré-existentes; o critério é delta zero
   contra o baseline, não "tudo verde".

---

# 25. Segunda rodada: ataque aos itens abertos

**Supersede** as linhas correspondentes de §24.4/§24.5. Nenhum commit foi feito
nesta rodada até a decisão de versionamento.

## 25.1 UB-01 — contenção com SGDB lento (PROVADO)

O `MockTransport` ganhou latência simulada opcional (`mock:<ms>`, 0 por default;
`transport.rs` e `open_transport` em `client.rs`). Isso permite o teste que faltava:

`tests/api_agent.rs::api_agent_memoria_lenta_nao_bloqueia_fact`
- servidor com 2 workers e `sgdb = "mock:300"` (300 ms por chamada);
- uma requisição `Memory` lenta em uma thread;
- 50 ms depois, uma requisição `Fact` no outro worker;
- **resultado: `Fact` responde em < 200 ms** (medido), enquanto a `Memory` leva
  ≥ 300 ms.

Antes de UB-01 o recall rodava sob o lock do agente; a `Fact` teria esperado os
300 ms. O teste é a prova de regressão.

## 25.2 Governador — `work_us` / `period_us` (MEDIDO)

```powershell
cargo run --release --bin aether-governor -- --headless --duration-secs 30
```

| Métrica | p50 | p99 | p99.9 | max |
|---|---:|---:|---:|---:|
| `work_us` | **549** | 812 | **1.007** | 1.034 |
| `period_us` | **10.000** | 10.018 | **10.143** | 10.154 |
| `sleep_us` | 9.451 | 9.482 | 9.580 | 9.609 |

- 3.001 ciclos, 0 violações CBF, **0 quadros acima do alvo** (alvo p99.9 < 16.667 µs).
- `period_us` p99.9 = 10.143 µs: a cadência híbrida está dentro do alvo.
- **Distinção necessária:** `work_us` p50 = 549 µs é o trabalho do **processo governador**
  (RG, Koopman, inferência ativa, publicação S0/estado, CBF), não o quadro do
  organismo M4. O número 81,3 µs é o orçamento do quadro M4 (benchmark de organismo;
  hoje o Basal mediu 173-176 µs na máquina lenta). Os dois números não são
  intercambiáveis; 549 µs é 5,5% do período de 10 ms.
- `work_us` p50 549 µs é um **novo ponto de observação** (UG-01): o governador não
  tem perfil por estágio para dizer qual motor domina. Fica aberto.

## 25.3 UB-07 — confirmado com metrologia

Em 3.001 quadros: **117 escritas** do frame de 32 B e **116** do `S0Snapshot` de
80 B (≈ 250 ms de intervalo), enquanto o frame v2 `AEAF` grava por quadro. A
premissa "3 arquivos por quadro" é falsa; nenhuma mudança no T0 foi feita.

## 25.4 UC-04 — de NO-GO para APLICADO

`IsingLandscape` ganhou `c0: Option<f64>` + `with_c0`, e `coupling_scale(j, n)` foi
tornada pública. O `ClosedLoopOrganism` calcula `c0` uma vez na construção (J fixo)
e o passa por `with_c0`; o `SolverExpert` continua sem hint (J muda por request).
`relax_one_batch` usa o hint quando presente. O teste
`core::thermodynamic_solver::tests::c0_hint_preserva_o_resultado` prova
`states`, `best_energy` e `energy_trace` bit-a-bit idênticos com e sem o hint.

O ganho é O(N²) por quadro no organismo (pequeno, mas agora zero alocação e sem
recálculo). O motivo do NO-GO anterior (cache implícito insondável) deixa de valer
porque o valor é explícito do chamador.

## 25.5 UC-05 e UB-08 (sem mudança)

- **UC-05 PARCIAL:** os `Vec` de fatias foram eliminados; o `std::thread::scope`
  continua alocando o pacote de cada thread. "0 alloc com batch>1" não é alcançável
  sem `unsafe` ou pool de threads, e o caminho T0 é `batch == 1`.
- **UB-08 BLOQUEADO:** sem crate Ed25519/openssl no `Cargo.lock`, `openssl` ausente
  no PATH e zero dependências novas. Assinar in-process exigiria dependência nova;
  o fallback "sem spawn" não existe. Precisa de decisão humana (aceitar dependência
  ou manter o spawn).

## 25.6 Gates após a segunda rodada

| Comando | Resultado |
|---|---|
| 15 alvos do plano | **PASS** (`api_agent` agora 19 testes, exit 0) |
| `--lib` | **PASS** (573/573) |
| `fmt` | sem diffs novos |
| `clippy -D warnings` | somente os lints pré-existentes (`law_pruning`, `quasi_qi/*`) |

## 25.7 Status atualizado

| ID | Antes (§24) | Agora |
|---|---|---|
| UB-01 | APLICADO, contenção UNKNOWN | **APLICADO + prova concorrente** |
| UC-04 | NO-GO | **APLICADO** (`with_c0` + teste bit-a-bit) |
| UB-07 | JÁ SATISFEITO | **CONFIRMADO por metrologia** |
| Governador `work_us`/`period_us` | UNKNOWN | **MEDIDO** (549/10.000 µs p50) |
| UC-05 | PARCIAL | PARCIAL (inalterado) |
| UB-08 | BLOQUEADO | BLOQUEADO (inalterado) |

---

# 26. 2ª prioridade: M5 de alta ordem (DenseAM / S-Hop, D=160)

**Contrato:** `SHopMemory` em `src/quasi_qi/m5_dense.rs` (T2, feature `agent`).
Guarda até 32 padrões como fasores pré-computados (`re`, `im`) em arrays fixos e
executa o recall com arrays de pilha:

$$
m_\mu = \frac{1}{D}\sum_k \operatorname{Re}(z_k \overline{\xi^{(\mu)}_k}),\quad
w = \operatorname{softmax}(\beta m),\quad
\tilde z = \sum_\mu w_\mu \xi^{(\mu)},\quad
z \leftarrow \tilde z / |\tilde z|
$$

com subtração do máximo antes do `exp` (sem overflow), projeção no círculo
(mantém `z` se `|z̃| < 1e-12`), parada em `‖Δz‖∞ < 1e-6` ou 10 iterações e
detecção de ciclo-limite de período 2.

**Gate:** `tests/m5_high_order_gate.rs` (20 sementes por ponto, `β = 32`).

| Medida | Resultado |
|---|---|
| Capacidade `K=12` | recall@1 **1,0000** · 1 iteração · sem ciclo |
| Capacidade `K=16` | recall@1 **1,0000** · 1 iteração · sem ciclo |
| Capacidade `K=24` | recall@1 **1,0000** · 1 iteração · sem ciclo |
| Capacidade `K=32` | recall@1 **1,0000** · 1 iteração · sem ciclo |
| Ruído uniforme `±π/4` (`K=24`) | recall@1 **1,0000** · 2 iterações · sem ciclo |
| Corrupção total de 25% dos slots (`K=24`) | recall@1 **1,0000** · 2 iterações · sem ciclo |
| Alocações no recall | **0** |
| Latência (`K=24`, 2.000 amostras) | p50 **14,3 µs** · p99 **30,4 µs** (< 50 µs) |
| Veredito | **GO** |

O teto de 4-8 padrões da memória de fase de 2 corpos é rompido com margem: 32
padrões aleatórios em `D=160` são recuperados com 100% de acerto no primeiro
candidato, e a mesma taxa se mantém sob 25% de ruído. O artefato está em
`target/m5_high_order_gate.json`.

**Ressalvas honestas:**
- O p99 é sensível a preempção do SO: com 200 amostras uma execução marcou
  83,8 µs; com 2.000 amostras (cauda mais estável) ficou em 30,4 µs. O p50 é o
  número robusto; o alvo de p99 foi mantido, não afrouxado.
- Os padrões são fasores aleatórios, não conceitos semânticos; isto mede
  **capacidade associativa**, não qualidade de representação.
- `dense_recall` já existia e já escalava; o ganho deste experimento é a
  implementação com buffers fixos (0 alloc), a telemetria de iterações/ciclos e
  os critérios de ruído e latência falsificáveis.

**Validação:** `m5_high_order_gate` 1/1 · `alloc_invariants` 6/6 ·
`--lib` 550/550 (default) e 574/574 (api) · `fmt` limpo nos arquivos novos ·
`clippy` sem avisos nos arquivos novos. **Sem commit** (decisão explícita desta
prioridade).

---

# 27. 3ª prioridade: borda semântica calibrada e currículo E1-E3

**Contrato:** `src/quasi_qi/semantic_edge.rs` (T2, feature `agent`):

- `SemanticEdge::fit(corpus, supports, seed)` — ZCA completo (`Zca::fit`,
  regularização `1e-2`), projeção Rademacher esparsa (32 toques) **fundida
  offline** em `P = projeção ∘ ZCA` (`320 × 1024` `f32`) + viés da média. A
  consulta é um único produto matriz-vetor com `dot16`; nada de materializar o
  vetor branqueado.
- `project_raw_into` (320 dims, preserva magnitude), `project_into` (ponte para
  as 160 fases consumidas por `SHopMemory`) e `recall` (cosseno no espaço
  projetado → `SemanticRecall { best, score, margin }`), **zero alocação**.
- `Calibration` (ECE/Brier em 10 bins) e `Platt` (calibração logística
  determinística).

**Gate:** `tests/e1_e3_curriculum_gate.rs`. Embeddings **sintéticas** de 1024
dimensões (16 conceitos, mistura esparsa + anisotropia): o modelo BGE-M3 real
não está disponível offline. O currículo usa `law_distill::fit_law` real.

| Medida | Resultado |
|---|---|
| **E1** ZCA — ECE / Brier | **0,2045** / 0,0607 |
| **E1** ZCA — OOD rejeitado / `false_act` / suporte | 0,9667 / **2** / 0,9833 |
| **E1** comparador cru — ECE / OOD rejeitado | 0,0655 / 1,0000 |
| **E2** tarefas resolvidas / `unsound` / contradições | **50/50** / **0** / 0 |
| **E3** candidatos Q1 → Q5 (controle) | 42,5 → **5,8** (42,5 → 42,5) |
| **E3** redução | **86,353%** (≥ 30%) |
| Latência projeção + lookup | p50 **14,2 µs** · p99 64,4 µs |
| Veredito | **E1 NO-GO** · **E2/E3 GO** |

**Interpretação honesta:** o currículo funciona — leis aceitas por held-out +
MDL reduzem a busca em 86,4% sem nenhuma poda da resposta certa. Mas o ZCA
**não** superou o escore cru neste banco (ECE 0,2045 vs 0,0655; cosseno
branqueado 0,39 vs cru 0,66), e a calibração não chegou a ECE ≤ 0,05. Isso é
consistente com a medição real de BGE-M3 já registrada na memória (AUC cru
0,6892 vs ZCA 0,6866): ZCA não é o divisor de águas prometido. A leitura por
fase pura perde magnitude; o cosseno do vetor projetado é melhor, mas ainda
sobrepõe as classes. O gate **afirma o NO-GO medido**: se alguém melhorar a
calibração/ZCA, ele falha e força a revisão.

**Validação:** `e1_e3_curriculum_gate` 1/1 (com NO-GO registrado) ·
`m5_high_order_gate` 1/1 · `g_law_distill_gate` 4/4 · `alloc_invariants` 6/6 ·
`--lib` 552/552 (default) · `fmt`/`clippy` limpos nos arquivos novos.
**Sem commit** (contrato desta prioridade).

---

# 28. 4ª prioridade: escalada vertical RG + G-ISO + G-MORPH/Fast-J

**Contrato:** `src/agent/vertical.rs` (T2, feature `agent`), reusando o que já
existe (`RenormalizationHierarchy::macro_signature`, `iso_transfer`,
`MorphogeneticField::new_basin_count`/`set_fast_g`, `ComplexPhaseMemory::imprint`):

- `compression_residual(&hierarchy) -> (r1, r2)` — `r1` é a perda de coerência
  média nos blocos de 4 micro (`64 → 16`); `r2` o mesmo nos blocos de 4 meso
  (`16 → 4`), com as fases meso reconstruídas como no `forward`.
- `ascend_guarded(micro, coupling)` — sobe a hierarquia e **aborta** no primeiro
  degrau com resíduo `> 0,04`; `Aborted` é `Abstain`, nunca `Act`.
- `law_phase_vector(terms)` — codifica só a **estrutura** ativa da lei (índices),
  não os coeficientes: mesma estrutura em outro domínio ⇒ mesmo vetor.
- `transfer_law(...)` — delega ao `iso_transfer::transfer` (assinatura macro
  invariante de domínio, teto 120).
- `SpecialistRegistry` — até 16 padrões de fase (`imprint` na
  `ComplexPhaseMemory`), ganho Fast-J em uma passada: o especialista ativo
  governa 4 unidades com `1,5`; os demais ficam em `0,5`; sem ativo, identidade.

**Gate:** `tests/g_iso_morph_vertical_gate.rs`.

| Medida | Resultado |
|---|---|
| G-ISO zero-shot (lei do domínio A → B isomórfico) | **transplantado**, autoridade `≤ 120` |
| Violações da lei transferida no domínio B | **0** |
| Guarda de sobre-abstração | **abortou em `16 → 4`** (`r1 = 0`, `r2 = 1`) |
| `false_act` | **0** |
| Eventos de bacia (`G-MORPH`, 80 ciclos × 2 regimes) | **160** (80 + 80) |
| Densidade após os regimes | 1,0 / 1,0 (≥ piso 0,15) |
| Especialistas cristalizados | **2** (registro de 16) |
| Troca Fast-J | **1 passo**, `0` alocações |
| Veredito | **GO** |

**Notas honestas:** `basins_detected = 160` conta *eventos* de bacia (um por
ciclo em que surpresa e densidade cruzam o limiar), não 160 bacias distintas; o
registro cristalizou **2** padrões distintos, um por regime. A troca Fast-J
muda o vetor de ganho em um passo e o campo evolui com ele sem erro. A
transferência G-ISO é estrutural: o domínio B compartilha a mesma lei dinâmica
com condições iniciais e identificadores diferentes; a validação é a explicação
local de cada transição, não uma promessa de generalização além disso.

**Validação:** `g_iso_morph_vertical_gate` 1/1 · `e1_e3_curriculum_gate` 1/1 ·
`m5_high_order_gate` 1/1 · `g_law_distill_gate` 4/4 · `alloc_invariants` 6/6 ·
`--lib` **554/554** (default) · `fmt`/`clippy` limpos nos arquivos novos.
Artefato: `target/g_iso_morph_vertical_gate.json`. **Sem commit** (contrato
desta prioridade).

---

# 29. 5ª prioridade: S0 por mmap, SPSC de sensores e UG-01

**Contratos novos (todos `T2`, nenhum no laço matemático do `T0`):**

- `src/platform/s0_mmap.rs` — `MappedS0`: view **somente leitura** do frame de
  80 B via `CreateFileMappingW`/`MapViewOfFile` (kernel32), com `unsafe`
  confinado ao módulo e invariantes de tamanho/alinhamento. A validação continua
  sendo `S0Snapshot::decode` (magic + CRC) e `reconcile` (divergência tipada,
  nunca LWW). Em sistemas não-Windows, fallback documentado por leitura de
  arquivo.
- `src/platform/transducer_pump.rs` — `SensorFrame` `#[repr(align(64))]` +
  `Copy`, produtor dedicado amostrando `HostTransducer` e empurrando por
  `SpscRingBuffer<_, 64>`; `TransducerSink::drain` consome sem alocar.
  Afinidade de E-core só com a feature `affinity` (no-op sem ela).
- `src/platform/stage_profile.rs` — `StageProfiler` com 5 estágios
  (`spsc`, `rg`, `koopman_sindy`, `active_inference`, `publish`), buffers
  pré-alocados, p50/p99/p99.9 e JSON.
- `aether-governor` instrumentado nos mesmos 5 estágios; grava
  `target/governor_stage_profile.json` (override por
  `AETHER_GOVERNOR_PROFILE`).

**Gate:** `tests/s0_mmap_spsc_gate.rs`.

| Medida | Resultado |
|---|---|
| Round-trip mmap bit-a-bit + campos | **ok** |
| Mesmo tick, conteúdo diferente | `SameTickDifferentDigest` (sem LWW) |
| Tick anterior | `OlderTick` |
| Leituras concorrentes aceitas / rejeitadas | 11 / 0 |
| Leituras aceitas que não re-codificam | **0** |
| Frames SPSC drenados | 52 |
| Alocações no consumidor SPSC | **0** |
| `cbf_violations` | **0** |
| Veredito do gate | **GO** |

**Perfil `UG-01` (30 s, 2.753 quadros; `target/governor_stage_profile.json`):**

| Estágio | p50 | p99 | p99.9 |
|---|---:|---:|---:|
| `publish` | **3.610 µs** | 15.317 | 24.910 |
| `spsc` (sensores) | 436 µs | 2.577 | 6.064 |
| `rg` | 234 µs | 2.201 | 3.684 |
| `koopman_sindy` | 4 µs | 12 | 212 |
| `active_inference` | 1 µs | 5 | 8 |
| **Soma (p50)** | **4.285 µs** | | |

`period_us` p50 = 10.000 µs, p99.9 = **28.352 µs** nesta execução (alvo
16.667 µs): **84 quadros acima do alvo** sob carga. A execução ociosa anterior
tinha p99.9 = 10.143 µs com 0 quadros acima do alvo; o alvo é sensível à carga do
SO, não é garantido.

**Achado principal (`UG-01` fazendo seu trabalho):** o `work_us` antigo (678 µs
p50 nesta execução, 549 µs na execução ociosa) é medido **antes** da publicação
(`cycle_us` na linha 327, antes das escritas de 338-365). A soma dos estágios
não-publicação é ~675 µs, igual ao `work_us`; o trabalho real por quadro é
~4,3 ms, dos quais **84% são `fsync` + `rename` da publicação**. O governador é
limitado por I/O durável, não pela física. Próximo passo óbvio: publicar em
buffer compartilhado (ou `fsync` amortizado) em vez de `fsync`+`rename` por
quadro.

**Limitação do Windows medida:** uma view mapeada **impede** escrita/rename do
arquivo alvo (`ERROR_USER_MAPPED_FILE`, 1224). Por isso o padrão correto é
publicar por `tmp+rename` e mapear em janelas curtas (o gate faz isso); um
mapeamento persistente com escrita in-place não é viável no Windows.

**Validação:** `s0_mmap_spsc_gate` 1/1 · `g_iso_morph_vertical_gate` 1/1 ·
`m5_high_order_gate` 1/1 · `g_law_distill_gate` 4/4 · `alloc_invariants` 6/6 ·
`--lib` **555/555** (default) e **579/579** (`--features api`) ·
`fmt`/`clippy` limpos nos arquivos novos. O `e1_e3_curriculum_gate` não foi
reexecutado após esta prioridade (código não tocado); a última execução foi 1/1.
`claims_gate`/`cycle_gate` seguem com as falhas pré-existentes do baseline.
**Sem commit** (contrato desta prioridade).

---

# 30. Lições das cinco prioridades (0.7.0)

1. **Cache reutilizado exige reset explícito.** Reusar o solver sem
   `reset_default` transformou o estado do request anterior em warm start
   invisível: o mesmo input deixou de dar o mesmo output. Todo cache precisa de
   um teste de repetição.
2. **Medir antes de promover.** O ZCA completo não superou o escore cru neste
   banco (ECE 0,2045 vs 0,0655) — e a medição real de BGE-M3 já registrada na
   memória apontava na mesma direção (AUC cru 0,6892 vs ZCA 0,6866). A hipótese
   "ZCA é o divisor de águas" não se sustentou.
3. **Fase pura perde magnitude.** Converter a projeção em fasores unitários antes
   de comparar derrubou a separação; o cosseno no vetor projetado preserva o
   sinal. A ponte para `SHopMemory` fica como caminho separado.
4. **Capacidade associativa não é representação semântica.** O S-Hop recupera 32
   padrões aleatórios com 100% de acerto, mas isso mede memória, não significado.
5. **`UG-01` antes de otimizar:** o `work_us` antigo parava antes da publicação;
   o trabalho real é ~4,3 ms, 84% em `fsync`+`rename`. O gargalo era I/O, não a
   física.
6. **mmap no Windows não convive com escrita no alvo** (`ERROR_USER_MAPPED_FILE`
   1224): o desenho obrigatório é `tmp+rename` + janela de leitura curta.
7. **`p99.9` é sensível à carga.** O mesmo governador fez 10.143 µs ocioso e
   28.352 µs sob carga; reportar as duas condições, nunca só a boa.
8. **Cadeia declarada no corpo só rebaixa.** `evidence_chains` evita a queda
   128→120, mas não é prova de independência: a única cadeia server-side é o
   certificado S0.
9. **Gate verde absoluto não existe nesta árvore.** `fmt`, `clippy`,
   `claims_gate` e `cycle_gate` têm falhas pré-existentes; o critério é delta zero
   contra o baseline, com a lista de falhas registrada.

---

# 31. Iteração pós-0.7.0: I/O durável amortizado (UG-01) e UB-08

## 31.1 Publicação com `fsync` amortizado (APLICADO)

`FrameV2Bridge::write_now_with(s0, state, durable)` mantém o `rename` atômico
**por quadro** (o leitor externo nunca vê quadro parcial) e amortiza apenas o
`fsync`: durável a cada `PUBLISH_SYNC_EVERY = 25` quadros (250 ms a 100 Hz),
via `state_bridge::sync_due(cycle, every)`. Os arquivos de 80 B (`S0Snapshot`) e
32 B (`GovernorState`) continuam duráveis pelos próprios bridges (250 ms). O
frame v2 é propriocepção efêmera: em crash ele é recalculado de S0 + estado.

| Estágio (30 s) | Antes p50 | Depois p50 | Δ |
|---|---:|---:|---:|
| `publish` | 3.610 µs | **654 µs** | **−81,9%** |
| `publish` (média) | 4.318 µs | 995 µs | −77,0% |
| `spsc` | 436 µs | 428 µs | ruído |
| `rg` | 234 µs | 138 µs | melhor |
| `koopman_sindy` | 4 µs | 1 µs | ruído |
| `active_inference` | 1 µs | 0 µs | ruído |
| **Soma p50** | **4.285 µs** | **1.221 µs** | **−71,5%** |

`period_us` p99.9 = **10.123 µs** nesta execução (alvo 16.667), 0 quadros acima
do alvo; a execução anterior sob carga havia falhado (28.352 µs), confirmando
que o p99.9 depende da carga do SO.

O `rename` remanescente (~654 µs p50) é o próximo alvo: memória partilhada ou
publicação só quando o consumidor pede. O contrato de arquivo externo não mudou.

## 31.2 UB-08 (BLOQUEADO por decisão de dependência)

Não há crate Ed25519 (`ed25519-dalek`/`ring`) no `Cargo.lock` **nem no cache local
do registro** (`~/.cargo/registry`), e `openssl` não existe no PATH desta máquina.
Assinar `receipt_v2` in-process sem dependência nova é impossível. Opções:

1. aprovar `ed25519-dalek` (dependência nova; exige rede e revisão);
2. manter o assinador externo (`openssl`) quando disponível;
3. trocar o esquema do recibo v2 por HMAC-SHA256 (já in-process), com mudança
   versionada de contrato e decisão HITL.

Nenhuma foi aplicada sem decisão humana.

## 31.3 Contenção SGDB e p99.9 (já medidos)

- Contenção: `api_agent_memoria_lenta_nao_bloqueia_fact` prova `Fact < 200 ms`
  com memória mock de 300 ms (UB-01).
- p99.9 do governador: 10.123-10.154 µs ocioso (passa) e 28.352 µs sob carga
  (falha). O alvo é sensível à carga; não é garantido.

**Validação:** `--lib state_bridge` 6/6 (inclui `fsync_amortizado_conta_um_em_cada_k`)
· `s0_mmap_spsc_gate` 1/1. `fmt`/`clippy` sem avisos novos nos trechos alterados.
**Sem commit** nesta iteração.

## 31.4 Publicação adaptativa no `FrameV2Bridge` (APLICADO)

`publish_interval()` devolve `1` em `tmpfs` (`/dev/shm`) e `5` em disco
persistente. `write_adaptive(s0, state, violations, durable)` publica:
sempre em transição de `(flow_regime, niche_role, flags, contradictions,
state.niche_role, violations > 0)`, senão a cada `interval` quadros. O
`rename` atômico continua por publicação; o leitor nunca vê quadro parcial.

| `publish` (30 s, NTFS) | p50 | p99 | p99.9 | média |
|---|---:|---:|---:|---:|
| Original (fsync por quadro) | 3.610 µs | 15.317 | 24.910 | 4.318 |
| `fsync` amortizado (25) | 654 µs | 5.574 | 7.887 | 995 |
| **+ publicação adaptativa (5)** | **1 µs** | 4.927 | 6.614 | 401 |

Soma dos estágios p50: **4.285 → 1.221 → 555 µs** (−87,1% no total).
`period_us` p99.9 = **10.117 µs**, 0 quadros acima do alvo, 0 violações CBF.

O `p50` de 1 µs significa que 4 de 5 quadros não tocam o arquivo; o `p99` de
~4,9 ms é o quadro que publica (rename + fsync periódico). O arquivo fica no
máximo 50 ms defasado, dentro de `max_age_s = 2.0` e da `CERT_WINDOW` de 16
quadros (~250 ms). Em `tmpfs` o intervalo é 1 (todo quadro), sem regressão.

**UB-08:** decisão registrada pela Opção 2 (manter o assinador `openssl`
externo; contrato Ed25519 assimétrico intacto; custo só em chamadas humanas
255). Nenhuma mudança de código; a ausência do binário no Windows fica
documentada como limitação de host.

**Validação atualizada:** `--lib` **557/557** · `s0_mmap_spsc_gate` 1/1 ·
`fmt`/`clippy` sem avisos novos nos trechos alterados.
**Sem commit** nesta iteração.

## 31.5 Lições da rodada de I/O

1. **Amortizar o `fsync` corta o custo dominante sem tocar a atomicidade de
   leitura.** O `rename` por quadro é o contrato; a durabilidade é política.
2. **Publicação adaptativa move o custo do p50 para o p99.** É obrigatório
   reportar os dois e o intervalo de defasagem que o consumidor aceita
   (aqui 50 ms << 2 s).
3. **Heurística de backend explícita e conservadora:** `/dev/shm` é `tmpfs`;
   em dúvida, publique mais (intervalo menor), nunca menos.
4. **Decisão de dependência é humana.** `UB-08` manteve o contrato assimétrico
   (verificador só com chave pública) ao custo de um spawn restrito ao caminho
   255, em vez de reintroduzir segredo simétrico na borda.
5. **O perfil por estágio paga-se na primeira execução:** sem `UG-01`, o
   gargalo seria atribuído à física (549 µs) quando 84% era publicação.

---

# 32. Worker de consolidação (`G-LAW → G-ISO → G-MORPH`)

**Contrato:** `src/agent/consolidation.rs` (`T2`, feature `agent`).

- `Episode { family, series, surprise }` e `EpisodeSource`:
  - `FixtureEpisodeSource` (gate/replay);
  - `SgdbEpisodeSource<T: Transport>`: lê memórias textuais do `neural-sgdb` no
    escopo `(organism, run, app)` e decodifica o contrato
    `{"family":N,"surprise":F,"series":[[x,v],…]}`.
- `ConsolidationWorker::run_once(source, max)`:
  1. drena episódios;
  2. `fit_law` (SINDy + held-out) e `LawCandidate::accept` (held-out `< 0,04` +
     MDL de duas partes);
  3. estima o acoplamento pelo termo `11` (`dv/dt = −ω²x …`) e abre janela `±10%`;
  4. assina a estrutura com `ascend_guarded` (`64 → 16 → 4`, guarda de resíduo
     `0,04`) para o `G-ISO`;
  5. lei compatível **refina** a janela; incompatível emite
     `Claim { relation: "contradicts" }` e **não sobrescreve**;
  6. recorrência (`accepted >= 2`) cristaliza um especialista no
     `SpecialistRegistry` (16 slots, dedup por padrão).
- Toda claim nasce com `authority = 120`; o worker não produz `Act`.

**Gate:** `tests/consolidation_worker_gate.rs` (50 episódios, 5 famílias, uma
família amortecida para gerar estrutura distinta).

| Medida | Resultado |
|---|---|
| Candidatos por tarefa: Q1 → Q5 | **25,0 → 4,0** |
| Redução | **84,0%** (meta ≥ 30%) |
| `unsound` (lei podou a resposta certa) | **0** |
| Claims emitidas / autoridade máxima | 6 / **120** |
| Contradição preservada (sem LWW) | **sim** |
| Especialistas cristalizados | **2** (de 16) |
| Episódios drenados da fonte SGDB (mock) | **3** |
| Veredito | **GO** |

**Ressalva:** o currículo de 50 episódios é procedural sintético; a fonte SGDB
está implementada e exercitada com o `MockTransport`, mas episódios reais em
produção ainda são `UNKNOWN`. O worker não roda sozinho: o laço de ócio que o
chama (`SleepCycle`) ainda não existe.

**Validação:** `consolidation_worker_gate` 1/1 · `--lib` **582/582**
(`--features api`) · `fmt`/`clippy` limpos nos arquivos novos. **Sem commit.**

---

# 33. Fiação de tarefa única (ii): SelfField + SHopMemory + episódios

**Checkpoint (iii):** commit `8a21799` registrado antes de tocar o fluxo do agente.

**Contratos:**
- `src/agent/working.rs` (`WorkingMemory`): chave de fase determinística por
  tarefa (`task_key`), índice associativo `SHopMemory` (`D=160`), capacidade 32,
  autoridade de toda entrada `≤ 120` e recall `(índice, alinhamento)`; FIFO no teto.
- `AetherAgent`: `self_field: SelfField` (consulta antes de aceitar `Act`,
  `observe` depois; **só veta**, nunca promove), `working: WorkingMemory` (recall
  no início do turno, insert no fim) e `episodes` (buffer de 64, drenável por
  `take_episodes`).
- `Outcome.working_hit: Option<(usize, f32)>`.
- **Episódio contínuo:** `Task::Predict` com série `≥ 8` vira trajetória
  `[x, dx]` → `Episode { family: 0, series, surprise: 1−support }`.
- **Borda HTTP:** `{series, horizon}` agora constrói `Task::Predict` (antes a rota
  não tinha esse caminho).

**Gate `tests/single_task_circuit_gate.rs` (2/2):**

| Medida | Resultado |
|---|---|
| Passos do `SelfField` | 4 |
| Episódios emitidos | 1 (219 pontos) |
| Lei aceita pelo worker | sim (janela `[0,022; 0,027]`) |
| Hit na memória de trabalho | **1,0000** no rótulo `law/0` |
| Contradição preservada (sem LWW) | sim — janela idêntica antes/depois |
| Autoridade máxima das claims | **120** |
| Falso `Act` | **0** |
| Rota HTTP `Predict` | 200 |

**Desvios declarados:**
- O `SelfField` é aplicado como veto **ao final** do laço (sobre o resultado), não
  antes da abdução. No warmup de 24 quadros ele só olha `margem < 0,20`; usá-lo
  para gatear a sonda suprimiria o `G-ABD` recém-ligado em turnos legítimos.
- O mapeamento automático lei→chave de trabalho é do `SleepCycle` (i); aqui a API
  `seed_working` é explícita e o gate a exercita.

**Validação:** `single_task_circuit_gate` 2/2 · `consolidation_worker_gate` 1/1 ·
`alloc_invariants` 6/6 · `--lib` **584/584** (`--features api`) · `fmt`/`clippy`
limpos nos arquivos novos. **Sem novo commit após a Etapa 2** (aguardando
revisão, conforme o contrato).

---

# 34. Lições da fiação de tarefa única (0.8.0)

1. **O `SelfField` como veto final é seguro; como gate da sonda antes do warmup,
   é contraproducente.** Com 24 quadros de aquecimento ele só olha a margem, e
   usá-lo para decidir *se investiga* suprimiria o `G-ABD` em turnos legítimos.
2. **`SHopMemory` é imutável depois de construído.** Um cache que cresce
   reconstrói o índice a cada inserção; isso é aceitável em `T2`, mas o teto de
   32 e a autoridade `≤120` têm de estar no tipo, não no chamador.
3. **Turno discreto não tem trajetória.** Episódio para o `G-LAW` só nasce de
   tarefa contínua (`Predict`); transformar `Fact` em série seria inventar dado.
4. **A rota HTTP precisa expor o caminho contínuo** (`{series, horizon}`) para o
   circuito ser testável de ponta a ponta; sem isso o `PredictExpert` era
   inalcançável pela borda.
5. **Hint nunca promove.** Memória de trabalho e especialistas entram com
   `authority ≤ 120` e postura máxima `Propose`/`Cite`; o gate confirma
   `false_act = 0`.

---

# 35. `SleepCycle` (elo i): consolidação automática em ócio

**Contrato:** `src/agent/sleep_cycle.rs` (`T2`), integrado ao `AetherAgent`.

- `SleepConfig { free_energy_threshold: 0,15, min_episodes: 1,
  cooldown_turns: 2, max_episodes: 32 }`.
- `SleepReport { triggered, episodes_drained, laws_accepted, working_seeded,
  contradictions_preserved, specialists_crystallized, max_authority }`.
- `SleepCycle::should_run` decide **por estado** (energia livre, episódios,
  cooldown em turnos) — nunca por relógio de parede (`INV-T5`).
- `SleepCycle::run` drena até `max_episodes`, roda o `ConsolidationWorker`
  (held-out + MDL, sem LWW) e semeia a `WorkingMemory` com a chave de origem de
  cada família consolidada, **autoridade 120**. Se o ciclo registrou
  contradição, **não** semeia (a lei anterior permanece).
- `AetherAgent::run_sleep_cycle(free_energy)`, `pending_episodes()` e
  `sleep_worker()`; `AgentConfig.sleep` carrega a política.
- `Episode.origin_key` leva a chave da tarefa que gerou o episódio; a
  `WorkingMemory` deduplica por chave e mantém rótulo consolidado (um turno cru
  não rebaixa `law/…` ou `sleep/law/…`).

**Gate `tests/sleep_cycle_gate.rs` (1/1):**

| Cenário | Medida |
|---|---|
| Alta energia livre (`F=0,9`) | `triggered=false`; 1 episódio retido |
| Baixa energia livre (`F=0,1`) | `triggered=true`; 1 drenado; 1 lei aceita; 1 semeada; `max_authority=120` |
| Turno seguinte da mesma família | `working_hit = 1,0000`; rótulo `sleep/law/0` |
| Episódio divergente (`ω` diferente) | `contradictions_preserved=1`; janela idêntica (sem LWW); `max_authority=120` |
| Falso `Act` | 0 |

**Validação:** `sleep_cycle_gate` 1/1 · `single_task_circuit_gate` 2/2 ·
`consolidation_worker_gate` 1/1 · `alloc_invariants` 6/6 · `--lib`
**591/591** (`--features api`) · `fmt`/`clippy` limpos nos arquivos novos.
**Sem commit até revisão do diff** (contrato deste prompt).

---

# 36. PLH fiado, mitose planejada e BGE bloqueado (0.9.0)

## 36.1 PLH no agente (APLICADO)

- `src/agent/plh.rs`: `PlhIndex` sobre o mundo de fase do
  `core::phase_language` (codebooks de entidade/verbo, âncoras de papel,
  acumuladores sharded, `K_TRACES`). Consulta por `hot_query` no shard
  `(sujeito, verbo)`; teto de **48 fatos/shard** aplicado na construção
  (`dropped` conta o excedente); `query_pair` é zero-alocação.
- `PhaseExpert` ganhou o índice opcional e o braço `Task::Fact`
  (`infer_fact`), emitindo `Claim` com autoridade **120** (`LEARN_AUTH_CAP`),
  nunca `Act`. `default_experts` constrói o PLH a partir dos fatos.
- Gate `tests/plh_agent_gate.rs` **3/3**: 24 fatos com `recall@1` correto,
  `max_load <= 48`, 60 fatos no mesmo shard → `max_load = 48` e `12`
  descartados, `0` alocações no hot query e o agente usa `ExpertId::Phase` sem
  conceder `Act`.

## 36.2 Mitose celular (PLANO APLICADO, SPAWN NÃO)

`src/platform/mitosis.rs`: `plan(MitosisInput) -> MitosisPlan` determinístico.
Não divide abaixo do piso de densidade (`0,15`); satura com working set acima
de 80% da L2, densidade `> 0,8`, fatos/shard `> 48` ou ordem local `> 0,85`;
filhos = `max(ceil(bytes/L2), ceil(fatos/(48·shards)), 2)` limitado a 16, com
`covers()` (nenhum fato perdido) e `within_l2`. Testes de unidade **2/2**
(folga e piso mandam; saturado divide sem perder fatos e é determinístico).
O **supervisor de spawn** e a reconciliação multi-valor no `neural-sgdb` são a
etapa seguinte: este contrato é a decisão, não a criação de processos.

## 36.3 BGE-M3 real (BLOQUEADO)

`EmbedPort::encode_refuse` sempre recusa (`src/agent/embed.rs`) e o workspace
não tem inferenciador BGE-M3 nem pesos. A era `BAAI/bge-m3` 1024d existe como
**contrato**, não como encoder. O experimento de calibração já rodado com
embeddings sintéticas deu **E1 NO-GO** (§27), e a medição real disponível na
memória (AUC cru 0,6892 vs ZCA 0,6866) aponta na mesma direção. Sem modelo,
não há GO a declarar: `UNKNOWN ≠ GO`.

## 36.4 Lições

1. **PLH cabe sem criar slot novo:** estender o `PhaseExpert` (que já existia)
   evita duplicar `ExpertId` e quebrar o mapeamento de 6 slots do MoE.
2. **Capacidade no tipo, não no chamador:** o teto de 48/shard é aplicado na
   construção do índice; o excedente é contado, não silenciado.
3. **Decisão de mitose é separável do supervisor de spawn:** o plano
   determinístico pode ser provado hoje; criar processos é outro contrato.
4. **Falta de encoder não se contorna com documentação:** BGE-M3 fica
   BLOQUEADO até existir modelo/inferenciador; a calibração sintética não
   substitui a medição real.

**Validação:** bateria GO/NO-GO de 13 alvos (36 testes) verde · `--lib`
592/592 (`--features api`) · `fmt`/`clippy` limpos nos arquivos novos.

---

# 37. Marcação de fallback 0.9.1 (2026-12-14)

Estado do projeto antes da implementação do plano de adequação às regras
revisadas. É o ponto de restauração: tudo abaixo foi medido, não prometido.

## 37.1 Comparativo com a linha de base inicial

| Eixo | 1º resultado | Atual | Leitura |
|---|---:|---:|---|
| `ACQ` (suíte própria) | 100 | **100** | paridade de integridade |
| `T12` latência / recall@1 | 13,5 µs / 1,0 | **3,765 µs / 1,0** | melhorou |
| `T03` erro pós-ruptura | 2,866 → 0,000155 | **2,866 → 0,000155** | paridade |
| `T08` composto | 1,0 | **1,0** | paridade |
| `hot_path_bytes` | 0 | **0** | paridade |
| Vazão Basal p50 | 146,5 µs | **67,1–176,4 µs** | depende da carga; dentro do orçamento |
| `act` precision (híbrido LLM+AETHER) | 0,150 | **0,367** | +2,4× |
| falsos `act` | 850 | **19** | −97,8% |
| Precisão da resposta (híbrido) | 0,150 | 0,147 | não melhorou |
| Cobertura útil | 0,030 | 0,030-0,044 | patamar |
| Currículo: redução de candidatos | 47,7% | **84,0%** | supera |
| S-Hop: padrões recuperados | 4-8 | **32** (recall@1 1,0) | rompeu o teto |
| G-ABD | não fiado | **fiado** (3/turno, teto 120) | novo |
| PLH no agente | não fiado | **fiado** (shards 24×48) | novo |
| `publish` do governador | 3.610 µs | **1 µs p50** | −99,97% |
| `period_us` p99.9 | 10.143 µs (ocioso) | **10.123-28.352 µs** | passa ocioso, falha sob carga |

## 37.2 Quadro GO / NO-GO

**GO (medido):** auditoria cognitiva 12/12; suíte do agente 24/24; G-LAW 4/4;
S-Hop GO; G-ISO/G-MORPH GO; currículo E2/E3 GO; `SleepCycle` GO; circuito de
tarefa única GO; S0 mmap/SPSC/UG-01 GO; `PolicyMemory` GO (255 só com HITL).

**NO-GO (medido e registrado):** I5.2 multi-hop (A saturou 20/20, C 3/20
prejudicial, D sem 2ª raiz); E1/ZCA (não superou o escore cru); BGE-M3 real
(bloqueado por ausência de encoder/pesos); `UC-05` parcial (spawn de thread
aloca); `UB-08` (assinatura in-process exige decisão de dependência).

**UNKNOWN:** contenção com SGDB real em produção; `p99.9` do governador sob
carga; qualidade semântica do BGE-M3 real.

## 37.3 Invariantes do marcador

`step_into` com `0 B`; `--lib` 597/597; contratos `S0` 80 B, estado 32 B,
`AEAF` 112 B; escada `96/120/128/200/255`; árvore pronta para restaurar via
`git checkout 0.9.1`.

---

# 38. Evidência de pesquisa em quarentena e step HTTP `research` (0.9.3)

## 38.1 Contratos

- `src/agent/research_evidence.rs`:
  - `ResearchEvidence::from_claims` filtra claims `research.*`, toma o veredito
    e capa a autoridade em **120** (piso 60);
  - `to_text` grava o contrato JSON (`kind`, `query`, `verdict`, `authority`,
    `claims`, `fetched_at_unix`, `scope`);
  - `persist_evidence` relê a evidência anterior da mesma consulta, grava a
    nova com `if_exists=add` (anti-LWW), TTL e, quando o veredito diverge,
    liga as duas por `contradicts` — sem apagar nenhuma.
- `src/api/mod.rs`: step `research`/`research.query` no pipeline
  (`GoalKind::Retrieve`, `relation = research.query`, teto `Medium`,
  `SuccessCriteria::Any`). Depois do `solve`, a evidência é persistida no shard
  `SgdbEdge` e a resposta traz
  `research_evidence { stored, contradicts, max_authority }`.
- `AETHER_RESEARCH_SCRIPT` permite trocar o vetor vivo por fixture em teste
  (`tests/fixtures/research_stub.py`).
- `MockTransport` ganhou `associate`/`contradicts` para o elo ser testável.

## 38.2 Medições

- Sonda viva anterior (`tools/research_live.py "teoria das cordas"` com
  `AETHER_RESEARCH_NETWORK=1`): `ok=true`, `verdict=open`,
  `reason=multi_provider_confirm`, **authority 80**, `n_independent=12`,
  provedores `ddg`+`wiki`.
- Gate `tests/research_evidence_gate.rs` **2/2**:
  - sink: grava em 80; veredito conflitante coexiste (2 registros) e gera
    **1** `contradicts`; autoridade 255 do texto é capada em 120; escopo não
    vaza; TTL expira a primeira e mantém a segunda;
  - HTTP: pipeline `research` com fixture → `200`, `stored=1`,
    `max_authority<=120`.

## 38.3 Limites

- A rede é opt-in (`AETHER_RESEARCH_NETWORK=1`); sem ela a tool devolve
  `network_off` sem inventar.
- A evidência é **dado**, nunca instrução: não entra em prompt de sistema.
- Nada chega a `255` sem HITL; o worker/step nunca promove a si mesmo.
- O step roda o script externo com timeout de 60 s (`run_backend`).

**Validação:** `research_evidence_gate` 2/2 · `--lib` 599/599
(`--features api`) · `fmt`/`clippy` limpos nos arquivos novos.





