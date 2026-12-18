# Sondas dos Temas 0–6 (CORTEX / FreeToken)

Status consolidado das sondas executadas em 2026-12-18 sobre `v0.9.13`.
Artefatos em `target/probes/<tema>/report.json` (não versionados).

## Regra de escopo do veredito

- Um veredito medido em um host vale **somente para o hardware medido**.
- Vereditos de GPU usam `GO_LOCAL_HW_PENDENTE` por host. O `GO` final exige a matriz
  de hardware (`tools/gpu_hw_matrix.py`) com as classes obrigatórias.
- `HARDWARE_INCOMPATIBLE` (ex.: workload CUDA-only em host AMD/Intel) **não** é `NO-GO`
  algorítmico.
- `HOST_OVERLOADED_RETRY` (RAM >= 85 %, < 1024 MB livres ou CV > 25 %) exige nova medição.

## Tabela de status

| Tema | Assunto | Status | Evidência |
|---|---|---|---|
| 0 | Baseline congelado | GO | `target/probes/baseline/report.json` (6/6 gates verdes) |
| 1 | $D_4 \subset O(2)$ não-abeliano + binding antissimétrico | GO | `examples/d4_nonabelian_probe.rs`, `benches/d4_binding.rs` |
| 2 | Crucible Sentinel vs `two_sat` | GO | `examples/crucible_sentinel_probe.rs`, `benches/crucible_alarm.rs` |
| 3 | Lei de barramento RMSNorm | GO | `examples/rmsnorm_bus_probe.rs` |
| 4 | Cache LRU elástico + split $q^\star$ (wgpu) | **POR TESTAR** (matriz de hardware) | `examples/adaptive_gpu_cache_probe.rs` |
| 5.1 | Âncoras semânticas de prefixo (T-LLM) | GO (protocolo) | `tools/t_llm_freetoken.py`, `tools/bench_t_llm_backends.py` |
| 5.2 | Benchmark FreeToken vs llama.cpp vs Ollama | **POR TESTAR** (exige NVIDIA CUDA + backend real) | `tools/bench_t_llm_backends.py` |
| 6 | X-Ray offline GGUF/Safetensors | GO | `tools/donor_xray_probe.py` |

## Detalhes por tema

### Tema 0 — Baseline
- 6/6 gates verdes: `agent_llm_gate`, `atms_lite_gate`, `b0_e1_order_gate`, `gpu_boundary_gate`,
  `multihop_i52_gate`, `t0_envelope_gate` (`0 B` de alocação no hot path).

### Tema 1 — $D_4$ não-abeliano
- 100 % de acerto para $L \in \{2,4,8,16,32\}$. Comutadores não nulos só em `D4`
  (`FHRR` e `C4` = 0 %).
- PAWS real (`n=2000`): AUC `0,6055 → 0,7444`.

### Tema 2 — Crucible Sentinel
- AUROC `1,0000`; FPR `0 %` em 100 casos de controle.
- `321 ns` contra `159 µs` do `two_sat::solve` em `N=16`.
- Captura 50/50 alvos indefinidos onde o 2-SAT puro retorna `SAT`.

### Tema 3 — RMSNorm no barramento
- Sob perturbação 3×/5×: `Naive` 0 % × `RMSNorm-gated` 100 %.
- G7 (OOV/ruído): 0/200 `act` falsos.

### Tema 4 — LRU elástico + $q^\star$ (POR TESTAR)
- Hardware medido até agora: `AMD Radeon(TM) Graphics` (iGPU UMA, Vulkan, sem CUDA).
- Três execuções no mesmo host deram vereditos diferentes:

| Execução | Veredito | Motivo |
|---|---|---|
| 1 | GO_LOCAL | erro de previsão do item 4.1 = 8,9 % |
| 2 | NO-GO | erro de previsão = 32,1 % (limite 15 %) |
| 3 | HOST_OVERLOADED_RETRY | CV do B_P = 27,1 % (limite 25 %) |

- O item 4.2 (speedup de 1,37× a 1,49× sobre CPU-only, `Determ=true`) se manteve.
- O critério instável é o item 4.1 (previsão de 4 blocos). Estabilização por mediana de
  repetições **ainda não decidida**.
- Classes obrigatórias na matriz: `nvidia_pcie`, `amd_pcie`, `intel_uma`, `amd_uma`, `cpu_only`.
  Hoje só `amd_uma` e `cpu_only` foram medidos.

Como rodar em cada máquina:

```powershell
cargo run --release --features gpu --example adaptive_gpu_cache_probe
# sem GPU (caminho CPU-only):
$env:AETHER_GPU="0"; cargo run --release --features gpu --example adaptive_gpu_cache_probe
# após medir as máquinas:
python tools/gpu_hw_matrix.py
```

