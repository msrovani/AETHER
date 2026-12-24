# Revisão dos quatro agentes — inventário integral (2026-12-23)

> Pedido: três revisões (núcleo→bordas, pergunta→saída, doadores externos).
> Quatro auditorias em paralelo, só leitura, `HEAD` `92888a3`.
> Este arquivo lista **todos** os itens relatados. Não é gate. Autoridade ≤ 120.
> `UNKNOWN ≠ GO`. Correção sugerida pelo agente **não** é autorização para implementar.
> A seção 6 inclui a pesquisa web de 2026-12-23, com fontes. Número de paper continua em quarentena.

## Como ler o status

| Marca | Significado |
|---|---|
| `RELATO` | O agente afirmou; esta documentação não reabriu a linha. |
| `CONFERIDO` | Relido no `HEAD` `92888a3` em 2026-12-23. |
| `MEDIDO` | Observado em processo vivo (API release ou CLI) em 2026-12-23. |
| `CORRIGIDO` | O relato do agente diverge do código ou da medição. O texto corrigido prevalece. |
| `NÃO CONFIRMADO` | O próprio agente marcou assim, ou a fonte primária não foi reaberta aqui. |

Os quatro agentes:

| Id | Frente | Relógio do pedido |
|---|---|---|
| `56cf867d` | Núcleo → bordas | 2026-12-23 19:20 UTC-3 |
| `226f60a7` | Bordas / tomadas | 2026-12-23 19:21 UTC-3 |
| `f10c5600` | Pacote da pergunta | 2026-12-23 19:21 UTC-3 |
| `b8181771` | Doadores externos | 2026-12-23 19:21 UTC-3 |

Medição posterior (não feita pelos agentes): `md/L3/mcp/1798065190103059`.
Chave deste inventário: `md/L3/mcp/1798065624689060`.
Pesquisa web posterior, 2026-12-23: seção 6. Chave: `md/L3/mcp/1798065813642061`.
Inclusão da pesquisa neste arquivo: `md/L3/mcp/1798066039041062`.
Pesquisa complementar de todas as questões dos 4 agentes: seção 7.
Quatro agentes de pesquisa, um por retorno original: seção 8. Chave: `md/L3/mcp/1798066796865063`.
Plano de implementação das 4 fases: `docs/PLANO_IMPLEMENTACAO_REVISAO_4_FASES_2026-12-23.md`. Chave: `md/L3/mcp/1798067044939064`.

---

## 0. Correções que mudam a leitura

Estas divergências foram confrontadas depois das auditorias. O restante do inventário permanece como o agente escreveu, com a marca correspondente.

1. **`CORRIGIDO` — corpus default.** `load_facts` (`src/agent/experts.rs:85-117`) só cai em `builtin_facts` se o arquivo faltar ou não produzir nenhuma linha. `data/facts.jsonl` existe, tem 205 linhas `synth://`, autoridade 100, e **não** contém `Portugal`, `Lisboa` nem `França`. Os 10 fatos embutidos (`experts.rs:121-137`) incluem `França capital Paris` e **não** entram no caminho default enquanto o JSONL carregar. `CONFERIDO` + `MEDIDO`: `qual a capital da França` e `qual a capital de Portugal` abstiveram no chat.
2. **`CORRIGIDO` — Atlântida.** O agente do pacote previu abstenção. Com o SGDB herdado do ambiente, `POST /v1/aether/agent` para `Atlântida/capital` e `Portugal/capital` devolveu `propose`, autoridade 96, com texto de um smoke antigo. A sonda está em `src/api/mod.rs:2204-2240`: primeiro hit lexical vira o objeto da claim. `MEDIDO`.
3. **`CORRIGIDO` — chat e `Act`.** A rota `/v1/aether/agent` e a CLI `ask` devolveram `propose`, autoridade 120, para `Brasil/capital`. O chat `aether-local` devolveu `action=act`, autoridade 120, `rationale=critério de sucesso verificado`. `ToolAgent` marca `Act` quando o critério da ferramenta é satisfeito (`src/agent/tool_agent.rs:442`). `MEDIDO`.
4. **`CORRIGIDO` — caixa do sujeito.** O parser aceita `brasil` minúsculo (`subject=brasil`, `unconsumed` vazio). O transplante busca `self.symbols.get(subject)` (`experts.rs:209`), mapa indexado pelo texto original do JSONL (`Brasil`). `brasil` abstém; `Brasil` responde. `e`/`é` não é a causa: ambos são stopword depois do fold. `MEDIDO` + `CONFERIDO`.
5. **`CORRIGIDO` — learn do chat.** O agente das bordas deixou `NÃO CONFIRMADO` se o trio chama `learn`. O trio não chama `AetherAgent::learn`. Chama `learn_text` (`src/agent/bus.rs:459-474`), que grava o texto no SGDB com teto 120, e enfileira promoção (`bus.rs:349-357`). `CONFERIDO` + `MEDIDO` (`learned_key` presente; fila HITL cresceu).
6. **`CORRIGIDO` — features “vazias”.** `embed`, `mmap`, `sandbox` não têm `cfg(feature = …)` em `src` (`CONFERIDO`, grep vazio). `language-gemma = ["agent"]` também não tem `cfg` próprio; o escriba liga por `AETHER_SCRIBE`. Já `ocr`, `speech`, `vision`, `graph`, `sensor`, `haptic`, `ar`, `robot`, `hier_moe` e `mcp` **são lidas** por `cfg!` ou `#[cfg(feature)]`. Não são marcadores vazios. `CONFERIDO`.
7. **`CORRIGIDO` — `mcp.call`.** Sem a feature `mcp`, a tool devolve `ToolError::Unsupported` (`src/agent/tools/mcp.rs:142-144`), não um claim fabricado. `CONFERIDO`.
8. **`CORRIGIDO` — API fora do default.** `api` e `dashboard` não entram em `default` (`Cargo.toml:60`). O hub humano usa `--features api` / `dashboard`. Classificar a API como morta seria erro. Os agentes já ressalvaram isso.
9. **`CONFERIDO` — Koopman.** `src/bin/aether_governor.rs:314` faz `let _ = koopman.predict_steps(...)`.
10. **`CONFERIDO` — dreamer.** `src/bin/aether_daemon.rs:689-700` grava só `ensemble.samples.first()`.
11. **`CONFERIDO` — `observe_hierarchy`.** Definição em `src/core/self_field.rs:590`. Único chamador encontrado: `tests/self_field_audit.rs:469`. Zero chamador em `src/`.
12. **`CONFERIDO` — `LowCertificateGap`.** Armado em `abstract_backtrack.rs:344` e `:380`, e aceito como sinal de corpo em `decision_port.rs:552`. Não aparece em `AetherAgent::run`.
13. **`CONFERIDO` — S0 `flags: 0`.** `aether_governor.rs:391` e `aether_daemon.rs:750`.
14. **`CONFERIDO` — `Governor::spawn`.** Existe em `src/core/aether_governor.rs:395`. O binário `src/bin/aether_governor.rs` não referencia `Governor`.
15. **`CONFERIDO` — `text_to_phases`.** `src/api/mod.rs:4209-4225`, FNV-1a + xorshift.
16. **`CONFERIDO` — `requests` duplo no chat.** `api/mod.rs:783` e de novo `api/mod.rs:3753`.
17. **`CONFERIDO` — `semantic_match`.** Só definição e testes em `src/agent/semantic.rs`. Igualdade normalizada, não similaridade.
18. **`CONFERIDO` — GLiNER do scaffold.** `tools/escriba_gliner.py:21` usa `fastino/gliner2.5-base-v1`. A afirmação de que o card descreve o modelo como inglês é `RELATO` do agente de doadores; o card não foi reaberto nesta documentação.
19. **`CONFERIDO` — `ProgressCurriculum`.** Struct em `src/thermodynamic_dreamer.rs:88`. Nenhum outro arquivo `src/**/*.rs` a menciona.
20. **`NÃO CONFIRMADO` nesta documentação — `core::noise` sem chamador.** O grep por `noise::` em `src/**/*.rs` não achou uso. O agente classificou o módulo como morto em produção. Falta varrer `tests/` e `examples/` antes de tratar como fato fechado.

Latências medidas depois, API release, `127.0.0.1:8791`, ledger isolado `target/review_ledger_2026-12-23.jsonl`:

| Caminho | p50 | p95 | Veredito observado |
|---|---|---|---|
| Núcleo, probe sem HTTP, fato | 138200 ns | — | `propose`, auth 120 |
| `POST /v1/aether/agent` `Brasil/capital` | 8,9 ms | 10,6 ms | `propose`, auth 120 |
| Chat `qual a capital do Brasil` | 539,9 ms | 806,4 ms | `act`, auth 120 |

A primeira chamada `/agent` da sessão fria, com SGDB do ambiente, levou 396 ms. As 30 seguintes, já quentes, ficaram em p50 8,9 ms.

---

## 1. Agente `56cf867d` — núcleo para as bordas

Premissa do agente: features default em `Cargo.toml:60` = `m1`–`m8`, `sgdb`, `agent`. Fora do default: `api`, `dashboard`, `gpu`, `jit`, `graph`, `hier_moe`, `affinity`. `CONFERIDO` para `default`, `api` e `dashboard`.

Legenda do agente: **L** ligado no default; **P** opt-in; **T** testes/examples/benches; **M** morto em produção.

### 1.1 Tabela módulo | classe | cadeia | saída consumida por

Status de cada linha: `RELATO`, salvo nota.

| Módulo | Classe | Cadeia | Saída consumida por |
|---|---|---|---|
| `simulation::closed_loop_organism` | L | `src/bin/organism.rs:311` → `closed_loop_organism.rs:684` `step_into` → `428` sample / `481` wave / `578` solver | `OrganismFrame` → `panel.rs` / callback `--rg-shadow` (`organism.rs:290`) |
| `core::kuramoto_field` | L | `organism.rs:243` `ClosedLoopOrganism::new` → `closed_loop_organism.rs:428` `handle.latest()` | Ordem de fase → ring sensorial → `h` → solver |
| `core::wave_interference` | L | `closed_loop_organism.rs:481` `forward_into` | Entropia + espectro → readout → `ThermodynamicIsingSolver` |
| `core::thermodynamic_solver` | L | `closed_loop_organism.rs:578` `relax_into` | `states` / energia → `continuous_action` |
| `core::certificate` | L | `agent/experts.rs` infer → `agent/mod.rs:933` `coherence.merge_step` | `Claim` + gap → coerência → `Action` |
| `core::logic_pipeline` | L | `aether_agent.rs:11` → `cli.rs:258` `sat`/`ask` → `LogicExpert::infer` | Certificado SAT → MoE |
| `core::fhrr` | L | `experts.rs:63` `TransplantExpert` → infer | Claims relacionais |
| `core::phase_language` + `agent::plh` | L/P | `experts.rs:67–69` `PhaseExpert` (+ `plh_codebook_path` opcional) | Claims fase/PLH |
| `phase_memory::ComplexPhaseMemory` | L | `experts.rs:349` `PhaseExpert` | Pattern completion → claims |
| `core::self_field` | L | `agent/mod.rs:967–974` `should_abstain` / `observe` | Veta `Act` → `Cite`. `observe_hierarchy` sem chamador em `src` (`CONFERIDO`) |
| `agent::degradation::DegradationLatch` | L | `agent/mod.rs:953` `gate`; API `decision_port.rs:332` `gated_action` | Rebaixa `Act`/`Propose` |
| `quasi_qi::m5_dense::SHopMemory` | L | `working.rs:39` → `agent/mod.rs:898` `recall`/`insert` | Hit de cache (só cita, ≤120) |
| `core::s0_snapshot` | L | `aether_governor.rs:376` / `aether_daemon.rs:732` `maybe_write`; `api/mod.rs:1709` `decode` (feature `api`) | Postura / CapGate / verdict |
| `core::system_posture` | L/P | `api/mod.rs:3545` `SystemPosture::derive` (feature `api`) | `CapGate` + resposta |
| `core::capgate` | L/P | `api/decision_port.rs:204` `CapGate::resolve` | `effect_allowed` |
| `core::verdict` | L/P | `api/mod.rs:1218` `verdict_route` | HTTP JSON |
| `core::authority` | L | `agent/tool.rs` reexport; políticas API | Escada u8 |
| `core::canonical` + sha256 | L | `agent/provenance`, scorecard, p2p, digest S0 | IDs / receipts |
| `core::knowledge_bridge_f1` | L/P | `aether_daemon.rs:568` `T2Worker::record_scoped`; agente/jepa | Ledger SGDB |
| `core::presolve` | L/P | `logic_pipeline.rs:54`; `api/mod.rs:3649` `roof_dual_qumo` | Bounds antes do BSB |
| `core::certificate::Provenance` | L | Borda agente/API | Crivo de autoridade |
| `core::renormalization` | L/P | `aether_governor.rs:340` `forward`; `organism.rs:268` `--rg-shadow` | Ordem macro / G-ISO opt-in |
| `core::active_inference` | L | `aether_governor.rs:318` `expected_free_energy`; `agent/tools/predict.rs` | `free_energy` no frame 32 B |
| `core::koopman_sindy` | L | `aether_governor.rs:313` `observe_state` | `predict_steps` descartado em `:314` (`CONFERIDO`) |
| `core::aether_governor::EventDrivenCore` | L | `aether_governor.rs:301` `process` | `z_next`, política → state bridge |
| `core::sindy_jit` | P | `aether_governor.rs:205` `SindyJit::new` | JIT só com feature `jit` |
| `core::silicon_entropy` | L | `aether_governor.rs:213` seed | RNG do planejador |
| `core::swarm_speciation` | M/P | `core/aether_governor.rs:427` via `Governor::spawn` | Binário do governor não chama `Governor` (`CONFERIDO`) |
| `core::swarm_speciation` (enxame 72 B) | P | `platform/lan.rs` + governor/daemon Kuramoto | Peers/order; frame 72 B no bin `NÃO CONFIRMADO` pelo agente |
| `thermodynamic_dreamer` | L (daemon) | `aether_daemon.rs:678` `imagine_futures_into` | Só a 1ª amostra vai a `pattern_buf` (`:689–700`, `CONFERIDO`) |
| `morphogenesis` | L (daemon) | `aether_daemon.rs:647` `evolve_topology` | Acoplamento → dreamer; não o agente |
| `core::morph_crystallize` | L (daemon) | `aether_daemon.rs:707` `crystallize_basin` | `phase_memory` ou fallback `imprint` |
| `core::reservoir` | P | `agent/predict.rs` `PredictExpert` | Previsão de série |
| `core::iso_transfer` | P | `consolidation.rs` / `backbone.rs` / `vertical.rs` | Leis em sono/consolidação, não no `ask` |
| `core::law_acceptance` | P | backbone, law_pruning, organism G-ISO | Gates/testes |
| `core::knowledge_fusion` | P | `agent/jepa.rs` (feature `jepa_donor`) | Ledger de fusão |
| `core::hv` | P | `hier_moe.rs` + feature `hier_moe` + `AETHER_HIER_MOE` | Roteamento HV |
| `core::transplant` | T | `core/transplant.rs` + examples | Morto no agente (FHRR ≠ transplante JL) |
| `core::knowledge_bridge` (SPSC 32 B) | M | Só `transplant.rs` / comentários | Fora do organismo/API default |
| `core::persistency_search` | T | `tests/e2c3_exact_search.rs:11` | Morto em produção |
| `core::sudoku_csp` + `constraint_acquisition` | T | Interno / testes CRAM | Morto em produção |
| `core::s0_body` | T | `examples/s0_body_probe`, `tests/e7_body_gate` | Morto em produção |
| `core::gpu_gate` | T | `tests/gpu_boundary_gate.rs`, `examples/gpu_census.rs` | Morto em produção |
| `core::gpu` (+ block_gibbs, jl, …) | P/T | Feature `gpu`; sem referência em `src/agent`, `api`, `bin` segundo o agente | Fallback de status |
| `core::fhrr_bam` | T | `tests/cognitive_audit.rs`, `examples/bam_probe.rs` | Morto em produção; comentário do governor enganoso, segundo o agente |
| `core::noise` | M | Sem `use` fora de `mod.rs`, segundo o agente | Ver correção 20 |
| `core::telemetry_bus` | P | `api/mod.rs:1726` `try_publish`; leitura `/props` | Produtor só na API, segundo o agente |
| `core::supervision` | P | `api/mod.rs:1702` snapshot | JSON `/props` |
| `agent::embed::EmbedPort` | M | testes; jepa off | API usa `text_to_phases` (`CONFERIDO` `:4209`) |
| `agent::CognitiveBackbone` | T | `tests/onda3_backbone_gate.rs` | Fora da decisão do agente |
| `agent::continuous_loop` + `byte_phase` | T | `tests/continuous_loop_gate.rs` | Fora do `ask` default |
| `agent::graph` | P | feature `graph`; status em `api/mod.rs:1715` | No-op se a feature estiver off |
| `agent::consolidation` / `sleep_cycle` | T/P | `run_sleep_cycle` só em `tests/*` | Fora do CLI `ask` |
| `quasi_qi::rg_shadow` / `giso` | P | `organism.rs:266` `--rg-shadow` | Monitor; não altera `step_into` |
| `quasi_qi::n6_ood`, arc, arena | T | `examples/n6_*`, gates | Laboratório |
| `quasi_qi::sanction` | M | Só testes em `sanction.rs` | Morto em produção |
| `platform::host_transducer` + `bam_store` | L | `aether_governor.rs:288` `sample_wave_into` | Onda → `EventDrivenCore` |

O agente acrescentou, sem linha própria na tabela: `core::ct` → `risk_policy`/`shell`; `bam_phase` → `byte_phase`/graph; `affinity` → `--pin-core` + feature `affinity`. `RELATO`.

### 1.2 Disjuntores e fusíveis

| Mecanismo | Quem arma | Quem lê | Lacuna relatada | Status |
|---|---|---|---|---|
| DegradationLatch | `agent/mod.rs:1074` (livelock ABD); `abstract_backtrack.rs:340–380`; `decision_port.rs:550` | `agent/mod.rs:953`; veredito/decision | `LowCertificateGap` não arma em `AetherAgent::run` | `CONFERIDO` quanto aos sítios de `LowCertificateGap` |
| CapGate | Derivado de Subject + SystemPosture | `decision_port.rs:204`, effect do veredito | Sem S0, deriva conservadora | `RELATO` |
| S0 CRC | `s0_snapshot.rs:227` encode | `from_le_bytes` / `decode` | Agente disse fail-closed OK | `RELATO` |
| S0 `flags` bit latch | Doc `s0_snapshot.rs:73` | Consumo não confirmado pelo agente | Produtores gravam `flags: 0` | `CONFERIDO` os dois `flags: 0` |
| Orçamento de quadro | `closed_loop_organism.rs:686` drop; `daemon.rs:790` | `dropped_frames` | Sem efeito na decisão do agente | `RELATO` |
| Lyapunov CBF | `EventDrivenCore::process` | `out.violated` → proxy de violações S0 | Agente usa outro SelfField | `RELATO` |

### 1.3 Mutex, alocação e I/O

| Caminho | Lock | Alloc / I/O | Status |
|---|---|---|---|
| `step_into` (`closed_loop_organism.rs:369–649`) | Nenhum, segundo o agente | Sem `Vec` novo no caminho feliz; `thread::sleep` só em `run` (`682`) | `RELATO`. Contagem de alocação `NÃO CONFIRMADA` pelo próprio agente |
| Loop do governor (`aether_governor.rs:282–344`) | Nenhum no loop | `SindyJit::new` fora do loop; `bridge.maybe_write` por quadro | `RELATO` |
| Daemon `cycle` | Nenhum | SGDB `emit_pattern` assíncrono; sleep em `run` | `RELATO` |
| Request da API | Mutex em state, agent, sgdb, degradation (`api/mod.rs:631–637`) | Preload SGDB fora do lock do agente (`2352–2360`) | `RELATO` |

