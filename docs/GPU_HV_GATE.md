# Gate `GPU-HV` — varredura Hamming exata em VRAM

> **Status:** especificação proposta (2026-12-08). **T2 apenas**; nunca no T0 de 60 Hz.
> **Pré-requisito:** decisão do G3b (`docs/E2_OPTIMIZATION.md`).

## 1. Objetivo

Provar que o top-k Hamming **exato** sobre o `HvBank` residente na VRAM é
correto, determinístico, rápido e cabe no orçamento de 6 GB, com fallback CPU.
Não substitui o LSH: é o caminho de exatidão em escala no T2.

## 2. De onde vem "1,28 GB por consulta"

Um átomo tem `D = 10.240` bits = **1.280 bytes**. O banco de 1M átomos ocupa
`1M × 1.280 B = 1,28 GB`. A busca exata compara a consulta com **todos** os
átomos, então o kernel precisa ler o banco inteiro uma vez por passe. Isso é
**custo de banda de memória**, não alocação nem PCIe:

```text
1,28 GB / ~200 GB/s (banda da VRAM) ≈ 6,4 ms por passe
```

O popcount em si é barato (~160M operações, dezenas de µs); o tempo é ~99%
banda. Em 100k, o banco é 128 MB → ~0,6 ms por passe.

**Amortização obrigatória:** processar `Q` consultas por passe. Cada palavra do
átomo é lida uma vez e comparada com `Q` consultas (Q acumuladores por átomo).
O custo do banco por consulta cai para `1,28 GB / Q`; com `Q = 16`, ~0,4 ms de
varredura por consulta em 1M. O readback de distâncias (`Q × 4 MB`) ou um top-k
parcial na GPU passa a ser o próximo gargalo.

## 3. Desenho do kernel

1. Banco sobe uma vez como `vec2<u32>` (WGSL não garante `u64`; `countOneBits()`
   existe para `u32`).
2. Um workgroup por bloco de átomos; cada thread trata um átomo e acumula `Q`
   distâncias (`u32`).
3. Consultas em `Q` palavras de 64 bits, mantidas em shared/registradores.
4. Distâncias vão para um buffer `[Q, n]`; seleção top-k **na CPU** por inserção
   ordenada com desempate por `key` (determinístico). Top-k parcial na GPU é
   otimização futura.
5. Fallback: sem adaptador, caminho CPU atual (LSH ou exato).

## 4. Orçamento de VRAM (6 GB)

| Componente | 100k | 1M |
|---|---:|---:|
| Banco HV | 128 MB | 1,28 GB |
| Distâncias (`Q=16`) | 6,4 MB | 64 MB |
| Consultas + staging | ~2 MB | ~16 MB |
| Doador Qwen3 (se co-residente) | 1,2 GB | 1,2 GB |
| **Total** | ~1,4 GB | ~2,6 GB |
| **Margem** | >4,5 GB | >3,4 GB |

Teto do gate: **pico ≤ 4,5 GB**.

## 5. Subitens, goal e teste

| ID | Goal | Teste | Kill |
|---|---|---|---|
| HV-0 ambiente | adaptador GPU disponível | `nvidia-smi` + adapter wgpu/CUDA | sem GPU = NO-GO ambiental |
| HV-1 correção | 100% de igualdade com a CPU | 200 consultas em 10k e 100 em 100k: mesmo conjunto `(dist,key)` top-10 | divergência não explicada por empate |
| HV-2 latência 100k | p99 ≤ 1 ms/consulta (lote de 16) | banco residente, 200 consultas | p99 > 1 ms |
| HV-3 latência 1M | p99 ≤ 2 ms/consulta (lote de 16) | idem | p99 > 2 ms |
| HV-4 speedup | ≥ 5× vs CPU exata em 1M | mesmo host e consultas | < 3× |
| HV-5 determinismo | 100 repetições idênticas | bit-a-bit + desempate por chave | qualquer variação |
| HV-6 VRAM | pico ≤ 4,5 GB | telemetria da GPU | acima do teto |
| HV-7 produto | fallback CPU; feature off; T0 intacto | `cargo test --release --features gpu` + bench T0 | p99 do T0 muda |

