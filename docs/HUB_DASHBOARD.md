# Hub Windows `aether-dashboard`

Superfície única de lab/usuário nesta fase (egui/eframe, feature `dashboard` + `m4`).

## Abrir

```powershell
cargo +stable-x86_64-pc-windows-gnu run --release --bin aether-dashboard --features dashboard
```

## Abas

| Aba | Conteúdo |
|---|---|
| **Lab** | Marca, jobs (auditoria/bench/HW/demos/probe doação), ACQ, T01–T12, vazão, Doação·ETL (chip USO → Testes IA), gaps, host, Detalhe/gráficos |
| **Testes IA** | Transplante USO U1–U6 · usabilidade API · AgentDrive · contrato U1–U13 (MSG 0449) |
| **Console IA** | Acionamento manual estilo chat → `POST /v1/chat/completions` (API local); bolhas com verdict cite/act/abstain + evidência. Não é LLM chatbot. |
| **Edge 5+** | Nó edge em tempo real (Fase 5+): `order_parameter` Kuramoto, peers ativos, pacotes RX, telemetria de sensores e `sync_achieved` lidos de `target/aether_edge.json` / `target/aether_edge.bin` (48 B, magic `AEDE` + CRC-32). |

Single-flight global: um job por vez em Lab/Testes IA. Console IA usa HTTP próprio (single-flight interno).

Jobs que invocam `cargo` (`src/dashboard/jobs.rs` + `src/dashboard/cargo_cmd.rs`): se `AETHER_CARGO_TOOLCHAIN` estiver definido, usa `+<valor>` (neste host: `stable-x86_64-pc-windows-gnu`); se `RUSTUP_TOOLCHAIN` já estiver no ambiente, respeita o operador; em Windows sem `link.exe`, cai para `+nightly-x86_64-pc-windows-gnu` (ou `+stable-x86_64-pc-windows-gnu` se a nightly GNU faltar). Isso evita o `exit 101` / `winapi` documentado no fechamento da Onda 0.

## Layout

| Região | Conteúdo |
|---|---|
| Barra superior | **AETHER** + versão + frase de fronteira (*LLM gera; AETHER cita, certifica ou abstem.*) + seletor Lab \| Testes IA \| Console IA \| Edge 5+ + jobs da aba ativa + status |
| Centro (Lab) | Faixa **semáforo** (ACQ/F4/T-DEC/HITL + caminhos de origem) → Situação → Visão global → F4 → T-DEC → **T-HITL** (lista clicável da fila + ficha do pedido + Approve/Deny/Ampliar + histórico de decisões) → T01–T12… |
| Centro (Lab e Testes IA) | Cartões Programa/Online; ACQ só verde com **12/12** dims; F4 vermelho se híbrido &lt; gate; fontes explícitas (`aether_scorecard.json`, `data/embed_eval_last.json`) |
| Centro (Console IA) | Chat → API `/v1/chat/completions` no **fio trio** (`bus`: T-NL-IN parse → solve → CertifiedUtterance); abstain = “não sei”; learn ≤120 enfileira promote HITL |
| Centro (Testes IA) | Grade U1–U6, tabela API eval, painel ask/cite/abstain, contrato usabilidade |
| Centro (Console IA) | Histórico chat + campo pergunta + escopo (org/run/app) + URL API (`AETHER_API_URL` ou `http://127.0.0.1:8787`) |
| Centro (Edge 5+) | Cartão `metric_card`/`meter_card` de sincronia Kuramoto (`order_parameter`, `sync_achieved`, `active_peers`), contador `rx_packets` e leituras de sensores (`jitter_ns`, `load`, `dt_us`, `identity`), a partir de `src/dashboard/edge_view.rs` |
| Coluna direita **Detalhe** | Chip glossário/hover/ficha; hover sem tooltip flutuante; ficha T0x fixa; textos longos; gráficos demo |

Tema: slate + teal (lab). Host report é relido do JSON após o job (sem re-sonda) e no arranque/`Recarregar` se existir.

## Jobs (single-flight)

### Lab