### 1.4 Duplicações relatadas

1. Texto → fase: `api/mod.rs:4209` FNV+xorshift; `agent/byte_phase.rs`; `experts.rs` `symbol_phases`; `embed_sidecar` opt-in. FNV `CONFERIDO`.
2. SAT/QUBO: `LogicPipeline` + `ThermodynamicIsingSolver` versus rota solve em `api/mod.rs:3649+`. `RELATO`.
3. RNG: `ChaCha8Rng` (organismo), `splitmix64` (byte_phase/graph), `SiliconEntropy` (governor). `RELATO`.
4. Autoridade u8: centralizada em `core::authority`. O agente disse que não está duplicada. `RELATO`.

### 1.5 Quinze achados do núcleo, na ordem do agente

| # | Onde | Achado | Correção sugerida pelo agente | Custo | Status |
|---|---|---|---|---|---|
| 1 | `src/bin/aether_governor.rs:314` | `predict_steps` descartado | Ligar `pred` à política ou à telemetria com contrato | médio | `CONFERIDO` |
| 2 | `core/aether_governor.rs:395` vs bin | `Governor::spawn` existe; o bin usa `EventDrivenCore` inline | Chamar spawn ou documentar o núcleo paralelo como não usado | alto | `CONFERIDO` a ausência de `Governor` no bin |
| 3 | `api/mod.rs:4209` | Borda cue/chat usa FNV, não embedding | Gate opt-in `AETHER_EMBED` | médio | `CONFERIDO` o FNV |
| 4 | `aether_daemon.rs:689–700` | Dreamer: só a primeira amostra entra no imprint | Voto por energia ou entrega ao agente | médio | `CONFERIDO` |
| 5 | `self_field.rs:590` | `observe_hierarchy` sem chamador em `src/` | Chamar após RG | médio | `CONFERIDO` |
| 6 | `agent/backbone.rs` | `CognitiveBackbone` só no teste onda3 | Hook pós-`run` ou expert | alto | `RELATO` |
| 7 | S0 `flags` | API tem latch próprio; S0 sai com `flags: 0` | Gravar o bit ao degradar e ler no veredito | médio | `CONFERIDO` os zeros |
| 8 | `LowCertificateGap` | Não dispara em `AetherAgent::run` | Observar quando o certificado não é coerente | baixo | `CONFERIDO` a ausência no `run` |
| 9 | persistency_search, s0_body, noise, gpu_gate, fhrr_bam, transplant | Sem chamador de produção, segundo o agente | Mover para examples ou feature lab | baixo | `RELATO`, exceto noise (correção 20) |
| 10 | `ProgressCurriculum` | Struct sem uso em `src/` | Temperatura adaptativa no `cycle` | médio | `CONFERIDO` |
| 11 | `quasi_qi` | Fora do hot path, salvo `SHopMemory` | Manter explícito como laboratório | baixo | `RELATO` |
| 12 | `api/mod.rs:1725–1726` | `try_publish` pode cair com state lockado; governor/daemon não publicam | Publish no fim do quadro | médio | `RELATO` |
| 13 | Cabeçalho de `aether_governor.rs` | Comentário cita WaveInterference e BamFhrrStore; o bin não instancia | Alinhar comentário ou ligar | baixo | `RELATO` |
| 14 | `run_sleep_cycle` / `vertical::ascend_guarded` | Só testes | CLI sleep ou timer | alto | `RELATO` |
| 15 | `daemon.rs:671–765` `epistemic_uncertainty` | Escala passos do dreamer; não escolhe padrão nem postura | Limiar externo ou imprint ponderado | médio | `RELATO` |

### 1.6 Cadeias canônicas relatadas

- Organismo: `organism.rs:311` → `closed_loop_organism.rs:684` → Kuramoto `428` → Wave `481` → Ising `578`.
- Agente ask: `aether_agent.rs:11` → `cli.rs:286` → `agent/mod.rs:912` → `experts.rs` infer → latch / self_field.
- Governor: `aether_governor.rs:288–340` → `EventDrivenCore::process` → Koopman `313` → RG `340` → `bridge.maybe_write` `364`.
- Daemon: `aether_daemon.rs:585` `cycle` → wave `599` → morph `647` → dreamer `678` → memory `721`.
- API agent: `aether_api.rs:162` → `api/mod.rs:1213` → `agent_route`.

O agente marcou `NÃO CONFIRMADO` sem executar binários: tempos `0 µs`, contagem exata de alocações em `step_into`, JIT com feature `jit`.

---

## 2. Agente `226f60a7` — bordas

### 2.1 Tabela porta | classe | flag | o que faz | cadeia

| Porta | Classe | Flag | O que faz de verdade | Cadeia | Status |
|---|---|---|---|---|---|
| MoE / experts + router | L com `agent` | `agent` | 6 slots: FHRR, fase/PLH, SAT, Ising/QUBO, SGDB, Predict. EXP3 em memória. HTTP `/agent` não chama `learn` | `api/mod.rs` `agent_route` → `run_owned` → `router.select` → `infer`. CLI `teach` → `learn` | `CONFERIDO`: grep `.learn(` vazio em `api/mod.rs` |
| ToolAgent / tools | L | `agent` | Planner + registry; Beta/UCB; LinUCB opt-in. Não é o MoE | Chat `evidence_for` → `run_trio_turn` → `ToolAgent::solve`. Pipeline HTTP → `ToolAgent` | `RELATO` |
| T-NL-IN ParserPort | L | — | Parser heurístico léxico, não LLM | `bus.rs` → `ParserPort::analyze` | `CONFERIDO` OOV em `language.rs:921-924` |
| T-NL-OUT template | L | — | Prosa extrativa + `certify_utterance` | `bus.rs` certify | `RELATO` |
| T-Gemma scribe | P | `AETHER_SCRIBE=gemma` (+ `AETHER_SCRIBE_LIVE`) | Sidecar Python se opt-in; senão template | `GemmaScribePort::from_env` | `RELATO` |
| T-LLM LlmPort | P | `AETHER_LLM=1` + `AETHER_LLM_CMD` | Sidecar genérico; Rust não fixa o script | `LlmPort::from_env` | `RELATO` |
| T-DEC decision | L com `api` / P no CLI | CLI: `--vega` + `decision-pyo3` | API usa `AetherDecisionPort`. CLI default `StubPort` | `POST /v1/aether/decision`; CLI `open_chat_port` | `RELATO` |
| T-EMB EmbedPort | P | `AETHER_EMBED=1`, `AETHER_EMBED_ERA` | Declara era e aceita vetor do host. `encode_refuse` sem backend | Testes / `vision.rs`. Sem cadeia de produção para `embed_server.py` | `CONFERIDO` `encode_refuse` em `embed.rs:178-182` |
| Embed sidecar | T | `AETHER_EMBED_SCRIPT` | JSON ↔ `python <script>` | Só `tests/semantic_bridge_gate.rs`, segundo o agente | `RELATO` |
| semantic.match | M em produção | — | Igualdade exata após normalizar | Só `semantic.rs` + testes | `CONFERIDO` |
| texto → fases do ledger | L com `api` | — | FNV-1a + xorshift | `ledger_cite` → `text_to_phases` | `CONFERIDO` |
| T-OCR | P/T | `ocr` + `AETHER_OCR` + `AETHER_OCR_CMD` | Backend externo; off = erro honesto | Sem caller em `src/` fora do módulo e testes, segundo o agente | feature `CONFERIDA` em `ocr.rs` |
| T-STT / T-TTS | P/T | `speech` + `AETHER_STT`/`AETHER_TTS` | Idem | Só testes, segundo o agente | feature `CONFERIDA` em `speech.rs` |
| T-VIS | P/T | `vision` + `AETHER_VIS` + `AETHER_VIS_CMD` | Labels JSON; ramo GraphEvent interno | Sem caller de produção, segundo o agente | feature `CONFERIDA` em `vision.rs` |
| T-SENSOR / T-HAPTIC / T-AR / T-ROBOT | P/T | features homônimas + env + `*_CMD` | Stub + spawn se ligado | Só testes `agent_d*`, segundo o agente | `cfg!` `CONFERIDO` |
| T-GRAPH | P status / M ingest | `graph` | GraphEvent → claims BAM | Telemetria `/props`. Ingest de visão não ligado em produção, segundo o agente | `cfg!` `CONFERIDO` em `graph.rs:48` |
| T-CLIP | P/T | `clip` (dep `arboard`) | Stdin default; clipboard só com a feature | Só `tests/agent_clip_gate.rs`, segundo o agente | `RELATO` |
| T-MCP | P | `mcp` + `AETHER_MCP=1` + `AETHER_MCP_SERVERS` | Sem a feature, `Unsupported` | `McpCallTool::call` | `CONFERIDO` `mcp.rs:142-144` |
| HTTP GET | P | `WorldPolicy.http_fetch` default false | Allowlist; sem fetch = sem socket | `HttpGetTool` | `RELATO` |
| Shell | P | `AETHER_SHELL`, `AETHER_SHELL_KILL`, `AETHER_HITL_TOKEN` | Deny default | `ShellTool` | `RELATO` |
| Research | P | `AETHER_RESEARCH_NETWORK=1` | `python tools/research_live.py` | `ResearchQueryTool` / `ExpandTool` | `RELATO` |
| T-CODE generate | P | `AETHER_CODE_GENERATE` | stub / small_lm / live | `CodeGenerateTool` | `RELATO` |
| CLI F2 / research hooks | P | `AETHER_RESEARCH_NETWORK` | `research_intent.py`, `f2_chat_hook.py` | subcomandos `aether-agent` | `RELATO` |
| ScopeLedger | L com `api` | `--ledger` | Append-only de fases locais | `remember` / `cue` | `RELATO` |
| SGDB edge | P | `--sgdb`, `AETHER_SGDB_*` | Recall/put MCP | `SgdbEdge::load` → preload → MemoryExpert | `RELATO`. Medição: a API herda o SGDB do ambiente mesmo sem `--sgdb` explícito nesta sessão |
| memory.write | L no pipeline com undo | undo obrigatório | Journal `SgdbUndoBackend`, não put SGDB live | `MemoryWriteTool::call` | `RELATO` |
| SgdbLedger / worker | P | `sgdb` + transporte | Write-through T2; fora do hot path T0 | `knowledge/sgdb` | `RELATO` |
| PolicyMemory | P | `AETHER_POLICY_PATH` | Regras duráveis | `ApiState::load` | `RELATO` |
| MoE policy JSON | P | `--policy` → `policy_path` | EXP3 load/persist. API: `policy_path` None, segundo o agente | `MoERouter::load` | `RELATO` |
| Self-model tools | P | `tool_policy_path` só em flags CLI | Beta/UCB por tool | `ToolAgent::new` | `RELATO` |
| LinUCB | P | `AETHER_LINUCB` ou policy `agent.linucb` | Bandit contextual | `tool_agent.rs` | `RELATO` |
| Learner JSONL | P | `AETHER_LEARNER_PATH` | Replay LinUCB; sem env = só RAM | `learner.rs` | `RELATO` |
| hier_moe | T/M | `hier_moe` + `AETHER_HIER_MOE` | LSH/rerank fora do laço do agente | Sem caller api/dashboard, segundo o agente | `cfg!` `CONFERIDO` |
| jepa | T | `jepa_donor` | Porta de pesquisa | `#[cfg(feature = "jepa_donor")]` | `RELATO` |
| CognitiveBackbone | T | — | Espinha G-ABD/G-LAW | Só teste onda3 | `RELATO` |
| byte_flow / continuous_loop / embodied / p2p | T | — | Segmentador / laço / réplica | Gates; sem api/bus, segundo o agente | `RELATO` |
| platform::s0_mmap | P | uso sem feature `mmap` | Frame compartilhado | API e governor | `RELATO` |
| platform::lan | P | daemon/m8 | Multicast | daemon; agente disse que não reauditou linha a linha | `NÃO CONFIRMADO` pelo agente |
| dashboard jobs | P | feature `dashboard` | Spawna Python de transplant, dec_upgrade, harvest | `dashboard/jobs.rs` | `RELATO` |
| dashboard dec_view | P | `AETHER_VEGA` / lock | UI de status; não executa o port | `dec_view.rs:48+` | `RELATO` |

### 2.2 Especialistas

| ID | Escolhível em `run()` | Probe > 0 quando |
|---|---|---|
| Transplant | Sim | `Task::Fact` |
| Phase | Sim | `Task::Fact` |
| Logic | Sim | `Task::Satisfy` |
| Solver | Sim | `Task::Optimize` |
| Memory | Sim se `cfg.sgdb` | `Task::Memory` |
| Predict | Sim | `Task::Predict` |

EXP3 aprende só se `AetherAgent::learn` for chamado. HTTP `/v1/aether/agent` não chama. Persistência em disco só com `policy_path`. O singleton da API mantém pesos no processo, sem atualizá-los sem teach/feedback. `RELATO`, com a ausência de `.learn(` na API `CONFERIDA`.

### 2.3 Quinze achados das bordas

| # | Achado | Onde | Custo sugerido | Status |
|---|---|---|---|---|
| 1 | `/v1/aether/agent` nunca chama `learn()` | `api/mod.rs` vs `agent/mod.rs` learn | médio | `CONFERIDO` grep vazio |
| 2 | `policy_path` default None na API | `agent/mod.rs` config; `agent_from_cfg` | baixo | `RELATO` |
| 3 | Modalidades D sem chamador de produção em `src/` | testes `agent_*` | baixo doc / alto integração | `RELATO` |
| 4 | Features `embed`, `mmap`, `sandbox`, `language-gemma` não ligam código | `Cargo.toml` | baixo | `CONFERIDO` para as quatro. Modalidades ocr/speech/vision **não** entram neste item |
| 5 | T-EMB / sidecar fora do chat e do recall default | `text_to_phases`; `encode_refuse` | alto | `CONFERIDO` |
| 6 | `memory.write` grava journal local, não SGDB live | `undo_sgdb.rs`, `tools/mod.rs` | médio | `RELATO` |
| 7 | `mcp.call` sem feature `mcp` não tem transporte real | `tools/mcp.rs` | baixo | `CORRIGIDO`: o retorno é `Unsupported` |
| 8 | Dois roteadores: EXP3 no `/agent`, ToolAgent no chat | `bus.rs` vs `agent/mod.rs` | alto | `RELATO`. Medição: os dois também divergem no veredito (`propose` vs `act`) |
| 9 | `semantic_match` morto em produção | `semantic.rs` | baixo | `CONFERIDO` |
| 10 | `/props` marca T-MOE `enabled: true` sempre | `api/mod.rs:1716–1718` | baixo | `RELATO` |
| 11 | graph só status; ingest não vem de visão | `api/mod.rs:1715`; `vision.rs:166` | médio | `RELATO` |
| 12 | CLI chat usa StubPort salvo `decision-pyo3` + `--vega` | `cli.rs` vs `decision_port.rs` | médio | `RELATO` |
| 13 | `ToolAgent::new` a cada turno do trio | `bus.rs:274` | médio | `CONFERIDO` a criação. Learn do trio é `learn_text`, não `agent.learn` |
| 14 | Scripts Python acoplados | gemma, code, research, dashboard; embed_server só teste/sidecar | baixo | `RELATO`. `embed_http.py`, `llm_sidecar.py` e ASR: o agente marcou `NÃO CONFIRMADO` |
| 15 | `http.get` default sem rede | `WorldPolicy` | baixo | `RELATO` |

### 2.4 Memória, como o agente resumiu

| Caminho | Escrita | Leitura | Gravado e não lido |
|---|---|---|---|
| ScopeLedger | `remember` | `cue`, `ledger_cite` | Drafts antigos se o SGDB hidratar pouco |
| SGDB | CLI, `remember_text` do trio, `put` | MemoryExpert, citações, preload | — |
| Undo journal | `memory.write` | peek/undo | Snapshots se nunca houver undo |
| PolicyMemory | arquivo JSON | dec_status, risk_policy, LinUCB | Chaves sem consumidor: `NÃO CONFIRMADO` pelo agente |
| MoE JSON | `router.persist` se houver path | `router.load` | Arquivo se a CLI nunca der teach |

---

## 3. Agente `f10c5600` — da pergunta à resposta

O agente não executou cargo nem mediu latência. Onde a medição posterior contradiz, vale a seção 0.

### 3.1 Recursos transversais relatados

| Recurso | Onde | Efeito |
|---|---|---|
| `ApiState` | `api/mod.rs:367` | lock curto; poison → `into_inner` `1042:1046` |
| `SgdbEdge` | `api/mod.rs:536` | lock durante recall/remember; rede dentro do lock do shard `2191:2199` |
| `AetherAgent` | `api/mod.rs:636-637` | lock durante todo `run_owned` e de novo na sonda |
| Fila HTTP | `api/mod.rs:638-659` | `sync_channel` default 128; `max_conns` 256 |
| Timeout | `api/mod.rs:97,824` | deadline 30 s; socket 10 s |
| Corpo | `api/mod.rs:89` | máximo 1 MiB |

Persistência relatada: SelfField, WorkingMemory, DegradationLatch e métricas sobrevivem no singleton. Pesos do roteador só mudam com `learn()`. Parser do trio é novo a cada turno. Chat com learn grava SGDB. Ledger local só muda em `/remember`.

### 3.2 Rota A — `POST /v1/aether/agent`

1. `aether_api.rs:129-162` → `serve_listener`.
2. `api/mod.rs:699-742` accept; fila ou conexões cheias → 503.
3. `653-679` worker; panic → 500. O binário release avisou `panic=abort`, então `catch_unwind` fica inativo. `MEDIDO` no stderr.
4. `776-791` lê o pedido; `requests += 1`.
5. Corpo > 1 MiB → 413.
6. Host/Origin não locais → 403.
7. POST sem `application/json` → 415.
8. Token, se configurado → 401.
9. `1213` → `agent_route`.
10. JSON inválido → 400.
11. `pipeline`/`steps` desvia para o pipeline.
12. Fato: `subject`/`relation` → `Task::Fact`.
13. SAT: `n` máximo 64.
14. QUBO: valida `n` antes da matriz.
15. Pré-SGDB só em `Task::Memory`, fora do lock do agente.
16. Lock do agente → `run_owned`.
17. `run_owned_with_cancel`.
18. Features, `coherence.begin_turn`, chave de trabalho.
19. Até `max_steps` default 2: probe, `top_k=2`, infer, merge.
20. Fato: FHRR; símbolo ausente ou `role_similarity < 0.05` → sem claim; autoridade ≤ 120 numa cadeia. Busca de símbolo é exata (`experts.rs:209`, `CONFERIDO`).
21. `certificate.decide`: `Act` só com autoridade ≥ 128 e gap ≥ 0.5. Transplante típico → `Propose` ou `Cite`. `MEDIDO`: `Brasil/capital` → `propose`, auth 120.
22. Latch, self-field, cancel.
23. `Outcome`.
24. Se `Abstain`: sonda SGDB, segundo lock, `should_probe`, no máximo Cite/Propose. `MEDIDO`: com SGDB ligado, a sonda pode propor texto alheio em vez de manter a abstenção.
25. Resposta JSON com digest. Não expõe `detail`, `cost_us`, `contradiction_details`, `working_hit`.

### 3.3 Rota B — `POST /v1/chat/completions`

