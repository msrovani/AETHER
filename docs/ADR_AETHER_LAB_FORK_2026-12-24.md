# ADR — Fork de identidade: `aether-engine` (certificador) + `aether-lab` (aprendizado)

> **Status:** sanção verbal HITL do dono **2026-12-24 18:42 UTC-3** — pacote **A**.
> Autoridade deste texto ≤ 120 até elevação formal `255` via canal HITL do servidor
> (se o dono quiser). Não bump `1.0.0`. Sem commit automático.
>
> Relacionados: [`ADR_POST_TOKEN.md`](ADR_POST_TOKEN.md),
> [`HITL_TRAVAS_CORE_E1_2026-12-24.md`](HITL_TRAVAS_CORE_E1_2026-12-24.md),
> [`CONSOLIDACAO_GI_2026-12-24.md`](CONSOLIDACAO_GI_2026-12-24.md).

## Contexto

O dono propôs “tirar as algemas” (backprop/AdamW/GPU, RAM/VRAM livre, FFI/BLAS,
AST/JSON/Protobuf, amostragem estocástica, auto-reescrita em sandbox, e
**zero poder executivo**). Isso é coerente como **produto de laboratório**,
não como emenda silenciosa do núcleo pós-token.

Evidência de que o gargalo GI/E1 atual **não** está no T0:
`docs/HITL_TRAVAS_CORE_E1_2026-12-24.md` / key `md/L3/mcp/1798119122841077`.
H1 já permitiu aprendizado local sem backward global
(`md/L3/mcp/1797903452044004`) — AdamW+PyTorch no núcleo seria outro salto.

## Decisão (pacote A)

### Duas árvores, duas autoridades

| Árvore | Papel | Premissa | Poder externo |
|---|---|---|---|
| **`aether-engine` 0.9.x** | Certificador / citador / abstenedor pós-token | Porta 1 de `ADR_POST_TOKEN` **intacta** | CapGate + escada `96→255` (Act irreversível só `255`) |
| **`aether-lab` (novo)** | Aprendizado contínuo, hipóteses, auto-mod em sandbox | Gradientes locais/AdamW, GPU, FFI, crates allowlisted, JSON/AST livres | **Somente leitura / simulação / Propose** — **zero `Effect`**, zero `channel_send`, zero mutação de host |

`ADR_POST_TOKEN` **não é revogado**. A porta 1 continua a definir o núcleo.
O lab **não herda** identidade pós-token; fatos do lab entram no engine
como quarentena `≤ 120` (ou `128` só com ≥2 cadeias disjuntas ATMS-lite).

### Matriz — o que permanece sagrado no T0 / engine

| Item | `aether-engine` | `aether-lab` |
|---|---|---|
| Zero tokenizer / backprop global / attention discreta no hot-path | **Sagrado** | N/A (lab pode treinar) |
| `#![deny(unsafe_code)]` no nosso código do core | **Sagrado** | FFI/`unsafe` só em crates de borda auditadas + feature-flag |
| `0 B` alloc / `N=64` / L2 ≤ 1,25 MB em `step_into` | **Sagrado** | RAM/VRAM/HugePages livres |
| Contratos `S0` 80 B / `state_bridge` 32 B / `verdict/1` | **Sagrado** | Não redefine; consome via API/leitura |
| Anti-LWW / fail-closed / `DegradationLatch` | **Sagrado** | Lab não escreve ledgers de produção |
| Pisos G1–G7 Opção B | **Sagrado** (produto) | Sondas de lab ≠ gates de produto |
| Escada `96/120/128/200/255` + CapGate | **Sagrado** | **Sem Act** — teto operacional = Propose/sim |
| `Cargo.lock` / crates novas no grafo default do engine | Congelado | Allowlist **própria** do lab (HITL por crate) |
| `wasmi` / build-vm / auto-reescrita | Proibido no core/API | Permitido **só** em sandbox do lab, guiado por testes |
| INV-T5 bit-a-bit onde CapGate depende | **Sagrado** | Estocástico/GPU ok; replay do engine permanece determinístico |
| Protocolos semânticos no T0 | Proibidos | JSON/Protobuf/AST/código entre órgãos do lab |

### Fronteira de integração (obrigatória)

1. Lab → engine: só artefatos tipados com `authority ≤ 120` (Propose), nunca
   `Effect::Irreversible`, nunca bypass de CapGate.
2. Engine → lab: leituras e certificados; o lab **não** manda no laço T0.
3. Nomeação: resultados de lab rotulados `LAB_*` / `SONDA_*`; **nunca**
   `GO` de produto sem Red Team + HITL.
4. Worktree ou crate isolada; **proibido** poluir `src/core/` com AdamW/CUDA.
5. Um writer `nsgdb` por DB; fatos de lab com entidade `aether/lab/...`.

## Consequências

- O enxame pode sofrer (e deve) no lab sem ameaçar a ponte Nix/LAN/verdict.
- Progresso GI mensurável no lab **não** promove sozinho G1–G7 nem `1.0.0`.
- Pedidos futuros de “relaxar o T0” para E1 continuam **anti-lista** no engine
  (ver HITL travas); o lab é a válvula de escape autorizada.
- Elevação deste ADR a `authority 255` = passo opcional do dono via
  `x-aether-hitl` no servidor — até lá, binding operacional ≤ 120 + sanção
  verbal registrada.

## Stack congelada (HITL 2026-12-24 18:47 UTC-3 — “ok, tudo aprovado”)

| Papel | Escolha | Nota |
|---|---|---|
| Cérebro do lab (treino) | **`pytorch-sidecar`** | AdamW / priors; JSONL stdin/stdout; `authority ≤ 120`; **zero Effect** |
| Músculo de simulação | **`wgpu`** (já opcional no engine, feature `gpu`) | Kernels fase/Gibbs; não é stack de treino neural |
| Candle in-process | **Diferido** | Só se o sidecar virar gargalo operacional + HITL de crate |

Diretório canônico do esqueleto: `lab/` (fora do workspace Cargo do engine;
**não** entra em `Cargo.toml` members neste ADR). Sidecar:
`lab/sidecar/train_server.py`.

## Não-decisões (ainda)

- Promover `lab/` a crate workspace member.
- Allowlist de crates Rust extras no lab.
- Aba Lab no `aether-dashboard`.
- Commit/push deste ADR / esqueleto.
- Elevação formal a `authority 255` via token do servidor.

## Próximo passo único

Plano L0–L6 entregue (`docs/PLANO_AETHER_LAB_FORK_2026-12-24.md`).
Aprofundar L2 DenseAM (mecanismo; atual = NOGO honesto) **ou** commit do
esqueleto lab quando o dono pedir.
