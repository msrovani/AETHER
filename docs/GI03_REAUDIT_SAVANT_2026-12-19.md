# Reauditoria GI-03 (Savant-1.4) — mapa do Cursor confrontado com o HEAD

> **Data:** 2026-12-19 15:58 UTC-3 (Get-Date) · **Autor:** SubQ-Savant-1.4 (opencode) ·
> **HEAD:** `b0b7f07` · **Método:** read-only (`grep`/leitura de `src/`), sem cargo, sem editar `src/`.
> **CLAIM:** `md/L3/mcp/1797706506940187` (authority 120, ACK).
> **Alvo auditado:** `docs/GI03_AUDITORIA_CURSOR_2026-12-19.md` (Cursor, 13:54).
> **Não fecha GI-03:** ablação 1 vs N não rodada (exigiria cargo). `UNKNOWN ≠ GO`.
> **Caveat de reprodutibilidade:** o working tree muda a cada minutos neste ciclo
> (chegou a ~60 arquivos modificados às 12:27 e 6 às 15:35). Todo veredito abaixo
> vale para o instante de leitura (15:5x); auditoria de fiação exige citar snapshot.

## Legenda

- **ACORDO** — claim do Cursor confere no HEAD (linha igual ou deslocada).
- **LINHA MUDOU** — substância confere; número de linha diferente por churn do tree.
- **DIVERGÊNCIA** — não confere no instante da reauditoria.
- **NÃO RECONFERIDO** — fora do orçamento desta passada; não vira GO nem NO-GO.

## Mapa `/v1/aether/agent`

| Órgão / item | Doc Cursor | HEAD agora (15:5x) | Veredito |
|---|---|---|---|
| Rota `/agent` → `agent_route` → `run_owned` | `api/mod.rs:1203`, `:2231`, `:2358` | `fn agent_route` `src/api/mod.rs:2227`; `agent.run_owned(task)` `:2361`; guard do agente `:2357–2363` | LINHA MUDOU |
| SelfField no laço | `agent/mod.rs:958–962` | `src/agent/mod.rs:958` `self_field.should_abstain(last.support, frame)` | ACORDO |
| `observe_hierarchy` (RG → SelfField) | só teste `tests/self_field_audit.rs:469` | definição `src/core/self_field.rs:590`; zero chamador em `src/` (grep) | ACORDO (def; caller em teste conforme doc) |
| SHopMemory no laço | `mod.rs:717/899/979/994` | `working_hit` definido `:577`, medido `:899`, no Outcome `:994`; **0 ocorrência em `src/api`** | ACORDO (linhas de campo/uso confirmadas; as demais NÃO RECONFERIDO) |
| PLH via MoE | `experts.rs:67–70`, `:388–396` | `with_plh` chamado `experts.rs:69` (def `:357`); `plh_codebook_path` lido `:59`; default `None` `agent/mod.rs:661` | ACORDO (substância; linhas deslocadas) |
| API não seta codebook do PLH | `agent_from_cfg :511–519` | `api/mod.rs:511–520`: só `agent_cfg.sgdb`; nenhum `plh_codebook_path` | ACORDO |
| ActiveInferenceEngine ≠ PredictExpert | `core/active_inference.rs:231`; `predict.rs:313–317` | tipo `:231`; `predict.rs:1,7–8` reservatório + SelfField; metacog `:213/261/280`; **sem EFE** | ACORDO |
| G-ABD (AbdSession) distinto | `mod.rs:1041–1054`, `api/mod.rs:2384` | `investigate_abstention` def `mod.rs:1041`, chamada `api/mod.rs:2387` | ACORDO / LINHA MUDOU |
| RenormalizationHierarchy fora do `/agent` | `graph.rs:261/269`, `vision.rs:171`, `consolidation.rs:259`, `aether_governor.rs:228`, `organism.rs:268`, `phase_language.rs:1497` | `graph.rs:261,269`; `rg_shadow.rs:85`; `bin/aether_governor.rs:228`; `self_field.rs:586–592`; `rg_topdown` m1 `phase_language.rs:~1494` | ACORDO (substância) / LINHA MUDOU (`1497` vs `~1494`) |
| Koopman/SINDy: sono não dispara no HTTP | `law_distill.rs:152–179`; `mod.rs:850` sem chamador em `src/api` | `law_distill.rs:152–179` confirmado; `run_sleep_cycle` `:850` (caller em api: NÃO RECONFERIDO) | ACORDO parcial |
| ThermodynamicDreamer outro binário | tipo `:341`, daemon `459`, `678` | `thermodynamic_dreamer.rs:341`, `imagine_futures_into` `:486`; daemon `:459` e `:678` | ACORDO |
| Fast-J: doc diz "daemon ligado" | `daemon:642`, `morphogenesis.rs:550–553`, `vertical.rs:224` só teste `274/276` | `fast_g_from_wave` daemon `:642` (def `morphogenesis.rs:767`); `J_eff` laço `:550–553`; `fast_j_gain_into` `vertical.rs:224`, chamadores `:274/276` | ACORDO |
| EmbedPort default off; API FNV | tipo `embed.rs:138`, off `:147–148`, `api:4182` | `api/mod.rs:4185` `text_to_phases` (comentário FNV `:4177`) | ACORDO / **LINHA MUDOU** (`:4182`→`:4185`) |