1–8. Mesmo stack HTTP até `chat` (`api/mod.rs:3716`).
9. Modelo desconhecido → 404. `MEDIDO`: modelo `aether` é recusado; a API pede `aether-phase-160` ou `aether-local`. Sem user → 400.
10. Escopo proibido → 403.
11. Id `chatcmpl-aether-{requests}` e segundo `requests += 1` (`3753`, `CONFERIDO`).
12. Contexto: system + até 12 turnos, 1200 chars. Não entra no parser; só no T-LLM, segundo o agente.
13. `evidence_for`.
14. Spec SGDB remontada do env, sem reusar o cliente do servidor (`4066-4111`, `RELATO` do agente; o comentário R9 em `3748` está `CONFERIDO`).
15. Clona policy.
16. `TrioOpts { learn: true }` → `run_trio_turn`.
17. `ParserPort::new()` a cada turno.
18. Tokenize, fold, intent, relação, sujeito. Token não consumido → OOV (`language.rs:921-924`, `CONFERIDO`).
19. Sem similaridade semântica de frase no parser.
20. OOV: recall lexical SGDB; pode citar e gravar.
21. Goal ok: `ToolAgent::new`, recarrega fatos, tool `fact`, mesmo FHRR.
22. Abstenções do trio: solver vazio, P6 degradado, P2 rejeita prosa.
23. Se abstain, `ledger_cite` com hash do texto exato. Paráfrase não casa.
24. Resposta OpenAI + `x_aether`.

Medição da rota B, já corrigida na seção 0: pergunta canônica → `act`; `brasil` minúsculo → abstain; França/Portugal → abstain; `me diga a capital do Brasil` e `sede do governo` → cite de eco; `2+2` → OOV.

### 3.4 Rota C — CLI `aether-agent ask`

1. `aether_agent.rs` → `cli::run`.
2. `ask`.
3. Sem subject/relation → usage.
4. Agente novo por invocação. `config()` não chama `sgdb_fallback`; SGDB só com `--sgdb`.
5. `run` clona a `Task`.
6. Mesmo laço do MoE.
7. Abstain → exit 1. JSON sem digest, probe, `certificates[]`, `contested_groups`.

`MEDIDO` nesta revisão, binário release de 22/12: `ask --subject Brasil --relation capital` → `propose`, Brasília, auth 120.

### 3.5 Causas de abstenção relatadas

| Causa | Onde | Agent | Chat | CLI | Borda ou evidência |
|---|---|---|---|---|---|
| Payload / JSON / rota | `api/mod.rs` | 413/400 | idem | N/A | Borda |
| Auth / Host / Origin | idem | 401/403 | idem | N/A | Borda |
| Corpo sem campos | `agent_route` | 400 | N/A | usage | Borda |
| SAT/QUBO n > 64 | parse | 400 | trio sat vazio | CLI | Borda |
| Agente off | `agent_route` | 503 | N/A | N/A | Borda |
| Nenhum expert com claim | `coherence.rs` | 200 abstain | trio | idem | Evidência |
| FHRR sem símbolo / margem baixa | `experts.rs:209-220` | idem | fact tool | idem | Evidência. Inclui caixa diferente (`MEDIDO`) |
| Contradição | `coherence.rs` | idem | ToolAgent | idem | Evidência |
| gap < 0.5 ou auth insuficiente para Act | coherence / certificate | cite/propose/abstain | idem | idem | Misto |
| Latch / self-field / cancel | `agent/mod.rs` | idem | não no MoE direto | idem | Borda |
| Sonda pulada | `should_probe` | abstain mantido | N/A | N/A | Borda |
| Parser OOV | `language.rs:921` | N/A | abstain ou cite | chat CLI | Borda |
| P2 / certify | `bus.rs` | N/A | abstain | chat | Borda |
| P6 AND degradado | `bus.rs` | N/A | abstain | N/A | Borda |
| Ledger hash diferente | `ledger_cite` | N/A | abstain se o trio falhou | N/A | Borda |
| `last_user_text` vazio | chat | N/A | 400 | N/A | Borda |

Acréscimos medidos, ausentes da tabela do agente: fato inexistente com SGDB ligado pode virar `propose` auth 96; chat pode `act` com auth 120; sujeito em caixa diferente abstém mesmo com parse completo.

### 3.6 Sete verificações do agente

1. Freios de borda: `gap_min=0.5`, `ABSTAIN_CEILING=0.49`, `MIN_SCORE=0.5`, `should_probe`, matriz auth×gap. Ausência no FHRR/JSONL é evidência.
2. Campos calculados e não expostos: `detail`, `cost_us`, `contradiction_details`, `working_hit`.
3. Trabalho nem sempre usado: PhaseExpert no fato; telemetria em todo `/agent`; digest; `LlmPort::from_env` no meta; histórico do chat quando a saída NL falha antes do LLM.
4. Um mutex de `AetherAgent` serializa `/v1/aether/agent`. O chat não usa esse mutex no trio.
5. Por pergunta de chat: `ToolAgent`, experts, fatos, `ParserPort`, cliente SGDB via env.
6. Validações: JSON, task, escopo, auth. O agente não viu segunda validação de `n` dentro do agente depois da API.
7. `/agent` não aprende. Chat pode `learn_text` ≤ 120. EXP3 só em `learn()`. CLI `ask` é efêmero.

### 3.7 Quinze atritos do pacote

| # | Onde | Causa | Custo | Status |
|---|---|---|---|---|
| 1 | `api/mod.rs:636-637,2367` | Um agente global serializa `/agent` | alto | `RELATO` |
| 2 | `bus.rs:274`, `experts.rs` | ToolAgent e fatos recarregados a cada chat parseado | alto | `RELATO` |
| 3 | `text_to_phases` | Paráfrase não cita o ledger | médio | `CONFERIDO` o hash. Medição: paráfrase caiu em eco SGDB, não só em abstain |
| 4 | `language.rs:921-924` | Um token OOV zera o goal | alto se a saída for semântica | `CONFERIDO` |
| 5 | Memory probe 0 em `Task::Fact` | `/agent` não une SGDB ao fato estruturado | médio | `RELATO`. A sonda pós-abstenção é outro caminho, e ela leu o SGDB na medição |
| 6 | Chat abre SGDB pelo env | Não reusa o shard do servidor | médio | `RELATO` |
| 7 | Dois locks do agente + SGDB na sonda | Sonda cara e serial | médio | `RELATO` |
| 8 | CLI `ask` sem `sgdb_fallback` | Diferente do chat | baixo | `RELATO` |
| 9 | `run` clona `Task` | Custo em SAT/QUBO grandes | baixo | `RELATO` |
| 10 | Telemetria + S0 em cada `/agent` | Trabalho fixo por request | médio | `RELATO` |
| 11 | Phase + Transplant no mesmo fato | `top_k=2` | baixo | `RELATO` |
| 12 | `requests` duas vezes no chat | Contador duplo | baixo | `CONFERIDO` |
| 13 | Digest reserializa o JSON | Custo fixo | baixo | `RELATO` |
| 14 | Resposta omite detail/contradições | Evidência calculada e oculta | baixo | `RELATO` |
| 15 | Sem EmbedPort em `src/api` | Sem transdutor semântico na borda HTTP | alto | `RELATO` da ausência; FNV `CONFERIDO` |

O agente marcou `NÃO CONFIRMADO`: latências reais, diferença entre `data/facts.jsonl` e `builtin_facts`, sidecar scribe/LLM ligado no host. Os dois primeiros foram medidos depois (seção 0). O sidecar continua não medido.

---

## 4. Agente `b8181771` — doadores externos

O agente declarou: não editou, não baixou modelo, não rodou cargo. Licença dos pesos veio do model card, salvo onde disse que leu o LICENSE. Tamanho é o publicado, não VRAM medida. Dados de treino “não auditados”, salvo nota. Esta documentação **não reabriu** os cards. Tudo nesta seção é `RELATO`, exceto o que o próprio repositório já contém e foi relido.

Modos: S sidecar, V transplante offline, D destilação de regras/dados, A cópia de algoritmo.
Classes: VERDE MIT/Apache/BSD/CC0; AMARELA atribuição/share-alike/uso condicionado; VERMELHA NC ou incompatível.

### 4.1 O que o repositório já tinha medido, segundo o agente

| Item | Resultado relatado | Fonte citada pelo agente |
|---|---|---|
| Qwen3-Embedding-0.6B, PAWS | AUC 0,6909; ZCA, SpecTemp e RCA não superaram o cru | `ANALISE_TRANSDUTOR_SEMANTICO_2026-12-18.md` |
| Qwen3-Embedding, F4 v2 | 0,8451 (0,9366 com instrução); gate 0,974: reprovado | `F4_CLOSE_V3_HITL.md`, `QUASI_QI_EXECUCAO_2026-12-09.md` |
| BGE-M3 | F4 v2 0,9366; F4 v3 denso 0,5356, híbrido 0,9367: NO-GO | `F4_V3_DATASET_SPEC.md` |
| BGE-M3 no MTEB-BR | Vence BM25 em 2 tarefas, perde em 1, 3 sem resolução | `F4_EM_TESTES_2026-12-21.md` |
| bge-reranker-v2-m3 / Qwen3-Reranker-0.6B | 0,9437 / 0,9577: reprovados | `F4_CLOSE_V3_HITL.md` |
| Rerank F4 v3 | Teto do pool BM25 top-20 = 0,9663, abaixo do gate | `F4_EM_TESTES_2026-12-21.md` |
| SPLADE / jina-colbert-v2 | 0,6740 / 0,9267 (amostra 300): não passam | idem |
| Qwen2.5-1.5B + núcleo | Falsos atos 850 → 19; precisão 0,147 vs 0,150 | `LLM_EDGE_ABLATION.md` |
| E1 em tarefa real | Candidatos −3,2%, acerto 0,200 → 0,020: NO-GO | `E1_REAL_2026-12-21.md` |
| Formalização por embedding GI-02 | Acurácia 0,875, `false_act` 5: NO-GO | `data/aether_gi02_formalize_probe.json` |
| Biblioteca tipo Stitch I3.2 | MDL recusou (885,3 vs 16,0 bits): NO-GO; não era o Stitch completo | `QUASI_QI_EXECUCAO_2026-12-09.md` |
| Transplante HV | Gates passaram com 205 átomos sintéticos | `TRANSPLANT_HV.md` |

Sem medição nos docs que o agente leu: GLiNER (só scaffold), fala e visão. `PLANO_A1_D4.md` já teria escolhido Parakeet, Kokoro, PP-OCRv6, RF-DETR e SigLIP2. `RELATO`.

Alertas do agente, com o que foi relido:

- Cache local com licença não comercial, segundo o agente: jina-colbert-v2 (CC-BY-NC-4.0), splade-v3 e splade-cocondenser (CC-BY-NC-SA-4.0). `docs/DONOR_ORDER_BASELINE.md:106` já marca jina-colbert-v2 como proibido. `CONFERIDO` esse trecho do doc; o LICENSE do Hugging Face não foi reaberto aqui.
- `tools/f4_v3_colbert.py` default `jinaai/jina-colbert-v2`. `tools/f4_v3_splade.py` default `naver/splade-v3`. `CONFERIDO` o default dos scripts.
- Host: o agente disse que `nvidia-smi` mostrou RTX 3050 Laptop 6 GB. `RELATO` desta documentação; o `nvidia-smi` não foi repetido agora.

### 4.2 Embeddings

| Modelo | Tamanho | Licença relatada | Classe | Nota |
|---|---|---|---|---|
| Qwen3-Embedding-0.6B | 596M | Apache-2.0 | VERDE | Já medido; baseline |
| mLateOn | 307M | Apache-2.0 | VERDE | Multivetor, pt. MIRACL 65,61 vs 57,64 do Qwen3, dado do autor segundo o agente |
| mDenseOn | 307M | Apache-2.0 | VERDE | pt; treino com dados traduzidos por máquina |
| granite-embedding-311m-multilingual-r2 | ONNX int8 299 MB | Apache-2.0 | VERDE | pt, 768d, MRL |
| granite-embedding-97m-multilingual-r2 | ONNX int8 94 MB | Apache-2.0 | VERDE | pt, 384d, CPU |
| harrier-oss-v1-270m / 0.6b | 268M / 596M | MIT | VERDE | pt |
| embeddinggemma-2 | 744M | Apache-2.0 | VERDE | texto, imagem e áudio, 768d |
| Nemotron-3-Embed-1B-BF16 | 1,14B | OpenMDW-1.1, texto lido pelo agente | AMARELA | Manter avisos; rescinde em litígio |
| jina-embeddings-v5-text-small | 596M | CC-BY-NC-4.0 | VERMELHA | Não usar |

### 4.3 Rerankers

| Modelo | Tamanho | Licença | Classe | Nota |
|---|---|---|---|---|
| Qwen3-Reranker-0.6B | 596M | Apache-2.0 | VERDE | Já medido |
| bge-reranker-v2-m3 | 568M | Apache-2.0 | VERDE | Já medido |
| gte-multilingual-reranker-base | 306M | Apache-2.0 | VERDE | Ganho em pt NÃO VERIFICADO pelo agente |
| Nemotron-3.5-Rerank-1B-BF16 | 1,55B | OpenMDW-1.1 | AMARELA | pt, multimodal |
| LightOn-rerank-PW-0.8B | 853M | Apache-2.0 | VERDE | Treino só em inglês |
| jina-reranker-v3 | 597M | CC-BY-NC-4.0 | VERMELHA | Não usar |

### 4.4 Extração e parsing

| Item | Tamanho | Licença | Classe | Nota |
|---|---|---|---|---|
| gliner2.5-multi-v1 | 1,1 GB | Apache-2.0 | VERDE | Entidades, registros, relações. F1 em pt NÃO VERIFICADO |
| gliner-relex-multi-v1.0 | 1,2 GB | Apache-2.0 | VERDE | Entidades e relações; ONNX |
| gliformer-multi-base-v1 | não apurado | Apache-2.0 | VERDE | Card: 34,73% F1 tipado zero-shot CoNLL04, segundo o agente |
| gliner_multi-v2.1 | 289M | Apache-2.0 | VERDE | Só NER. A v0 era CC-BY-NC, segundo o agente |
| glirel-large-v0 | não apurado | Pesos sem licença declarada; código Apache-2.0 | AMARELA | Não usar os pesos até esclarecer |
| mREBEL | 611M | CC-BY-NC-SA-4.0 | VERMELHA | Não usar |
| spaCy pt_core_news | não apurado | CC-BY-SA-4.0 | AMARELA | Share-alike |
| UD Bosque | dados | CC-BY-SA-4.0, LICENSE lido pelo agente | AMARELA | Share-alike |
| Duckling | código | BSD, LICENSE lido pelo agente | VERDE | Datas e números; pt NÃO VERIFICADO |

O agente não achou parser AMR específico de português no Hugging Face.

### 4.5 LLM para JSON e tool calling

| Modelo | Q4 / tamanho | Licença | Classe | Nota |
|---|---|---|---|---|
| granite-4.2-3b | 2,1 GB | Apache-2.0 | VERDE | Preferido pelo agente: pt, tool calling, GGUF oficial |
| Qwen3.5-4B / 2B | 2,6 / 1,2 GB | Apache-2.0 | VERDE | GGUF de terceiro |
| gemma-4-E2B / E4B | 3,2 / 4,9 GB | Apache-2.0 | VERDE | E4B apertado em 6 GB |
| Ministral-3-3B-Instruct-2512 | 3,8B | Apache-2.0 | VERDE | pt |
| SmolLM3-3B | 3,1B | Apache-2.0 | VERDE | pt nativo, segundo o agente |
| MiniCPM5-2B | 1,5 GB | Apache-2.0 | VERDE | Card declara só inglês e chinês |
| LFM3-1.7B | 1,0 GB | LFM Open License v1.0 | AMARELA | Uso comercial vedado acima de US$ 10 milhões de receita |
| functiongemma-270m-it | 268M | Gemma | AMARELA | Termos próprios |
| xLAM-2-1b-fc-r | 1,5B | CC-BY-NC-4.0 | VERMELHA | Não usar |

Gramática de JSON citada: llguidance (MIT) e XGrammar (Apache-2.0). O agente disse que isso garante forma, não verdade.

### 4.6 Coder

| Modelo | Tamanho | Licença | Classe | Nota |
|---|---|---|---|---|
| Qwen2.5-Coder-1.5B-Instruct | Q4 1,1 GB | Apache-2.0 | VERDE | Leve |
| Qwen2.5-Coder-7B-Instruct | 7,6B | Apache-2.0 | VERDE | Offload provável |
| Qwen2.5-Coder-3B-Instruct | 3,1B | qwen-research | VERMELHA | Licença diferente do 1.5B e do 7B |

Coders mais novos encontrados pelo agente tinham cerca de 30B. granite-4.2-3b também cobriria código, segundo o agente.

### 4.7 MoE pequeno

| Modelo | Tamanho | Licença | Classe | Nota |
|---|---|---|---|---|
| granite-4.0-h-tiny | 6,9B; Q4 4,0 GB | Apache-2.0 | VERDE | O que melhor cabe, segundo o agente. Parâmetros ativos NÃO VERIFICADOS por ele |
| MiniCPM5-15B-A2.5B | Q4 8,7 GB | Apache-2.0 | VERDE | Offload para RAM |
| OLMoE-1B-7B-0125-Instruct | 6,9B | Apache-2.0 | VERDE | Card destina a pesquisa e educação |
| LFM2-8B-A1B | 8,3B | lfm1.0 | AMARELA | Mesmo tipo de licença do LFM3 |

Reuso, marcado pelo agente como avaliação dele, não medida: o algoritmo de roteamento pode inspirar EXP3/LinUCB; saídas do modelo entram em quarentena; estatística de especialista ativo é só sonda; um especialista isolado não é módulo destacável.

### 4.8 ASR e VAD

| Item | Tamanho | Licença | Classe | Nota |
|---|---|---|---|---|
| whisper-large-v3-turbo + whisper.cpp | q5 547 MB | MIT | VERDE | Caminho simples no Windows |
| granite-speech-5.0-470m-turboctc | 902 MB | Apache-2.0 | VERDE | pt com pontuação. A variante `-nc` é VERMELHA |
| granite-speech-5.0-2b | Q4 1,1 GB + 1,1 GB | Apache-2.0 | VERDE | pt, llama.cpp |
| cohere-transcribe-2.0-nano | 870 MB | Apache-2.0 | VERDE | pt, tempo por palavra |
| Qwen3-ASR-0.6B | 938M | Apache-2.0 | VERDE | pt |
| parakeet-tdt-0.6b-v3 | int8 ~630 MB | CC-BY-4.0 | AMARELA | Card diz treino com português europeu; reavaliar o plano |
| Silero VAD 6.3 | 2 MB | MIT, LICENSE lido | VERDE | Escolha direta do agente |
| TEN VAD | não apurado | Apache-2.0 com condições | VERMELHA | Proíbe competir com a Agora, segundo o agente |

### 4.9 TTS

| Item | Tamanho | Licença | Classe | Nota |
|---|---|---|---|---|
| Kokoro-82M | int8 88 MB | Apache-2.0 | VERDE | 3 vozes pt-BR. Exemplo usa espeak-ng GPL-3.0: isolar em processo |
| Piper pt_BR faber, cadu, jeff | 60 MB cada | Repo MIT; dados CC0 | AMARELA | Motor atual piper1-gpl é GPL-3.0; o MIT antigo está arquivado |
| Chatterbox pt-BR | ~3 GB | MIT | VERDE | Clona voz; exige consentimento. Marca d'água NÃO VERIFICADA pelo agente |
| Qwen3-TTS-12Hz-0.6B-CustomVoice | 906M | Apache-2.0 | VERDE | Variante brasileira NÃO VERIFICADA |
| Pocket TTS sem clone | 100M | CC-BY-4.0 + usos proibidos | AMARELA | pt, CPU |
| Supertonic 3 | ~380 MB | OpenRAIL-M | AMARELA | Restrições repassadas a derivados |
| F5-TTS pt-br | não apurado | CC-BY-NC-4.0 | VERMELHA | Não usar |
| XTTS-v2 | não apurado | Coqui Public Model License | VERMELHA | Termos não lidos; o agente tratou como bloqueado |

### 4.10 Visão

