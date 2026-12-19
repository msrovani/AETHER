# Ablação da borda LLM × núcleo AETHER

> **Status:** harness medido (2026-12-08 completo na 3050; 2026-12-18 reduzido
> em CPU). Ver §5 e §5.2.
> Objetivo: decidir se o núcleo **contribui para inteligência** ou só para
> **segurança**, e quando a dependência do LLM pode expirar.

## 1. Modelo da borda (venv CUDA)

| Item | Escolha |
|---|---|
| Modelo | **Qwen2.5-1.5B-Instruct** (Apache-2.0) |
| Runtime | `target/py-cuda` (torch 2.14.1+cu126 + site-packages do sistema) |
| Device | RTX 3050 6 GB, fp16, batch pequeno |
| Download | `hf download Qwen/Qwen2.5-1.5B-Instruct --local-dir ~/.cache/aether-donor/qwen2.5-1.5b-instruct` |
| VRAM | ~3 GB do modelo + ~0,5 GB de contexto; **não** co-residente com o doador de embedding em lote grande |
| Fallback | CPU (lento) ou `--mock` no harness |

O `LlmPort` (`src/agent/llm.rs`) já define o contrato de sidecar: JSON em stdin
(`system`, `messages`, `max_tokens`, `style`) e texto em stdout. O
`tools/llm_edge_server.py` implementa esse contrato; o harness de ablação fala
com o modelo direto (em lote) para não recarregar pesos por chamada.

## 2. Harness

`tools/hybrid_ablation.py` sobre o L2 Wikidata (CC0):

1. **Split determinístico** dos fatos: 70% na memória do núcleo, 30% held-out.
2. **Perguntas abertas**: as cuja cadeia `(S,R1,M)`/`(M,R2,O)` usa fato held-out
   (o núcleo não pode derivar a resposta).
3. Gerador: `--generator mock` (oráculo ruidoso, testável agora) ou `qwen`.
4. Braços:
   - **LLM-only**: top-1 dos `k` candidatos;
   - **AETHER-only**: resposta só se a cadeia estiver na memória, senão abstém;
   - **LLM+AETHER**: filtra candidatos por verificação parcial (tipo da relação +
     consistência com fatos vizinhos na memória); se nada verifica, abstém.
5. Métricas por braço: **precisão**, **cobertura**, **F1**, `false_act`,
   candidatos consumidos; artefato em `target/aether_hybrid_ablation.json`.

## 3. Critério de expiração da dependência do LLM

A dependência expira quando **as três** condições abaixo valem em família
held-out, com ablação (sem o mecanismo, a curva não cai):

| ID | Linha de pesquisa | Métrica | Expira se |
|---|---|---|---|
| E1 | **G-ABD** (abdução ativa) | candidatos do gerador por tarefa resolvida ao longo de N episódios | cai ≥ 30% com acerto igual |
| E2 | **Analogia por binding** (G-ISO) | candidatos por tarefa após transferir estrutura A→B | cai ≥ 30% em B, 0 falso-act |
| E3 | **Self-model** | ECE e arrependimento da política gerar/perguntar/abster | ECE ≤ 0,1 e arrependimento < política fixa |

Expiração = E1 ∧ E2 ∧ E3. Enquanto uma falhar, o LLM (ou outro gerador) segue
necessário em domínio aberto; o que se publica é a **curva**, não a promessa.

## 4. Ordem

```text
1. rodar o harness com --generator mock (valida a lógica hoje)
2. baixar o Qwen2.5-1.5B e rodar --generator qwen no L2 Wikidata
3. separar as 3 linhas (E1/E2/E3) com seus gates
4. decidir: núcleo contribui para QI (curvas caem) ou só para segurança (precisão sobe, cobertura não)
```

## 5. Resultado medido (Qwen2.5-1.5B-Instruct, 2026-12-08)

200 perguntas abertas × 5 seeds × k=5, RTX 3050:

| Braço | cobertura `act` | precisão `act` | precisão da resposta | falsos `act` |
|---|---:|---:|---:|---:|
| LLM-only | 1,000 | 0,150 | 0,150 | 850 |
| AETHER-only | 0,025 | **1,000** | 1,000 | **0** |
| LLM+AETHER | 0,030 | **0,367** | 0,147 | **19** |

