# Onda 3 — Relatório de Execução (2026-11-30)

Complemento de [`ONDA3_CLAIM.md`](ONDA3_CLAIM.md): o que foi implementado, os
gates que provam e o comparativo contra o baseline da Parte 2B. Sem bump
durante a execução (versão registrada no `CHANGELOG.md` 0.6.7).

## 1. Auditoria das tomadas & fios lógicos

| Tomada | Classe | Arquivo | Acoplamento back→front | Antes | Depois |
|---|---|---|---|---|---|
| T-SENSOR | A (nativa contínua) | `src/agent/sensor.rs` | hot-path `HostTransducer`/SPSC; nunca acoplada ao `/props` | off-stub honesto | igual |
| T-XP | B | `src/core/presolve.rs`, `src/agent/experts.rs` | `Task::Optimize/Satisfy` → certificado → `/v1/aether/agent` | sem status | status no `/props` via barramento |
| T-MOE | B | `src/agent/router.rs`, `hier_moe.rs` | EXP3 no laço | sem status | status no `/props`; especialistas da bacia registrados por `backbone.rs` |
| T-GRAPH (A6) | B | `src/agent/graph.rs` | evento→átomo BAM→RG→claims SGDB L6 | sem arestas temporais | arestas `(src,dst,rel,tick,wall_ms)`, tick monotônico por chave/escopo, ciclo causal ⇒ claim `contradicts` (sem LWW), status no `/props` |
| KnowledgeBridge / S0Snapshot | B | `knowledge_bridge*.rs`, `s0_snapshot.rs`, `state_bridge.rs` | dreno T1/T2 | `S0Snapshot` sem produtor | `S0Bridge` (80 B, rename atômico) no **governador** e no **daemon**; consumido por `/v1/aether/s0-snapshot` e `/props` |
| Fio 1 (`SupervisionMetrics`) | B | `supervision.rs`, `api/mod.rs` | contadores do agente na borda T2 | `write_meta` nunca chamado | `publish_telemetry` publica `SupervisionSnapshot` real → `/props.supervision` |
| Fio 3 (espinha cognitiva) | B | `src/agent/backbone.rs` | dreno/agente T2 | APIs soltas, só em gates | `CognitiveBackbone::absorb_episode`: G-ABD (sonda ≤ 120, nunca `Act`) → G-LAW (held-out < 0.04 + MDL, `Contradicts` sem LWW, escalada HITL ≥ 200) → G-ISO (quarentena 96–120) → G-MORPH (piso 0.15, `homeostatic_density` intocado, T-MOE registrado) → `corroborate` (≥ 2 cadeias ⇒ 128) → `RetractionLedger` local ao escopo |
| T-CODE / T-DEC / portas modais | C (borda) | `tools/`, `dec_status.rs`, `modality.rs` | fora do T0 | status avulso | `T-DEC` via `DecTomadaStatus::lite()` no barramento |
| Consumidor `AES0` (Onda 3C) | C | `aether-decision/src/s0_consumer.rs` | `CapGate` do `nosd` | não existia | leitor 80 B + CRC-32 + SHA-256 + `reconcile` sem LWW → `Allow/Throttle/Quarantine/RequireHitl` (fail-closed) |

## 2. Comparativo baseline → Onda 3

| Métrica | Baseline (Parte 2B) | Onda 3 | Evidência |
|---|---|---|---|
| Fixação em posiform quadrático (`h_i = 0` presa em ciclo) | dominância 1ª ordem: 0 fixações | persistência forte por probing (Dinic, `ROOF_MAX_N = 64`, 0 alloc no T0); ótimo preservado por força bruta | `tests/onda3_backbone_gate.rs::e2c2_*` |
| `/props` — lock/latência | só `ApiState` + `sgdb.try_lock()` | `TelemetryBus::try_publish` (produtor nunca bloqueia, descarte contado); leitor clona `Arc` sem Mutex do agente; rotas `/props` e `/v1/aether/s0-snapshot` | `src/core/telemetry_bus.rs`, `src/api/mod.rs` |
| `S0Snapshot` publicado | 0 produtores | governador + daemon publicam 80 B por ciclo (`cert_digest` = identidade do quadro; `self_field_err` honesto: taxa CBF / `nmse`) | `src/platform/state_bridge.rs::S0Bridge` |
| T-GRAPH | sem arestas temporais | monotonia + ciclo causal + escopo isolado (6 testes de unidade + gate) | `src/agent/graph.rs` |
| `clippy --all-targets` | 12 avisos | **0 avisos, exit 0** (inclui conserto de `tests/f1_contract.rs`, quebrado desde `aa44d4f`) | `cargo clippy --all-targets -- -D warnings` |
| `fmt --all` | 7 diffs reportados | **0 diffs, exit 0** | `cargo fmt --all --check` |
| Testes `--lib` (release) | 259 | **294 verdes** | `cargo test --release --lib` |
| Gates de integração | 7 | **8** (+ `onda3_backbone_gate`); 24/24 verdes em release | `target/onda3_backbone_gate.json` |
| `G-CLAIM` | ok | `ok: true`, `fatal: []`, `findings: []` | `tools/claims_gate.py` |
| `aether-decision --lib` | — | 40/40 (inclui `s0_consumer`) | `cargo test -p aether_decision --lib` |

## 3. Limites honestos (residuais)

- A espinha (`CognitiveBackbone`) é acionada no gate e disponível para o dreno
  `T2`; a promoção a 128 **exige** segunda cadeia real, então em produção com
  uma só sonda a crença permanece ≤ 120 — por desenho.
- O governador não roda o `SelfField` de 16 canais: `self_field_err` do frame
  `AES0` é a taxa de violação CBF (medida, documentada no código).
- `neural-sgdb` single-writer: o fato da onda ficou pendente enquanto o banco
  estava travado por outra sessão (outbox não spoola lock de DB).
