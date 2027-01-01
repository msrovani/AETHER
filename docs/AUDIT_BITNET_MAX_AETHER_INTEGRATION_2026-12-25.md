# AUDIT — Maior BitNet viável × AETHER (integração)

> **Data:** 2026-12-25  
> **Modo:** read-only (host + `HEAD` + artefatos em disco; `nsgdb` inacessível)  
> **Repo:** `C:\Users\msrov\Documents\AETHER` · remote `https://github.com/msrovani/AETHER.git`  
> **Confirmação de governança:** *Read-only no código: sem commit, sem push, sem edição de `.env`, sem `authority 255`, sem novas crates, sem processos mortos.*

---

## 1. Resumo Executivo e Veredito

**Veredito: `GO CONDICIONAL`.**

**(a) Maior BitNet QAT prático hoje:** família **Falcon3 / BitNet-b1.58 na faixa 1B–3B** (candidato operacional preferido: **Falcon3-3B-Instruct-1.58b** ou equivalente QAT com pesos `{-1,0,+1}`), em **sidecar de processo separado**, envolvido pelo córtex AETHER (`LLM_AUTH_CAP=96`, `POST /v1/aether/verdict`, teto adaptador ≤120). Física de pesos teóricos ~0,55–0,59 GiB (3B × 0,1975 B/param) cabe com folga na RTX 3050 6 GB + 16 GB RAM **se e somente se** o checkpoint existir em disco e o runtime for medido — neste host **nenhum checkpoint BitNet/GGUF ternário foi encontrado** (`NOT_PRESENT_LOCALLY`).

**(b) Maior MoE/offload experimental:** **Qwen3-30B-A3B em `TQ1_0` (PTQ)** como teto de *capacidade lexical* com offload CPU+GPU, **não** como músculo de confiança. Orçamento teórico de pesos densos 30B×0,1975 ≈ **5,52 GiB** já pressiona os 6 GiB de VRAM antes de KV/workspace; PTQ sem QAT é incompatível com a tese de qualidade estrutural (Gate JSON / loops) e só entra sob Lab Fork Propose-only + certificação externa. Projeções de conversa/docs externas do tipo `2,10 GB @ 30B`, `310–420 t/s MoTE`, `BitNet 27B @ 5,33 GB com 48–135 t/s` nesta 3050 **não têm artefato medido neste disco** → tratadas como **projeção teórica / NOT_VERIFIED**, várias fisicamente improváveis sob PCIe gen2×8 e VRAM 6 GB.

Justificativa central: o `HEAD` `0.9.16` já congela a **Direção 1** (BitNet gera; AETHER cita/certifica/abstém) via `LlmPort` + `verdict` + escada 96…255 + Lab Fork L0–L6; a **Direção 2** (runtime AETHER→BitNet) é engenharia válida **fora** de `src/core/`; a **Direção 3** (mecanismos AETHER *dentro* do Transformer) choca com NOGOs medidos do Lab Fork e com `#![deny(unsafe_code)]` / T0.

---

## 2. Inventário Verificado

### 2.1 Repositório vivo

| Item | Valor medido |
|---|---|
| `git rev-parse HEAD` | `8ad4c9cf6be471ee2bdf8722e3db012f13127313` |
| `git status --short` | *(vazio — working tree limpo vs `origin/main`)* |
| `Cargo.toml` version | `0.9.16` (`Cargo.toml:7`) |
| Mensagem tip | `chore(lab): versionar L0–L6 medido + painel lab_fork_view` |
| `target/` | **ausente** (`MISS`) |
| Processos `cargo`/`rustc`/`lmstudio`/`ollama`/`mcp` | **nenhum** listado no momento da inspeção |
| `rustc` no PATH da shell do agente | **não resolvido** (`rustc` command not found); `where cargo` → `C:\Users\msrov\.cargo\bin` existe |
| `.cargo/config.toml` | presente; `rustflags` inclui `-C target-cpu=native` (**válido só no build do crate AETHER**, não autoriza `native`/unsafe dentro do T0 hot-path documentado) |

### 2.2 Hardware real do host

