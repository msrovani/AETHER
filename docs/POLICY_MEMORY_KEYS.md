# Chaves de `PolicyMemory` (política durável)

> Fonte da verdade do código: `src/agent/policy.rs` (tipo) + os leitores listados
> abaixo. Este doc apenas consolida o conjunto; se divergir do código, o código vence.

Precedência geral: **`env > política > default`** (`PolicyMemory::effective_u64/f64`).
Kill switches e segredos **não** passam por política: continuam exclusivamente em
`env` (ADR/regra "Política ≠ fato", `AGENTS.md`).

## Chaves migradas

| Chave | Env correspondente | Default | Leitor | Origem |
|---|---|---|---|---|
| `abd.probe_budget` | — | `TOOL_PROBE_BUDGET_DEFAULT` | `src/agent/mod.rs` (`AbdSession::set_budget`) | B4 |
| `sleep.free_energy_threshold` | — | `0.15` | `src/agent/sleep_cycle.rs` (`SleepConfig::from_policy`) | B4 |
| `sleep.min_episodes` | — | `1` | `src/agent/sleep_cycle.rs` | B4 |
| `sleep.cooldown_turns` | — | `2` | `src/agent/sleep_cycle.rs` | B4 |
| `sleep.max_episodes` | — | `32` | `src/agent/sleep_cycle.rs` | B4 |
| `risk.hitl_medium` | `AETHER_HITL_MEDIUM` | `false` | `src/agent/risk_policy.rs` (`hitl_medium_required_with`) | B4 (2026-12-19) |
| `agent.linucb` | `AETHER_LINUCB` | `false` | `src/agent/linucb.rs` (`linucb_enabled_with`) | B4 (2026-12-19) |
| `dec.vega` | `AETHER_VEGA` / `VEGA_MODEL` | `false` | `src/agent/dec_status.rs` (`DecTomadaStatus::from_env_with` → `PolicyMemory::flag`); fiado no trio via `src/agent/bus.rs` (`trio_dec_status`), no snapshot da API (`src/api/mod.rs::publish_telemetry`) e no hub (`src/dashboard/dec_view.rs`) via `AETHER_POLICY_PATH` | B4 (2026-12-19) |

Valores booleanos aceitos: `1`, `true`, `yes`, `on` (linucb também `hitl`/`linucb`;
HITL Medium também `kill`, por herança do parser de env). Qualquer outro valor = desligado.

## Só `env` (nunca política)

| Nome | Papel |
|---|---|
| `AETHER_AGENT_KILL` | kill switch global do agente |
| `AETHER_HITL_TOKEN` | segredo HITL do host (comparado em tempo constante) |
| `AETHER_SHELL_KILL` | kill do backend de shell |
| `AETHER_HIER_MOE` | opt-in de **status**/compilação do T-MOE-HIER (`HierMoeStatus`); **não** há chave `PolicyMemory` — `may_enable` = feature `hier_moe` ∧ env ∧ medida A5 (`lsh_ok`). Leitor de produção em `bus.rs` (`t_moe_hier`), `api/mod.rs` (`/props` + `publish_telemetry` → `T-MOE-HIER`). Roteamento MoE hierárquico continua default-off até artefato A5 |

## Como injetar

- `AETHER_POLICY_PATH=<json>`: carrega `PolicyMemory::from_json` no startup da API (`ApiState::load`) e em `load_dec_view`; `env` de cada flag continua vencendo.
- A mesma `ApiState.policy` entra em `agent_from_cfg` (`/v1/aether/agent`) e em `agent_pipeline_config` (pipeline HTTP). Sem isso o JSON carregava no estado e o agente seguia com `policy: None`.
- `AgentConfig.policy: Option<PolicyMemory>` no `ToolAgent::new`/`AetherAgent::new`.
- `ToolAgent::with_policy(policy)` em testes/gates (reaplica o opt-in do LinUCB).
- Proposta `120` (`propose`); `255` só com sanção HITL verificada (`sanction(.., hitl_ok=true)`).
