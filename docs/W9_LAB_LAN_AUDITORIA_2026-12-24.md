# W9 — Lab / noise / LAN (2026-12-24)

Não é gate. `UNKNOWN ≠ GO`. Sem alterar contratos congelados.

## W9.2 `core::noise`

| Local | Uso |
|---|---|
| `src/core/noise.rs` | definição + testes unitários do módulo |
| `src/core/mod.rs` | `pub mod noise` |
| `tests/` | **0** callers |
| `examples/` | **0** callers |
| produção (agent/api/bin) | **0** callers |

**Decisão:** `ISOLAR`. Módulo compilado, só testes internos. Não entra no T0.

## W9.8 LAN reauditoria

| Item | Estado no HEAD |
|---|---|
| Multicast | `239.255.42.99:7777` em `src/platform/lan.rs` |
| Frame Kuramoto | 40 B (`kuramoto_field`) — contrato distinto do swarm 72 B |
| `swarm_speciation::FRAME_BYTES` | 72 B — contrato de especiação |
| `SO_REUSEADDR` | usado para multi-instância local; master pede sem reuse |
| Porta distinta por instância | `node_config_at` permite porta alternativa |

**Decisão:** `HITL` (W10.3) para remover `SO_REUSEADDR` ou unificar frames. Neste ciclo: documentado, **não alterado**.

## W9.5–W9.7

- SAT/QUBO: agente recusa `n>64`; rotas distintas verdict/decision mantidas.
- RNG: ChaCha8 nos gates; SiliconEntropy opt-in `hw-entropy`.
- GPU: feature `gpu` + fallback CPU; fora de `step_into`; sem `target-cpu=native`.

Sem commit, sem push, sem `.env`, sem `authority 255`.
