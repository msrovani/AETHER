# AETHER — motor cognitivo pós-token em Rust

Versão crate: ver `Cargo.toml` e `CHANGELOG.md` (freeze `v0.1.0` = tag
`v0.1.0` · MSG 0666 / `c8621d2` — planos: `docs/V01_DELIVERY_PLAN.md` ·
`docs/CYCLE_CLOSE_V01_FREEZE.md`).
Suite cognitiva: `docs/COGNITIVE_AUDIT_RUN_2026-11-17.md` (ACQ 100 · 12/12).
Memória HV em escala: B1 10k e B2 100k verdes em `tests/b1_10k_gate.rs` /
`tests/b2_100k_gate.rs` (números em `docs/AETHER_AGENT_ROADMAP.md`).

Protótipo experimental de computação baseada em física contínua: **zero tokens,
zero transformers, zero protocolos semânticos de rede, zero backpropagation**.

**Frase de fronteira:** AETHER é computação pós-token em sinal contínuo — o núcleo
não tokeniza. LLM de borda é adaptador de linguagem opcional (`<= 120`, nunca
`255`); identidade e primeiro domínio seguem aguardando HITL
(`docs/ADR_POST_TOKEN.md`, rascunho não assinado).

## Primeiros 5 minutos (Windows)

```powershell
cd C:\Users\msrov\Documents\AETHER
.\scripts\run-demo.ps1                  # organism ~15 s (ANSI)
# opcional Ratatui:
# .\scripts\cargo.ps1 run --release --bin aether-organism --features tui -- --duration 15s --tui
.\scripts\cargo.ps1 run --release --bin aether-dashboard --features dashboard
```

Guia do hub: [docs/USER_GUIDE.md](docs/USER_GUIDE.md) · doação/ETL: [docs/DOACAO_PLAYBOOK.md](docs/DOACAO_PLAYBOOK.md).

## Produto C — escudo de host

```powershell
.\scripts\cargo.ps1 run --release --bin aether-daemon -- --duration 15s --human
.\scripts\produto-c-smoke.ps1 -Package   # zip em target\aether-daemon-win.zip
```

Guia: [docs/PRODUTO_C.md](docs/PRODUTO_C.md).

## 5 minutos IA (agente pós-token)

```powershell
# Gates de freeze (lab)
.\scripts\v01_freeze_gates.ps1

# Smoke F7 (sobe API, fato conhecido, OOD abstain)
.\scripts\v01_freeze_smoke.ps1

# CLI agente
.\scripts\cargo.ps1 run --release --bin aether-agent -- ask `
  --facts data/agent_facts.jsonl --subject AETHER --relation proibe --json