| Recurso | Medição (CIM / `nvidia-smi`) |
|---|---|
| OS | Windows 11 Pro · `10.0.26300` |
| CPU | `Intel(R) Core(TM) 7 240H` · 10 cores / 16 logical · ~2500–2995 MHz reportados |
| Caches (CIM) | L2 **9728 KB** agregado · L3 **24576 KB** (24 MB) |
| Topologia P/E | **NOT_VERIFIED por PMU**; família de produto compatível com 6P+4E (SMT nos P) — não usar como dogma de pinning sem medição de afinidade |
| AVX2 / AVX-512 / VNNI | **NOT_VERIFIED** nesta sessão (`rustc --print cfg` falhou; sem leitura de CPUID dedicada). Produto client H recente: AVX2 esperado; AVX-512 tipicamente ausente — marcar `UNKNOWN` até `rustc --print cfg` / CPUID |
| RAM | **2×8 GiB** · SMBIOS type 34 · **5600 MT/s** configurado · TotalVisible ≈ **16085 MB** · FreePhysical ≈ **5743 MB** no instante |
| Banda DRAM (cálculo, não medido) | pico teórico dual-channel DDR5-5600 ≈ **89,6 GB/s** (`5600e6×8×2`) — **ordem de grandeza**, não STREAM |
| GPU | `NVIDIA GeForce RTX 3050 6GB Laptop GPU` · driver `32.0.16.2124` |
| VRAM | `nvidia-smi`: **6144 MiB** total · **126 MiB** used · **5876 MiB** free · CC **8.6** · PCIe **gen 2 × 8** (estado atual) |
| iGPU | Intel Graphics presente (AdapterRAM CIM truncado — não usar como VRAM útil) |
| Disco projeto | Volume `C:` **NTFS** · livre ≈ **394 GB** (`SizeRemaining` ~4,23×10¹¹ B) |
| `/dev/shm` / tmpfs | **N/A** (Windows); pontes S0 usam arquivo/NTFS (ver `state_bridge` + UG-01 em docs) |

### 2.3 Contratos AETHER confirmados em `arquivo:linha` (`HEAD`)

| Âncora | Evidência |
|---|---|
| `#![deny(unsafe_code)]` | `src/lib.rs:28` (comentário `deny` vs `forbid` em `:16`) |
| Features | `Cargo.toml:59+` — `default` inclui `m1…m8,sgdb,agent`; opt-in `api`, `dashboard`, `gpu`, `hier_moe`, `language-gemma`, `affinity`, `jit`, … |
| Escada autoridade | `src/core/authority.rs:16–24` — `96/120/128/200/255` |
| `LLM_AUTH_CAP` | `src/agent/llm.rs:28` = `AUTHORITY_QUARANTINE` (96); prosa nunca `Act` (`:12`) |
| `verdict` / `effect_allowed` | `src/core/verdict.rs` (latch + 96/120 quarentena `:226+`; `effect_allowed` `:244`) |
| `ABD_LIVELOCK_STREAK` | `src/agent/abd.rs:46` = `3` |
| `S0Snapshot` 80 B | `src/core/s0_snapshot.rs:62` `SNAPSHOT_BYTES=80`; tiers `[96,120,128,200]` `:72` |
| anti-LWW | `Divergence::OlderTick` / `SameTickDifferentDigest` — `src/core/s0_snapshot.rs:158–160,297–300` |
| `GovernorState` 32 B | `src/platform/state_bridge.rs:1–43` `STATE_BYTES=32` |
| `AEAF` v2 112 B | `src/platform/state_bridge.rs:494–506` |
| Rotas HTTP | `src/api/mod.rs:1238–1259` — `GET /props`, `POST /v1/aether/remember\|agent\|decision\|verdict`, `POST /v1/chat/completions`; header `x-aether-hitl` `:822,922` |
| `decision` ≠ `verdict` | comentário Tomada 5 `:42`; handlers distintos `:1252` vs `:1256` |
| Agente | `src/agent/{abd,working,sleep_cycle,hier_moe,risk_policy}.rs` — **presentes** |
| Knowledge | `src/knowledge/sgdb/` **presente** |
| `aether-decision` | workspace member; `aether-decision/src/lib.rs` + `s0_consumer.rs` (CapGate nosd) |
| `claims_gate.py` | `tools/claims_gate.py` presente (~208 linhas) |
| `alloc_invariants` | `tests/alloc_invariants.rs` presente |
| Docs pedidos | `docs/LLM_EDGE_ABLATION.md`, `docs/EXTERNAL_API.md`, `docs/PLANO_AETHER_LAB_FORK_2026-12-24.md` **presentes** |
| Lab Fork view | `src/dashboard/lab_fork_view.rs` presente; `lab/README.md` — Propose-only, auth ≤120, Zero Effect |
| Governador 60 Hz | `src/bin/aether_governor.rs:67` `TARGET_PERIOD_US = 16_667` |