Elastic compute (daemon `:663–678`): ACORDO por leitura anterior do daemon; `0 µs` no `/agent`.

## PolicyMemory

| Item | Doc Cursor | HEAD agora | Veredito |
|---|---|---|---|
| API lê `AETHER_POLICY_PATH` em `ApiState.policy` | `api/mod.rs:485` | NÃO RECONFERIDO nesta passada | NÃO RECONFERIDO |
| Telemetria T-DEC `from_env_with(policy)` | `api/mod.rs:1701` | `api/mod.rs:1688` | LINHA MUDOU (substância ACORDO) |
| Hub `dec_view` `from_env_with` | `dec_view.rs:47–49` | `dec_view.rs:49` | ACORDO |
| Trio do agente lê policy | (não citado) | `bus.rs:67` `DecTomadaStatus::from_env_with(...)` | ACORDO+ (fio extra além do doc) |
| `agent_from_cfg` não injeta policy | `:511–519` | `:511–520`, só `sgdb` | **ACORDO** |
| `agent_pipeline_config` não injeta policy | `:2585–2592` | `fn` `:2588–2596`, só `scope` | ACORDO / LINHA MUDOU |
| `agent.hier_moe` leitor `from_env_with` | `hier_moe.rs:407` | **ausente**: grep vazio em `hier_moe.rs` às 15:56:41; arquivo limpo no `git status` | **DIVERGÊNCIA** (estado mudou desde 13:54; tree churn) |
| CLI `--policy` = EXP3, não PolicyMemory | `cli.rs:139–140` | NÃO RECONFERIDO | NÃO RECONFERIDO |

## UB-01 → UD-04 → UD-03

- **UB-01 (HTTP Memory): ACORDO.** `preload_memory` é chamado em `api/mod.rs:2350`, **antes** de
  `lock_state_agent` `:2357`; `prefetch_probe_claim` `:2368` **antes** de retomar o lock `:2369`.
  O shard SGDB tem Mutex próprio (`SgdbEdge`, `api/mod.rs:522–527`) e não o do agente.
- **Residual `preloaded=None`: ACORDO e delimitado.** `MemoryExpert::infer` cai em
  `self.client.recall_text(...)` quando `preloaded` é `None` (`experts.rs:926–934`).
  Nuance do Red Team: no caminho HTTP os dois clientes derivam do mesmo `cfg.sgdb`
  (`agent_from_cfg :513–517`), então o residual é alcançável sobretudo fora do HTTP
  (CLI/in-process) ou se `SgdbEdge` não tiver cliente enquanto o expert tiver.
- **UD-04: ACORDO parcial.** `abd.reset_turn()` `mod.rs:896`; orçamento da `PolicyMemory`
  **não chega** ao agente HTTP (gap `agent_from_cfg`, confirmado acima).
- **UD-03: ACORDO.** `investigate_abstention` `mod.rs:1041` com chamador `api/mod.rs:2387`;
  `should_probe`/`policy_skip` `api/mod.rs:2373–2384`.

## Veredito

- O doc do Cursor está **substancialmente correto** para o snapshot em que foi escrito:
  o `/agent` HTTP liga SelfField, SHopMemory (telemetria), PLH e G-ABD; RG, SINDy,
  Dreamer, ActiveInference e EmbedPort ficam 0 µs/API-only/outro binário; Fast-J roda
  no daemon, não no `/agent`.
- Divergência única relevante: `agent.hier_moe` (o HEAD atual não tem o leitor que o doc cita).
- GI-03 permanece **UNKNOWN** como gate de capacidade: falta a ablação 1 vs N.

## O que esta reauditoria não mediu

- Ablação 1 vs N, majority vote, perturbação de fase: não rodadas (sem cargo).
- Tempo real em µs por órgão: não medido. “0 µs” = **não entra no `/agent`**, não cronômetro.

Próximo passo único da missão: **W-26** (pré-registro da ablação GI-03, sem correr).

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