### Tema 5 — T-LLM com âncoras de prefixo
- **5.1 (protocolo):** reuso de prefixo em 20 turnos `87,7 %` contra `0,4 %` ingênuo.
  P2 aceitou o prefixo ancorado e rejeitou a tentativa de forjar `authority=255`.
  Queda do servidor: fallback limpo em `2,2 s`.
  **Limite:** o servidor é um loopback do próprio harness; não há latência de modelo real.
- **5.2 (benchmark real):** `HARDWARE_INCOMPATIBLE`. Sem NVIDIA CUDA e sem backend ativo.
  FreeToken 35B–753B exige CUDA e >= 32 GiB de RAM. Falta rodar em máquina com GPU NVIDIA.

### Tema 6 — X-Ray offline
- `1,215 s` em CPU. Distorção monotônica: F32 0 %, BF16 0,16 %, Q8_0 0,40 %,
  Q4_0 7,30 %, Q2_K 35,03 %.
- `recall@1` cai para 77,3 % em Q2_K; `Spearman rho = 0,7071`.

## Testes de regressão

Executados neste estado do working tree:

- Verdes: `gpu_boundary_gate` (3/3), `t0_envelope_gate` (1/1), `properties_gate`,
  `onda0_q3_roteiro_gate`, `core::gpu` (5 default e 13 com `--features gpu`), e todos os
  demais testes do lib (594/594).
- Checagem de tipos verde: default, `--features gpu` (`--all-targets`) e
  `--features dashboard --bin aether-dashboard`.

### Falhas pré-existentes no HEAD `9151561` (9 testes — PENDENTE DE CORREÇÃO)

Não introduzidas por estas sondas. Verificadas em árvore extraída do HEAD (`git archive`),
e a suíte completa (`cargo test --no-fail-fast`) continua com as mesmas falhas no `main` atual.

| Binário | Teste | Causa observada | Ação necessária |
|---|---|---|---|
| `tests/agent_cli.rs` | `cli_agent_ask_abstem_e_demo` | `ask` com autoridade `120` retorna `propose`, não `act` | Cap `<= 120` sem HITL (Onda 1, `src/api/mod.rs`) exige `>= 128` para `act`: decidir se o teste ou a corroboração muda |
| `tests/agent_cli.rs` | `cli_agent_teach_e_sat` | mesma causa (`after` = `propose`) | idem |
| `tests/usability_ai_usage_gate.rs` | `usability_ai_usage_gate` | `ACQ` = `96,65` (esperado `100`); T08 ~`82`, T12 ~`78` no scorecard | Recuperar T08/T12 no `cognitive_audit` |
| `tests/daemon_federation_gate.rs` | `gate_s6_porta_duplicada_rejeitada` | falha em `daemon_federation_gate.rs:36` | Investigar fixture/porta |
| `tests/daemon_federation_gate.rs` | `gate_s6_portas_distintas_coexistem` | idem | idem |
| `tests/e1_e3_curriculum_gate.rs` | `gate_e1_e3_curriculo` | falha em `e1_e3_curriculum_gate.rs:642` (~500 s) | Investigar critério do currículo E1/E3 |
| `tests/m5_high_order_gate.rs` | `gate_m5_alta_ordem` | falha em `m5_high_order_gate.rs:233` | Investigar critério de alta ordem M5 |
| `tests/phase5_hardware.rs` | `t12_bam_d160_vs_fhrr_f32` | falha em `phase5_hardware.rs:285` (teste de tempo) | Revisar orçamento de tempo sob carga |
| `tests/phase5_hardware.rs` | `t12_bam_d256_abaixo_de_5us_sem_alocar` | falha em `phase5_hardware.rs:267` (teste de tempo) | idem |

Demais suítes (lib 594/594, `gpu_boundary_gate`, `t0_envelope_gate`, `properties_gate`,
`onda0_q3_roteiro_gate`) passam.

## Pendências

- [ ] **Corrigir os 9 testes acima** (prioridade: `agent_cli` e `usability_ai_usage_gate`, que tocam o núcleo).
- [ ] Tema 4: medir em `nvidia_pcie`, `amd_pcie`, `intel_uma` (e repetir `amd_uma`) e rodar
      `tools/gpu_hw_matrix.py`.
- [ ] Tema 4: decidir a estabilização do item 4.1 (mediana de repetições).
- [ ] Tema 5.2: rodar `tools/bench_t_llm_backends.py` com GPU NVIDIA e backend real ativo.