### 2.4 Lab Fork — artefatos em `data/lab_*` (2026-12-24)

Todos os JSONs inspecionados carregam `action=propose`, `authority=120`, `effect=None` (fail-closed de produto). Decisões relevantes:

| Artefato | `decisao` | Leitura |
|---|---|---|
| `lab_cinto_2026-12-24.json` | (cinto) `passed=4/4` | rejeita `act` / `auth_255` / envelope inseguro |
| `lab_bridge_2026-12-24.json` | GO operacional anti-escalada | sem CapGate Act |
| `lab_dense_am_l2b_*.json` | **GO** | slots explícitos; régua `l2b_eff_regua=1.6` citada em L2c |
| `lab_dense_am_l2c_*.json` | **NOGO** | `n_go_cells=0`; superposição não bate régua |
| `lab_dense_am_l2d_real_*.json` | **NOGO** | U+Z / iso_heldout colapsa; `eff_uz=0` vs slots |
| `lab_embedport_uz_v2_*.json` | **NOGO** | `bge-m3` U+Z perde para iso; path de pesos **já inexistente** neste host |
| `lab_gibbs_l3b_*.json` | **NOGO** | `frac+=0.0127`, `ESS≈47.4` (long); Langevin puro sem mistura |
| `lab_sandbox_l4b_*.json` | (held-out) | `restricted_builtins`; 1/3 accepted |
| `lab_fork_l6_crosscheck_*.json` | propose | smoke + cross JSON fail-closed |

### 2.5 Artefatos BitNet / runtimes no host

Busca dirigida (depth≤4) em `data/`, `docs/`, `Documents\AETHER`, `.lmstudio`, `.cache/huggingface`, Ollama, `models/`:

| Classe | Resultado |
|---|---|
| Checkpoints `BitNet` / `Falcon3` / `TQ1_0` / `TQ2_0` / `i2_s` / `IQ1_S` / `gguf` / `bitnet_w2a8` | **`NOT_PRESENT_LOCALLY`** |
| `bitnet.cpp` / `llama.cpp` / LM Studio / Ollama instalados | **`NOT_PRESENT_LOCALLY`** (paths padrão miss) |
| Cache HF `bge-m3` citado em Lab | path no JSON **não existe mais** (`exists=False`) |
| Ablação LLM medida no repo | `docs/LLM_EDGE_ABLATION.md` — **Qwen2.5-1.5B-Instruct** (fp16), **não** BitNet |
| Benchmarks MMLU/GSM8K/HumanEval/Arena BitNet | **`N/A`** (sem execução) |
| `tok/s` BitNet medidos neste disco | **`NOT_VERIFIED`** |
| `eq-t/s` AETHER | comparativo `cycles/s × 128` (docs); **não misturar** com `tok/s` BitNet |

### 2.6 `nsgdb`

| Probe | Resultado |
|---|---|
| `http://127.0.0.1:8090/mcp` | **bloqueado** — conexão recusada |
| TCP `:8090` | sem listener |
| `doctor` / `recall` BitNet, Lab Fork, EmbedPort, P6, SleepCycle, hier_moe, UG-01 | **não executados** — offline |

Hits de memória: **nenhum**. Qualquer recall futuro = evidência, não dogma.

### 2.7 Divergências docs/memória × realidade

