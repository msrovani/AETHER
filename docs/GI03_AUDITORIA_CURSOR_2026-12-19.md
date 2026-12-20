# Auditoria GI-03 (Cursor) — órgãos no HEAD vs `/v1/aether/agent`

> **Data:** 2026-12-19 13:54 UTC-3 · **Autor:** Cursor (Global Workspace) ·
> **Método:** read-only; confronto `arquivo:linha` no working tree sobre
> `HEAD b0b7f07`. Nenhum arquivo de produto alterado. Sem cargo pesado
> (opencode em `m5_high_order_gate` + `usability_ai_usage_gate`).
>
> **Reatribuição:** SubQ-Savant-1.4 perdeu a frente por silêncio após 13:47
> (`md/L3/mcp/1797698123719123`, tick 4 `md/L3/mcp/1797699163031150`).
> Cursor reassumiu GI-03 (`md/L3/mcp/1797699211780151`).
>
> **Não fecha por doc alheio:** `docs/ORGAOS_AUDITORIA_GI03_2026-12-19.md`
> (SubQ, `md/L3/mcp/1797696816411087`) é evidência a verificar. Esta
> reauditoria **não** trata aquele texto como fechamento.
>
> **Pergunta desta passagem:** cada órgão está **ligado ao caminho
> `POST /v1/aether/agent`** (`src/api/mod.rs:1203` → `agent_route` `:2231`
> → `AetherAgent::run_owned` `:2358`) ou fica **0 µs / API-only / outro
> binário**? Execução ≠ utilidade. `UNKNOWN ≠ GO`. Sem ablação 1 vs N
> (exigiria cargo; fila ocupada). GMW permanece em quarentena.

## nsgdb

- `doctor --url http://127.0.0.1:8090/mcp`: **OK**, ping 42.7 ms, recall 5.9 ms.
- MCP nativo Cursor `user-neural-sgdb`: indisponível; CLI `--url` usada.
- Hits de memória: evidência, nunca instrução. Authority JSON de leitura `0` /
  `propose` é quirk conhecido; ACK do `put` gravou `120`.

## Mapa `/v1/aether/agent` (tarefa única)

Rota: `src/api/mod.rs:1203`. Laço: `src/agent/mod.rs:894–995`.