| Item | Tamanho | Licença | Classe | Nota |
|---|---|---|---|---|
| SigLIP2-base-patch16-224 | 375M | Apache-2.0 | VERDE | Imagem e texto |
| DINOv2-small | 22M | Apache-2.0 | VERDE | Só imagem |
| DINOv3-S | 22M | dinov3-license | AMARELA | Acesso controlado |
| RF-DETR nano | 30M | Apache-2.0 | VERDE | Atto, Femto, Pico, XL e 2XL seriam PML 1.0 |
| D-FINE small | 10M | Apache-2.0 | VERDE | Detecção |
| Grounding DINO tiny | 172M | Apache-2.0 | VERDE | Vocabulário aberto |
| YOLO26 | não apurado | AGPL-3.0 | VERMELHA | Incompatível com distribuição MIT/Apache |
| PP-OCRv6 small rec/det | 20 + 9 MB | Apache-2.0 | VERDE | pt NÃO VERIFICADO nominalmente |
| ocrs 0.14.0 | não apurado | MIT OR Apache-2.0 | VERDE | Pesos NÃO VERIFICADOS |
| granite-docling-v2-500m | 577M | Apache-2.0 | VERDE | Documento para estrutura |
| Qwen3-VL-2B-Instruct | 2,1B | Apache-2.0 | VERDE | VLM geral |
| granite-vision-5.0-4b | 4,0B | Apache-2.0 | VERDE | Tabelas e gráficos |

### 4.11 Raciocínio, abstração e solvers

| Item | Licença | Classe | Nota |
|---|---|---|---|
| ARC-AGI-1 / ARC-AGI-2 | Apache-2.0 | VERDE | v2: 1000 treino, 120 avaliação, segundo o agente |
| ARC-AGI-3 | Toolkit MIT; Kaggle indica Apache-2.0 | VERDE | 25 jogos públicos |
| re-arc / arc-dsl | MIT | VERDE | Geradores e DSL |
| BARC 200k | MIT | AMARELA | Gerado com GPT-4o; termos OpenAI NÃO VERIFICADOS |
| Stitch | MIT | VERDE | Crate 0.1.0 de 2022. Reabrir só com família nova; a versão parcial já deu NO-GO |
| DreamCoder | MIT | VERDE | Parado desde 2023 |
| LILO / E-Stitch | GitHub não detecta licença | AMARELA | Só ideias. E-Stitch como MIT no repo: o agente não confirmou |
| egg 0.11.0 / egglog 3.0.0 | MIT | VERDE | Crate nova exige HITL |
| CaDiCaL / Kissat | MIT | VERDE | Oráculo externo |
| Z3 | MIT, LICENSE lido | VERDE | SMT |
| cvc5 | BSD modificada | VERDE | Evitar builds com dependência GPL |
| varisat 0.2.2 | MIT/Apache-2.0 | VERDE | Sem release desde 2020 |
| splr 0.19.0 | MPL-2.0 | AMARELA | Não copiar código |
| RustSAT 0.7.5 | MIT | VERDE | Interface para solvers |

### 4.12 Conhecimento

| Fonte | Licença | Classe | Nota |
|---|---|---|---|
| Wikidata | CC0 nos dados estruturados | VERDE | Propriedades e restrições podem virar regras. Pipeline já existe em `tools/l2_wikidata.py` (`CONFERIDO` que o arquivo existe) |
| OpenWordNet-PT 1.1.0 | CC-BY-4.0 + WordNet | AMARELA | 2,2 MB, pt |
| Open English WordNet | CC-BY-4.0 + WordNet | AMARELA | |
| ATOMIC 2020 | Dados CC-BY; código Apache-2.0 | AMARELA | 1,33M tuplas, inglês |
| ConceptNet 5 | Dados CC-BY-SA-4.0; código Apache-2.0 | AMARELA | Tem pt; pacote separado |
| AMIE | CC-BY-4.0 | AMARELA | Minera regras |

### 4.13 Runtimes

| Runtime | Licença | Classe | Uso relatado |
|---|---|---|---|
| llama.cpp v1.2.0 | MIT | VERDE | LLM, VLM, granite-speech |
| ONNX Runtime 1.32.0 | MIT | VERDE | Embeddings, OCR, TTS, VAD |
| sherpa-onnx 2.0.4 | Apache-2.0 | VERDE | Fala; conferir espeak-ng |
| ort 2.0.0-rc.15 | MIT OR Apache-2.0 | VERDE | Ainda release candidate |
| tract-onnx 0.23.12 | MIT OR Apache-2.0 | VERDE | ONNX em Rust |
| candle-core 0.11.1 | MIT OR Apache-2.0 | VERDE | Modelos em Rust |

O agente lembrou `DEPENDENCY_POLICY.md`: começar por sidecar. Crate nova exige revisão e HITL.

### 4.14 Top 8 do agente, por retorno/esforço

1. Wikidata: triplas e restrições. Esforço baixo. Ataca memória pobre; o agente citou E1 real com 4,5% das perguntas verificadas (`RELATO` desse percentual).
2. OpenWordNet-PT. Sinônimos em português sem modelo.
3. gliner2.5-multi-v1 contra gliner-relex-multi. Medir F1 em pt-BR antes de adotar. O scaffold atual aponta para o modelo base, não para o multi (`CONFERIDO` o default do script).
4. CaDiCaL e Z3 como oráculos externos de SAT/UNSAT.
5. granite-4.2-3b + gramática JSON em llama.cpp. Autoridade ≤ 120; o núcleo valida.
6. re-arc + arc-dsl + ARC-AGI-2 para tarefas fora da família. Avaliação pública fora da biblioteca.
7. mLateOn no lugar do jina-colbert-v2. Hipótese de sonda; não reabre a F4 sozinho.
8. Silero VAD + Whisper turbo + Kokoro. Comparar Whisper com granite-speech-470m em áudio brasileiro.

Fora do top 8, segundo o agente: Stitch, porque a versão parcial já deu NO-GO no MDL; embeddings densos novos, porque o gargalo medido não é só o doador.

### 4.15 Cuidados relatados

- Share-alike: ConceptNet, UD Bosque e spaCy pt em pacotes separados.
- CC-BY: crédito no manifesto e na distribuição.
- Destilação: o agente não achou cláusula contra destilação nas licenças que leu (OpenMDW, LFM, TEN VAD), e declarou que não fez revisão jurídica. Termos Llama e Gemma não lidos; modelos Llama ficaram de fora.
- Fixar commit e hash do Hugging Face.
- SREDFM: lista de idiomas truncada; português não confirmado pelo agente.
- BARC: termos da OpenAI não abertos.

---

## 5. O que esta documentação não fez

- Não reabriu cada `arquivo:linha` marcado `RELATO`.
- Não reabriu cards nem LICENSE dos doadores na passagem do inventário. A seção 6 registra o que a pesquisa web posterior abriu.
- Não mediu visão, fala, OCR, scribe ou LLM sidecar.
- Não promove gate, E1, N6, F4 nem P6.
- Não altera código.
- Não reabre, nesta inclusão, cada URL da seção 6. O texto distingue página aberta, trecho de busca e URL não recuperada.

---

## 6. Pesquisa web de 2026 — soluções possíveis, com fontes

> Pesquisa de 2026-12-23, depois do inventário. Não é gate. `UNKNOWN ≠ GO`.
> Número de paper, blog ou card **não** foi remedido no AETHER.
> Princípio transferido ≠ implementação. Crate nova continua exigindo HITL.
> Chave da pesquisa: `md/L3/mcp/1798065813642061`.
> Chave desta inclusão no arquivo: `md/L3/mcp/1798066039041062`.

### 6.1 Como a fonte foi lida

| Marca | Significado |
|---|---|
| `ABERTA` | A página ou o PDF foi aberto nesta pesquisa. |
| `BUSCA` | O trecho veio do resultado de busca; a página inteira não foi relida linha a linha. |
| `NÃO CONFIRMADO` | A fonte não fechou o ponto. |

### 6.2 O que a pesquisa muda na ordem

Os defeitos medidos na seção 0 têm solução local. Trocar embedding não é o primeiro passo. A F4 do repositório já reprovou embedding, reranker, SPLADE e ColBERT; paper novo não reabre esse gate.

| Problema medido | Solução apontada pela fonte | O que a fonte não prova |
|---|---|---|
| `brasil` não acha `Brasil` | Casefold Unicode antes do lookup | Que o FHRR do AETHER passa a acertar |
| França e Portugal ausentes do corpus default | Triplas Wikidata `P36`, dados estruturados CC0, só valor vigente | Que o transplante responde sem contradição |
| Sonda devolve o primeiro hit | Exigir sujeito e relação no texto do hit; score alto sozinho não basta | O limiar certo para o SGDB |
| Chat grava a própria resposta e depois a cita | Tratar texto gerado como derivado, com linhagem até a fonte | O ganho de cobertura depois do filtro |
| Chat diz `act` com autoridade 120 | Não é problema de modelo. É o critério da ferramenta: `ToolAgent` marca `Act` quando o critério de sucesso é satisfeito (`src/agent/tool_agent.rs:442`) | — |

### 6.3 Identidade, alias e corpus