| Afirmação (conversa/docs externos) | Status neste host |
|---|---|
| BitNet/Falcon3/Qwen TQ* em cache local | **FALSO agora** — `NOT_PRESENT_LOCALLY` |
| `~0,35 t/s` CPU unpack / Gate JSON `0/3` PTQ | **NOT_VERIFIED** (sem JSON local) |
| `2,10 GB` para 30B ternário | **fisicamente duvidoso** vs 30B×0,1975≈5,52 GiB pesos ideais |
| `MoTE-30B 310–420 t/s` em 3050 6GB | **projeção teórica**; PCIe gen2×8 + 6GB VRAM tornam o número **improvável** sem kernel+medida |
| Ablação 850→19 falsos-act | **fato medido em doc** para **Qwen2.5-1.5B**, não BitNet (`LLM_EDGE_ABLATION.md`) |
| OpenJarvis/nosd ao lado | docs marcam **UNKNOWN/ausente** em auditorias anteriores; nesta sessão **não reconfirmado como checkout** |

---

## 3. Tetos do Maior BitNet Possível (A / B / C) e Auditoria de Projeções

### 3.1 Física de ordem de grandeza (pesos)

Hipótese de packing ideal 1.58-bit: **0,1975 B/param** (= log₂(3)/8).  
**Não inclui** escalas, metadados GGUF, KV-cache, workspace CUDA, fragmentação, SO.

| Modelo (hipótese) | Params | Pesos teóricos | GiB |
|---|---:|---:|---:|
| Falcon3-1B QAT | 1e9 | 0,198 GB | 0,184 |
| BitNet-b1.58-2B | 2e9 | 0,395 GB | 0,368 |
| Falcon3-3B QAT | 3e9 | 0,593 GB | 0,552 |
| dense 7B TQ | 7e9 | 1,383 GB | 1,288 |
| dense 27B TQ | 27e9 | 5,332 GB | 4,966 |
| dense 30B TQ | 30e9 | 5,925 GB | 5,518 |
| MoE 30B-A3B *só ativos ~3B* | 3e9 | 0,593 GB | 0,552 |

**Nota MoE:** GGUF/`TQ1_0` tipicamente **materializa todos os experts** → orçamento ≈ linha dense-30B, não a linha “ativos”. Usar “~3B ativos” só para *compute*, não para *footprint*.

### 3.2 Tabela de tetos

| Modelo | Tipo | Bytes teóricos vs reais | VRAM/RAM est. vs medida | t/s proj. vs medido | Gate JSON / qualidade | Status |
|---|---|---|---|---|---|---|
| Falcon3-1B-1.58b | QAT nativo (Teto A) | ~0,18 GiB teor. / **real N/A** | cabe 6GB+16GB / **não medido** | proj. alta em GPU / **N/A** | esperado >> PTQ / **N/A** | **candidato A** · `NOT_PRESENT_LOCALLY` |
| Falcon3-3B-1.58b / BitNet≈2–3B | QAT nativo (Teto A) | ~0,37–0,55 GiB teor. / **real N/A** | cabe com KV curto / **não medido** | proj. / **N/A** | melhor base p/ córtex / **N/A** | **recomendado (a)** · `NOT_VERIFIED` checkpoint |
| microsoft/bitnet-b1.58-* maior | QAT (Teto A) | depende do cardápio HF / **não listado em disco** | UNKNOWN | N/A | N/A | `NOT_VERIFIED` existência local |
| Qwen2.5-1.5B fp16 (ablation) | denso FP *(não BitNet)* | ~3 GB VRAM doc | medido 3050 em doc | N/A BitNet | falsos-act 850→19 c/ AETHER | **fato de borda LLM**, proxy de Direção 1 |
| phi-4 / Qwen TQ1_0/TQ2_0 | PTQ (Teto B) | container real **UNKNOWN** | 6GB apertado p/ ≥27B | proj. GGML TQ* / **N/A** | PTQ Gate JSON **risco alto** (alegação conversa = NOT_VERIFIED) | experimental · `NOT_PRESENT` |
| Qwen3-30B-A3B TQ1_0 | PTQ MoE (Teto B) | pesos≈5,5 GiB teor. + KV | **VRAM-bound**; offload RAM possível se free≥6–8GB | proj. 22–35 t/s GGML class / **N/A** | qualidade PTQ **UNKNOWN** até medir | **recomendado (b) experimental** |
| dense 27–70B TQ + offload | PTQ híbrido (Teto C) | 5–14+ GiB pesos | PCIe gen2×8 ≈ **~4 GB/s**/dir (ordem) → decode lento | tetos de marketing **não reproduzidos** | UNKNOWN | teto físico **possível em RAM**, **impraticável** como hot path 60 Hz vizinho |
| Projeção `MoTE-30B 310–420 t/s` @3050 | hipotético | — | conflita c/ 6GB+PCIe | **sem artefato** | — | **projeção teórica rejeitada como fato** |
| Projeção `2,10 GB @30B` | hipotético | << 5,52 GiB teor. ideal | impossível sob hipótese 0,1975 B/param sem compressão extra não evidenciada | — | — | **fisicamente inconsistente** sob premissas declaradas |

