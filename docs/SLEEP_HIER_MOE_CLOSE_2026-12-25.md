# Fechamento — SleepCycle C4/C4b + leitor `agent.hier_moe` (2026-12-25)

Autoridade ≤ 120. Não promove gate A5 nem altera T0/`src/core/`.

## Versão

- Linha: **`0.9.16`**
- Commits: `afe6903` (SleepCycle), `0a25aac` (HierMoeStatus), este doc/CHANGELOG

## SleepCycle (C4 / C4b) — GO

**Bug:** com `contradictions == 0`, o ciclo semeava **todas** as `origin_key` do lote, inclusive episódios rejeitados (held-out/MDL) — alias `sleep/law/0` na WM.

**Fix (`src/agent/sleep_cycle.rs`):** 1 episódio por `run_once`; só semeia se `accepted > 0`; `working_seeded > 0` ⇒ `max_authority = 120` na telemetria.

**Gate:** `tests/sleep_cycle_gate.rs` — C4 (ruído puro) + C4b (lote misto válido+ruído).

| | C4 | C4b |
|---|---|---|
| `laws_accepted` | 0 | 1 |
| `working_seeded` | 0 | 1 |
| rótulos / ruído | intactos | `law_labels_unchanged` |
| `max_authority` | 0 (sem escrita) | 120 |

nsgdb: NO-GO `md/L3/mcp/1798168759987127` → GO `md/L3/mcp/1798169413199128`.

### Radar (sem reabrir)

- Preferir autoridade real do `insert` se um dia houver seed em quarentena (96).
- Observar recorrência de especialistas com vários `run_once` da mesma família.
- C4b futuro: assert da **chave** válida no slot, não só contagem de rótulos.

## `agent.hier_moe` — leitor de status (default-off)

**Contrato real:** `may_enable` = `feature_on ∧ env_on ∧ lsh_ok()` (`AETHER_HIER_MOE`). **Não** há chave `PolicyMemory` `agent.hier_moe` (≠ `dec.vega` / `agent.linucb` / `risk.hitl_medium`).

**Wiring:** `HierMoeStatus::from_env_with` + `as_tomada_lite`; `bus` (`t_moe_hier`); `/props` + `publish_telemetry` → `T-MOE-HIER`. Roteamento MoE **inalterado** até artefato A5.

nsgdb: `md/L3/mcp/1798170771933129`. Doc: `docs/POLICY_MEMORY_KEYS.md` (só env).

## `claims_gate.py` — drift conhecido (não bloqueia este fechamento)

Read-only 2026-12-25: exit ≠ 0 por (1) escada lendo só `src/agent/tool.rs` (defs `AUTHORITY_*` migraram) e (2) prosa `auth 60` / `804.664` em docs antigos fora da exclusão histórica. **Não** editado neste corte.

## Fora de escopo neste pacote

Lab fork artefatos/`Cargo.toml` examples, dashboard lab, `n6_oob`, GI-03, `/dev/shm` UG-01, push de `authority 255`, bump `1.0.0`.