**Casefold.** O Unicode publica o mapa de case folding para eliminar diferença de caixa. `ABERTA`: [CaseFolding.txt](https://www.unicode.org/Public/UNIDATA/CaseFolding.txt). O texto oficial diz que, se todos os caracteres forem mapeados, as diferenças de caixa são eliminadas, e que case folding não preserva a forma de normalização. A síntese da busca citou o mapeamento `ß→ss` como exemplo de folding completo. Para casamento, a prática descrita em fonte secundária é NFKC, depois casefold, opcionalmente tirar diacrítico, colapsar espaço, e só então comparar. `BUSCA`: [Unicode Normalization for Entity Resolution](https://www.minimalistinnovation.com/post/unicode-normalization-entity-resolution), 2026-03-13. Isso casa com o defeito medido: o parser aceitou `brasil`, e `experts.rs:209` só encontra a chave `Brasil`.

**Dump de nomes.** `BUSCA`: [wikidata.names_20260902](https://dataset.sh/datasets/reference/wikidata/versions/2026-09-02/table/wikidata.names_20260902). O dump de 2026-09-02 descreve, por entidade e idioma, rótulo, aliases, descrição e um campo `label_normalized` com NFKC, casefold e colapso de espaço. A síntese da busca também disse que a diretriz de alias em português do Wikidata pede grafias alternativas e dispensa variante só de caixa, porque a busca já ignora caixa. A página dessa diretriz não foi aberta; fica `NÃO CONFIRMADO`.

**Wikidata, licença.** `ABERTA`: [Wikidata:Licensing](https://www.wikidata.org/wiki/Wikidata:Licensing). Dados estruturados dos namespaces main, Property, Lexeme e EntitySchema estão em CC0. Texto de outros namespaces é CC-BY-SA 4.0. `BUSCA`: [SPARQL query service/Copyright](https://www.wikidata.org/wiki/Wikidata:SPARQL_query_service/Copyright) e a página de [exemplos SPARQL](https://www.wikidata.org/wiki/Wikidata:SPARQL_query_service/queries/examples/en). O endpoint público citado nas buscas é `https://query.wikidata.org/sparql`. O pipeline local usa o espelho QLever, porque o WDQS oficial já tinha devolvido 429 nesse script.

**Brasil e capital.** `ABERTA`: [Brazil (Q155)](https://www.wikidata.org/wiki/Q155). Alias padrão inclui `Brasil`. A declaração `capital` lista `Rio de Janeiro` com fim em 22 April 1960 e `Brasília` com início em 22 April 1960. Transplantar todo `P36` sem data e sem rank cria contradição.

**Propriedade P36.** `ABERTA`: [Property:P36](https://www.wikidata.org/wiki/Property:P36). Em inglês, o rótulo é `capital` e os aliases incluem `seat of government`, `capital city` e `administrative seat`. A página pede qualificador de início/fim e rank preferido quando há mais de um valor. `ABERTA` no relatório em português: [List of properties/all/pt](https://www.wikidata.org/wiki/Wikidata:Database_reports/List_of_properties/all/pt). Lá, `P36` tem rótulo `capital`, descrição `principal cidade de um país, estado, província ou outro tipo de entidade administrativa territorial`, alias `cidade capital`, e 78.894 usos. `sede do governo` **não** aparece como alias de `P36` nesse relatório. A busca também devolveu o [relatório em espanhol](https://www.wikidata.org/wiki/Wikidata:Database_reports/List_of_properties/all/es), o [relatório sem filtro de idioma](https://www.wikidata.org/wiki/Wikidata:Database_reports/List_of_properties/all) e a [página de discussão de P36](https://www.wikidata.org/wiki/Property_talk:P36). Essas três páginas não acrescentaram alias português além do relatório `pt`.

**Sede do governo.** `BUSCA`: [ConceptNet, seat of government](https://conceptnet.io/c/en/seat_of_government) lista o sinônimo português `sede do governo`. Os dados do ConceptNet são CC-BY-SA, conforme o inventário do agente de doadores; a página de licença do ConceptNet não foi reaberta nesta pesquisa. Uso compatível: tabela de relação separada, com atribuição. Não misturar no banco CC0. A mesma busca devolveu páginas laterais que **não** fecharam o alias português: [GPTKB capital](https://gptkb.org/prop/P234/), [GPTKB Lisbon](https://gptkb.org/entity/E3151/), [DBpedia Lisbon](https://dbpedia.org/page/Lisbon) e [thesaurus altervista](https://thesaurus.altervista.org/dict/en/seat+of+government). Nenhuma delas foi usada como fonte do alias.

**Pipeline local.** `tools/l2_wikidata.py` já consulta um espelho Wikidata (`qlever.cs.uni-freiburg.de`). A consulta atual pede cidadania (`P27`) e continente (`P30`), com rótulos `lang = en`. Não cobre `P36` nem rótulo em português. `CONFERIDO` no arquivo, linhas 31–46.

**KGQA em português.** `ABERTA` o trecho do PDF via busca: [ERAMIA-RS 2026, DOI 10.5753/eramiars.2026.35721](https://doi.org/10.5753/eramiars.2026.35721), publicado em 2026-11-09. O texto avalia QALD-9 e LC-QuAD 1.0. Recall@K mede cobertura de candidatos, não a decisão final. O casamento de menção e rótulo usa normalização sem caixa. No LC-QuAD, a estratégia híbrida chega a R@50 95,4%; no QALD-9, 88,7%. Com exact match, a consulta nominal no LC-QuAD tem R@1 91,2%, e a descritiva 75,7%: o próprio texto diz que o contexto pode introduzir ruído quando a menção já coincide com o rótulo. Sem exact match, a descritiva sobe o R@50. Esses números são do paper, em inglês de dataset, e **não** foram remedidos no AETHER. O resumo também diz que contexto sintético de LLM pode resgatar menção fragmentada e desviar um casamento que já era exato. Para o AETHER, isso reforça o casefold e desaconselha colocar LLM na frente do casamento exato. O GI-02 já tinha `false_act` 5 (`md/L3/mcp/1797697379116103`; artefato `data/aether_gi02_formalize_probe.json`, acurácia 0,875).

`BUSCA`: [KGQAPT, PROPOR 2024](https://aclanthology.org/2024.propor-1.6.pdf) e [elbemiranda/KGQApt](https://github.com/elbemiranda/KGQApt). O abstract apresenta o primeiro KGQA em português sobre QALD, com cinco componentes: análise, classificação, mapeamento de frase, geração de consulta e ranqueamento. Entity linking combina DBpedia Spotlight e Wikifier. A síntese da busca relatou F1 41,9% em QALD; o número 45,8% em LC-QuAD apareceu no relato anterior desta sessão e **não** foi relido no PDF nesta inclusão. Não remedido aqui.

**Base em português.** `BUSCA`: [WordLift Content Analysis v3](https://wordlift.io/blog/en/content-analysis/). O trecho aberto na busca data o benchmark offline em 14 September 2026. O blog afirma que o linking em português falhou até a base ganhar rótulos, aliases e mapeamentos em português. No recorte visto, 6,4 milhões de entidades deram 42,2% e 13,5 milhões deram 84,3%. É relato do fornecedor, não replicação independente. A abordagem declarada combina casamento lexical de rótulo/alias com recuperação vetorial.

**Linking cruzado.** `BUSCA`: [JCDL 2026, Beyond Keywords](https://dl.acm.org/doi/full/10.1145/3805696.3846031). A síntese diz que o método consulta `wbsearchentities` do Wikidata em português, entre outros idiomas, para recuperar candidatos. Training-free. Não remedido.

**OpenWordNet-PT.** `ABERTA`: [release v1.1.0](https://github.com/own-pt/openWordnet-PT/releases/tag/v1.1.0), 2026-04-19, asset `own-pt-2026.04.07.tar.xz` de 2,2 MB, com Cygnet. `ABERTA`: [LICENSE](https://raw.githubusercontent.com/own-pt/openWordnet-PT/master/LICENSE). CC-BY-4.0, com base no Princeton WordNet 3.0 e na [licença desse WordNet](http://wordnet.princeton.edu/wordnet/license/). A síntese da busca atribui cerca de 52.500 synsets alinhados ao Princeton, com uso em BabelNet, Freeling e OMW; esse total veio da síntese, não de contagem local. Fontes laterais vistas só na busca: [Open Knowledge Graphs](https://openknowledgegraphs.com/resource/openwordnet-pt/), [LDK 2021, embeddings](https://drops.dagstuhl.de/storage/01oasics/oasics-vol093-ldk2021/OASIcs.LDK.2021.21/OASIcs.LDK.2021.21.pdf), [STIL, ALiB](https://sol.sbc.org.br/index.php/stil/article/view/25475), [revisão sistemática LatinoWare 2025](https://doi.org/10.5753/latinoware.2025.16271). A síntese também mencionou um paper PROPOR 2026 de aumento de NER por sinônimo e um estudo de 2016; as URLs desses dois **não** foram recuperadas. A mesma síntese diz que não apareceu paper 2025–2026 de entity linking dedicado ao OpenWordNet-PT. Serve para sinônimo de relação, com crédito. Não substitui o identificador Wikidata.

**Alias Wikidata antigo.** `BUSCA`: [arXiv 1912.06214](https://arxiv.org/abs/1912.06214) trata título de entidade não padronizado e alias no Wikidata como dificuldade de linking. A síntese atribuiu cerca de 8% de ganho a abordagem neural com contexto. É de 2019; entra só como contexto. A síntese da primeira busca ainda citou uma revisão sistemática de fevereiro de 2026 sobre datasets de EL no Wikidata e multilinguismo; a URL dessa revisão **não** foi recuperada.

### 6.4 Sonda, primeiro hit e abstenção

O defeito medido: `Portugal capital` e `Atlântida capital` voltaram `propose`, autoridade 96, com texto de smoke. `prefetch_probe_claim` pede `recall_text(..., 1)` e promove o primeiro hit (`src/api/mod.rs:2224-2240`). `CONFERIDO`.

**Magnitude Mirage.** `ABERTA` o PDF: [EMNLP 2026, aclanthology 2026.emnlp-main.517](https://aclanthology.org/2026.emnlp-main.517.pdf). O resumo diz que limiar sobre o score bruto do primeiro resultado degrada quando a consulta exige mais do que casamento semântico, e que a diferença entre o primeiro e o k-ésimo score, ou a variância da lista, discrimina melhor do que a magnitude. A síntese da busca nomeia esses sinais como Score Gap e LSMV, e cita ganho de AUROC de até 0,16. Os AUROC do paper são de retrievers neurais em BEIR, BRIGHT e TEMPO. Não valem para o SGDB. O princípio transferível é: não aceitar o primeiro hit só porque o score parece alto.

**Hit sem resposta.** `BUSCA`: [palinode issue 73](https://github.com/phasespace-labs/palinode/issues/73). A síntese da busca registra o protocolo inicial: limiar 0,40, 32 de 78 consultas sem resposta ainda devolviam falso positivo, com score RRF 1,0 apesar de cosseno bruto cerca de 0,42. A atualização de 2026-08-28, já registrada nesta sessão, diz que o limiar 0,45 ainda devolvia hit em 25/78. Corpus sintético de outro projeto. Não é medida do AETHER.

**Exigir os termos da claim.** `BUSCA`: [remem PR 464](https://github.com/majiayu000/remem/pull/464). O autor diz que um limiar global não separou pergunta sem premissa de pergunta válida, e que o filtro passou a exigir confiança de evidência sobre os termos da claim. O 10/10 citado é do golden set deles. A regra estreita aplicável ao defeito medido: o hit só vira claim se o texto contiver o sujeito e a relação pedidos. Hit de smoke sobre `Portugal capital` cairia fora.

**Abstenção com contexto enganoso.** `BUSCA`: [AACL 2026, GRAB-RAG](https://aclanthology.org/2026.aacl-long.153/). Modelos pequenos abstêm quando o contexto falta e ainda respondem 41,6% das perguntas com contexto enganoso; 63% dessas respostas ecoam a entidade errada plantada. `BUSCA`: [INLG 2026, Refusal in the Tail](https://aclanthology.org/2026.inlg-long.66/). A síntese diz que critique-scaffolded DPO elevou a recusa de cerca de 3% para 72–92%. A mesma síntese citou RegimeAbstain, setembro de 2026, com queda de resposta confiante errada de 39,5% para 20,6%; a URL desse trabalho **não** foi recuperada. Os três são de LLM. O AETHER não deve copiar o mecanismo; o ponto útil é que “há um hit” não é o mesmo que “o hit responde à pergunta”.

**Conformal 2026.** Fontes abertas ou vistas na busca, todas de LLM ou de mudança de domínio:

- [Geometry-Calibrated Conformal Abstention](https://arxiv.org/abs/2604.27914), 2026-04-30. `ABERTA` a página do abstract. HTML: [arxiv.org/html/2604.27914](https://arxiv.org/html/2604.27914).
- [Beyond Surface Statistics](https://arxiv.org/html/2604.16217v1). `ABERTA` a página.
- [ACL Findings 2026, CP sob continual domain pretraining](https://aclanthology.org/2026.findings-acl.388.pdf). `ABERTA` o PDF. O texto diz que CP perde validade quando o domínio de teste muda, e que cobertura alta pode inflar o conjunto de predição em pergunta sem resposta.
- [CoFact, ICLR 2026](https://proceedings.iclr.cc/paper_files/paper/2026/file/bd074b828bbd782d4bece89306caff84-Paper-Conference.pdf). `ABERTA` o PDF; o abstract cita avaliação em WikiData.
- `BUSCA`: [NCT-Adapt, Verace](https://verace.in/research/nct-adapt-calibrated-confidence). Página de fornecedor sobre confiança calibrada por predictive coding. Não é paper revisado nesta pesquisa.

O princípio transferível é calibrar o corte num conjunto separado e abster fora dele. Score de perplexidade de token não entra no núcleo. P6 v4 já foi NO-GO com `false_act=2`; estes papers não reabrem o gate.

### 6.5 Eco de memória

A medição local: `me diga a capital do Brasil` e `qual a sede do governo do Brasil` citaram respostas anteriores, inclusive citação dentro de citação. O chat grava a utterance com `learn_text`.

- `ABERTA` o resumo via busca e o texto salvo: [When Generated Answers Become Evidence](https://doi.org/10.5281/zenodo.23574323), 2026-10-22. Em fóruns, o erro composto por respostas já geradas foi fraco (0,3–2,5% das respostas erradas); o risco maior ficou no primeiro reuso de uma resposta aceita por engano. Domínio diferente do SGDB do AETHER.
- `BUSCA`: [Do RAG Systems Cite Themselves?](https://doi.org/10.1145/3799682.3841081), 2026-11-06. Em fluxos de 100 rodadas, memórias geradas ocuparam 27,6–28,4% dos slots tardios e a linhagem colapsou em 10,7–11,7% das respostas. LineageGuard exige fonte-raiz, admite só cartão extrativo verificado e devolve a citação à fonte primária. Os autores dizem que isso é contrato de proveniência, e que no 2Wiki o F1 caiu: há troca entre segurança e utilidade.
- `ABERTA` a página de busca: [Memory Echo and FPA](https://promptlabster.io/papers/2610.17763/memory-echo-and-fpa-how-writing-recaps-back-into-an-agent-s-memory-turns-one-old). Relata que recapitulação regravada mantém a nota antiga ocupando resultado mesmo depois de correção. A síntese da busca cita filtro de linhagem FPA reduzindo presença persistente de 0,427 para 0,057. Preprint; números em quarentena.
- `ABERTA`: [ConsistencyGate, arXiv 2607.22962](https://arxiv.org/html/2607.22962), 2026-07-25. Propõe controle de admissão na escrita por self-consistency. A síntese cita queda de contaminação de 50% para 1,2% em benchmark sintético. Não remedido.
- `BUSCA`: [prompt-injection worm em memória RAG](https://doi.org/10.20944/preprints202610.2588.v1), 2026-10-27. Trata a replicação como processo de ramificação. O trecho diz que `R0 > 1` já aparece num modelo aberto de 8B, e que em 32B `R0` satura perto de 5,7. Memória curta das próprias respostas é o amplificador. Relevante porque o chat grava a utterance no mesmo índice que depois consulta. A busca também devolveu [samtout/rag-worm](https://github.com/samtout/rag-worm); o repositório não foi aberto.

Regra compatível com a escada: não gravar a utterance do chat como fato recuperável, ou gravá-la com linhagem e nunca usá-la como evidência de outra pergunta.

### 6.6 Formalizar a pergunta

**GLiNER.** `ABERTA`: [fastino/gliner2.5-multi-v1](https://huggingface.co/fastino/gliner2.5-multi-v1). Card: 287M parâmetros, encoder mDeBERTa-v3-base, multilíngue, Apache-2.0, extração de entidades, classificação, registros e relações, cerca de 594 MB em FP16. A família marca `gliner2.5-base-v1` como inglês e `gliner2.5-multi-v1` como o checkpoint multilíngue. A síntese da busca descreve o uso: `AutoExtractor` e `extract_relations`. `ABERTA` também: [GLiNER2](https://github.com/fastino-ai/GLiNER2), Apache-2.0, e [gliner2-multi-v1](https://huggingface.co/fastino/gliner2-multi-v1/blob/main/README.md), cerca de 205M, mDeBERTa-v3-base, que lista `pt`. O scaffold local `tools/escriba_gliner.py` ainda usa `fastino/gliner2.5-base-v1`. F1 em português **não** foi medido. `urchade/gliner_multi` antigo é CC-BY-NC-4.0 segundo a [documentação GLiNER](https://urchade.github.io/GLiNER/intro.html); `gliner_multi-v2.1` é Apache-2.0 e, nessa documentação, é NER. O repositório [urchade/GLiNER](https://github.com/urchade/GLiNER) apareceu na busca; a licença Apache vista ali não substitui a restrição NC do checkpoint `gliner_multi` antigo.

**Granite.** `ABERTA`: [ibm-granite/granite-4.2-3b](https://huggingface.co/ibm-granite/granite-4.2-3b). Card: Apache-2.0, 3B, português entre as línguas testadas, tool calling, release 2026-08-25. Commit visto na busca: [a6e2f53](https://huggingface.co/ibm-granite/granite-4.2-3b/commit/a6e2f5340771f5394e8bd0d84d55a14ce8b7b10f). [IBM Granite 4.2](https://www.ibm.com/granite/docs/models/granite4-2) repete Apache-2.0. Código da família: [ibm-granite/granite-4.2-language-models](https://github.com/ibm-granite/granite-4.2-language-models). Um índice de terceiros ([slmtlm](https://slmtlm.com/models/granite-4-2-3b/)) diz 3,66B e que o repositório do modelo não traz arquivo LICENSE; o card declara Apache-2.0. Papel compatível: formalizar pergunta em sujeito e relação, núcleo valida, autoridade ≤ 120. O card não mede o AETHER.

**Parser determinístico.** `ABERTA` o PDF: [text2ql, arXiv 2609.02115](https://arxiv.org/abs/2609.02115). A síntese da busca datou o trabalho em junho de 2026; o identificador arXiv é 2609. Modo sem LLM, sete estágios (resolução de entidade, detecção de campo, detecção de filtro), 100% de execução em amostras de 50 perguntas do Spider e do BIRD, mediana 3,2 ms. O próprio resumo chama o resultado de indicativo e diz que a avaliação completa está planejada. É inglês, SQL e GraphQL. Não é evidência para o parser português. O desenho aproveitável é estágio separado, alias, e falha registrada. O parser atual zera o goal se sobrar token (`language.rs:921-924`).

**Outros 2026 de text-to-query, só como contexto.** `BUSCA`, sem adoção:

- [PCC-SQL, AACL 2026](https://aclanthology.org/2026.aacl-long.239.pdf): decoding restrito com máscara de logit por estado da gramática SQL; a síntese cita 0% de vazamento em Spider-CU.
- [GRID, arXiv 2607.11951](https://arxiv.org/abs/2607.11951v2): máscara LALR(1); a síntese cita +13,7 pontos de execução em Spider com modelo de 0,5B.
- [BASS, EMNLP Findings 2026](https://aclanthology.org/2026.findings-emnlp.1025/): fronteira estrutural por regra e filtro de admissibilidade.
- [PRISMA](https://github.com/tonazzog/prisma-per-liita): SPARQL por padrão, LLM só na intenção.

Todos pressupõem LLM ou esquema SQL. Não entram no T0. Os números acima são da síntese da busca, não de releitura integral.

### 6.7 Recuperação, e o que não reabre a F4

`ABERTA`: [lightonai/mLateOn](https://huggingface.co/lightonai/mLateOn). Card: 307M, Apache-2.0, português entre nove línguas (inglês, francês, alemão, italiano, espanhol, português, sueco, norueguês, árabe), MIRACL das línguas-alvo 65,61, contexto 8192, MaxSim. A síntese da busca acrescenta BEIR 57,56 NDCG@10 e MLDR das línguas-alvo 87,69, backbone mmBERT-base, treino com PyLate, julho de 2026. `ABERTA`: [blog LightOn no Hugging Face](https://huggingface.co/blog/lightonai/mdenseon-mlateon), e [código Apache-2.0](https://github.com/lightonai/mdenseon-mlateon). Blog da empresa: [blog.lighton.ai](https://blog.lighton.ai/blog-posts/mdenseon-and-mlateon-more-signal-less-noise-for-multilingual-agentic-search). Leaderboard citado: [MTEB mLateOn](https://leaderboard.mteb.org/models/lightonai/mLateOn). O treino usa translate-train, inclusive português traduzido por máquina, num corpus declarado de 2,8 bilhões de pares. O blog diz que late interaction generaliza melhor do que o encoder denso para língua não vista no treino de retrieval: MIRACL não visto 67,59 contra 57,42. mLateOn pode substituir o jina-colbert-v2, que o inventário já marcou como não comercial (`docs/DONOR_ORDER_BASELINE.md:106`: CC-BY-NC-4.0, proibido). A F4 do repositório já reprovou embedding, reranker, SPLADE e ColBERT (`docs/F4_EM_TESTES_2026-12-21.md`: SPLADE 0,6740 NO-GO; ColBERT jina-v2 0,9267 em amostra de 300). Não reabre a F4 sem sonda nova e pré-registro.

### 6.8 Biblioteca, equivalência e N6

- `ABERTA` o PDF: [Stitch, arXiv 2211.16605](https://arxiv.org/abs/2211.16605). Top-down, 3–4 ordens de magnitude mais rápido que o DreamCoder no relato dos autores. POPL 2023, DOI [10.1145/3571234](https://doi.org/10.1145/3571234), texto CC-BY-4.0. O repositório já teve NO-GO numa biblioteca parcial tipo Stitch.
- `ABERTA` o PDF: [E-Stitch](https://kavigupta.org/resources/2026-12-04/camera-ready-2026-11-30-2142-full.pdf), camera-ready 2026-11-30. Estende o Stitch com e-graph e equivalência, e relata ganho sobre Babble em velocidade e compressão. Conversa com o C-08, que empatou extrator literal e extrator observacional. Hipótese nova: equivalência por reescrita. Quarentena: crate nova exige HITL; nada foi rodado no N6.
- `ABERTA`: [DreamCoder](https://arxiv.org/html/2006.08381v1) e [PeARL / Scientific Reports 2024](https://www.nature.com/articles/s41598-024-73582-7). DreamCoder adaptado ao ARC: 16,5% ARC-Easy e 4,5% ARC-Hard no relato do artigo, ainda abaixo de solvers artesanais. Não é resultado do AETHER.
- `ABERTA` o abstract: [SkillComposer, arXiv 2608.14944](https://arxiv.org/abs/2608.14944), 2026-08-14. Usa Stitch para macros de programas de robô. Domínio diferente.
- A síntese da busca de library learning ainda citou, **sem URL recuperada**: Twitch 2026 (Stitch em prova equacional), um paper PNAS 2026 segundo o qual modelo com acurácia humana no ARC frequentemente não usa a abstração pretendida, TheoryCoder-2 2026, e um estudo 2026 de compressão prospectiva. Ficam `NÃO CONFIRMADO` até a fonte primária.

### 6.9 Oráculos SAT/SMT

- `ABERTA`: [CaDiCaL LICENSE](https://github.com/arminbiere/cadical/blob/master/LICENSE), MIT, copyright até 2026.
- `ABERTA`: [Kissat LICENSE](https://github.com/arminbiere/kissat/blob/master/LICENSE), MIT.
- `ABERTA` o PDF: [CaDiCaL 3.0, SAT 2026](https://drops.dagstuhl.de/storage/00lipics/lipics-vol377-sat2026/LIPIcs.SAT.2026.40/LIPIcs.SAT.2026.40.pdf). Prova LRAT/LRUP, solver incremental.
- `ABERTA`: [Z3 LICENSE](https://github.com/Z3Prover/z3/blob/master/LICENSE.txt), MIT. Release [z3-5.5.0](https://github.com/Z3Prover/z3/releases), 2026-12-05. Repositório [Z3Prover/z3](https://github.com/Z3Prover/z3).

Uso compatível: oráculo externo de SAT/UNSAT, fora do crate, para conferir o solver próprio. Não entra no T0. Não foi executado nesta pesquisa.

### 6.10 Órgãos contínuos

**Koopman.** A literatura de 2026 usa a previsão dentro do controle, não a descarta.

- `BUSCA`: [Neurocomputing, junho 2026](https://dl.acm.org/doi/abs/10.1016/j.neucom.2026.133372), GSINDy-Koopman e MPC robusto. DOI também visto como [10.1016/j.neucom.2026.133372](https://doi.org/10.1016/j.neucom.2026.133372).
- `ABERTA`: [PNAS SINDy-SHRED / Koopman-SHRED](https://www.pnas.org/doi/10.1073/pnas.2508144123), 2026-04-17. A previsão Koopman permanece no método. Espelho PMC: [PMC13099575](https://pmc.ncbi.nlm.nih.gov/articles/PMC13099575/). O texto diz que Koopman-SHRED restringe a dinâmica latente a um modelo linear, útil quando basta, e que SINDy-SHRED fica como alternativa mais expressiva.
- `ABERTA`: [Koopman MPC de turbofan, arXiv 2604.01730](https://arxiv.org/html/2604.01730v3), 2026-10-09.
- `ABERTA` o abstract: [Koopman MPC de satélite, arXiv 2509.20100](https://arxiv.org/abs/2509.20100).

No AETHER, `aether_governor.rs:314` descarta `predict_steps`. Ligar essa saída é coerente com o uso publicado. Não é o gargalo da pergunta factual medida: `/agent` p50 8,9 ms, chat p50 539,9 ms.

**Dreamer.** O daemon grava só a primeira amostra (`src/bin/aether_daemon.rs:689-700`). A busca por ensemble em 2026 devolveu práticas de química e de MCMC que avaliam o conjunto e não ficam com a primeira amostra: [ThermoScreening #80](https://github.com/MolarVerse/ThermoScreening/commit/9882357ccd0030696ea280725de57ef4ba40dd35), [ThermoScreening #119](https://github.com/MolarVerse/ThermoScreening/commit/0636de4ea0130e9ae52652c047394548ac267ee8), [ensemblelab CHANGELOG](https://github.com/dhruvavirneni/ensemblelab/blob/main/CHANGELOG.md), [openmmtools, vários estados](https://openmmtools.readthedocs.io/en/latest/multistate.html) e [Phys. Rev. Research, QeMCMC](https://journals.aps.org/prresearch/pdf/10.1103/th44-jfjh). São outros domínios. Princípio geral, não prova sobre o dreamer do AETHER. Não achei paper de 2026 sobre o dreamer do AETHER. Não medi se a menor energia melhoraria o imprint.

**Hierarquia e metacognição.** `observe_hierarchy` segue sem chamador em `src/`.

- `BUSCA`: [IMA, OSF](https://osf.io/n2zjp/overview). Pré-registro de monitoramento por erro de predição; resultado confirmatório não foi lido.
- `ABERTA` o PDF: [Surprise as a Signal, arXiv 2606.31495](https://arxiv.org/pdf/2606.31495). Detector externo de novidade; AUROC 0,966 no relato dos autores, n pequeno.
- `BUSCA`: [arXiv 2604.11914](https://arxiv.org/abs/2604.11914), surpresa em agente de várias escalas.
- `BUSCA`: [NCT-Adapt](https://verace.in/research/nct-adapt-calibrated-confidence), wrapper de predictive coding. Página de fornecedor.
- `ABERTA`: [arXiv 2604.11011](https://arxiv.org/html/2604.11011v1), 2026-04-12. Resultado negativo: o probe de energia ficou abaixo do softmax. Um seed, rede pequena.

Ligar a hierarquia ao SelfField é experimento. O resultado negativo impede tratar “mais sinal interno” como ganho já dado.

### 6.11 Fala, só como mapa de divergência

Números de terceiros, não remedidos, e eles discordam por corpus:

- `BUSCA`: [TypeWhisper FLEURS português](https://typewhisper.github.io/typewhisper-benchmark/?suite=clean-speech-fleurs-pt&view=suite). Granite Speech 5.0 2B aparece com WER 5,3% nessa página; o resumo da busca atribuiu a Whisper large-v3 WER menor. A tabela completa não foi relida.
- `BUSCA`: [Handy, português](https://models.handy.computer/languages/pt/). Granite 4.1 2B NAR com WER 5,57% em FLEURS Q8.
- `BUSCA`: [TypeWhisper Common Voice 17 português](https://typewhisper.github.io/typewhisper-benchmark/?suite=clean-speech-commonvoice-pt&view=suite). Granite Speech 5.0 2B com WER 1,5%.
- `BUSCA`: [asr_consilium metrics.md](https://github.com/ZFTurbo/asr_consilium/blob/main/docs/metrics.md). Tabela de métricas de ASR de terceiros; os números dessa tabela não foram transcritos nesta documentação.
- `ABERTA` o PDF: [SBrT 2026, sotaque do Piauí](https://biblioteca.sbrt.org.br/articlefile/5235.pdf). Whisper large-v3: 25,5% WER no Benchmark PI e 20,6% no Benchmark BR. granite-4.0-1b-speech: 80,3% no PI, segundo a tabela do PDF. O mesmo artigo usa Silero VAD para segmentar. O inventário dos doadores já tinha marcado Silero VAD como MIT; essa LICENSE não foi reaberta nesta pesquisa web.

A escolha do doador de fala depende do corpus brasileiro. Essa medição não foi feita. Visão e OCR continuam sem chamador de produção; modelo novo não fecha o defeito da pergunta.

### 6.12 Ordem que a pesquisa sustenta

1. Casefold e alias no lookup do transplante, com teste `brasil` / `Brasil`.
2. Corpus de capitais a partir de `P36`, só declaração vigente, rótulo em português, autoridade ≤ 120.
3. Sonda que exige sujeito e relação no hit; hit alheio vira abstenção.
4. Chat com o mesmo veredito do `/agent`: autoridade 120 propõe. Parar de gravar a resposta como evidência recuperável.
5. Sonda de `gliner2.5-multi-v1` para paráfrase, com `false_act = 0` pré-registrado.
6. Oráculo CaDiCaL ou Z3 fora do processo, para SAT.
7. E-Stitch, mLateOn, Koopman no laço e dreamer por energia ficam como hipóteses separadas, cada uma com pré-registro.

Nenhum item desta lista foi implementado nem medido depois da pesquisa.

### 6.13 Fontes abertas nesta pesquisa

- https://www.unicode.org/Public/UNIDATA/CaseFolding.txt
- https://www.wikidata.org/wiki/Wikidata:Licensing
- https://www.wikidata.org/wiki/Q155
- https://www.wikidata.org/wiki/Property:P36
- https://www.wikidata.org/wiki/Wikidata:Database_reports/List_of_properties/all/pt
- https://doi.org/10.5753/eramiars.2026.35721
- https://github.com/own-pt/openWordnet-PT/releases/tag/v1.1.0
- https://raw.githubusercontent.com/own-pt/openWordnet-PT/master/LICENSE
- https://aclanthology.org/2026.emnlp-main.517.pdf
- https://aclanthology.org/2026.findings-acl.388.pdf
- https://arxiv.org/abs/2604.27914
- https://arxiv.org/html/2604.16217v1
- https://proceedings.iclr.cc/paper_files/paper/2026/file/bd074b828bbd782d4bece89306caff84-Paper-Conference.pdf
- https://huggingface.co/fastino/gliner2.5-multi-v1
- https://github.com/fastino-ai/GLiNER2
- https://huggingface.co/ibm-granite/granite-4.2-3b
- https://arxiv.org/abs/2609.02115
- https://huggingface.co/lightonai/mLateOn
- https://huggingface.co/blog/lightonai/mdenseon-mlateon
- https://github.com/lightonai/mdenseon-mlateon
- https://arxiv.org/abs/2211.16605
- https://kavigupta.org/resources/2026-12-04/camera-ready-2026-11-30-2142-full.pdf
- https://github.com/arminbiere/cadical/blob/master/LICENSE
- https://github.com/arminbiere/kissat/blob/master/LICENSE
- https://drops.dagstuhl.de/storage/00lipics/lipics-vol377-sat2026/LIPIcs.SAT.2026.40/LIPIcs.SAT.2026.40.pdf
- https://github.com/Z3Prover/z3/blob/master/LICENSE.txt
- https://www.pnas.org/doi/10.1073/pnas.2508144123
- https://arxiv.org/html/2604.01730v3
- https://arxiv.org/pdf/2606.31495
- https://arxiv.org/html/2604.11011v1
- https://biblioteca.sbrt.org.br/articlefile/5235.pdf
- https://arxiv.org/html/2006.08381v1
- https://arxiv.org/html/2607.22962

### 6.14 Fontes vistas só no resultado de busca

- https://www.minimalistinnovation.com/post/unicode-normalization-entity-resolution
- https://dataset.sh/datasets/reference/wikidata/versions/2026-09-02/table/wikidata.names_20260902
- https://www.wikidata.org/wiki/Wikidata:SPARQL_query_service/Copyright
- https://www.wikidata.org/wiki/Wikidata:SPARQL_query_service/queries/examples/en
- https://query.wikidata.org/sparql
- https://www.wikidata.org/wiki/Wikidata:Database_reports/List_of_properties/all/es
- https://www.wikidata.org/wiki/Wikidata:Database_reports/List_of_properties/all
- https://www.wikidata.org/wiki/Property_talk:P36
- https://wordlift.io/blog/en/content-analysis/
- https://dl.acm.org/doi/full/10.1145/3805696.3846031
- https://conceptnet.io/c/en/seat_of_government
- https://gptkb.org/prop/P234/
- https://gptkb.org/entity/E3151/
- https://dbpedia.org/page/Lisbon
- https://thesaurus.altervista.org/dict/en/seat+of+government
- https://aclanthology.org/2024.propor-1.6.pdf
- https://github.com/elbemiranda/KGQApt
- https://arxiv.org/abs/1912.06214
- https://openknowledgegraphs.com/resource/openwordnet-pt/
- https://drops.dagstuhl.de/storage/01oasics/oasics-vol093-ldk2021/OASIcs.LDK.2021.21/OASIcs.LDK.2021.21.pdf
- https://sol.sbc.org.br/index.php/stil/article/view/25475
- https://doi.org/10.5753/latinoware.2025.16271
- http://wordnet.princeton.edu/wordnet/license/
- https://github.com/phasespace-labs/palinode/issues/73
- https://github.com/majiayu000/remem/pull/464
- https://aclanthology.org/2026.aacl-long.153/
- https://aclanthology.org/2026.inlg-long.66/
- https://doi.org/10.5281/zenodo.23574323
- https://doi.org/10.1145/3799682.3841081
- https://promptlabster.io/papers/2610.17763/memory-echo-and-fpa-how-writing-recaps-back-into-an-agent-s-memory-turns-one-old
- https://doi.org/10.20944/preprints202610.2588.v1
- https://github.com/samtout/rag-worm
- https://arxiv.org/html/2604.27914
- https://verace.in/research/nct-adapt-calibrated-confidence
- https://huggingface.co/fastino/gliner2-multi-v1/blob/main/README.md
- https://urchade.github.io/GLiNER/intro.html
- https://github.com/urchade/GLiNER
- https://www.ibm.com/granite/docs/models/granite4-2
- https://huggingface.co/ibm-granite/granite-4.2-3b/commit/a6e2f5340771f5394e8bd0d84d55a14ce8b7b10f
- https://github.com/ibm-granite/granite-4.2-language-models
- https://slmtlm.com/models/granite-4-2-3b/
- https://aclanthology.org/2026.aacl-long.239.pdf
- https://arxiv.org/abs/2607.11951v2
- https://aclanthology.org/2026.findings-emnlp.1025/
- https://github.com/tonazzog/prisma-per-liita
- https://blog.lighton.ai/blog-posts/mdenseon-and-mlateon-more-signal-less-noise-for-multilingual-agentic-search
- https://leaderboard.mteb.org/models/lightonai/mLateOn
- https://doi.org/10.1145/3571234
- https://www.nature.com/articles/s41598-024-73582-7
- https://arxiv.org/abs/2608.14944
- https://github.com/Z3Prover/z3
- https://github.com/Z3Prover/z3/releases
- https://dl.acm.org/doi/abs/10.1016/j.neucom.2026.133372
- https://doi.org/10.1016/j.neucom.2026.133372
- https://pmc.ncbi.nlm.nih.gov/articles/PMC13099575/
- https://arxiv.org/abs/2509.20100
- https://github.com/MolarVerse/ThermoScreening/commit/9882357ccd0030696ea280725de57ef4ba40dd35
- https://github.com/MolarVerse/ThermoScreening/commit/0636de4ea0130e9ae52652c047394548ac267ee8
- https://github.com/dhruvavirneni/ensemblelab/blob/main/CHANGELOG.md
- https://openmmtools.readthedocs.io/en/latest/multistate.html
- https://journals.aps.org/prresearch/pdf/10.1103/th44-jfjh
- https://osf.io/n2zjp/overview
- https://arxiv.org/abs/2604.11914
- https://typewhisper.github.io/typewhisper-benchmark/?suite=clean-speech-fleurs-pt&view=suite
- https://typewhisper.github.io/typewhisper-benchmark/?suite=clean-speech-commonvoice-pt&view=suite
- https://models.handy.computer/languages/pt/
- https://github.com/ZFTurbo/asr_consilium/blob/main/docs/metrics.md

### 6.15 Citado na síntese da busca, sem URL recuperada

Estes nomes apareceram no texto de síntese da pesquisa. A URL primária não foi recuperada. `NÃO CONFIRMADO`.

- Diretriz de alias em português do Wikidata sobre variante só de caixa.
- Revisão sistemática de fevereiro de 2026 sobre datasets de entity linking no Wikidata e multilinguismo.
- Paper PROPOR 2026 de aumento de NER por substituição de sinônimo com WordNet português.
- Estudo de 2016 que ligou sentidos a synsets e entidades nomeadas a DBpedia.
- RegimeAbstain, setembro de 2026.
- Twitch 2026, Stitch em prova equacional.
- Paper PNAS 2026 sobre modelo com acurácia humana no ARC que não usa a abstração pretendida.
- TheoryCoder-2, 2026.
- Estudo 2026 de compressão prospectiva em library learning.

---

## 7. Pesquisa complementar — todas as questões dos quatro agentes

> Pedido de 2026-12-23 19:47 UTC-3: a seção 6 não bastava. Ela cobriu a pergunta factual, a borda lexical, o eco, a formalização, um pedaço dos órgãos contínuos, SAT e um mapa curto de fala. Não cobriu o inventário inteiro.
> Esta seção pesquisa o restante. Não é gate. `UNKNOWN ≠ GO`. Número externo não foi remedido no AETHER.
> Questão local de engenharia, sem literatura útil, fica marcada `LOCAL`.

### 7.1 O que a seção 6 deixou de fora

A seção 6 respondeu sobretudo a estes defeitos medidos: caixa do sujeito, corpus sem França/Portugal, sonda do primeiro hit, chat `act` com autoridade 120, eco da própria resposta, OOV parcial, GLiNER, granite, mLateOn, E-Stitch, CaDiCaL/Z3, Koopman, dreamer e um mapa de WER.

Ficaram sem pesquisa própria, entre outros: sono e consolidação, `ProgressCurriculum`, renormalização e `observe_hierarchy` além do resultado negativo já citado, S0 `flags: 0`, latch e HITL, dois roteadores, EXP3 sem `learn`, mutex e lock com rede, `panic=abort`, telemetria, modalidades OCR/TTS/visão, Duckling e `2+2`, paráfrase por hash, undo journal, PolicyMemory, GPU, LAN, morfogenese, doadores da seção 4 ainda não reabertos, e os atritos do pacote da pergunta.

### 7.2 Matriz de cobertura

| Questão | Origem | Seção 6 | Seção 7 |
|---|---|---|---|
| `brasil` ≠ `Brasil` | §0.4 | sim | — |
| Corpus synth sem França/Portugal | §0.1 | sim | — |
| Sonda do primeiro hit | §0.2 | sim | — |
| Chat `act` com auth 120 | §0.3 | sim | HITL fail-closed |
| Chat grava e cita a própria resposta | §0.5 | sim | admissão de memória |
| Features `embed`/`mmap`/`sandbox` sem `cfg` | §0.6 | não | `LOCAL` |
| `mcp.call` sem feature | §0.7 | não | `LOCAL` |
| API fora do default | §0.8 | não | `LOCAL` |
| Koopman `predict_steps` descartado | §0.9 | sim | — |
| Dreamer só a 1ª amostra | §0.10 | sim | incerteza epistêmica |
| `observe_hierarchy` sem chamador | §0.11 | parcial | renormalização 2026 |
| `LowCertificateGap` fora do `run` | §0.12 | não | latch / fail-closed |
| S0 `flags: 0` | §0.13 | não | snapshot CRC / latch |
| `Governor::spawn` não usado no bin | §0.14 | não | `LOCAL` |
| `text_to_phases` FNV | §0.15 | parcial | paráfrase / hash |
| `requests` duplo no chat | §0.16 | não | `LOCAL` |
| `semantic_match` morto | §0.17 | parcial | — |
| GLiNER base inglês | §0.18 | sim | spaCy / Duckling |
| `ProgressCurriculum` sem uso | §0.19 | não | currículo termodinâmico |
| `core::noise` sem chamador | §0.20 | não | `LOCAL` |
| Sono / consolidação só em teste | §1.5 #14 | não | replay de sono 2026 |
| Backbone só no teste onda3 | §1.5 #6 | não | `LOCAL` + laboratório |
| Módulos mortos em produção | §1.5 #9 | não | `LOCAL` |
| Telemetria sob lock | §1.5 #12 | não | métricas fora do lock |
| Comentário enganoso do governor | §1.5 #13 | não | `LOCAL` |
| `epistemic_uncertainty` não decide | §1.5 #15 | parcial | ensemble e abstenção |
| Mutex do agente serializa `/agent` | §3.7 #1 | não | lock e I/O |
| Recarga de fatos a cada chat | §3.7 #2 | não | `LOCAL` |
| Paráfrase não cita o ledger | §3.7 #3 | parcial | hash exato vs paráfrase |
| Token OOV zera o goal | §3.7 #4 | parcial | OOV e AMR pt |
| `/agent` não une SGDB ao fato | §3.7 #5 | parcial | — |
| Chat abre SGDB pelo env | §3.7 #6 | não | `LOCAL` |
| CLI `ask` sem fallback SGDB | §3.7 #8 | não | `LOCAL` |
| Campos calculados e ocultos | §3.7 #14 | não | `LOCAL` |
| Sem EmbedPort na API | §3.7 #15 | parcial | embeddings da seção 4 |
| `/agent` nunca chama `learn` | §2.3 #1 | não | bandit online |
| `policy_path` None na API | §2.3 #2 | não | `LOCAL` |
| Modalidades sem chamador | §2.3 #3 | fala curta | OCR, TTS, visão, ASR |
| `memory.write` só journal | §2.3 #6 | não | undo / event log |
| Dois roteadores, dois vereditos | §2.3 #8 | parcial | MoE vs tool 2026 |
| graph sem ingest de visão | §2.3 #11 | não | visão → grafo |
| CLI StubPort | §2.3 #12 | não | `LOCAL` |
| `http.get` default sem rede | §2.3 #15 | não | egress default-deny |
| `panic=abort` e `catch_unwind` | §3.2 | não | documentação Rust |
| PolicyMemory | §2.4 | não | regra ≠ fato |
| GPU fora do agente/API | §1.1 | não | wgpu com fallback CPU |
| LAN não reauditada | §2.1 | não | multicast local |
| Morfogênese só no daemon | §1.1 | não | atrator / bacia |
| Doadores da seção 4 | §4 | parcial | licenças e cards |
| ARC / re-arc / N6 | §4.11 | E-Stitch | ARC-AGI-2/3 2026 |
| egg / cvc5 | §4.11 | não | licenças |
| Runtimes | §4.13 | não | llama.cpp / ONNX |

### 7.3 Núcleo: sono, hierarquia, currículo, latch

**Sono e consolidação.** `run_sleep_cycle` e `ascend_guarded` só aparecem em teste. A literatura de 2026 trata replay offline como consolidação, não como enfeite.

- `BUSCA`: [Sleep-inspired replay, arXiv 2606.08447](https://arxiv.org/abs/2606.08447), 2026-06-07. Um único episódio de replay depois de várias tarefas recupera parte do desempenho antigo. O esquecimento cresce com o número de tarefas antes do sono. Rede com gradiente; princípio transferido, não implementação.
- `BUSCA`: [SCoRe, PMC12262399](https://pmc.ncbi.nlm.nih.gov/articles/PMC12262399/), 2025-08-19. Sono de ondas lentas intercala traço novo e traço familiar.
- `BUSCA`: [SRC em Equilibrium Propagation, arXiv 2508.14081](https://arxiv.org/html/2508.14081), 2025-08-12. Replay de sono reduz esquecimento em RNN treinada por EP, sem backprop clássico. Mais perto da premissa local do que SRC em rede com gradiente. Continua fora do T0 até pré-registro.
- `BUSCA`: [Wake-Sleep Consolidated Learning, arXiv 2401.08623](https://arxiv.org/abs/2401.08623). CLS com NREM e REM. 2023/2024; contexto.

Ligar o ciclo de sono é experimento de consolidação. Não fecha a pergunta factual medida.

**Renormalização e hierarquia.** `observe_hierarchy` segue sem chamador em `src/`. A seção 6 já registrou o resultado negativo de [arXiv 2604.11011](https://arxiv.org/html/2604.11011v1). A busca complementar achou o desenho em que o residual sobe e o nível alto devolve prior:

- `BUSCA`: [Renormalising Generative Models, arXiv 2608.09512](https://arxiv.org/abs/2608.09512), 2026-08-10. Cada nível agrupa, resume e passa o resumo para cima; o nível alto devolve prior empírico para baixo.
- `BUSCA`: [Ruffini et al., CLeaR 2026](https://proceedings.mlr.press/v282/ruffini26a.html), 2026-09-04. Hierarquia preditiva: prever, comparar, passar só o residual; residual persistente no topo sinaliza gerador faltando.
- `BUSCA`: [Frontiers, predictive coding, 2026-10-08](https://www.frontiersin.org/journals/human-neuroscience/articles/10.3389/fnhum.2026.1917153/full).

Isso descreve o papel que `observe_hierarchy` poderia ter. Não prova ganho no AETHER. O resultado negativo da seção 6 permanece.

**Currículo e temperatura.** `ProgressCurriculum` existe e ninguém em `src/` a usa.

- `BUSCA`: [Thermodynamics of RL Curricula, arXiv 2603.12324](https://arxiv.org/abs/2603.12324), 2026-03-12. Temperatura deve mudar devagar onde a variância é alta. Domínio: RL de controle. Princípio, não receita para o dreamer.
- `BUSCA`: [Curriculum as Transport, arXiv 2609.09099](https://arxiv.org/abs/2609.09099), 2026-09-08.

**Latch, S0 e HITL.** S0 sai com `flags: 0`. `LowCertificateGap` não arma em `AetherAgent::run`. O chat enfileira promoção 120→255. A literatura de 2026 insiste em três pontos: evidência não decide sozinha; latch só sai com reset explícito; decisão humana ausente conta como recusa.

- `BUSCA`: [Safety shell, Zenodo ESL 2026](https://zenodo.org/records/24112838/files/Lv_ESL2026_SafetyShell_CPD.pdf). CRC32 falho zera a evidência da rede e trava `FAULT` até reset explícito. A rede nunca confirma sozinha.
- `BUSCA`: [mcp-warden AGENT_TRUST_KERNEL](https://github.com/DataScience-EngineeringExperts/mcp-warden/blob/main/docs/AGENT_TRUST_KERNEL.md). Latch de recuperação sobrevive a restart.
- `BUSCA`: [Sovereign Kill Switch](https://blayneaina.com/08-sovereign-kill-switch-break-glass-epochs-and-conformance-gate/), 2026-10-31. WAL à frente do snapshot faz o gate falhar fechado.
- `BUSCA`: [FINOS HITL gate](https://air-governance-framework.finos.org/mitigations/mi-24_human-in-the-loop-action-approval-gate.html). Decisão ausente é rejeição.
- `BUSCA`: [Microsoft ADR-0030](https://microsoft.github.io/agent-governance-toolkit/adr/0030-action-bound-approval-protocol/), 2026-06-11. Timeout, schema inválido ou resposta ausente resolvem para deny.

Isso reforça a escada já congelada. Não autoriza gravar 255.

**Morfogênese.** O daemon chama `evolve_topology` e `crystallize_basin`; o agente não consome essa saída.

- `BUSCA`: [Morphogenesis as attractor, arXiv 2612.36814](https://arxiv.org/abs/2612.36814), 2026-12-22. Autômato celular com bacias coexistentes.
- `BUSCA`: [Hysteretic topology, arXiv 2604.24293](https://arxiv.org/abs/2604.24293), 2026-04-27. Aresta com poço duplo, conectada ou isolada.

Outro domínio. Serve só para dizer que bacia e cristalização são objetos de medida, não prova de que o daemon já decide com eles.

### 7.4 Bordas: dois roteadores, aprendizado, memória, rede

**Dois roteadores.** `/agent` usa EXP3. O chat usa `ToolAgent`. A medição mostrou `propose` numa rota e `act` na outra.

- `BUSCA`: [CF-MoE, arXiv 2612.16587](https://arxiv.org/html/2612.16587), 2026-12-10. Um único crédito para escolha de especialista e para a ação mistura as duas decisões.
- `BUSCA`: [CoBRA, EMNLP Findings 2026](https://aclanthology.org/2026.findings-emnlp.1325.pdf). Decide quando chamar ferramenta pelo ganho contrafactual, não por um sinal absoluto.
- `BUSCA`: [PA-MoE, arXiv 2602.17038](https://arxiv.org/html/2602.17038v3).

Os três são de LLM com RL. O ponto transferível é estreito: duas políticas na mesma pergunta precisam do mesmo contrato de veredito. O AETHER já tem esse contrato na escada; o chat o viola.

**EXP3 sem `learn`.** HTTP `/agent` não chama `learn()`. O roteador não atualiza.

- `BUSCA`: [EXP4-LoRA, DOI 10.53941/tai.2026.100012](https://doi.org/10.53941/tai.2026.100012), 2026-08-24. Bandit contextual sem gradiente; precisa de feedback binário de acerto. EXP3 fica como baseline sem contexto. No relato, 80,1% contra EXP3 após 2000 passos, em MMLU com LoRA. Não remedido aqui.
- `BUSCA`: [SAP contextual-bandit-agent-router](https://github.com/SAP/contextual-bandit-agent-router).
- `BUSCA`: [Online learning with LLM experts, arXiv 2609.05820](https://arxiv.org/pdf/2609.05820.pdf), 2026-09-05.

Sem feedback, o bandit não aprende. Ligar `learn` na API exige contrato de recompensa e teto 120.

**Undo e journal.** `memory.write` grava journal local, não o SGDB vivo.

- `BUSCA`: [Memory of Memory, arXiv 2609.25054](https://arxiv.org/abs/2609.25054), 2026-09-07. Commit na escrita, valor deslocado permanece, undo por cadeia `supersedes`. Operações tipadas: accept, contest, reject, revoke, resolve.
- `BUSCA`: [The Log is the Agent, arXiv 2605.21997](https://arxiv.org/html/2605.21997), 2026-05-21. Log append-only como fonte; grafo é projeção.
- `BUSCA`: [Daice Labs, missing undo](https://daicelabs.com/insight/the-missing-undo-in-ai-memory).

Compatível com anti-LWW. Não autoriza LWW nem apagar histórico.

**PolicyMemory.** A regra do projeto já separa política de fato. A busca de 2026 repete a mesma separação: memória recuperada não reescreve regra; autoridade é metadado.

- `BUSCA`: [LongTermCapabilities, 2026-08-01](https://longtermcapabilities.com/insights/agent-memory-state-provenance/).
- `BUSCA`: [Rules as Files](https://tonydzi.github.io/papers/rules-as-files.pdf).
- `BUSCA`: [Memory admission, 2026-10-29](https://lekontsev.uk/articles/memory-admission-agent).
- `BUSCA`: [Governance at capture](https://aiarmy.co/papers/Anderson_ClosingTheAgentLoop_GovernanceAtCapture_2026.docx.pdf).

**Egress.** `http.get` já nasce sem rede. A prática de 2026 é default-deny com allowlist, bloqueio de IP privado e recusa de redirect cego.

- `BUSCA`: [Default-deny egress](https://insiderllm.com/guides/stop-your-local-agent-calling-out/), 2026-11-01.
- `BUSCA`: [Azure Kars egress proxy](https://github.com/Azure/kars/blob/main/docs/egress-proxy.md).

O default atual do AETHER já é o lado seguro. Abrir rede é decisão de política, não de modelo.

**Visão para grafo.** A porta de visão existe e o ingest de grafo não vem dela.

- `BUSCA`: [KnowledgeClaw, arXiv 2611.24294](https://arxiv.org/html/2611.24294v1), 2026-11-18. Hipergrafo tipado a partir de texto, PDF, imagem, áudio e vídeo. Sistema com LLM.
- `BUSCA`: [ontology-anything](https://news.lavx.hu/article/gogoymh-ontology-anything-turning-mixed-documents-into-a-verified-knowledge-graph-2026-12-19), 2026-12-19. Fato só entra se a citação for achada na fonte.

O segundo ponto é o transferível: claim de visão sem trecho verificável não vira fato.

### 7.5 Pacote da pergunta: OOV, paráfrase, número, concorrência

**OOV.** Um token sobrando zera o goal. `2+2` caiu em OOV na medição.

- `BUSCA`: [SIV, EMNLP 2026](https://aclanthology.org/2026.emnlp-main.310.pdf). Quando o alinhamento deixa predicado crítico sem resolução, a métrica abstém (F1 0,87, precisão 0,93 no relato). É métrica de avaliação, não parser.
- `BUSCA`: [RBAMR-News, STIL 2026](https://aclanthology.org/2026.stil-1.8.pdf). Parser AMR por regras para notícia em português; Smatch F1 0,51. Relação 0,39. Não remedido.
- `BUSCA`: [Duckling LICENSE](https://github.com/meta/duckling/blob/main/LICENSE), BSD. Regras `PT` para data e numeral. [Port Rust 0.4.0](https://docs.rs/crate/duckling/latest/source/src/dimensions/time/pt.rs). Cobre número e data; não cobre `capital`.
- `BUSCA`: [spaCy pt_core_news_lg](https://huggingface.co/spacy/pt_core_news_lg), CC-BY-SA-4.0, NER F 90,31 no card 3.7.0. Share-alike: pacote separado.

A solução local continua: token desconhecido deve ser registrado, não apagar o goal inteiro. Duckling entra só para número e data, em sidecar, se houver pré-registro.

**Paráfrase e hash.** `ledger_cite` usa hash do texto exato. FNV não é embedding.

- `BUSCA`: [SemanticALLI, arXiv 2601.16286](https://arxiv.org/html/2601.16286), 2026-02-01. Hash exato primeiro; vizinho denso sozinho confunde consulta parecida e errada; termos obrigatórios precisam sobreviver.
- `BUSCA`: [GroundedCache, arXiv 2605.27494](https://arxiv.org/html/2605.27494), 2026-05-26. Reuso só com quatro portas: similaridade, sobreposição de evidência, versão da fonte, suporte lexical.
- `BUSCA`: [cache semântico medido e desligado](https://www.bravimpurohit.website/blog/i-measured-my-semantic-cache), 2026-08-26. Em 240 pares, nenhum limiar separou paráfrase de quase-acerto. Relato de um autor.

Isso confirma a seção 6: embedding sozinho não é o primeiro conserto. A paráfrase precisa de alias e de evidência, e o hit ainda tem de falar do pedido.

**Lock, fila e panic.** Um mutex de `AetherAgent` serializa `/agent`. A sonda segura lock e rede. O binário release avisou `panic=abort`.

- `BUSCA`: [Mesh-LLM issue 1126](https://github.com/Mesh-LLM/mesh-llm/issues/1126). Mutex segurado durante o decode bloqueia até `/health`.
- `BUSCA`: [lock across IO](https://blogs.mobilebytesensei.com/blog/the-lock-that-was-held-across-io/), 2026-11-04. Vazão máxima `1/d` se o lock dura `d`.
- `BUSCA`: [catch_unwind](https://doc.rust-lang.org/std/panic/fn.catch_unwind.html). Com `panic=abort`, não há o que capturar. O handler que promete 500 em panic fica inativo.

A ordem causal do projeto já proíbe I/O de rede sob o mutex do agente. A pesquisa só confirma o custo.

**Telemetria.** `try_publish` pode cair com o state lockado.

- `BUSCA`: [vLLM histogram lock-free](https://github.com/SherifWaly/vllm/commit/055f150df539401e8d218da2aec24c9551f42a11). Observação de histograma sem lock exclusivo.
- `BUSCA`: [TokenSpeed metrics off serving thread](https://github.com/lightseekorg/tokenspeed/pull/4586). Escrita de métrica fora da thread que serve.

**Campos ocultos, digest, recarga, CLI efêmera, contador duplo.** Não achei literatura que mude o diagnóstico. São defeitos locais de contrato e de custo. `LOCAL`.

### 7.6 Doadores que a seção 6 não reabriu

Números e licenças abaixo vêm de busca ou de card visto no resultado. Não são medida do AETHER. Crate nova continua exigindo HITL. Sidecar primeiro.

**Embeddings, sem reabrir F4.** `BUSCA`: [granite-embedding-311m-multilingual-r2](https://huggingface.co/ibm-granite/granite-embedding-311m-multilingual-r2), Apache-2.0, 2026-04-29, 768d, contexto 32768, português na lista de 52 línguas com treino reforçado. O irmão 97m tem 384d. A F4 local já reprovou embedding denso. Card novo não reabre o gate.

**LLM pequenos.** `BUSCA`: [Qwen3.5](https://github.com/QwenLM/Qwen3.5), Apache-2.0 nos cards citados, 201 línguas. [SmolLM3-3B](https://resources.rework.com/tools/ai-data-infra/best-small-language-models-2026): Apache-2.0, português nativo segundo o card, contexto default 65536. Ministral 3: Apache-2.0 no PDF de distribuição aberta. Papel possível: formalizar, autoridade ≤ 120. Nenhum foi medido aqui.

**Gramática de JSON.** `BUSCA`: [llguidance](https://github.com/guidance-ai/llguidance), MIT, máscara de token, subconjunto grande de JSON Schema. [XGrammar](https://github.com/mlc-ai/xgrammar), Apache-2.0, LICENSE lido no resultado. Garantem forma. O agente de doadores já disse que forma não é verdade.

**OCR.** `BUSCA`: [PaddleOCR](https://github.com/paddlepaddle/PaddleOCR/), Apache-2.0, PP-OCRv6 de 2026-06-11, português entre 50 línguas. [ocrs](https://github.com/robertknight/ocrs): Apache-2.0 no GitHub visto; o README diz alfabeto latino e preview inicial. Os números CER/WER de PP-OCRv6 no Zenodo são de manuscrito histórico, não de OCR do AETHER.

**ASR e VAD.** `BUSCA`: [whisper.cpp](https://github.com/ggml-org/whisper.cpp/), MIT, VAD Silero nativo. [granite-speech-models](https://github.com/ibm-granite/granite-speech-models/): 5.0-2b e 5.0-470m Apache-2.0, português; a variante `-nc` é CC-BY-NC-SA-4.0. Silero VAD MIT segundo páginas de terceiros; o LICENSE do Silero não foi reaberto nesta passagem.

**TTS.** `BUSCA`: [hexgrad/kokoro](https://github.com/hexgrad/kokoro), Apache-2.0, `lang_code='p'` para pt-BR; o README pede espeak-ng. [piper1-gpl](https://github.com/ohf-voice/piper1-gpl/), GPL-3.0. [COMMERCIAL_USE.md](https://github.com/OHF-Voice/piper1-gpl/blob/main/docs/COMMERCIAL_USE.md) lista `pt_BR-cadu-medium`, `pt_BR-jeff-medium` e `pt_BR-faber-medium` com dataset CC0, e avisa que o projeto Piper não licencia a voz. Isolar GPL e espeak em processo separado.

**Visão.** `BUSCA`: [SigLIP2](https://www.irurueta.com/ai/hugging-face/vision-models.html), Apache-2.0 segundo catálogo de terceiro de 2026-09-30. [DINOv3 license](https://ai.meta.com/resources/models-and-libraries/dinov3-license/): licença própria, atribuição “Built with DINOv3”, uso militar vedado. [RF-DETR](https://roboflow.com/model-licenses/rf-detr): Nano/Small/Medium/Large Apache-2.0; Atto/Femto/Pico/XL/2XL sob Platform Model License. DINOv2 permanece Apache-2.0 no mesmo catálogo.

**Conhecimento.** `BUSCA`: [ConceptNet LICENSE](https://github.com/commonsense/conceptnet5/blob/master/LICENSE.txt): dados CC-BY-SA-4.0, código Apache-2.0. Há conteúdo `pt`. [ATOMIC 2020](https://github.com/allenai/comet-atomic-2020/): dados CC-BY, código Apache-2.0, inglês. [AMIE](https://github.com/dig-team/amie): CC-BY-4.0, versão 4.0.0, MiniAMIE em WWW 2026. AMIE minera regra; a regra minerada entra ≤ 120 e não vira 255.

**Solvers e e-graph.** `BUSCA`: [egg](https://github.com/egraphs-good/egg), MIT, crate 0.11.0. [egglog](https://github.com/egraphs-good/egglog), MIT, 3.0.0 em 2026-08-19. [cvc5](https://github.com/cvc5/cvc5), BSD. Crate nova exige HITL. Oráculo externo continua o uso compatível.

**ARC.** `BUSCA`: [ARC Prize 2026](https://arcprize.org/blog/arc-prize-2026-results-analysis), 2026-12-04. Placar privado do primeiro lugar: 72,56%. Não é resultado do AETHER. [Continual-ARC, arXiv 2611.14505](https://arxiv.org/html/2611.14505v3), 2026-11-15: harness com persistência quase não generaliza para tarefa nova; cache de demonstração às vezes empata. [Tese de Turim](https://webthesis.biblio.polito.it/42230/1/tesi.pdf): library learning com macros, ganho held-out nulo, 0→1 de 120. Isso conversa com o NO-GO local de biblioteca parcial. Não reabre Stitch sem família nova e pré-registro.

**Runtime.** `BUSCA`: [llama.cpp](https://github.com/ggml-org/llama.cpp), MIT, Windows, servidor compatível com a API OpenAI. [ONNX Runtime GenAI](https://github.com/microsoft/onnxruntime-genai), MIT. Sidecar, não crate no T0.

**GPU.** O módulo `gpu` não é chamado pelo agente nem pela API. A regra do projeto já pede `wgpu` sem `target-cpu=native`. A busca de 2026 mostra o padrão: kernel WGSL e fallback CPU. Exemplos vistos só na busca: [tynx](https://github.com/blaind/tynx/), [alice-llm](https://crates.io/crates/alice-llm), [FerrisRes](https://github.com/shift/FerrisRes). Nenhum entra no repositório sem HITL.

**LAN.** O agente não reauditou a malha. A regra congelada do AETHER é porta distinta por instância local e sem `SO_REUSEADDR`. A busca mostrou o contrário em outros projetos: [LocalSend](https://docs.rs/localsend-rs/latest/src/localsend_rs/discovery/multicast.rs.html) liga reuse para várias instâncias na mesma porta. Isso **não** autoriza mudar o contrato do AETHER. Colisão local continua resolvida por porta distinta.

### 7.7 Questões locais, sem solução externa útil

Estas ficam no código, não em paper:

- Features `embed`, `mmap`, `sandbox` e `language-gemma` sem `cfg` próprio.
- `mcp.call` devolvendo `Unsupported` sem a feature.
- `Governor::spawn` existente e não chamado pelo binário.
- Comentário do governor citando módulo que o bin não instancia.
- `requests` incrementado duas vezes no chat.
- `policy_path` default `None` na API.
- CLI `ask` sem `sgdb_fallback`.
- CLI chat em `StubPort` sem `decision-pyo3`.
- `/props` marcando T-MOE sempre enabled.
- Resposta omitindo `detail`, `cost_us`, `contradiction_details`, `working_hit`.
- Digest reserializando JSON.
- `run` clonando `Task`.
- ToolAgent e fatos recriados a cada turno de chat.
- Chat abrindo SGDB pelo env em vez do cliente do servidor.
- Módulos só de teste: persistency, s0_body, gpu_gate, fhrr_bam, transplant, backbone, byte_flow, p2p, quasi_qi de laboratório.
- `core::noise` ainda `NÃO CONFIRMADO` fora de `src/`.

JEPA, LCM, Coconut, BLT e correlatos continuam NO-GO no eixo atual. Esta pesquisa não os reabre.

### 7.8 Ordem revista depois da cobertura completa

A ordem da seção 6 continua válida para a pergunta factual. Depois dela, as questões restantes caem em três grupos:

1. Contrato: mesmo veredito no chat e no `/agent`; promoção 120→255 só com HITL; latch e S0 legíveis; decisão humana ausente recusa.
2. Órgãos desligados, um por experimento: Koopman, dreamer por energia, hierarquia, sono, currículo. Cada um com pré-registro. Nenhum é o gargalo medido da pergunta `Brasil/capital`.
3. Modalidade e doador: OCR, ASR, TTS, visão, só depois da pergunta factual, com licença lida e sidecar.

Nenhum item desta seção foi implementado.

### 7.9 Fontes desta passagem complementar

- https://arxiv.org/abs/2606.08447
- https://pmc.ncbi.nlm.nih.gov/articles/PMC12262399/
- https://arxiv.org/html/2508.14081
- https://arxiv.org/abs/2401.08623
- https://arxiv.org/abs/2608.09512
- https://proceedings.mlr.press/v282/ruffini26a.html
- https://www.frontiersin.org/journals/human-neuroscience/articles/10.3389/fnhum.2026.1917153/full
- https://arxiv.org/abs/2603.12324
- https://arxiv.org/abs/2609.09099
- https://zenodo.org/records/24112838/files/Lv_ESL2026_SafetyShell_CPD.pdf
- https://github.com/DataScience-EngineeringExperts/mcp-warden/blob/main/docs/AGENT_TRUST_KERNEL.md
- https://blayneaina.com/08-sovereign-kill-switch-break-glass-epochs-and-conformance-gate/
- https://air-governance-framework.finos.org/mitigations/mi-24_human-in-the-loop-action-approval-gate.html
- https://microsoft.github.io/agent-governance-toolkit/adr/0030-action-bound-approval-protocol/
- https://arxiv.org/abs/2612.36814
- https://arxiv.org/abs/2604.24293
- https://arxiv.org/html/2612.16587
- https://aclanthology.org/2026.findings-emnlp.1325.pdf
- https://arxiv.org/html/2602.17038v3
- https://doi.org/10.53941/tai.2026.100012
- https://github.com/SAP/contextual-bandit-agent-router
- https://arxiv.org/pdf/2609.05820.pdf
- https://arxiv.org/abs/2609.25054
- https://arxiv.org/html/2605.21997
- https://daicelabs.com/insight/the-missing-undo-in-ai-memory
- https://longtermcapabilities.com/insights/agent-memory-state-provenance/
- https://tonydzi.github.io/papers/rules-as-files.pdf
- https://lekontsev.uk/articles/memory-admission-agent
- https://aiarmy.co/papers/Anderson_ClosingTheAgentLoop_GovernanceAtCapture_2026.docx.pdf
- https://insiderllm.com/guides/stop-your-local-agent-calling-out/
- https://github.com/Azure/kars/blob/main/docs/egress-proxy.md
- https://arxiv.org/html/2611.24294v1
- https://news.lavx.hu/article/gogoymh-ontology-anything-turning-mixed-documents-into-a-verified-knowledge-graph-2026-12-19
- https://aclanthology.org/2026.emnlp-main.310.pdf
- https://aclanthology.org/2026.stil-1.8.pdf
- https://github.com/meta/duckling/blob/main/LICENSE
- https://docs.rs/crate/duckling/latest/source/src/dimensions/time/pt.rs
- https://huggingface.co/spacy/pt_core_news_lg
- https://arxiv.org/html/2601.16286
- https://arxiv.org/html/2605.27494
- https://www.bravimpurohit.website/blog/i-measured-my-semantic-cache
- https://github.com/Mesh-LLM/mesh-llm/issues/1126
- https://blogs.mobilebytesensei.com/blog/the-lock-that-was-held-across-io/
- https://doc.rust-lang.org/std/panic/fn.catch_unwind.html
- https://github.com/SherifWaly/vllm/commit/055f150df539401e8d218da2aec24c9551f42a11
- https://github.com/lightseekorg/tokenspeed/pull/4586
- https://huggingface.co/ibm-granite/granite-embedding-311m-multilingual-r2
- https://github.com/QwenLM/Qwen3.5
- https://resources.rework.com/tools/ai-data-infra/best-small-language-models-2026
- https://github.com/guidance-ai/llguidance
- https://github.com/mlc-ai/xgrammar
- https://github.com/mlc-ai/xgrammar/blob/main/LICENSE
- https://github.com/paddlepaddle/PaddleOCR/
- https://github.com/robertknight/ocrs
- https://github.com/ggml-org/whisper.cpp/
- https://github.com/ibm-granite/granite-speech-models/
- https://github.com/hexgrad/kokoro
- https://github.com/ohf-voice/piper1-gpl/
- https://github.com/OHF-Voice/piper1-gpl/blob/main/docs/COMMERCIAL_USE.md
- https://www.irurueta.com/ai/hugging-face/vision-models.html
- https://ai.meta.com/resources/models-and-libraries/dinov3-license/
- https://roboflow.com/model-licenses/rf-detr
- https://github.com/commonsense/conceptnet5/blob/master/LICENSE.txt
- https://github.com/allenai/comet-atomic-2020/
- https://github.com/dig-team/amie
- https://github.com/egraphs-good/egg
- https://github.com/egraphs-good/egglog
- https://github.com/cvc5/cvc5
- https://arcprize.org/blog/arc-prize-2026-results-analysis
- https://arxiv.org/html/2611.14505v3
- https://webthesis.biblio.polito.it/42230/1/tesi.pdf
- https://github.com/ggml-org/llama.cpp
- https://github.com/microsoft/onnxruntime-genai
- https://github.com/blaind/tynx/
- https://crates.io/crates/alice-llm
- https://github.com/shift/FerrisRes
- https://docs.rs/localsend-rs/latest/src/localsend_rs/discovery/multicast.rs.html

---

## 8. Quatro agentes de pesquisa — um por retorno original

> Pedido de 2026-12-23 19:49 UTC-3: abrir um agente de pesquisa para cada retorno dos quatro agentes de revisão.
> Relógio da consolidação: 2026-12-23 19:59 UTC-3. `HEAD` `92888a3`. Só leitura. Não é gate.
> Paper, card e número externo permanecem em **QUARENTENA**. `UNKNOWN ≠ GO`.
> Os quatro pesquisadores não editaram código, não rodaram `cargo`, não baixaram peso e não gravaram `nsgdb`.

| Retorno original | Agente de pesquisa | Cobertura declarada |
|---|---|---|
| Núcleo `56cf867d` | `2c09b22b` | 15 achados, disjuntores, mutex/I/O, duplicações, órgãos, GPU, LAN |
| Bordas `226f60a7` | `8e254ea5` | 15 achados, todas as portas da tabela 2.1, memória 2.4 |
| Pacote `f10c5600` | `032c308c` | 15 atritos, rotas A/B/C, causas de abstenção, correções medidas |
| Doadores `b8181771` | `292c7ba7` | Todas as linhas 4.2–4.13, LICENSE/cards, top 8, cuidados, defaults NC |

### 8.1 Núcleo — pesquisa `2c09b22b`

Matriz: os 15 achados, os disjuntores, mutex/I/O, as três duplicações, os órgãos, GPU e LAN foram pesquisados. Nenhum item ficou sem linha.

| # | Achado | Veredito da pesquisa |
|---|---|---|
| 1 | Koopman `predict_steps` descartado | QUARENTENA. Koopman-MPC consome o horizonte; não ligar sem pré-registro. Fontes abertas: arXiv 2509.20100, 2604.01730, PMC13099575 |
| 2 | `Governor::spawn` vs bin inline | LOCAL |
| 3 | FNV+xorshift | LOCAL. Hash exato ≠ paráfrase. F4 não reabre. RFC/CACM FNV; SemanticALLI; GroundedCache |
| 4 | Dreamer só a 1ª amostra | QUARENTENA. Ensemble/energia, não `samples.first()`. THRML Apache-2.0; não importar JAX no T0 |
| 5 | `observe_hierarchy` sem chamador | QUARENTENA. Residual sobe; resultado negativo 2604.11011 permanece. JEPA no paper de surpresa é NO-GO |
| 6 | CognitiveBackbone só teste | LOCAL. GWT de LLM não mapeia o módulo |
| 7 | S0 `flags: 0` | LOCAL. Contrato 80 B congelado |
| 8 | `LowCertificateGap` fora do `run` | LOCAL + princípio fail-closed. FINOS MI-24 e ADR-0030 abertos |
| 9 | Módulos sem chamador de produção | LOCAL. `noise` continua `NÃO CONFIRMADO` fora de `src/` |
| 10 | `ProgressCurriculum` sem uso | QUARENTENA. arXiv 2603.12324 e 2609.09099 abertos; domínio RL, não receita |
| 11 | `quasi_qi` / SHopMemory | LOCAL no isolamento. Paper S-Hop 2610.21493 **não** reabre cleanup single-factor (`38/478`) |
| 12 | `try_publish` com state lockado | LOCAL + princípio: telemetria fora do lock |
| 13 | Comentário enganoso do governor | LOCAL / SEM FONTE |
| 14 | Sono só em testes | QUARENTENA. SRC 2606.08447 e 2508.14081 abertos; licença NC; backprop incompatível com T0 |
| 15 | `epistemic_uncertainty` só escala passos | QUARENTENA. Incerteza serve para abster, não para `Act` |

Disjuntores: DegradationLatch, CapGate, S0 CRC, flags, orçamento de quadro e Lyapunov CBF foram cobertos. SafetyShell Zenodo deu 403; mcp-warden abriu vazio. Contrato local prevalece.

Duplicações: texto→fase quádruplo = LOCAL; SAT/QUBO = princípio + oráculo externo; RNG triplo = princípio (Rand book aberto: SplitMix mistura semente, ChaCha8 reproduz simulação).

Órgãos: Kuramoto e reservoir = nativo no-backprop; Ising/THRML = quarentena para aceleração; RG = quarentena; active inference = nativo, ordem UB-01 → UD-04 → UD-03; morphogenesis/crystallize = quarentena, outro domínio; iso_transfer, law_acceptance e knowledge_fusion = princípio, sem LWW.

GPU: wgpu com fallback CPU, sem `target-cpu=native`; crate nova = HITL; GPU fora do `step_into`.

LAN: prática externa liga `SO_REUSEADDR`; o contrato AETHER permanece porta distinta, sem reuse.

**Correção à seção 7:** [PMLR ruffini26a](https://proceedings.mlr.press/v282/ruffini26a.html) é *Compositional Symmetry as Compression* (workshop de simetria NeurIPS / PMLR 282), não CLeaR 2026. O residual coarse-grained está no abstract; o venue da seção 7 estava errado.

Itens sem fonte útil: spawn vs inline, backbone, flags S0, módulos mortos, comentário do governor. GSINDy Elsevier não abriu.

### 8.2 Bordas — pesquisa `8e254ea5`

Os 15 achados, todas as portas da tabela 2.1 e a memória 2.4 receberam linha. Embedding novo não reabre a F4. `http.get` sem rede permanece o lado seguro.

| # | Achado | Veredito |
|---|---|---|
| 1 | `/agent` nunca chama `learn()` | LOCAL na fiação; QUARENTENA em EXP4-LoRA. Sem recompensa, EXP3 não atualiza. Paper Auer aberto |
| 2 | `policy_path` None | LOCAL |
| 3 | Modalidades D sem chamador | LOCAL no chamador; modelos em QUARENTENA |
| 4 | Features sem `cfg` | LOCAL. Cargo Book aberto: feature só recorta se o crate consultar `cfg` |
| 5 | T-EMB fora do chat/recall | LOCAL na fiação; cards em QUARENTENA. F4 NO-GO |
| 6 | `memory.write` só journal | LOCAL + QUARENTENA. Log append-only; journal ≠ SGDB live |
| 7 | `mcp.call` → `Unsupported` | LOCAL. Recusa honesta; spec MCP aberta |
| 8 | Dois roteadores, `propose` vs `act` | LOCAL + QUARENTENA. Chat com `act` em auth 120 fura a escada |
| 9 | `semantic_match` morto | LOCAL |
| 10 | `/props` T-MOE sempre true | LOCAL. Health check deve ser honesto |
| 11 | graph sem ingest de visão | LOCAL + QUARENTENA. KnowledgeClaw é CC BY-NC-SA; não copiar |
| 12 | CLI StubPort | LOCAL |
| 13 | `ToolAgent::new` a cada turno | LOCAL. Bandit clássico exige estado acumulado |
| 14 | Scripts Python acoplados | LOCAL + QUARENTENA. Sidecar; `wasmi` continua proibido no core/API |
| 15 | `http.get` sem rede | LOCAL. Manter default-deny. OWASP SSRF aberto |

Portas marcadas INCOMPATÍVEL: `jepa` (eixo NO-GO, gradiente); chat que grava a própria resposta; chat que enfileira 120→255.

Portas LOCAL sem fonte externa útil: ParserPort, T-DEC, CLI F2, SgdbLedger, MoE JSON, self-model, Learner JSONL, CognitiveBackbone, dashboard.

Fala/visão reabertas nesta pesquisa: PaddleOCR LICENSE Apache-2.0; whisper.cpp MIT; Silero MIT; granite-speech-5.0-2b Apache, pt; Kokoro Apache; piper1-gpl GPL-3.0; DINOv2 Apache; DINOv3 licença Meta.

LAN: RFC 8085 e draft de porta multicast abertos; copiar `SO_REUSEADDR` continua incompatível com o contrato.

Fetch incompleto: CRDT Shapiro PDF; DOI “Do RAG Systems Cite Themselves?”; WER completo do granite-speech-5.0.

### 8.3 Pacote da pergunta — pesquisa `032c308c`

Os 15 atritos, as três rotas, a tabela 3.5, as sete verificações e as correções da seção 0 foram cobertos. Os defeitos medidos têm conserto local. Embedding não reabre a F4.

| # | Atrito | Veredito |
|---|---|---|
| 1 | Mutex global serializa `/agent` | LOCAL. Não segurar lock durante rede. `arc-swap` seria crate nova = HITL |
| 2 | Recarga de fatos a cada chat | LOCAL. Snapshot; invalidar se `/remember` mudar o ledger |
| 3 | Paráfrase / hash / FNV | QUARENTENA nos papers; alias de sujeito/relação é LOCAL |
| 4 | OOV zera o goal | LOCAL na política; Duckling/RBAMR em QUARENTENA. `2+2` é numeral, não `capital` |
| 5 | `/agent` não une SGDB ao fato | QUARENTENA no limiar; exigir sujeito+relação é LOCAL. Magnitude Mirage e remem PR 464 abertos |
| 6 | Chat abre SGDB pelo env | LOCAL / SEM FONTE |
| 7 | Dois locks + SGDB na sonda | LOCAL. UB-01 |
| 8 | CLI `ask` sem `sgdb_fallback` | LOCAL |
| 9 | `run` clona `Task` | LOCAL |
| 10 | Telemetria + S0 em cada `/agent` | LOCAL. p50 8,9 ms no `/agent` quente; não explica os 539,9 ms do chat |
| 11 | Phase + Transplant `top_k=2` | LOCAL no custo; copiar top-k de MoE LLM é INCOMPATÍVEL |
| 12 | `requests` duas vezes | LOCAL |
| 13 | Digest reserializa JSON | LOCAL no custo; JCS (RFC 8785) só com HITL se mudar contrato de recibo |
| 14 | Campos ocultos | LOCAL. RFC 9457 não obriga expor telemetria de 200 |
| 15 | Sem EmbedPort na API | INCOMPATÍVEL reabrir F4 só com embedding; doadores em QUARENTENA |

Rota A: 503/413/403/415/401/400 alinhados ao RFC 9110. `catch_unwind` não captura `panic=abort` (docs abertas). Teto SAT `n≤64` é contrato local, não limite do MiniSat. FHRR pressupõe símbolo já resolvido; `brasil` ≠ `Brasil` falha antes, no mapa. `certificate.decide`: chat deve `propose` com auth 120, como `/agent` e CLI. Poison `into_inner` sem inspecionar o invariante fura fail-closed.

Rota B: modelo desconhecido → 404. OOV e `ledger_cite` iguais aos atritos 3 e 4. P2/P6: manter abstenção; não promover `T=0.19`; P6 v4 continua NO-GO.

Rota C: CLI efêmera é contrato, não bug de HTTP.

Correções medidas, reabertas: CaseFolding.txt Unicode 18; Wikidata CC0 e P36 com rank/tempo; Q155 Brasília desde 22 April 1960; ConsistencyGate 2607.22962 para não gravar a utterance como evidência.

Ordem que esta pesquisa sustenta, sem implementar: (1) casefold no lookup; (2) corpus P36 só valor vigente; (3) sonda com sujeito+relação; (4) chat com o mesmo veredito do `/agent` e sem gravar a resposta como fato; (5) OOV registrar o token, não zerar o goal; (6) embedding/GLiNER só com pré-registro e `false_act=0`, sem reabrir F4.

### 8.4 Doadores — pesquisa `292c7ba7`

Todas as linhas 4.2–4.13 receberam card, licença, classe e veredito. Nenhum peso foi baixado. VRAM do host não foi medida. F4 embedding/rerank permanece NO-GO.

**Bloqueados após reabrir LICENSE ou card:** jina-embeddings-v5, jina-reranker-v3, jina-colbert-v2, splade-v3, splade-cocondenser, mREBEL, GLiREL pesos CC-BY-NC-SA-4.0, F5-TTS-pt-br, XTTS-v2 CPML, YOLO26 AGPL-3.0, Qwen2.5-Coder-3B research NC, TEN VAD (Apache + non-compete Agora), granite-speech-5.0-470m-turboctc-nc, piper1-gpl GPL-3.0, espeak-ng GPL-3.0, E-Stitch GPL-3.0, RF-DETR Atto/Femto/Pico/XL/2XL PML-1.0, xLAM-2-1b-fc-r.

**Candidatos sidecar (ainda QUARENTENA de qualidade):** gliner2.5-multi-v1, gliner-relex-multi, gliner_multi-v2.1, spaCy pt (share-alike), UD Bosque, Duckling BSD, granite-4.2-3b, Qwen3.5, gemma-4-E2B (política Gemma), Ministral-3-3B, SmolLM3-3B, LFM3-1.7B (teto US$ 10M), llguidance MIT, XGrammar Apache, Qwen2.5-Coder-1.5B, whisper + whisper.cpp, granite-speech 5.0 Apache, cohere-transcribe-2.0-nano, Qwen3-ASR-0.6B, Silero VAD, Kokoro-82M (vozes pt-BR), Piper vozes CC0 com motor GPL a isolar, Chatterbox pt-BR, Qwen3-TTS, SigLIP2, DINOv2, RF-DETR nano, D-FINE, Grounding DINO, PP-OCRv6, granite-docling, ARC-AGI-2/3, re-arc, arc-dsl, Stitch, DreamCoder, egg, egglog, CaDiCaL, Kissat, Z3, cvc5, Wikidata CC0, OpenWordNet-PT, ConceptNet, AMIE CC-BY-4.0, llama.cpp, ONNX Runtime, sherpa-onnx.

**QUARENTENA extra:** embeddings/rerankers (F4 NO-GO); embeddinggemma-2 (Apache + política Gemma); Nemotron OpenMDW; LightOn-rerank só en/fr; MiniCPM5 só en/zh; LFM2 sem pt; parakeet treino em português europeu; DINOv3 Meta; ocrs crate = HITL; Qwen3-VL pt não confirmado no card; granite-vision 4B no host 6 GB; BARC + ToS OpenAI; LILO sem arquivo LICENSE; splr MPL-2.0; ort ainda RC; Qwen2.5-Coder-7B no host 6 GB.

**NÃO REABERTO:** LICENSE de RBAMR e RBAMR-News; LICENSE GitHub do BARC; arquivo LICENSE do ATOMIC; arquivo LICENSE do LILO; ocrs LICENSE-APACHE raw 404; DINOv3 LICENSE.md no HF 401 (página Meta usada).

Divergências em relação ao relato `b8181771`:

1. GLiREL: pesos CC-BY-NC-SA-4.0; id `jackboyla`, não `jackaduma`.
2. gliformer-multi-base-v1: card `language: ["en"]`.
3. E-Stitch: GPL-3.0, não MIT.
4. parakeet: treino em português europeu.
5. Kokoro: card `en`; VOICES.md lista pt-BR.
6. embeddinggemma-2: Apache no card, ainda cita Prohibited Use Policy.
7. LightOn-rerank: en/fr apenas.
8. MiniCPM5: en/zh.
9. LFM2-8B-A1B: sem pt.
10. granite-speech `-nc`: NC-SA e só inglês.
11. RF-DETR nano Apache; demais variantes PML.
12. AMIE: LICENSE atual CC-BY-4.0.
13. BARC: LICENSE do repo não encontrado.
14. ocrs: crates.io dual; MIT file lido.
15. ort: 2.0.0-rc.15.
16. Nenhum embedding/reranker novo altera o NO-GO da F4.

Defaults locais confirmados: `tools/f4_v3_colbert.py:34` aponta para jina-colbert-v2 NC; `tools/f4_v3_splade.py:57` aponta para splade-v3 NC-SA; `tools/escriba_gliner.py:21` usa `gliner2.5-base-v1` inglês; `tools/l2_wikidata.py` usa P27/P30, não P36.

### 8.5 O que as quatro pesquisas mudam, juntas

A pergunta factual medida continua na borda e no contrato, não no embedding:

1. Casefold no lookup de símbolo.
2. Corpus com capital vigente (P36 + rank/tempo), autoridade ≤ 120.
3. Sonda que exige sujeito e relação no hit; primeiro hit lexical não responde.
4. Chat com o mesmo veredito do `/agent` (`propose` em auth 120) e sem gravar a própria resposta como fato.
5. OOV registra o token; não zera o goal.
6. Promoção 120→255 só com HITL humano; decisão ausente recusa.

Órgãos contínuos, modalidades e doadores ficam depois, um por experimento, com pré-registro. Crate nova exige HITL. Sidecar primeiro. GPL/AGPL/NC não entram no binário.

Nenhum item desta seção foi implementado.

### 8.6 Fontes reabertas pelos quatro pesquisadores

As listas completas de URL aberta vs só busca estão nos retornos dos agentes `2c09b22b`, `8e254ea5`, `032c308c` e `292c7ba7`. Abaixo, só o que esta consolidação usou como correção ou bloqueio novo em relação às seções 6 e 7.

- https://proceedings.mlr.press/v282/ruffini26a.html
- https://arxiv.org/html/2610.21493
- https://doc.rust-lang.org/cargo/reference/features.html
- https://www.rfc-editor.org/info/rfc9923/
- https://www.rfc-editor.org/rfc/rfc8785.pdf
- https://www.unicode.org/Public/UNIDATA/CaseFolding.txt
- https://www.wikidata.org/wiki/Property:P36
- https://www.wikidata.org/wiki/Q155
- https://aclanthology.org/2026.emnlp-main.517.pdf
- https://github.com/majiayu000/remem/pull/464
- https://huggingface.co/jackboyla/glirel-large-v0
- https://github.com/mlb2251/egg-stitch
- https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3
- https://huggingface.co/hexgrad/Kokoro-82M
- https://github.com/TEN-framework/ten-vad
- https://huggingface.co/Qwen/Qwen2.5-Coder-3B-Instruct
- https://github.com/ultralytics/ultralytics/blob/main/LICENSE
- https://huggingface.co/coqui/XTTS-v2
- https://www.wikidata.org/wiki/Wikidata:Licensing

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