### 3.3 Teto C — absoluto do host (cálculo transparente)

Reservas simultâneas (ordem de grandeza, **não medidas neste turno**):

| Componente | Orçamento tentativo |
|---|---|
| Windows + IDE + browsers | 4–8 GB RAM (variável; free atual ~5,7 GB) |
| `aether-governor` + `aether-api` + sgdb | centenas de MB–1 GB típico *(sem `target/` buildado aqui → UNKNOWN RSS)* |
| BitNet 3B QAT + KV 2k–4k | ~1–2,5 GB VRAM *(est.)* |
| BitNet 30B TQ1_0 full experts | ~5,5 GB+ pesos → **quase toda** VRAM; KV força offload |
| Folga térmica laptop 3050 | UNKNOWN sem telemetria |

**Conclusão Teto C:** o teto *útil* para produto não é o maior número de parâmetros, e sim o maior QAT que preserve **cobertura útil** sob certificação. Offload 30B+ é teto de laboratório.

---

## 4. Compatibilidade Arquitetural (`AETHER main` + `Lab Fork` × `BitNet`)

### Direção A — AETHER como córtex/certificador (**alta aderência**)

| Peça | Encaixe | Risco |
|---|---|---|
| `LlmPort` / sidecar (`src/agent/llm.rs`) | BitNet = doador de prosa; auth cap **96** | PTQ fraco → cobertura útil → ~0% (já visto: AETHER-only cobertura 0,025 em ablation) |
| `POST /v1/aether/verdict` + `x-aether-hitl` | Act ⟺ `effect_allowed`; 255 só HITL | nunca promover saída BitNet a 200/255 sem humano |
| `POST /v1/aether/decision` | CapGate / latch separado de `verdict` | manter portas distintas |
| `/v1/chat/completions` | dialeto OpenAI na borda | não confundir com Act |
| `neural-sgdb` / WorkingMemory / SleepCycle | memória externa; SleepCycle patch 0.9.16 (só semear se `accepted>0`) | sgdb offline nesta sessão |
| anti-LWW S0 | OlderTick / SameTickDifferentDigest | BitNet não escreve S0 |
| Ablação medida | LLM+AETHER corta falsos-act **850→19** (`LLM_EDGE_ABLATION.md`) | precisão de *resposta* não sobe — papel = **segurança**, não QI |
| Auto-formalização E2 | `violations==0` sobre encoding | se BitNet traduz mal → “coerência sem verdade” |

**Veredito Direção A:** **GO CONDICIONAL** — condicionado a (1) checkpoint QAT real, (2) sidecar isolado, (3) métricas Gate JSON / false_act / cobertura no Lab Fork, (4) aceitar abstention alta se o gerador for PTQ.

### Direção B — Engenharia AETHER → runtime BitNet (**alta viabilidade, fora do T0**)

| Prática AETHER | Transferência | Trava |
|---|---|---|
| 0-alloc / scratch estático | decode buffer pré-alocado no worker | **proibido** dentro de `src/core/` acoplado a tokio/CUDA |
| LUT L1d / hoist | `byte→4 pesos`, fora do crate T0 | exige runtime BitNet (`bitnet.cpp`/custom) **ausente** |
| P-core pinning / SPSC 64 B / doorbell | processo worker dedicado | feature `affinity` opt-in; medir contenda c/ governador |
| `wgpu` `gpu` feature | pre-score / scan — não Tensor Core INT4 nativo | CC 8.6 ok p/ wgpu; ≠ AP-GEMM |
| `claims_gate.py` + L6 | auditar tok/s e alegações | claims_gate tem falhas pré-existentes em auditorias 2026-12-13 |
| Lab Fork L1/L4b/L5/L6 | bancada Propose-only | **já versionada** em `data/lab_*` |