## 6. Artefato

`target/aether_gpu_hv.json`:

```json
{"host":"...","gpu":"RTX 3050 6GB","driver":"...","bank_atoms":1000000,
 "batch_q":16,"vram_peak_mb":2610,"p50_us_per_query":700,"p99_us_per_query":1800,
 "speedup_vs_cpu":6.2,"recall_exact":1.0,"deterministic":true,"fallback_cpu":true}
```

## 6.1 Resultado do probe torch (2026-12-08)

`tools/gpu_hv_probe.py` no banco de 100k (RTX 3050 6GB, torch 2.14.1+cu126):

| Medida | Valor |
|---|---:|
| divergências top-10 vs CPU | **0** (correção GO) |
| p50 por consulta | **46,8 ms** |
| p99 por consulta | **52,4 ms** |
| pico de VRAM | **243 MB** |

Diagnóstico (medido): `xor` de 128 MB = 2,87 ms (~90 GB/s); `sum(dim=1)` = 17,4 ms;
matmul 4096³ = 32,5 ms (4,2 TFLOPS). O gargalo é a **falta de fusão** do torch:
~5 passadas de popcount sobre 128 MB + redução lenta por linha. O banco lido uma
vez custaria ~1,4 ms a 90 GB/s; com lote `Q=16`, ~0,09 ms/consulta de leitura.

**Conclusão:** a correção e o orçamento de VRAM passam no protótipo; a latência
**não** passa sem um kernel fundido (wgpu/WGSL), que lê o banco uma vez e
acumula em registradores/shared. O probe torch valida o desenho, não certifica
HV-2/HV-3.

### Kernel WGSL fundido (2026-12-08)

`src/core/gpu/hv_scan.rs` + `hv_scan.wgsl` (feature `gpu`, T2):
banco transposto *word-major* na subida (leitura coalescida), cada thread trata
um átomo e acumula até 16 consultas em registradores, top-k determinístico na
CPU. O device agora pede ao adapter os limites suportados (o default de 128 MiB
de binding não comporta 1M átomos).

| Medida (RTX 3050 6GB) | Valor |
|---|---:|
| HV-1 correção (257 átomos × 4 consultas) | exata, 0 divergências |
| HV-5 determinismo (2 varreduras idênticas) | idênticas |
| HV-2 · 100k, lote 16 | **177–210 µs/consulta** → GO |
| HV-3 · 1M, lote 16 | **1,33–1,50 ms/consulta** → GO |
| HV-4 · CPU exata (1 thread, 1 consulta em 1M) | 59,2 ms → **speedup 39,4×** → GO |
| HV-6 · VRAM em 1M (limite analítico) | ~1,4 GB (banco 1,28 GB + distâncias/staging 128 MB) ≤ 4,5 GB → dentro do teto |
| HV-7 produto | feature off por default; fallback é o caminho CPU do `HvBank`; nada no T0 |

## 7. Riscos

| Risco | Mitigação |
|---|---|
| WGSL sem `u64` | `vec2<u32>` + `countOneBits` |
| Readback domina em 1M | top-k parcial na GPU + merge determinístico |
| Driver/wgpu sem adaptador | fallback CPU; NO-GO ambiental registrado |
| VRAM compartilhada com o doador | teto de 4,5 GB e descarga do doador antes do banco grande |
| Concorrência com T0 | gate explícito: p99 do quadro inalterado |

## 8. O que este gate **não** é

- Não reabre o MIH: a GPU torna o índice desnecessário no T2.
- Não melhora o CEGAR: o trabalho por estratégia não muda.
- Não é ganho de QI: é infraestrutura de medição e de memória exata.
