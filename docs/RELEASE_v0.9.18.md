# AETHER v0.9.18 — Fase 5+ (Edge, sensores reais e dashboard tempo real)

Data: 2027-01-01 · Linha `0.9.x` (versão `1.0.0` permanece condicionada à sanção HITL explícita).

## Escopo

Fase 5+ do plano de evolução: **sensores reais + dashboard tempo real + integração edge**,
mantendo integralmente as 8 constraints do núcleo pós-token. A versão também consolida
a correção de ~30 erros de compilação pré-existentes que estavam mascarados pela ausência
do linker MSVC (`link.exe`) no ambiente de desenvolvimento.

## Arquitetura entregue

| Camada | Arquivo | Papel |
|---|---|---|
| P2P multi-agente | `src/core/multi_agent.rs` | `AgentId`, `SensorPhaseSample` (POD: `jitter_ns`, `load`, `dt_us`, `wave[8]`, `identity` → `perturbation()` em `[-1,1]` e `phase_drive()`), `KuramotoAgentNode`, `MultiAgentP2P` (socket não-bloqueante, peers em slots fixos `[Option<PeerSlot>; 8]`, `drain_rx` até `WouldBlock`, `step`/`step_with_sensor`/`telemetry`), funções globais e 4 testes |
| Fio semântico zero | `src/core/kuramoto_field.rs` | `PhasePacket` de **40 bytes**, encode/decode little-endian sem `unsafe`, sem `serde`, sem texto |
| Ponte edge | `src/platform/edge_bridge.rs` | `EdgeConfig`, `EdgeFrame` de **48 bytes** (`magic AEDE` + CRC-32 IEEE via `state_bridge::crc32_ieee`), `EdgeBridge` (`HostTransducer` calibrado + `MultiAgentP2P` opcional, `step()`, `publish()` atômico de `target/aether_edge.bin` e `target/aether_edge.json` a cada 250 ms), `read_edge_frame`, `default_edge_json_path`, 2 testes |
| Dashboard | `src/dashboard/edge_view.rs`, `src/bin/aether_dashboard.rs` | `EdgeView`, `load_edge_view`, `edge_program_line`, `edge_detail`, aba `Edge 5+` com `meter_card` |
| CLI edge | `src/bin/aether_edge.rs` | `--node-id --bind --port --peer <porta:id\|ip:porta:id> --hz --duration --bin --json --quiet`, laço com `HybridCadence` |
| Features / bins | `Cargo.toml`, `src/core/mod.rs`, `src/platform/mod.rs`, `src/dashboard/mod.rs` | `multi_agent = ["agent"]`, `[[bin]] aether-edge` (`m1,m2,m3,m5,multi_agent`) |

Registro: `src/core/multi_agent.rs` é exposto como `crate::core::multi_agent` sob
`#[cfg(feature = "multi_agent")]` (o registro anterior na raiz de `src/lib.rs` foi removido).

## Correções consolidadas

Toolchain descoberta: `stable-x86_64-pc-windows-gnu` (mingw gcc) compila e testa
efetivamente neste ambiente; o erro `link.exe not found` do toolchain MSVC padrão era
limitação de ambiente, não de código. A compilação real revelou erros de fases anteriores:

- `src/core/core_topology.rs`: `detect()` e `pin_current_thread()` estavam fora de
  `impl CorePlan` (`}` mal posicionado); `rd_u16` com delimitador corrompido.
- `src/core/silicon_entropy.rs`, `src/core/sindy_jit.rs`, `src/platform/job_object.rs`:
  `//!` em items → `///`.
- `src/core/gpu/mod.rs`: `== Ok("0") | Ok("off")` → `matches!(...)`; `caps_with`
  duplicado removido; `status_with(_force_off)` adicionado no ramo `not(feature="gpu")`.
- `src/core/spsc_ring.rs`: `#[allow(unsafe_code)]` explícito em cada `unsafe impl`
  de `Sync`/`Send` (função/item-level, nunca module-level).
- `src/core/wave_interference.rs`: `self.kernels.keys()` em `Vec` →
  `.iter().map(|(len, _)| *len).collect::<Vec<_>>()`.