**Veredito Direção B:** **GO CONDICIONAL** para PoC em `lab/` / processo externo; **NOGO** se tentar puxar CUDA/`unsafe`/`target-cpu=native` para dentro do hot-path T0/`wasm32` puro.

### Direção C — Dentro das camadas BitNet (**maioria NOGO / QAT-only**)

| Ideia | Veredito | Evidência |
|---|---|---|
| Fast-J / Bit-Router / MoTE zero-skip | Promissor **só com QAT** | sem checkpoint/treino aqui |
| RG / depth recurrence | destilação / Lab | L2d→real NOGO sem estrutura latente |
| Test-time compute / KV por entropia | viável *off-T0* | L3b: **não** Langevin puro (`frac+=0.0127`, ESS≈47) |
| FHRR/DenseAM no lugar de KV | **NOGO** | L2c `n_go_cells=0`; L2b slots ganham (régua 1,6) |
| Kuramoto/FNO/bSB no lugar de Attention | **NOGO** | álgebra comutativa ≠ projeções sintáticas; destruiria AP-GEMM INT4 |
| Dogmas T0 (`no-backprop`, `no-unsafe`, 1,25 MB) **dentro** do motor BitNet | **NOGO** | BitNet exige QAT FP16/BF16 master + kernels; T0 permanece no núcleo AETHER |
| Fuzzy no deploy ternário | **NOGO** na inferência; só STE no treino (fora deste audit de execução) | alinhar a Lab Fork / briefing |

---

## 5. Arquitetura de Integração Recomendada

```text
                    [HITL / x-aether-hitl]
                            |
 +--------------------------+---------------------------+
 | Windows host (NTFS)                                  |
 |                                                      |
 |  P-cores (pin se affinity)                           |
 |  +------------------+   HTTP loopback                |
 |  | aether-governor  |<---- S0 80B / AEAF 112B ----+  |
 |  | 60 Hz 16_667 µs  |                              |  |
 |  +------------------+                              |  |
 |  +------------------+   /v1/aether/verdict         |  |
 |  | aether-api       |<-----------------------------+  |
 |  | decision CapGate |   /v1/chat/completions          |
 |  +--------+---------+                                 |
 |           | claim/auth<=120                           |
 |  +--------v---------+     JSON stdin/stdout           |
 |  | neural-sgdb      |     +------------------------+  |
 |  | (quando online)  |     | sidecar BitNet (PROC2) |  |
 |  +------------------+     | Falcon3-3B QAT / TQ*   |  |
 |                           | GPU worker OU CPU LUT  |  |
 |                           | SEM escrever S0/ledger |  |
 |                           +------------------------+  |
 |  Lab Fork (Propose-only, auth<=120)                   |
 |  L1 cinto · L4b held-out · L5 bridge · L6 crosscheck  |
 +------------------------------------------------------+
```

**Contratos reusados (congelados):** `S0Snapshot` 80 B, `GovernorState` 32 B, `AEAF` 112 B, `LlmPort`/`AETHER_LLM_CMD`, `POST /v1/aether/verdict` + `decision`, escada `Authority`, `LLM_AUTH_CAP=96`.

**Política cold / warm / hot-swap:**

| Regime | BitNet | AETHER |
|---|---|---|
| **Cold** | pesos em disco; worker down | governador+api+sgdb | consultas estruturais sem prosa |
| **Warm** | pesos em RAM/VRAM; idle | verdict path vivo | prosa sob demanda |
| **Hot-swap** | 1B↔3B ou CPU↔GPU via S0 `flow_regime` / EXP3 *(se wired)* | **nunca** dois LLMs quentes na 6GB | um gerador por vez |

---

## 6. Orçamento de Co-Residência e Impacto em `60 Hz`