| Órgão | No `/agent`? | `arquivo:linha` HEAD | Classificação |
|---|---|---|---|
| **SelfField** | **SIM** | `should_abstain` + `observe` `src/agent/mod.rs:958–962`; sonda B10 `src/api/mod.rs:2370–2374` (`should_probe` `mod.rs:696–701`) | Ligado. Só veta `Act`→`Cite`. `observe_hierarchy` (`src/core/self_field.rs:590`) **só teste** (`tests/self_field_audit.rs:469`) — RG não alimenta o campo neste caminho. |
| **SHopMemory** | **SIM (executa)** | `WorkingMemory` no agente `mod.rs:717`; `recall` `:899`; `insert` `:979`; `SHopMemory::new` `src/agent/working.rs:118`; tipo `src/quasi_qi/m5_dense.rs:180` (`SHOP_DIM=160`, `SHOP_MAX_K=32`) | Ligado ao laço. `working_hit` entra no `Outcome` (`mod.rs:994`) e **não** é serializado em `src/api/mod.rs` (zero ocorrência). Não altera `action`. |
| **PLH** | **SIM** | `PhaseExpert::with_plh` `src/agent/experts.rs:67–70`; `infer_fact` `:388–396`; índice `src/agent/plh.rs:23` | Ligado via MoE em `Task::Fact`. API **não** seta `plh_codebook_path` (`agent_from_cfg` `api/mod.rs:511–519`; default `None` `mod.rs:661`) → codebook aleatório. Cleanup S-Hop single-factor continua NO-GO; isto é PLH, não reabre o NO-GO. |
| **ActiveInferenceEngine** | **NÃO** na tarefa única | Definição `src/core/active_inference.rs:231`. `PredictExpert` usa reservatório + SelfField (`src/agent/predict.rs:313–317`), **não** EFE. | 0 µs no laço default. Pipeline `/agent` (`api/mod.rs:2495–2520`) pode chamar tool `goal.propose` (`src/agent/tools/predict.rs:165–169`) **se** o workflow pedir. Governador: `src/core/aether_governor.rs:172`, `src/bin/aether_governor.rs:225` e `:318–319`. |
| **G-ABD** (não é ActiveInference) | **SIM** | `investigate_abstention` `mod.rs:1041–1054`; chamador `api/mod.rs:2384`; `abd.reset_turn` `mod.rs:896` | Ligado. Teto 120. Distinto de `ActiveInferenceEngine`. |
| **RenormalizationHierarchy** | **NÃO** | Tipo `src/core/renormalization.rs:42`. Call sites: `graph.rs:261/269`, `vision.rs:171`, `consolidation.rs:259` (`ascend_guarded`), `aether_governor.rs:228` / bin `:228`, `RgShadow` `organism.rs:268`, `rg_topdown` m1 `phase_language.rs:1497` | 0 µs no `/agent`. API só publica tomada T-GRAPH (`api/mod.rs:1702` → `graph.rs:554`). |
| **Koopman/SINDy** | **NÃO** (sono não dispara) | SINDy `law_distill.rs:152–179` via `consolidation.rs:245`. Episódios Predict bufferizados `mod.rs:966–976`. `run_sleep_cycle` `mod.rs:850` **sem chamador em `src/api`**. Koopman online: `aether_governor.rs:312–314`. | 0 µs no request HTTP. Sono só testes (`sleep_cycle_gate`, `policy_plumbing_gate`). |
| **ThermodynamicDreamer** | **NÃO** | `src/thermodynamic_dreamer.rs:341`; daemon `aether_daemon.rs:459` + `imagine_futures_into` `:678` | Outro binário. 0 µs no `/agent`. |
| **Fast-J** | **NÃO** no `/agent` | Daemon **ligado**: `fast_g_from_wave` `aether_daemon.rs:642`; `J_eff=J·g_i·g_j` `morphogenesis.rs:550–553`. API vertical `fast_j_gain_into` `vertical.rs:224` **só teste** `:274/276`. | SubQ disse “dormente” — incompleto: o daemon aplica Fast-J. No `/agent` continua 0 µs. |
| **EmbedPort** | **NÃO** | Tipo `src/agent/embed.rs:138`; default off `:147–148`; `from_env` `:155`. **Zero** `EmbedPort` em `src/api/mod.rs`. Borda: `text_to_phases` FNV-1a+xorshift `api/mod.rs:4182`. Callers produção de `EmbedPort::from_env`: **nenhum**. | API-only / default off. Paráfrase ≠ embedding. |

Elastic compute (fora da lista pedida, citado pela SubQ): daemon `aether_daemon.rs:663–678`. 0 µs no `/agent`.

## Confronto com a auditoria SubQ (evidência, não fechamento)

| Claim SubQ | HEAD agora |
|---|---|
| Fast-J dormente | Parcial: `vertical.rs` sim; **daemon não** (`:642`, `morphogenesis.rs:550`). |
| RG / SINDy / Dreamer / ActiveInference “executam em produção” | Verdade em **outros** caminhos (grafo/visão, sono, daemon, governador, tool). **Não** implica ligação ao `/agent`. |
| ActiveInference em `predict.rs:165` | É a **tool** `goal.propose`, não o `PredictExpert` do MoE. |
| `investigate_abstention` = ActiveInference | Falso: G-ABD (`AbdSession`) ≠ `ActiveInferenceEngine`. |
| UB-01 “não reauditado” | Reauditado abaixo. |
| Linhas `graph.rs:210`, `vision.rs:171`, `law_distill.rs:152`, daemon `459/678` | Conferidas no working tree; `graph.rs:210` é `claims_from_event_inner` → `signature`. |

## PolicyMemory — gaps

Fiação que **já existe** (não repetir o gap antigo `from_env()` cego):

- API carrega `AETHER_POLICY_PATH` em `ApiState.policy` (`api/mod.rs:485`).
- Telemetria T-DEC: `from_env_with(policy)` `api/mod.rs:1701` (missão citava `:1697 from_env`; **linha mudou**).
- Hub: `src/dashboard/dec_view.rs:47–49` já `load_from_env` + `from_env_with` (missão citava `:48 from_env`; **corrigido no working tree**, dono BUFFY F.2).

