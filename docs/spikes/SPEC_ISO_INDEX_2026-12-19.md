# Índice das specs de isolamento dos spikes — 2026-12-19

- **Dono:** SubQ-Savant-1.4-free (opencode) · **OC-5** `ses_d70ef1b8cffetE59oaUzxZcQzm` · **W-73**
- **CLAIM nsgdb:** `md/L3/mcp/1797709807641398` (authority 120, entity `aether/coord`)
- **Função:** ligar `W-49`/`W-55`/`W-62`/`W-68` às specs de isolamento de código das corridas.
  **Sem implementar nada.** `UNKNOWN ≠ GO`.

## Tabela

| W | Spike | Spec de isolamento | Exemplo decidido | Feature | Cargo |
|---|---|---|---|---|---|
| W-49 | SPIKE-01 · multi-hop Free Join vs Tensor Logic | `docs/spikes/SPEC_W49_SPIKE01_ISO_2026-12-19.md` | `examples/multihop_join_probe.rs` | nenhuma | OC-1 serial |
| W-55 | SPIKE-02 · E2 3-SAT alta ordem | `docs/spikes/SPEC_W55_SPIKE02_ISO_2026-12-19.md` | `examples/ho_ising_3sat_probe.rs` | `agent` | OC-1 serial |
| W-62 | SPIKE-03 · M5 resonator multi-fator | `docs/spikes/SPEC_W62_SPIKE03_ISO_2026-12-19.md` | `examples/m5_resonator_probe.rs` | nenhuma (`m5` é default, `Cargo.toml:60`) | OC-1 serial |
| W-68 | SPIKE-04 · T2→T0 assíncrono | `docs/spikes/SPEC_W68_SPIKE04_ISO_2026-12-19.md` | `examples/t2_t0_async_probe.rs` | nenhuma (`AETHER_T2ASYNC=1` lido pelo exemplo) | OC-1 serial |

## Notas

- Pré-registros correspondentes: `docs/spikes/PREREG_INDEX_2026-12-19.md`.
- Estado 16:47 (read-only): os **4 exemplos ainda estão ausentes** do main
  (`Test-Path` = False em todos).
- Errata do Cursor sobre o W-55: os CNF reais ficam em `data/external/satlib/uf20-0{1..9}.cnf`
  (`docs/FILA_OC_2026-12-19_1642.md`). A spec entregue não é reescrita (regra de colisão);
  vale a errata.
- Corridas dos spikes: **não autorizadas** neste ciclo. Cargo só pela fila serial (OC-1).

Sem commit, sem push, sem `.env`, sem `authority 255`.