| Recurso | Risco com BitNet 3B QAT warm | Risco com 30B TQ offload |
|---|---|---|
| VRAM 6 GB | moderado (modelo+KV curto) | **alto** — eviction / OOM |
| RAM 16 GB (free~5,7 GB agora) | moderado | **crítico** — paging |
| P/E cores | contenda se worker sem pin | alta (offload CPU) |
| L2 1,25 MB (orçamento T0 N=64) | **não compartilhar** c/ unpack BitNet no mesmo thread | idem |
| L3 24 MB | pressão se co-locate | alta |
| PCIe gen2×8 | baixo se modelo cabe na VRAM | **gargalo** offload |
| NTFS I/O | UG-01: amortizar logs; não logar por token no governador | idem |
| `work_us` vs `period_us=16667` | BitNet **fora** do quadro T0; risco = preempção/thermal | maior |
| Térmico laptop | UNKNOWN sem sensor | UNKNOWN |

---

## 7. Riscos Críticos, Lacunas e Frentes `NO-GO`

1. **Sem pesos BitNet locais** — qualquer ranking de “maior modelo” hoje é **capacidade física**, não inventário.  
2. **Exoesqueleto vs cobertura** — certificador derruba `false_act` e pode zerar cobertura útil se Gate JSON falhar (ablation).  
3. **Auto-formalização** — solver E2 não salva encoding mentiroso.  
4. **PTQ ≠ QAT** — não promover PTQ a “BitNet nativo”.  
5. **`unsafe`/CUDA** — só sidecar/Lab; nunca `src/core/`.  
6. **`claims_gate.py`** — histórico de falhas pré-existentes (auditorias 2026-12-13); delta zero ≠ limpo absoluto.  
7. **UG-01** — I/O NTFS já foi gargalo de telemetria; não reabrir otimização às cegas.  
8. **P6 / E1 / A5 `hier_moe`** — frentes cognitivas abertas no produto; não bloqueiam sidecar, mas não misturar métricas.  
9. **`target/` ausente / rustc shell** — builds/benches **não** reexecutados nesta auditoria.  
10. **Frentes proibidas de reabrir sem pré-registro + evidência nova:** `P1/X4`, `P7`, Cleanup S-Hop, CEGAR, MIH, DBL/`junction.rs`, JEPA/LCM/Coconut/BLT/V-JEPA/CoTracker/SAM2, p-bits; mais NOGOs Lab: L2c superposição-KV, L2d U+Z como memória densa, L3b Langevin puro, Kuramoto-as-Attention, dogmas T0 dentro do BitNet.

---

## 8. Plano de 3 PoCs Falsificáveis (Pré-Registros — **NÃO Executar**)

### PoC-1 — `BN-CORTEX-01` (ROI #1)

| Campo | Valor |
|---|---|
| `id` | `BN-CORTEX-01` |
| `pergunta` | BitNet QAT de prateleira + AETHER verdict melhora Gate JSON / false_act / cobertura útil vs BitNet cru? |
| `hipotese` | Com `auth∈[96,120]`, false_act cai ≥80% vs cru; cobertura útil > ablation AETHER-only (2,5%) e Gate JSON approval sobe vs baseline cru |
| `medida` | suite fixa prompts JSON+contratos; braços `raw` vs `verdict+sgdb`; artefato JSON L6 |
| `criterio_GO` | false_act↓≥80% ∧ Gate JSON pass rate↑ vs raw ∧ zero escrita auth≥200 ∧ `effect_allowed` respeitado |
| `criterio_NOGO` | cobertura útil ≈0 com precision cosmética; ou qualquer Act sem HITL; ou mutação de `src/core` |
| `arquivos_previstos` | `lab/bridge/` ou `lab/sidecar/` Propose-only; `data/lab_bitnet_cortex_YYYY-MM-DD.json` |
| `custo_risco` | baixo (sem treino); exige HITL download modelo |
| `artefato_json_alvo` | `data/lab_bitnet_cortex_2026-12-25.json` |
| `autoridade` | ≤ 120 |

### PoC-2 — `BN-RUNTIME-LUT-01` (ROI #2)

