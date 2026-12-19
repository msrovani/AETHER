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

### Tema 4 — LRU elástico + $q^\star$ (2 classes medidas; critério instável)
- Classes medidas nesta máquina (dGPU NVIDIA + iGPU Intel): `nvidia_pcie`
  (`NVIDIA GeForce RTX 3050`, Vulkan) e `intel_uma` (`Intel(R) Graphics`,
  Vulkan). O histórico tem `amd_uma` (`AMD Radeon(TM) Graphics`).
- O item 4.1 (erro de previsão de 4 blocos, limite 15 %) é **instável em toda
  classe**:

| Classe | Execuções do item 4.1 | Item 4.2 (speedup) |
|---|---|---|
| `amd_uma` | 8,9 % · 32,1 % · retry (CV 27,1 %) | 1,37–1,49× |
| `nvidia_pcie` | **17,6 % · 33,1 % · 51,5 %** | **2,02–2,10×** |
| `intel_uma` | **63,1 %** | 1,13× |

- O item 4.2 se mantém (dGPU ~2,0×; iGPU 1,13×); o 4.1 oscila por corrida e é o
  bloqueio. Estabilização por mediana de repetições **ainda não decidida**.
- Matriz (`tools/gpu_hw_matrix.py`, 2026-12-18): `nvidia_pcie` ok
  (`GO_LOCAL_HW_PENDENTE`), `cpu_only` ok (`HARDWARE_INCOMPATIBLE` esperado no
  caminho CPU), `intel_uma` NO-GO; veredito final **NO-GO**; faltam `amd_pcie`
  e `amd_uma`.
- Seletor de adaptador opt-in: `AETHER_GPU_ADAPTER=<trecho do nome>` mede iGPU
  e dGPU na mesma máquina.
- **Causa raiz do 4.1 (medida, não conjectura):** o estimador antigo prevê
  `t(4 blocos) = 4·t(1 bloco)`, mas o custo real é afim com overhead fixo de
  submit: medido na RTX 3050 `t(1)=0,32–0,37 · t(2)=0,53–0,54 · t(4)=0,93–1,01
  · t(8)=1,82–1,97` ms (`t(k) ≈ 0,09–0,12 + 0,21–0,23k`). Prever pelo `k=1`
  superestima o `k=4` em ~40–45% **por construção**. Com o estimador corrigido
  (ajuste afim sem o `k=4` e previsão held-out do `k=4`), o erro foi
  **4,4% · 6,9% · 10,1%** em três corridas, abaixo do limite de 15%. O resto da
  variação vem do CV de `B_P` (9–45%).
- **Causa raiz do 4.2:** o critério usa o p99 de **uma única rodada** de 40
  turnos. p99 por rodada medido: híbrido `[3,06 2,77 4,41 2,39 3,21]` ms vs
  streaming `[3,91 3,11 3,17 4,20 3,94]` ms. Com a mediana de 5 rodadas:
  híbrido **3,06** < streaming **3,91** ⇒ 4.2 verdadeiro de forma estável; o
  speedup (mediana de 5) é **1,98×**, acima do limiar real de `1,35×`.
- **Adotado em 2026-12-18 pelo dono** (autoridade HITL 255): o item 4.1 usa o
  estimador afim held-out, com o mesmo limite de 15%. Com isso `nvidia_pcie`
  deu `GO_LOCAL_HW_PENDENTE` (4.1 = 5,6%; 4.2 = 2,06×); a matriz final segue
  NO-GO por `intel_uma` NO-GO e pelas classes não medidas.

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

### Re-verificação 2026-12-19 (HEAD `b0b7f07`, working tree com edições alheias)

| Teste | Estado medido hoje | Observação |
|---|---|---|
| `agent_cli` (`cli_agent_ask_abstem_e_demo`, `cli_agent_teach_e_sat`) | **PASS 2/2** | O teste já aceita `propose`/`cite`; a causa descrita acima não reproduz. |
| `daemon_federation_gate` (2) | **PASS 2/2** | Corrigido o caminho fixo `target/release` → `env!("CARGO_BIN_EXE_aether-daemon")` (o spawn dava panic quando o binário não estava no perfil corrente). Federação real observada: `R(LAN)=0.975 peers=1`. |
| `usability_ai_usage_gate` | **PASS em janela de menor carga** | Falhou antes (`p99.9 Basal = 17.087 µs > 16.667 µs`) com dezenas de builds concorrentes; re-medido a ~15 % de carga: **1/1 PASS sem mudança** ⇒ a falha era carga, não regressão. |
| `m5_high_order_gate` | **FALHA só de cauda (p99)** | Capacidade 4/4 (K=12..32), ruído 1,0/1,0 com 2 iterações, 0 allocs, determinístico. Em menor carga: `p50=14,2 µs` (OK), `p99=1.054,3 µs` (limiar 50 µs) por preempção do SO. Decisão master B: asserts estritos, sem melhor-de-3; limiar não alterado. |
| `e1_e3_curriculum_gate` | **FALHA só de latência sob carga** | Sondas 4/4 PASS; gate funcional OK (E3 redução 86,4%, 50/50 tarefas, 0 unsound, E1 ECE 0,2045 = NO-GO esperado) mas `p50=68,1 µs` (limiar 50 µs) sob carga. |
| `phase5_hardware` | **9/10, falha só de latência** | `t12_bam_d256`: recall 1,0, SNR 7,79, 0 allocs, melhor-de-64 `p50=6,147 µs` vs orçamento 5 µs; `t12_bam_d160_vs_fhrr` PASS. Re-medido 3× com carga ~23%: p50 = 6,3 / 22,4 / 22,5 µs (melhor-de-64 9,4–13,9 µs). O orçamento de 5 µs não é atingido neste host nem com carga baixa ⇒ descompasso orçamento × hardware, não regressão funcional. Revisitar o orçamento é decisão HITL. |

## Pendências

- [ ] **Corrigir os 9 testes acima** (prioridade: `agent_cli` e `usability_ai_usage_gate`, que tocam o núcleo).
- [ ] Tema 4: medir em `nvidia_pcie`, `amd_pcie`, `intel_uma` (e repetir `amd_uma`) e rodar
      `tools/gpu_hw_matrix.py`.
- [ ] Tema 4: decidir a estabilização do item 4.1 (mediana de repetições).
- [ ] Tema 5.2: rodar `tools/bench_t_llm_backends.py` com GPU NVIDIA e backend real ativo.
