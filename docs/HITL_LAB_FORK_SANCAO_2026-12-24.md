# Sanção HITL — pacote A (fork `aether-lab`) — 2026-12-24

> Gestor (chat): `a` (= pacote A). Timestamp host: **2026-12-24 18:42 UTC-3**.  
> Registro ≤ 120. **Não** grava `authority 255` sem token do servidor.  
> ADR: [`ADR_AETHER_LAB_FORK_2026-12-24.md`](ADR_AETHER_LAB_FORK_2026-12-24.md).

## O que foi sancionado

- Congelar `aether-engine` 0.9.x como certificador pós-token (T0 / CapGate / G1–G7 intactos).
- Abrir árvore/lab `aether-lab` com liberdade de aprendizado (GPU, gradientes, FFI, sandbox) e **zero Effect**.
- `ADR_POST_TOKEN` porta 1 **não** revogada; lab não herda identidade do núcleo.

## Adendo stack (mesmo dia)

Gestor: `ok, tudo aprovado` após recomendação Master → **`pytorch-sidecar`**
congelado; `wgpu` = simulação; Candle diferido.
Esqueleto: `lab/` + `lab/sidecar/train_server.py`.

## O que NÃO foi sancionado

- Relaxar T0 / `unsafe` / backprop no engine.
- Crate workspace / Candle no grafo do engine.
- Commit, push, `.env`, bump `1.0.0`, `authority 255`.

## Próximo passo

Smoke Propose-only do sidecar + artefato `data/lab_smoke_*` (sem T0).