```

Contrato e checklist de tag: [docs/V01_DELIVERY_PLAN.md](docs/V01_DELIVERY_PLAN.md) ·
API: [docs/EXTERNAL_API.md](docs/EXTERNAL_API.md). O hub **observa** (ACQ); a IA
**responde** via `aether-api` / `aether-agent`.

* **ARCHITECTURE.md** — Fase 1 (Módulos 1–4): organismo reflexivo.
* **ARCHITECTURE_PHASE2.md** — Fase 2 (Módulos 5–8): memória, imaginação,
  morfogênese e encarnação em LAN.
* **docs/API_CONTRACT.md** — contrato normativo de API entre módulos.
* **docs/HW_TARGET.md** — hardware alvo (PC/note/servidor, CPU multithread + GPU AMD/Intel/NVIDIA).
* **docs/HARDENING_REPORT.md** - auditoria, correcoes e medicoes finais (2026-11-15).
* **docs/COGNITIVE_AUDIT_RUN_2026-11-17.md** — reexecução da auditoria cognitiva (12/12 `MEASURED`, ACQ 100, 318 testes).
* **docs/USER_DELIVERY_PLAN.md** — mapa do entregável ao usuário + plano de ondas (demo → Produto C → A/B).
* **docs/PRODUTO_C.md** — escudo de host: CALMO/ALERTA/SONHANDO, zip e smoke.
* **docs/V01_DELIVERY_PLAN.md** — freeze v0.1: IA usável (coerência act/cite/abstain + gates F1–F7).
* **docs/O_PROBLEMA_DOS_3_CORPOS_NAO.md** (+ `_VOL2`, `_VOL3`) — dossiê dos três "NÃO" (linguagem, lógica, self): tese, preço em hardware e gestão do conhecimento. Registro mestre no Vol. III §11.
* **docs/SGDB_INTEGRATION.md** — encaixe operacional do `neural-sgdb` (`T2`): MCP, outbox, leitura de fase e gates F4.
* **docs/EVIDENCE_TABLE.md** — claims G1–G7 + limitações (disciplina Evidence Table; probe ≠ gate).
* **docs/ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md** — adequação Symthaea→AETHER (F0–F2 lab; sem AGPL/Φ no núcleo).
* **docs/F2_ZKP_LAB_STUB_2026-12-30.md** — F2 commitment de transição (lab; ZK real = F2b HITL).
* **docs/AETHER_AGENT.md** — organismo agêntico: inferência, MoE, coerência e autoaprendizado (`aether-agent`).
* **docs/AETHER_AGENT_ROADMAP.md** - plano v0.1→v1.0: autonomia (autoescolha EFE/UCB), transplante em escala e híbrido LLM; tiers e gates.
* **docs/ADR_AGENT.md** — decisões (T2, sem gradiente, memória=prior, feedback verificado, linguagem na borda).
* **docs/LANGUAGE_PORT.md** — por que “LLM de borda” e alternativas (parser/gramática, LCM/conceito, reservoir/ESN, xLSTM/RWKV/Mamba/BLT, difusão, spiking, VSA/JEPA) com papers e gates.
* **docs/PESQUISA_NOTOKEN_2026-12.md** — pesquisa 2026 de IA não-token: aderência (A/B/C), convergência (energia, VSA, aprendizado local, substrato, verificação) e o que destranca sem hardware.
* **docs/PROGRAMA_NOTOKEN_UNIFICADO.md** — programa unificado não-token: um laço (codificar → assentar → situar → decidir → aprender → verificar), sondas S1–S6 testáveis no HW dev/test e ordem de execução.
* **docs/LESSONS_AETHER_AGENT.md** - lições do agente: o que quebrou, invariantes e receitas.
* **AGENTS.md** — ritual para agentes de IA usarem a memória (`context` antes, `put` depois) sem tratar memória como instrução.

## Pilares

| Módulo | Feature | Arquivo | Física |
|---|---|---|---|
| 1 | `m1` | `src/core/thermodynamic_solver.rs` | Ising contínuo por Bifurcação Simulada Balística (Euler simplético, paredes inelásticas, elitismo) |
| 2 | `m2` | `src/core/wave_interference.rs` | Operador Neural de Fourier (interferência espectral, invariante à resolução) |
| 3 | `m3` | `src/core/kuramoto_field.rs` | Sincronização de fase P2P por UDP binário de 40 bytes (zero texto) |
| 4 | `m4` | `src/simulation/` | Organismo integrado de loop fechado a 60 Hz |
| 5 | `m5` | `src/phase_memory.rs` | Memória associativa oscilatória com acoplamento complexo (atratores de fase) |
| 6 | `m6` | `src/thermodynamic_dreamer.rs` | GSB na borda do caos + Langevin (amostragem de Boltzmann, incerteza epistêmica) |
| 7 | `m7` | `src/morphogenesis.rs` | Plasticidade topológica por energia livre (crescimento hebbiano + poda metabólica) |
| 8 | `m8` | `src/bin/aether_daemon.rs`, `src/transducer_io.rs`, `src/transducer_host.rs` | Transdutor físico real + enxame UDP multicast `239.255.42.99:7777` |
| 5+ | `multi_agent` | `src/core/multi_agent.rs`, `src/platform/edge_bridge.rs` | P2P UDP entre agentes (`PhasePacket` 40 B), sensores reais e `EdgeFrame` 48 B (`AEDE` + CRC-32) |
| — | `sgdb` | `src/knowledge/sgdb/` | `T2` do `neural-sgdb`: MCP (mock/HTTP/stdio), outbox, recall→fase |
| — | `sgdb` | `src/bin/aether_sgdb.rs` | CLI `aether-sgdb`: doctor, put, recall, sync, export/import |
| — | `agent` | `src/agent/` | organismo agêntico: FHRR/SAT/QUBO/fase/SGDB + MoE + coerência + EXP3 |

## Build

Neste host a toolchain funcional é **`stable-x86_64-pc-windows-gnu`** (mingw gcc);
o toolchain MSVC padrão não tem `link.exe` instalado e falha no link (limitação
ambiental, não de código). Prefixe os comandos com `+stable-x86_64-pc-windows-gnu`:

```bash
cargo +stable-x86_64-pc-windows-gnu test --release   # suíte completa: fase 1 + fase 2 + gates E/F/M + invariantes
cargo +stable-x86_64-pc-windows-gnu check --all-targets --features "jepa_donor dashboard multi_agent"
cargo +stable-x86_64-pc-windows-gnu run --release --bin aether-organism   # Fase 1: painel em tempo real
cargo +stable-x86_64-pc-windows-gnu run --release --bin aether-daemon     # Fase 2: organismo encarnado
cargo +stable-x86_64-pc-windows-gnu run --release --bin aether-edge       # Fase 5+: edge P2P + sensores reais
# Windows — hub de métricas (detalhe à direita + gráficos dos demos, aba "Edge 5+"):
# docs/USER_GUIDE.md · docs/HUB_DASHBOARD.md · docs/DASHBOARD_METRICS.md
cargo +stable-x86_64-pc-windows-gnu test --release --test cognitive_audit
cargo +stable-x86_64-pc-windows-gnu run --release --bin aether-dashboard --features dashboard
```

Outros binários opt-in: `aether-api` (`api`), `aether-sgdb` (`sgdb`),
`aether-agent` / `aether-governor` (`agent`), `aether-edge`
(`m1,m2,m3,m5,multi_agent`). Detalhes da ponte edge em
[`docs/RELEASE_v0.9.18.md`](docs/RELEASE_v0.9.18.md).

## Agente (`aether-agent`)

Costura os especialistas do motor em um ciclo agêntico com MoE, coerência e
autoaprendizado (feature `agent`; sem LLM e sem backpropagation):

```bash
cargo run --release --bin aether-agent -- ask --subject Brasil --relation capital
cargo run --release --bin aether-agent -- demo
cargo run --release --bin aether-agent -- tools
cargo run --release --bin aether-agent -- plan --subject AETHER --relation proibe
cargo run --release --bin aether-agent -- pipeline target/workflow.json
cargo run --release --bin aether-agent -- sat target/instancia.dimacs
```

Detalhes, gates e limites: `docs/AETHER_AGENT.md`.

## Enxame multi-máquina

```bash
# máquina A
cargo run --release --bin aether-daemon
# máquina B (mesma rede)
cargo run --release --bin aether-daemon
```

As instâncias acoplam fase automaticamente via multicast — observe `R(LAN)`
subir a ~1.0 e a Surpresa `F(t)` reagir a carga de CPU na outra máquina, sem um
único pacote JSON/HTTP.

## Governador de hardware real (`aether-governor`, Fase 6)

Encarna o laço completo — `HostTransducer` → `EventDrivenCore` →
`WaveInterferenceBlock` → `BamFhrrStore` → `OnlineKoopmanOperator` →
`ActiveInferenceEngine` (CBF de Lyapunov) → `RenormalizationHierarchy` →
`KuramotoPhaseNode` — e publica telemetria em `%TEMP%\aether_state.bin`
(32 bytes, CRC-32 IEEE, `rename` atômico a cada 250 ms).

### Uma máquina

```bash
# headless por 30 s (telemetria no stdout + frame binário)
cargo run --release --bin aether-governor -- --headless --duration-secs 30

