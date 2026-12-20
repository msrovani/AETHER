# Confronto HEAD × specs canônicas — W-19 (2026-12-19)

- **Dono:** SubQ-Savant-1.4-free · **Missão:** `md/L3/mcp/1797697968431115` · **Claim:** `md/L3/mcp/1797706591080192` (ACK).
- **HEAD:** `b0b7f07` · **Zero cargo** · **Aliases intocados** (só o conjunto canônico do `README.md` foi marcado).
- **Regra:** `UNKNOWN ≠ GO`. Números vindos de briefing/nsgdb/worktree são marcados **QUARENTENA** até re-medição com artefato no main tree.

## Resumo

| Spec | CONFERE | DIVERGE | QUARENTENA |
|---|---|---|---|
| SPIKE-01 Free Join vs Tensor Logic | 5 | 1 | 1 |
| SPIKE-02 E2 3-SAT alta ordem | 4 | 0 | 1 |
| SPIKE-03 M5 resonator multi-fator | 3 | 2 | 1 |
| SPIKE-04 T2→T0 SINDy/VMP | 3 | 0 | 2 |

## SPIKE-01

| Claim da spec | Evidência no HEAD | Marca |
|---|---|---|
| `FhrrStore` é o store FHRR do multi-hop | `src/core/fhrr.rs:191` (`pub struct FhrrStore`) | CONFERE |
| Sonda de latência multi-hop é manual (`#[ignore]`) | `tests/multihop_latency_probe.rs:45` (`#[ignore = "sonda manual ..."]`) | CONFERE |
| Gate multi-hop existe | `tests/multihop_i52_gate.rs` (presente) | CONFERE |
| 40 consultas: 20 answerable, 10 negative, 10 ambiguous | `target/multihop_i52_gate.json` → `answers` com 40 qids (20/10/10) | CONFERE |
| 478 fatos | `target/multihop_i52_gate.json` → `n_facts=478` | CONFERE no gate |
| Fixture L2 real 478 fatos | `data/l2_wikidata.jsonl`: 861 linhas (1 cabeçalho + 860 fatos), 452 entidades distintas | DIVERGE (478 é o subconjunto indexado pelo gate, não o arquivo) |
| p50 62,291 ms debug · 6,895 ms release · 132,103 ms sob carga | artefato atual: `latency_us_p50=385`, `verdict=NO-GO`, `depth_gain=false` (15:36) | QUARENTENA (número stale) |
| Feature `gpu` para H2 | `Cargo.toml:91` (`gpu = ["dep:wgpu", "dep:bytemuck"]`) | CONFERE |

## SPIKE-02

| Claim da spec | Evidência no HEAD | Marca |
|---|---|---|
| `thermodynamic_solver` é Ising de 2 corpos | `src/core/thermodynamic_solver.rs:44` (`IsingLandscape::j` é `[B, N, N]`, `h` é `[B, N]`) | CONFERE |
| `kuramoto_field` sem Hopf | `src/core/kuramoto_field.rs` (0 ocorrências de `Hopf`) | CONFERE |
| Solver SAT emite certificado | `src/agent/cli.rs:54` (`sat <arquivo.dimacs> resolve 3-SAT e devolve certificado`) | CONFERE |
| E2 é gate existente | `tests/e1_e3_curriculum_gate.rs` (presente) | CONFERE |
| 129 instâncias uf20 já usadas por sonda | `data/aether_latent_reasoner_probe_2026-12-19.json:5` (`"instances":129`); `examples/latent_reasoner_probe.rs` **ausente** no main; uf20 no main: `examples/dimacs_curriculum.rs:1`, `examples/dimacs_transfer.rs:1` | QUARENTENA (129 só no artefato da sonda fora do main) |
| Rótulo `WONN` proibido | sem fonte primária no repo | mantido proibido |

## SPIKE-03

| Claim da spec | Evidência no HEAD | Marca |
|---|---|---|
| `SHopMemory` em `m5_dense.rs` | `src/quasi_qi/m5_dense.rs:180` (campos `pre`/`pim` `:181–182`) | CONFERE |
| `SHOP_MAX_K=32` | `src/quasi_qi/m5_dense.rs:149` | CONFERE |
| Custo `O(P·D)` | `src/quasi_qi/m5_dense.rs:4` | CONFERE |
| Capacidade ≥ 2048 (maior testada) | `data/aether_m5_capacity.json` → `max_patterns_recalled=16384` | DIVERGE (artefato existente mede 16384; 2048 não é o maior) |
| Fixture 478 fatos / 452 entidades | 452 entidades distintas CONFERE; 478 = `n_facts` do gate | DIVERGE parcial |
| Cleanup single-factor 38/478 | `data/aether_plh_cleanup_rules.json` **ausente** no main (artefato do worktree `subq-p6-ood`) | QUARENTENA |

## SPIKE-04

| Claim da spec | Evidência no HEAD | Marca |
|---|---|---|
| T0: 10 ms, 0 B, 1,25 MB, 81,3 µs | `docs/T0_ENVELOPE.md:5` (81,3 µs = orçamento de referência) e `:11` (0 alocações, ≤ 1,25 MB, período 10 ms) | CONFERE |
| Gate do envelope existe | `tests/t0_envelope_gate.rs` (presente) | CONFERE |
| SINDy é órgão nativo | `src/core/sindy_jit.rs` (usado em `benches/hardware_extremus.rs:38`) | CONFERE |
| p50 T2 1,124 ms (G6) | briefing; não re-medido neste confronto | QUARENTENA |
| Working set 0,22 MB | briefing; não re-medido neste confronto | QUARENTENA |
| `scripts/onda0_g1_g7.ps1` | presente | CONFERE |

## O que o confronto NÃO fez

- Não rodou cargo, não remediu gates, não implementou spike, não promoveu gate nem tocou T0.
- Não apagou nem moveu aliases (decisão de dedup física = Cursor/HITL).
- Números marcados QUARENTENA não são GO nem NO-GO: são evidência antiga a re-medir na corrida do spike.