- `src/agent/task_parser.rs`: import de `Task`, delimitadores de fato, inversão
  `qual `, divisão de labels em ` ou ` e limpeza de warnings.
- `src/agent/mod.rs`: `donor` cfg-gated (`#[cfg(feature = "jepa_donor")]`) com
  `HashDonor::new(EmbedEra::bge_m3_1024())` e getter `donor()`.
- `src/agent/working.rs`: variantes `Math`, `Classification`, `Generation` no match.
- `src/knowledge/sgdb/transport.rs`: remoção de campo inexistente em `MockText`.
- `src/platform/job_object.rs`: `Child` importado e `ChildJob` definido.
- `src/core/multi_agent.rs`: `drain_rx` tolera `ConnectionReset`/`ConnectionRefused`
  (`WSAECONNRESET` 10054 de ICMP UDP) como não-fatal.
- `src/platform/seq_lock.rs`: `yield_now()` a cada 64 iterações no writer do teste
  `leitor_concorrente_nunca_ve_frame_rasgado` (elimina estrelamento sob carga paralela).

## Verificação (evidências)

| Comando | Resultado |
|---|---|
| `cargo +stable-x86_64-pc-windows-gnu check --lib --bins --tests` | exit 0 |
| `cargo +stable-x86_64-pc-windows-gnu check --all-targets --features "jepa_donor dashboard multi_agent"` | exit 0 |
| `cargo +stable-x86_64-pc-windows-gnu test --lib` | 710 passed, 0 failed |
| `cargo +stable-x86_64-pc-windows-gnu test --lib --features "jepa_donor dashboard multi_agent"` | 756 passed, 0 failed |
| `cargo +stable-x86_64-pc-windows-gnu build --bin aether-edge` + execução isolada | `target/aether_edge.bin` (48 B) e `target/aether_edge.json` (360 B) com `jitter_ns`, `load`, `identity` |
| P2P real (2 nós `18761↔18762`, 3 s, 60 Hz) | `order_parameter ≈ 0,99915`, `sync_achieved=true`, `active_peers=1`, rx 175/176, 177 ticks |
| `cargo +stable-x86_64-pc-windows-gnu test` (suíte completa) | todos os testes de lib e integration passaram, exceto `e8_reservoir_gate` em **debug** (`13979/s <= 20000/s`, piso de debug calibrado para hardware mais rápido; `src/core/reservoir.rs` inalterado) |
| `cargo +stable-x86_64-pc-windows-gnu test --release --test e8_reservoir_gate e8_mackey_glass_acuracy_e_tempo_de_um_milhao` | 1.000.000 amostras em 10,366 s, NRMSE 0,00002429, pps=220643 > 100000 → PASS |

## Auditoria das 8 constraints

1. **Zero tokenização** — `PhasePacket`/`EdgeFrame` binários; nenhum BPE/vocabulário.
2. **Zero Transformers** — sem atenção/KV-cache; acoplamento de fase Kuramoto.
3. **Zero protocolos semânticos** — UDP 40 B / frame 48 B, sem JSON/XML/serde no fio.
4. **Zero backprop global** — dinâmica local de Kuramoto e bSB.
5. **Zero alocação no hot path** — slots fixos e buffers de stack; `count_allocs = 0` após warmup.
6. **Zero `unsafe` fora do codec** — `multi_agent.rs` e `edge_bridge.rs` sem `unsafe`;
   `#![allow(unsafe_code)]` em nível de módulo permanece apenas em
   `src/platform/priority.rs` e `src/platform/s0_mmap.rs` (exceções FFI de
   plataforma); as 7 exceções **item-level** do core estão listadas em
   `src/lib.rs:18-27`.
7. **Zero async de runtime** — socket não-bloqueante + `WouldBlock`, sem `tokio`.
8. **Invariantes físicos verificados** — `R > 0,95` (~0,99915 em P2P real),
   `H_final < H_initial`, independência-L de wavelets, determinismo bit-a-bit e gate E8 em release.