# interativo: 1 = pulso térmico · 2 = rajada de ruído · 3 = gravar assinatura · q = sair
cargo run --release --bin aether-governor

# com pinning do núcleo reflexivo (feature opt-in)
cargo run --release --features affinity --bin aether-governor -- \
    --headless --duration-secs 30 --pin-core
```

No modo interativo só os **intervalos** `Δt` entre teclas são medidos; nenhum
caractere é gravado ou exibido.

### Duas ou mais máquinas na mesma LAN

```bash
# máquina A
target/release/aether-governor --headless --duration-secs 60 --node-id 1
# máquina B (mesma rede)
target/release/aether-governor --headless --duration-secs 60 --node-id 2
```

As duas entram no grupo multicast `239.255.42.99:7777` (UDP, pacotes binários
de 40 bytes). `lan_peers` no frame conta os nós ativos e `coherence_r` mistura
a coerência local (RG L2) com o parâmetro de ordem da LAN.

- Windows: libere `aether-governor.exe` no Defender Firewall (rede **privada**)
  na primeira execução, senão o multicast é bloqueado.
- Para rodar sem rede (CI, bancada isolada): `--no-lan`.
- `--node-id` deve ser único por máquina (o default já deriva do PID).

### Ler o estado de fora (PowerShell)

```powershell
$b = [IO.File]::ReadAllBytes("$env:TEMP\aether_state.bin")
[BitConverter]::ToSingle($b, 0)    # coherence_r
[BitConverter]::ToSingle($b, 4)    # identity_confidence
[BitConverter]::ToSingle($b, 8)    # free_energy
$b[12]                             # flow_regime  0=Basal 1=DeepFocus 2=Vigilante 3=Critico
$b[13]                             # niche_role   0=Sentinel 1=Architect 2=Regulator
[BitConverter]::ToUInt16($b, 14)   # lan_peers
[BitConverter]::ToUInt32($b, 16)   # cycle_us
```

Os 4 últimos bytes são o CRC-32 IEEE dos 28 primeiros: um leitor pode recusar
frames rasgados sem lock. O mesmo frame é validado pelo teste
`tests/governor_e2e.rs`.

## Invariantes validados (`cargo test --release`)

1. **Termodinâmico** — `H(s_final) < H(s_0)` estritamente, 50/50 matrizes `J`
   simétricas aleatórias (`N = 64`).
2. **Resolução ondulatória** — o mesmo bloco processa `L = 128/512/2048` com
   pesos bit-a-bit idênticos.
3. **Sincronização sem mensagens** — 4 nós UDP de 40 bytes atingem
   `R(t) > 0.95` em < 3 s (medido: ~0,3 s).
4. **Memória de fase** — recall com 40% de máscara reconstrói fases ocultas
   com erro angular médio < 0.15 rad.
5. **Imaginação** — `U(T=1.5) > U(T=0.001)` e amostras abaixo do estado
   aleatório típico.
6. **Morfogênese** — simetria estrita de `J`, poda no silêncio, zero NaN/Inf.
7. **Engenharia** — `relax_into`/`forward_into` com zero alocação, codec de
   40 bytes com round-trip e rejeição de tamanho, determinismo bit-a-bit.

## Status (2027-01-01)

- Versão do crate: **0.9.18** (linha `0.9.x`; `1.0.0` só com sanção HITL explícita).
  `T0` é envelope de 10 ms com `0 B` em `step_into` e working set `≤ 1,25 MB`;
  `81,3 µs` é orçamento de referência, **não** medida universal.
- **Verde e medido (toolchain GNU):** `check --lib --bins --tests` e
  `check --all-targets --features "jepa_donor dashboard multi_agent"` → exit 0;
  `test --lib` → 710 passed; com features → 756 passed; Fase 5+ P2P real entre
  2 nós (`18761↔18762`, 60 Hz) → `order_parameter ≈ 0,99915`, `sync_achieved=true`;
  gate E8 em release → 1.000.000 amostras, NRMSE 0,00002429, pps=220643 → PASS.
- **Aberto, com número:** `e8_reservoir_gate` em **debug** falha apenas no piso de
  throughput (13979/s ≤ 20000/s calibrado para hardware mais rápido; o mesmo gate
  passa em release); capacidade do M5 (~4–8 padrões em D=160); o 100k monolítico
  fica acima da capacidade E1B, então o piso de recall 0,90 **não** vale nele.
- Superfície de usuário: 9 binários (`aether-organism`, `aether-daemon`,
  `aether-api`, `aether-dashboard`, `aether-sgdb`, `aether-agent`,
  `aether-governor`, `aether-edge` e utilitários) — Fase 5+ entregue em
  [`docs/RELEASE_v0.9.18.md`](docs/RELEASE_v0.9.18.md); plano de entrega em
  [`docs/USER_DELIVERY_PLAN.md`](docs/USER_DELIVERY_PLAN.md).
- Regra que vale repetir: **o core não decide** (devolve fase/energia/evidência);
  **certificado é de factibilidade, não de verdade**; a régua de progresso é a
  métrica de aquisição (cobertura útil, `Pass@K → Pass@1`, tarefas por sonda),
  não `ACQ 100`.
- Detalhes de hardening/arquitetura: `docs/HARDENING_REPORT.md`, `ARCHITECTURE_PHASE2.md` §6, `docs/COGNITIVE_AUDIT_REPORT.md`.