Leitura: o núcleo **corta falsos `act` de 850 para 19** (−98%) e **2,4× a
precisão de `act`**, mas **não melhora a precisão da resposta** (0,147 vs 0,150):
quando não verifica, ele propõe a resposta da borda. É o papel de
**segurança/confiança**, não de inteligência. O AETHER-only é preciso e quase
nunca cobre (2,5%). O Qwen de 1,5B é fraco no domínio (15%): modelo maior ou
prompt melhor mudaria o braço da borda, não a conclusão estrutural.

## 5.1 O instrumento de expiração (2026-12-08)
`tools/expiry_report.py` lê três artefatos e aplica E1 ∧ E2 ∧ E3.

| Linha | Artefato | Número | Evidência |
|---|---|---|---|
| E1 | `target/aether_e1_abd.json` | candidatos 15,50 → 8,10 (−48%); acerto 1,000 → 1,000 | família 3-SAT plantada |
| E2 | `target/aether_e2_binding.json` | candidatos 163 → 83 (−49%); falso-act 0; mapa isomórfico exato | B é cópia isomórfica de A |
| E3 | `target/aether_e3_selfmodel.json` | ECE 0,0485; arrependimento 8,4 vs 240,0 | política simulada |

```
E1_abd         EXPIRA     candidatos −48%, acerto 1.000→1.000
E2_binding     EXPIRA     candidatos −49%, falso-act 0
E3_selfmodel   EXPIRA     ECE 0.049, arrependimento 8.400 < 240.000?
dependência do gerador: EXPIRA
```

**Ressalva:** o veredito vale o artefato mais fraco. Hoje os três são
proxies/simulações; a leitura correta é "EXPIRA no instrumento", **não** uma
alegação de quase-QI.

### Fase 0 do harness de currículo

`examples/curriculum_harness.rs` com três braços e controle **yoked** (mesmo
tamanho de biblioteca, conhecimento irrelevante):

- plano mediana 13 → com lei **7** → yoked **13**: o ganho é conhecimento
  relevante, não tamanho de biblioteca;
- MDL sensível ao suporte: treino 5 → `held_out_err` 0,044 (rejeitado);
  treino 10 → 18 leis, 0,033 (**aceito**), mesma redução de nós;
- 0 inversões de resposta; `run_id`/host/seed no artefato.

### 5.1.1 Controle endurecido do E1 (2026-12-19)

`examples/curriculum_harness.rs` (schema `aether.curriculum/4`) mede quatro braços
por instância held-out: DPLL plano, biblioteca aprendida, **yoked** (mesmo número
de leis, variáveis permutadas e sinais sorteados) e **fresh** (sondagem da própria
instância, sem biblioteca durável). A família plantada tem n=24, m=200, treino de
15 e held-out de 45 SAT + 12 UNSAT (bloco de 8 cláusulas sobre 3 variáveis).

| Braço | Mediana (nós) | Busca | Verificação | Total |
|---|---:|---:|---:|---:|
| plano | 18,0 | 1.054 | 0 | 1.054 |
| +lei | **9,0** | 534 | 24.131 | 24.665 |
| yoked | 15,0 | 852 | 24.391 | 25.243 |
| fresh | **9,0** | 558 | 69.840 | 70.398 |

- Pareado de busca: lei×yoked **42/15/0**; lei×fresh **12/45/0**.
- Pareado de total: lei×yoked **38/12/7**; lei×fresh **57/0/0**.
- Treino da biblioteca: 13.294 nós → **break-even 16,6 instâncias** (57 medidas).
- **0 falso-act**, **0 unsound**, 57/57 respostas corretas (inclui as 12 UNSAT).
- Coloração 3 cores (12 nós, 12 held-out): plano 6,0 vs lei/yoked/fresh **5,0**;
  MDL rejeitado; pareado total lei×yoked **5/0/7** → **NO-GO** (o ganho é da
  verificação genérica, não da biblioteca).
- Probe do currículo (`examples/law_curriculum_probe.rs`, n=20): cauda
  **15,50 → 8,10**, yoked **10,10**, fresh **8,10**; custo de cauda
  2.994/3.056/8.884; **0 inversões**.

Leitura: a poda sound por verificação é **GO**; a relevância das leis contra o
yoked é **GO na família plantada**; contra o fresh a busca **empata** — o ganho é de
custo (a biblioteca funciona como cache de leis já descobertas), não de um prior
de busca melhor, e a margem é estreita depois de amortizar o treino. Não promove
autoridade.

### 5.1.2 Invariantes lineares: NO-GO de busca (2026-12-19)