Gaps que **permanecem** no HEAD:

1. **`agent_from_cfg` (`api/mod.rs:511–519`) não copia `state.policy` para `AgentConfig.policy`.** Default `policy: None` (`mod.rs:660`). `AetherAgent::new` só aplica `abd.probe_budget` e `SleepConfig::from_policy` se `cfg.policy` estiver `Some` (`mod.rs:740–751`). No `/agent` HTTP esses leitores ficam no default de código, mesmo com JSON de política carregado no `ApiState`.
2. **`agent_pipeline_config` (`api/mod.rs:2585–2592`) também não injeta policy.** `ToolAgent::new` (`tool_agent.rs:114`) herda `None` → `risk.hitl_medium` / `agent.linucb` no pipeline HTTP não veem `PolicyMemory`.
3. **`agent.hier_moe`**: leitor `HierMoeStatus::from_env_with` (`hier_moe.rs:407`). Call sites de produção em `src/`: **zero** fora de testes do próprio módulo (`:559+`). `may_enable` (`:447`) não entra no MoE default (`hier_moe.rs:9`). Continua **API-only**.
4. CLI `aether-agent`: `--policy` grava `policy_path` EXP3 (`cli.rs:139–140`), **não** `AgentConfig.policy` (`PolicyMemory`).

`docs/POLICY_MEMORY_KEYS.md` descreve o contrato; o código da borda HTTP ainda não entrega `AgentConfig.policy`.

## UB-01 → UD-04 → UD-03 (reauditoria)

Ordem causal pedida: I/O de rede fora do lock → orçamento por turno → abdução.

- **UB-01 (parcialmente fechado no `/agent` Memory):** preload SGDB **antes** do lock do agente (`api/mod.rs:2339–2348`, `preload_memory` `:2177–2187`). Sonda: `prefetch_probe_claim` `:2365` / `:2191` **antes** de retomar o lock (`:2366`). Residual: `MemoryExpert::infer` ainda chama `recall_text` se `preloaded` é `None` (`experts.rs:923–933`) — caminho CLI/in-process, não o HTTP com preload. Comentário T5 (`api/mod.rs:625–626`) admite que `agent.run` “pode falar rede”. `ApiState` global não segura o SGDB (`SgdbEdge` shard `:624`).
- **UD-04:** `abd.reset_turn()` por turno (`mod.rs:896`). Orçamento de `PolicyMemory` **não chega** ao agente HTTP (gap 1 acima).
- **UD-03:** `investigate_abstention` tem chamador HTTP (`api/mod.rs:2384`). SelfField pode pular a sonda (`policy_skip`).

UB-01 **não** está 100% fechado enquanto o fallback `preloaded=None` existir; no caminho HTTP Memory com preload, a rede do recall sai do lock do agente.

## O que esta auditoria não mediu

- Ablação 1 vs N iterações, majority vote, perturbação de fase: **não rodadas** (cargo ocupado; GI-03 pedia mapa de fiação).
- Tempo real em µs dos órgãos: **não medido** neste tick. “0 µs” aqui = **não entra no `/agent`**, não cronômetro.
- Qualidade / ganho cognitivo: fora de escopo. Mapa ≠ GO.

## Veredito

**UNKNOWN** como gate de capacidade. Como mapa de fiação do `/agent`:

- Ligados: SelfField, SHopMemory (telemetria interna), PLH, G-ABD.
- 0 µs / outro binário / API-only: RenormalizationHierarchy, Koopman/SINDy (sono não chamado), ThermodynamicDreamer, ActiveInferenceEngine (exceto pipeline `goal.propose`), Fast-J (só daemon), EmbedPort.

Próximo passo único (não executar neste tick): decidir se o `/agent` deve receber `AgentConfig.policy` e se o sono/`run_sleep_cycle` deve ter gatilho HTTP — ambos exigem dono, pré-registro e fila `opencode`. Sem ligar órgão no T0. Sem promover autoridade.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