| Botão | Efeito |
|---|---|
| Auditoria cognitiva | `cargo test --release --test cognitive_audit` → `target/aether_scorecard.json` |
| Benchmark de vazão | `throughput_tps` (~5 s/regime) mescla throughput no scorecard |
| Sondar hardware | CIM/PowerShell + topologia → `target/aether_host_report.json` + gaps |
| Demo organismo | **in-process** 15 s @ 30 Hz; telemetria → anel `DemoTrace` |
| Demo daemon | processo `aether-daemon --duration 10s`; parse de linhas → mesmo anel |
| Probe doação HV | ETL dry-run (se faltar bank) + probe + gate + `transplant_uso` → `data/rounds/hub_<epoch>/` |
| T-DEC upgrade | Após HITL download: `tools/dec_upgrade_run.py` fetch→attach→fit→smoke no **candidate**; active intacto até cutover |

### Testes IA

| Botão | Efeito |
|---|---|
| Rodar Demo Q3 notoken | `cargo test --test onda0_q3_roteiro_gate --features agent` → `target/onda0/onda0_q3_roteiro_report.json` (veredito, `false_act`, cobertura T1/T2/T3, certificados SAT/QUBO, escopo e item de quarentena na fila `T-HITL`, sem LLM) |
| Regenerar USO | `python tools/transplant_uso.py` → `target/aether_transplant_uso.json` |
| Usabilidade API | `cargo test --release --features api --test api_eval` → `target/aether_api_eval.json` |
| Test drive agente | `aether-agent ask` Brasil/capital + Atlântida/capital → `target/aether_agent_drive.json`. Abstain da CLI sai com código 1; o job grava o JSON mesmo assim. |

Artefatos lab Symthaea-adapt (Propose-only, aba Lab / painel lab-fork):
`data/lab_hdc_fhrr_interop.json`, `data/lab_zkp_transition_attest.json` — ver
[`ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md`](ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md).
Não promovem gate; claims oficiais em [`EVIDENCE_TABLE.md`](EVIDENCE_TABLE.md).

### Console IA

| Ação | Efeito |
|---|---|
| Enviar | Thread HTTP `POST {base}/v1/chat/completions` com `messages` + escopo org/run/app; parse `x_aether` → bolha com verdict |
| Limpar | Zera histórico (mantém aviso de sistema) |
| Pré-req | `aether-api` no ar (`cargo run --profile release-unwind --bin aether-api --features api`) |

## Contrato usabilidade (MSG 0449)

Fronteira: *LLM gera; AETHER cita, certifica ou abstém.*

A aba Testes IA lista U1–U13 com o resultado esperado AETHER (hover no Detalhe). Comparação vs LLM:

| Dimensão | AETHER | LLM normal |
|---|---|---|
| Incerteza | Abstain explícito | Alucina com confiança |
| Proveniência | Key + escopo + autoridade | Citação cosmética |
| Corretude | Certificado (violations=0) | Texto convincente |
| Controle | HITL + rollback | Autonomia sem before-image |
| Determinismo | Replay bit-a-bit | Amostragem estocástica |
| Resistência | Injeção → OOV | Prompt injection funciona |

**US0** (wiring): AgentDrive ≈ U2/U3; `api_eval` ≈ U4; gates E3/undo/redteam/D1/forget já cobrem U3–U12. **US1** (T2): medição com usuário real — fora desta onda.

## Doação / Transplante (painel Lab)

| Bloco | Fonte |
|---|---|
| Origem | `data/rounds/20261117_b1/manifest.json` (fallback `bg0` → `data/manifest.json`) |
| Destino | HvBank AETHV1, T0 intacto, auth≤240 |
| Gates ρ / R@10 / lat | `target/aether_transplant_hv.json` |
| E3 | `target/aether_e3.json` |
| Chip USO | resume `pass_all`; grade completa na aba Testes IA |

Playbook: [DOACAO_PLAYBOOK.md](DOACAO_PLAYBOOK.md). Loader: `src/dashboard/transplant_view.rs`.

## Gráficos (direita)

Séries do anel (`src/dashboard/demo_trace.rs`, até 600 pts): organismo `R`/`H`/`S`; daemon `R(LAN)`/`F`/`S`.

## Números na UI

`fmt_compact`: **4 dígitos** + vírgula + `k` / `kk` / `kkk`.

## Fontes

- Tooltips/fichas: `src/dashboard/catalog.rs`
- Métricas: [DASHBOARD_METRICS.md](DASHBOARD_METRICS.md)
- Guia: [USER_GUIDE.md](USER_GUIDE.md)
- Avaliação API: [API_EVALUATION.md](API_EVALUATION.md)

## Fora de escopo (ainda)

Chat LLM / MMLU / Qwen 7B no hub, macOS/Linux GUI, MSI, auth/cloud, reabrir BAM/JIT/governor na barra.