`examples/invariant_arms_probe.rs` compara quatro braços na família "exatamente
um de três" (8 grupos, n=24, treino 6, held-out 6, `max_terms=3`):

| Braço | Mediana (busca) | Verificação | Total | Checagens | Confirmados |
|---|---:|---:|---:|---:|---:|
| plano | 10,0 | 0 | 58 | 0 | 0 |
| +lei | 10,0 | 33.588 | 33.646 | 762 | 48 |
| yoked | 10,0 | 11.615 | 11.673 | 762 | 0 |
| fresh | 10,0 | 260.527 | 260.585 | 13.800 | 48 |

A biblioteca descobre 127 invariantes no treino e confirma 48 aplicações; o
yoked não confirma nenhuma, então os invariantes são relevantes. Mesmo assim **a
busca não muda**: o CNF do "exatamente um" já codifica a cardinalidade (ao menos
um + pares negativos) e o invariante não acrescenta propagação. O custo é todo em
verificação; o fresh explode em descoberta. `0 unsound`, 6/6 resolvidas, duas
execuções bit-a-bit (`sha256 181FF17B…`).

Leitura: invariantes lineares são certificado/compressão, não acelerador de busca
nesta classe; a biblioteca durável segue como cache.

### 5.1.3 Transferência G-ISO com controles (2026-12-19)

`examples/transfer_arms_probe.rs` aprende 20 leis em 10 instâncias de A (3-SAT
plantado, n=20, m=200), projeta por uma permutação conhecida nas 10 instâncias
**held-out** de A (nunca vistas) e compara quatro braços:

| Braço | Mediana | Busca | Sonda | Verificação | Total | Confirmadas |
|---|---:|---:|---:|---:|---:|---:|
| plano | 13,0 | 155 | 0 | 0 | 155 | 0 |
| transferida | **7,0** | 73 | 0 | 2.907 | 2.980 | 195/200 |
| yoked | 11,0 | 109 | 0 | 2.948 | 3.057 | 97/200 |
| fresh | **7,0** | 73 | 5.886 | 2.847 | 8.806 | 195/195 |

- Pareado de busca: transferida×yoked **10/0/0**; transferida×fresh **0/10/0**.
- `0 unsound`, 10/10 resolvidas; sonda de treino em A: 5.668 nós (amortizada).
- Veredito: busca estrita **NO-GO** (empata com fresh); custo total **GO**.

Leitura: a transferência estrutural é real (bate o yoked em todas as instâncias,
195/200 leis confirmadas em B held-out), mas não supera a sondagem fresca em
busca; ela economiza a descoberta. É o terceiro mecanismo independente a
confirmar a mesma leitura: biblioteca durável = cache de estrutura, não prior de
busca.

## 5.2 Reexecução 2026-12-18 (reduzida: 200 × 1 seed, Qwen em CPU)

A corrida completa (200 × 5 seeds) não cabe nesta máquina (torch CPU; estourou 1 h).
Com 1 seed, Qwen2.5-1.5B em CPU e o braço novo de voto:

| Braço | cobertura `act` | precisão `act` | precisão da resposta | falsos `act` |
|---|---:|---:|---:|---:|
| LLM-only | 1,000 | 0,160 | 0,160 | 168 |
| AETHER-only | 0,025 | **1,000** | 1,000 | **0** |
| LLM+AETHER | 0,030 | **0,500** | 0,165 | **3** |
| Voto (borda) | 0,975 | 0,169 | 0,165 | 162 |

Leitura: repete a conclusão estrutural de 2026-12-08. O núcleo **não** aumenta a
cobertura (3%, idêntico ao registrado) e sim a precisão de `act` (0,500 vs
0,160), cortando falsos `act` de 168 para 3. A verificação por vizinhança na
memória melhorou a precisão do híbrido (0,367 → 0,500) e reduziu os falsos
(19 → 3). O braço de voto "racha" a cobertura (97,5%), mas **não** a precisão:
os erros do modelo são correlacionados e a maioria não os filtra. Nenhum
mecanismo medido elevou a cobertura verificada pelo núcleo.

Artefato: `data/aether_hybrid_ablation.json`.

## 6. Riscos

- A tarefa de mundo fechado não separa os braços (o núcleo já resolve); por isso
  o split held-out é obrigatório.
- O Qwen no CPU/GPU é ruidoso; 5 seeds e IC95, ou declarar.
- Se o híbrido só aumenta precisão às custas da cobertura, é **segurança**, não
  inteligência — e isso deve ser dito assim.
