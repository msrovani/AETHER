# Plano geral do fork aether-lab

> Autoridade ≤ 120. Não promove gates de produto. Não toca T0 / CapGate.
> ADR: [`ADR_AETHER_LAB_FORK_2026-12-24.md`](ADR_AETHER_LAB_FORK_2026-12-24.md).
> Recibo: [`HITL_LAB_FORK_SANCAO_2026-12-24.md`](HITL_LAB_FORK_SANCAO_2026-12-24.md).

## Premissa (já sancionada)

- Engine 0.9.x = certificador pós-token; `ADR_POST_TOKEN` porta 1 **intacta**.
- Lab = aprendizado livre com **zero Effect** (só `propose` / simulação / leitura).
- Stack: **pytorch-sidecar** (treino) + **wgpu** (simulação); Candle diferido.
- Evidência: smoke `data/lab_smoke_2026-12-24.json`, keys
  `md/L3/mcp/1798148544546102` e `md/L3/mcp/1798148869776103`.
- N6-lab no engine permanece **congelado** por cobertura (`freeze_n6_lab`); o lab
  é a válvula, não substituto silencioso do GO_E1 de produto.

```mermaid
flowchart LR
  subgraph engine [aether_engine]
    T0[T0 CapGate S0 verdict]
    T2[T2 cite abstain]
  end
  subgraph lab [aether_lab]
    Side[pytorch_sidecar AdamW]
    Wgpu[wgpu kernels]
    Sand[sandbox wasmi]
  end
  Side -->|"Propose auth le 120 JSON"| T2
  Wgpu -->|"metricas LAB_*"| T2
  Sand -->|"skills testadas Propose"| T2
  T0 -->|"leitura certificados"| lab
  T2 -->|"nunca Effect"| Deny[effect_allowed false]
```

## Invariantes (não negociáveis sem novo HITL)

- Proibido AdamW/CUDA/`wasmi` em `src/core/`.
- Lab nunca emite `effect_allowed: true`, `Act`, `authority > 120`.
- Artefatos `LAB_*` / `SONDA_*` ≠ gates G1–G7; `UNKNOWN ≠ GO`.
- Engine: anti-LWW, fail-closed, contratos S0/bridge/verdict intactos.
- Fatos lab → `nsgdb` entidade `aether/lab/...`, auth 120.
- Sem commit/push/`.env`/`255` até pedido explícito.

## Fases

### L0 — Fundação (FEITO)

- ADR + sanção HITL pacote A + stack congelada.
- Esqueleto `lab/` + `lab/sidecar/train_server.py`.
- Smoke AdamW Propose-only (`data/lab_smoke_2026-12-24.json`).

### L1 — Contrato e higiene do lab

- Schema JSON do envelope Propose.
- Cinto: `effect` / `auth>120` falha fechado.
- Manifesto de doadores; pré-registro Anexo D para sondas `LAB_*`.
- Entrega: `lab/contracts/propose_envelope.md` + `data/lab_cinto_*.json`.

### L2 — DenseAM / M5-lab

- AM densa ≥1024 padrões fora do T0.
- Pré-reg + artefato `data/lab_dense_am_*.json`.
- Entrega: `lab/sidecar/dense_am.py`.

### L3 — Simulação estocástica

- block-Gibbs / Langevin em `lab/sim/` (fora do `step_into`).
- Artefato `data/lab_gibbs_*.json`.

### L4 — Sandbox auto-reescrita

- `wasmi`/VM **só** no lab; currículo teste → Propose.
- Entrega: `lab/sandbox/` + `data/lab_sandbox_*.json`.

### L5 — Ponte lab → engine

- Ingesta Propose ≤120; Red Team anti-escalada 255 / Effect.
- Sem member Cargo até HITL de crate.

### L6 — Hub

- Painel Lab no dashboard após L1–L5; só smoke/Propose, nunca Effect.

## Relação com o enxame

| Frente engine | Relação com lab |
|---|---|
| N6-lab congelado / E1 produto | Lab **não** descongela N6 |
| GI-02 EmbedPort / P6 | Lab não reabre F4 |
| GI-03 órgãos 0 µs | Lab não religa T0 |
| Fila cargo `opencode` | Lab Python não disputa `target/` |

## Fora de escopo

- Revogar pós-token / relaxar T0.
- Candle no grafo do engine.
- Bump `1.0.0`, commit/push, `.env`, `authority 255`.
- GO de produto a partir de smoke lab.
