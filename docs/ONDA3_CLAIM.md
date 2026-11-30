# CLAIM — Onda 3: tomadas, fiação back↔front sem lock e profundidade lógica

Publicado antes de qualquer edição (diretriz de execução Onda 3). Este documento é
prosa **verificável**: cada constante citada tem âncora em `src/` e o
`tools/claims_gate.py` (`G-CLAIM`) audita a escada e os números.

## Escopo comprometido (sem bump de versão, sem commit automático)

1. **Onda 3A — ponte atômica back↔front:**
   - `src/core/telemetry_bus.rs` novo: snapshot atômico, `#![deny(unsafe_code)]`,
     publicado por `try_publish` (produtores `T1`/`T2` **nunca bloqueiam** —
     perda de telemetria é preferível a atrasar o ciclo, mesma disciplina do
     `SpscKnowledgeBridge`). O leitor alimenta `/props` e a rota nova
     `/v1/aether/s0-snapshot` em `src/api/mod.rs`, **sem adquirir Mutex no
     caminho cognitivo** (`AetherAgent` segue em shard próprio).
   - Conteúdo do snapshot: `SupervisionSnapshot` (schema `aether.supervision/1`),
     `S0Snapshot` (80 B, `AES0`) e o vetor de `DecTomadaStatus` das tomadas.
   - `src/bin/aether_governor.rs` e `src/bin/aether_daemon.rs` passam a publicar
     o `S0Snapshot` atualizado junto ao frame de 32 B (`aether_state.bin`) e ao
     quadro UDP de 40 B, com escrita por rename atômico.

2. **Onda 3B — profundidade lógica e T-GRAPH:**
   - `E2c-2`: o *presolve* lógico (`src/core/presolve.rs`) estende a fixação por
     persistência forte: variáveis com viés linear nulo presas em implicações
     quadráticas passam pelo min-cut da rede de implicação (Dinic já existente,
     `ROOF_MAX_N = 64`, zero alocação no `T0`), mantendo `violations == 0` no
     `Certificate`.
   - `T-GRAPH` (`src/agent/graph.rs`): arestas temporais `(src, dst, rel, tick,
     wall_ms)` com `tick` monotônico, detecção de ciclo causal contraditório
     emitindo claim de relação `contradicts` (**sem LWW** — `coherence.rs`
     decide), isolamento por escopo e status exposto em `DecTomadaStatus`.

3. **Onda 3C — consumidor do contrato `S0Snapshot v1`:**
   - O crate `aether-decision` ganha leitor/validador dos 80 B canônicos:
     `CRC-32` IEEE + digest SHA-256 + `reconcile()` sem LWW, traduzindo
     `(flow_regime, contradictions, self_field_err, auth_tiers)` em decisão
     tipada `Allow | Throttle | Quarantine | RequireHitl`.

## Escada de autoridade (fonte: `src/agent/tool.rs` / `src/agent/bus.rs`)

- Sonda G-ABD: teto `ABD_PROBE_AUTH_CAP = 120` (`src/agent/abd.rs`).
- Lei aceita (G-LAW): teto `LAW_AUTH_CAP = 120`, escalada HITL em `200`
  (`src/core/law_acceptance.rs`); recusa de lei existente `>= 200` sobe para
  humano.
- Transplante G-ISO: piso/cap `96/120` (`src/core/iso_transfer.rs`).
- Promoção para `AUTHORITY_CORROBORATED = 128`: **exclusivamente** via
  `provenance::corroborate` com `MIN_INDEPENDENT_CHAINS = 2` cadeias disjuntas
  (`src/agent/provenance.rs`).
- Verificação `200` e sanção humana `255` (`AUTHORITY_VERIFIED`,
  `AUTHORITY_HITL`) permanecem fora do alcance automático.
- Invalidação axiomática: `RetractionLedger::retract` **local ao escopo**
  (`src/agent/retraction.rs`), nunca atravessando escopo.

## Critério de aceitação

- `python tools/claims_gate.py` → `exit 0`, `fatal: []`, `findings: []`.
- `cargo fmt --all --check` → exit 0 (baseline: já limpo).
- `cargo clippy --all-targets -- -D warnings` → exit 0 (baseline: 11 avisos na
  lib + ~20 em tests/examples/benches — todos corrigidos sem mudar semântica
  numérica).
- Gate novo `tests/onda3_backbone_gate.rs` fecha a espinha cognitiva
  `G-ABD → G-LAW → G-ISO → G-MORPH → T-MOE → ATMS-lite` ponta a ponta.
- `cargo test --release --lib` verde; gates de integração existentes
  (`g_iso_morph_gate`, `federation_partition_gate`, `atms_lite_gate`,
  `agent_abd_gate`, `g_law_acceptance_gate`, `s0_snapshot_gate`,
  `alloc_invariants`) permanecem verdes.

Não-goal: nenhum bump de versão, nenhum commit automático, nenhum toque nos
arquivos `data/*.meta.json` pré-existentes em modificação local.