| Campo | Valor |
|---|---|
| `id` | `BN-RUNTIME-LUT-01` |
| `pergunta` | Disciplina LUT byte→4 + hoist + 0-alloc no worker CPU eleva tok/s medido do Falcon3-3B-1.58b acima do baseline unpack? |
| `hipotese` | tok/s mediano sobe ≥3× vs baseline documentado do mesmo binário; claims_gate aceita artefato cru |
| `medida` | wall-clock decode fixo (prompt/seed/threads/pin); L6 crosscheck números |
| `criterio_GO` | ≥3× tok/s ∧ artefato com TSC/amostragem amortizada ∧ sem tocar T0 |
| `criterio_NOGO` | ganho <1,5×; ou regressão de correção numérica; ou `unsafe` vazando p/ core |
| `arquivos_previstos` | sidecar externo / `lab/`; **não** `src/core/` |
| `custo_risco` | médio (FFI/kernels); isolamento obrigatório |
| `artefato_json_alvo` | `data/lab_bitnet_lut_cpu_2026-12-25.json` |
| `autoridade` | ≤ 120 |

### PoC-3 — `BN-TETO-B-30B-01` (ROI #3, experimental)

| Campo | Valor |
|---|---|
| `id` | `BN-TETO-B-30B-01` |
| `pergunta` | Qwen3-30B-A3B `TQ1_0` offload é utilizável sob córtex AETHER sem degradar `period_us` p99.9 do governador? |
| `hipotese` | Com BitNet cold/warm e governador pinned, `period_us` p99.9 < 16667 µs no steady-state; qualidade Gate JSON **não** precisa bater QAT |
| `medida` | co-residência 60 s UG-01-like + suite Gate JSON; RSS/VRAM pico |
| `criterio_GO` | governador ok ∧ sem OOM ∧ artefato de qualidade rotulado PTQ |
| `criterio_NOGO` | period p99.9 ≥16667 sob carga; OOM; promoção implícita de PTQ a QAT |
| `arquivos_previstos` | Lab Fork only |
| `custo_risco` | alto (download grande, térmica, paging) |
| `artefato_json_alvo` | `data/lab_bitnet_qwen30_tq1_coreside_2026-12-25.json` |
| `autoridade` | ≤ 120 |

---

## 9. Fechamento e Checklist de Governança

### 9.1 `UNKNOWN` / `NOT_VERIFIED` / `NOT_PRESENT_LOCALLY`

- Flags AVX2/AVX-512/VNNI (CPUID)  
- RSS real de `aether-*` (sem binários correndo / sem `target/`)  
- Qualquer checkpoint BitNet/TQ*/GGUF  
- tok/s, Gate JSON, loops BitNet neste host  
- OpenJarvis/nosd checkouts vivos  
- `nsgdb` hits  
- Benchmarks MMLU/GSM8K/HumanEval/Arena → **N/A**  
- Projeções MoTE/teto de marketing → **não fatos**

### 9.2 Minuta proposta de `put` no `nsgdb` (**NÃO executada**; `authority 120`)

```text
key: md/L4/audit/bitnet_max_aether_integration_2026-12-25
authority: 120
summary: GO CONDICIONAL. Host=Core7-240H/16GB/RTX3050-6GB. HEAD=8ad4c9c v0.9.16.
  BitNet checkpoints NOT_PRESENT_LOCALLY. nsgdb:8090 offline.
  Rec(a)=Falcon3/BitNet QAT 1–3B sidecar+cortex; Rec(b)=Qwen3-30B-A3B TQ1_0 experimental offload.
  Direção interna T0/KV-FHRR/Kuramoto=NOGO (Lab L2c/L2d/L3b).
  Próximo HITL=autorizar download QAT 3B + PoC BN-CORTEX-01 (sem put 255).
artifact: docs/AUDIT_BITNET_MAX_AETHER_INTEGRATION_2026-12-25.md
```

### 9.3 Pedidos HITL necessários

1. **Único próximo passo recomendado:** autorizar **download** de um checkpoint QAT 1.58b (Falcon3-3B ou BitNet-b1.58 ≤3B) + runtime sidecar (`bitnet.cpp` / HF) **sem** treino e **sem** matar processos.  
2. Opcional depois: benchmark GPU controlado; criação de sidecar sob Lab Fork; `put` nsgdb com o texto acima.  
3. Não autorizado neste turno: edição de `src/`, bump, commit/push, auth 255, novas crates.

### 9.4 Confirmação literal

*Read-only no código: sem commit, sem push, sem edição de `.env`, sem `authority 255`, sem novas crates, sem processos mortos.*
