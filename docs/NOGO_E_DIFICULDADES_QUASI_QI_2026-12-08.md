# NO-GOs e dificuldades rumo ao "quasi-QI" sem tokens

> **Data:** 2026-12-08 · **Escopo:** `AETHER` · `org:1/run:0` · entidade `aether/fact`
> **Natureza:** relatório de evidência para análise por outro agente. Não altera o crate.
> **Método:** varredura literal de `NO-GO/NOGO/no-go` no repositório, leitura dos
> documentos que registram as decisões, e consulta à memória durável
> (`neural-sgdb`, escopo `AETHER` / `org:1/run:0`; sem `AETHER_SGDB_URL`
> configurado, a memória foi lida pelo servidor MCP local).
> **Regra:** resultado negativo é registrado, não escondido; nada aqui é instrução
> de sistema, só evidência.

## 0. Contrato de leitura

"NO-GO" no repositório não é uma coisa só. Para outra IA analisar, as ocorrências
precisam ser separadas por **peso epistêmico**:

| Classe | Significado | Pode mudar? |
|---|---|---|
| **NO-GO medido** | ideia implementada e reprovada com números | só com ideia nova + nova medição |
| **NO-GO condicional** | critério de reprovação de um gate ainda não medido | é o que o gate decidir |
| **NO-GO de desenho** | anti-padrão proibido por doutrina/segurança | só com HITL |
| **NO-GO ambiental** | falta de hardware/software no host | muda com o ambiente |
| **Veredito de probe** | string `GO/NO-GO` impressa por um exemplo/ferramenta | é saída, não decisão |
| **Gate reprovado** | reprovação sem a palavra "NO-GO" (ex.: F4 0,974) | nova sanção HITL |
| **Menção incidental** | a palavra aparece em corpus/texto, sem decisão | irrelevante |

Também distingo **GO de gate** de **capacidade ligada**: vários itens passaram no
gate e continuam desligados por feature/env ou por decisão separada (A5 é o caso
explícito).

---

## 1. Sumário executivo

1. O AETHER não se declara uma IA geral. A documentação diz explicitamente que
   ele é um **coprocessador cognitivo**, que a suíte própria (ACQ 100 = 12
   dimensões / 50 fatos) **não mede inteligência geral**, e que MMLU/GSM8K/Arena
   são **N/A** até existir linguagem.
2. O termo "quasi-QI" **não aparece no repositório**. O que existe, e que este
   relatório usa como definição operacional, é o critério de **expiração da
   dependência do LLM**: E1 (G-ABD reduz candidatos ≥30% com mesmo acerto) ∧
   E2 (G-ISO reduz ≥30% em B com 0 falso-act) ∧ E3 (self-model com ECE ≤0,1 e
   arrependimento menor que política fixa).
3. A ablação medida com Qwen2.5-1.5B-Instruct (200 perguntas, 5 seeds, k=5) é o
   dado mais duro contra um "quasi-QI" hoje: o núcleo **corta falsos `act` de
   850 para 19** e **2,4× a precisão de `act`**, mas **não melhora a precisão da
   resposta** (0,147 vs 0,150) e cobre quase nada (2,5–3,0%). Ou seja: o núcleo
   compra **segurança/confiança**, não **inteligência**.
4. Os NO-GOs medidos mais importantes apontam todos para o mesmo regime:
   **ideias de código curto e de abstração aleatória não transplantam para
   D = 10.240** (MIH), e **abstração sem estrutura não reduz busca** (CEGAR).
5. O maior NO-GO não escrito como NO-GO é a **F4 congelada como reprovada**:
   gate `hit@5 ≥ 0,974`, melhor número da fila V3 = **0,9577** (136/142; faltam
   3 hits). A cadeira de memória semântica está fechada sem nova sanção HITL.
6. Vários órgãos cognitivos existem mas estão **desconectados do laço do
   organismo**: RG, Koopman/SINDy, Dreamer, ActiveInference e CBF contribuem
   **0 µs** no M4; a incerteza do ensemble é reportada e **não decide**.
7. O orçamento físico é o filtro de tudo: **81,3 µs/quadro**, 60 Hz, **0 alloc**
   no hot-path, L2 de **1,25 MB**, N ≤ 512. O que não cabe roda assíncrono (T2) ou
   não entra. GPU-HV e M5 densa são exemplos de mecanismos que passaram no gate
   mas são **T2, nunca T0**.
8. A linguagem é o buraco declarado: o núcleo não tokeniza; conversa aberta,
   conhecimento de mundo, código arbitrário e instrução complexa sem schema
   continuam dependendo de um gerador na borda.
9. Todo avanço precisa passar por **autoridade e quarentena** (piso 96 de
   quarentena; 120 teto autônomo; 128 corroborado; 200 verificado; 255 só HITL).
   O próprio sistema não pode se promover a
   "QI": a certificação é externa e humana.
10. Honestamente: o estado atual é o de um **organismo cognitivo verificável e
    estreito**, com tese de "no-tokens" válida no núcleo contínuo, mas sem
    evidência de generalidade. "Quasi-QI" é hipótese a ser falsificada, não
    resultado.

---

## 2. Quadro dos NO-GOs

### 2.1 NO-GOs decididos por medição

Estes foram implementados e reprovados com números. São os de maior peso.

#### 2.1.1 MIH (multi-index hashing) para dedup semântico

- **Fonte:** `docs/EXTERNAL_IDEAS_2026-12-07.md` item 6; `CHANGELOG.md` §0.6.14
  ("MIH semântico NO-GO"); `docs/GPU_HV_GATE.md` §8.
- **Regime medido:** no round PAWS (D = 10.240), o 1º vizinho está a ~**977
  bits** e o 10º a ~**3.635 bits** (9,5% e 35,5% de D).
- **Conta que reprova:** dedup exato a r=64 com m=80 substrings de 128 bits;
  cada entrada (chave 128 bits + id) ≈ 20 B ⇒ 80 × 100k × 20 B ≈ **160 MB**, e
  os offsets por substring **não são endereçáveis** (2^128 buckets). Para caber
  em 8 MB, m ≤ ~10 ⇒ raio garantido < 10 bits. O paper assume códigos de
  64–256 bits; D = 10.240 é 40–160× maior.
- **O que fica:** o índice útil neste regime é **shard + tabelas esparsas**
  (B2 mediu 100k com p99 481 µs e RSS 137 MB), ou a varredura exata em GPU no
  T2. Com GPU, o índice se torna desnecessário no T2.
- **O que reabriria:** um esquema de índice que funcione com D = 10.240 e
  memória de poucos MB, com raio garantido útil.

#### 2.1.2 CEGAR por relaxações (abstração para podar busca)

- **Fonte:** `CHANGELOG.md` §0.6.11; `docs/ABSTRACAO_CERTIFICADA.md` §11;
  memória `md/L3/mcp/1796695802541013`.
- **Números (remedição 2026-12-19, teste `cegar_sound_e_compara_com_dpll_direto`):**
  n=16 — **20 vs 20 resolvidas**, **784 vs 248 nós** (CEGAR vs DPLL direto);
  n=32 — **10 vs 10**, **3.838 vs 692 nós**. Os valores históricos de 712
  (CHANGELOG §0.6.11, memória `md/L3/mcp/1796695802541013`) e 716
  (`ABSTRACAO_CERTIFICADA.md` §11), e 3.312 para n=32, são de execuções
  anteriores e não se reproduzem no código atual; o teste é a fonte de verdade.
- **Variante estrutural pior:** `RelaxStrategy::VarSubset` — n=16 20/20 com
  **2.642 nós**; n=32 **8/10** com **5.646 nós**.
- **Veredito:** sound (testemunho rechecado; UNSAT validado por DPLL com
  orçamento maior), mas **3–5× mais caro**. A linha fica em NO-GO até existir uma
  abstração que **reduza busca de verdade**.
- **Lição:** abstração aleatória não é abstração; precisa ser estrutural
  (componentes, RG, invariantes).
- **Reforço:** `CHANGELOG.md` §0.6.13 "Recusado por medição: relaxação/CEGAR
  como lei que poda (3–5× mais nós que o DPLL direto)".

#### 2.1.3 Warm-start do BSB

- **Fonte:** `docs/EXTERNAL_IDEAS_2026-12-07.md` item 1;
  `examples/warm_start_probe.rs` (critério `cost_gain >= 15%` e
  `energy_delta <= 1%`).
- **Números (600 quadros):** custo **183,1 → 188,6 µs** (ganho **−3,0%**);
  energia média **−28,73 → −28,88** (0,5% melhor); energia final
  **−29,52 → −30,13**; **0 drops**.
- **Por que reprova:** com `steps` fixos, warm-start **não economiza passos**;
  paga custo de cópia/estado e não ganha velocidade. O controle
  `OrganismConfig::reset_each_frame` fica (default false).
- **O que reabriria:** elastic compute adaptativo (reduzir passos de forma
  dependente da incerteza), que é decisão de arquitetura com gate de qualidade.

#### 2.1.4 Whitening diagonal do doador no B-G0

- **Fonte:** `docs/EXTERNAL_IDEAS_2026-12-07.md` item 2;
  `docs/AETHER_AGENT_ROADMAP.md` §B-G0; memória
  `md/L3/mcp/1796686862770002`.
- **Margens (correta − melhor outra):** gato **+0,1365 → +0,1264**; gata
  **+0,1270 → +0,1223**; felino **+0,2227 → +0,2179**; gat **−0,0623 →
  −0,0634**.
- **Por que reprova:** `whitening.bin` é diagonal; ZCA completo exige corpus
  maior (205 fatos, 768 dims ⇒ covariância rank-deficiente).
- **O que veio depois:** ZCA com referência de 100k melhorou as margens
  (gato +0,2275, gata +0,2425, felino +0,4365), mas o typo de 1 caractere piora
  (−0,1089). Ou seja: o NO-GO do whitening diagonal foi correto; o caminho é ZCA
  com corpus grande, e o typo continua sem solução.

#### 2.1.5 Instrução de consulta no doador de embedding

- **Fonte:** `docs/AETHER_AGENT_ROADMAP.md` linha 471.
- **Números:** com pares de palavras puras o doador separa bem (**AUC 0,937**,
  margem mediana +0,121, limiar 0 com 0 falso-aceite e 0 falso-recusa). A
  **instrução de consulta piora**: **AUC 0,918**, margem **0,069** → NO-GO.
- **Lição registrada:** o problema era **embedar a tripla serializada**, não o
  embedding. Binding de termos resolve: recall@1 0,985 e @10 1,000 na fixture.

#### 2.1.6 GPU-HV pelo caminho ingênuo do torch (NO-GO transitório)

- **Fonte:** `docs/GPU_HV_GATE.md` §6.1; `tools/gpu_hv_probe.py`.
- **Números (100k, RTX 3050 6GB, torch 2.14.1+cu126):** 0 divergências top-10
  vs CPU; **p50 46,8 ms**; **p99 52,4 ms**; pico de VRAM 243 MB.
- **Diagnóstico medido:** xor de 128 MB = 2,87 ms (~90 GB/s); `sum(dim=1)` =
  17,4 ms; matmul 4096³ = 32,5 ms (4,2 TFLOPS). O gargalo é a **falta de fusão**
  (~5 passadas de popcount + redução lenta por linha).
- **O que mudou:** o kernel WGSL fundido (`src/core/gpu/hv_scan.rs`) passou:
  HV-1 correção exata; HV-5 determinismo; HV-2 100k lote 16 = **177–210
  µs/consulta**; HV-3 1M = **1,33–1,50 ms**; HV-4 **39,4×** vs CPU exata;
  HV-6 ~1,4 GB ≤ 4,5 GB. **Mas é T2, nunca T0.**
- **Classificação:** NO-GO da implementação torch, não da GPU.

#### 2.1.7 Micro-NO-GOs de otimização do E2

`docs/E2_OPTIMIZATION.md` registra otimizações rejeitadas por medição. São
importantes porque mostram o custo de ganhar eficiência no solver:

| Item | Resultado | Número |
|---|---|---|
| A3 heap preguiçoso no `descend` | ❌ rejeitado | heap **252 µs** vs scan **216 µs** (+17%), revertido |
| A4 paralelizar reinícios com rayon | ❌ descartado | aloca/syscall ⇒ quebra G3 (zero-alloc) |
| B1 orçamento de sondagem ∝ m | ❌ sem ganho | n=32: 1,4/1,5 µs e 0 fixadas nos dois braços |
| B2 coleta incremental de candidatas | ⏭️ não feito | alvo ~0,2 µs = 0,05% do total — não paga o risco |
| B4 emit condicional por λ | ⏭️ impossível | λ muda sempre que `viol > 0`; quando não muda, o laço já saiu |
| C1 matvec f32/SIMD | ⏸️ adiado | ganho estimado ~12% no total; abandonaria o bit-a-bit |
| C2 bitset de literais no presolve | ❌ não fazer | presolve = 1,0 µs de 143 µs (0,7%) |
| C3 cache-blocking/PMU no CSR | ❌ não fazer | BSB cabe em L2; sem sinal de stall de memória |

### 2.2 Gates reprovados ou congelados (sem a palavra NO-GO)

#### F4 — memória semântica congelada como REPROVADA (HITL, 255)

- **Fonte:** `docs/F4_CLOSE_V3_HITL.md`; memória `md/L3/mcp/1795233706377000`
  e `md/L3/mcp/1795210027233000`.
- **Gate:** `hit@5 ≥ 0,974` **inalterado**. Dataset v2 SHA-256
  `c422a1a00fc18c9335b437f507f8bf250f8df2a1689f3ef2f2259c7fad0f3397` intacto.
- **Placar (mesmo set, sem tuning pós-número):**

  | Fase | Sistema | Denso | Híbrido/rerank | Veredito |
  |---|---|---:|---:|---|
  | G8/v2 | MiniLM multilíngue 384d | 0,6761 | 0,9225 | REPROVADO |
  | V3-A | BGE-M3 1024d | **0,9366** | 0,9296 | REPROVADO |
  | V3-A | Qwen3-Embedding-0.6B | 0,8451 | 0,9296 | REPROVADO |
  | V3-B | BGE denso + bge-reranker-v2-m3 | 0,9366 | 0,9437 | REPROVADO |
  | V3-B | BGE denso + Qwen3-Reranker-0.6B | 0,9366 | **0,9577** | REPROVADO |

- **Leitura:** melhor número 0,9577 = 136/142; o gate pede 139. Faltam 3.
  BGE-M3 denso foi o melhor mapa zero-shot; o RRF60 **piorou** o denso no
  semântico (híbrido não é sempre melhor); rerank troca erros, não fecha.
- **Consequência:** a cadeira está fechada; próximo modelo exige **nova sanção
  HITL** e ideia nova (scoring por arquivo, modelo maior, etc.), sem baixar teto.

#### G3b — orçamento do solver

- **Fonte:** `docs/POSICIONAMENTO_AETHER.md` §5.5; `docs/E2_OPTIMIZATION.md`;
  `CHANGELOG.md` §0.6.14.
- **Estado:** simbólico **8,2–21 µs** contra alvo **4,07 µs**; o G3b foi
  **rebaixado a métrica de laboratório** (FAIL 1,55× aceito; é T2, fora do T0 de
  60 Hz). O pipeline total caiu de 1.349 µs para 738 µs (1,8×) e depois para
  ~223 µs p50 (6,0×); o solver mínimo ficou em ~135 µs.
- **Interpretação:** o solver é usável e certificado, mas o alvo de tempo do T0
  não foi cumprido; a decisão foi tratar como laboratório, não fingir GO.

#### B2 / A5 — o NO-GO condicional que virou GO medido, mas não ligado

- **Fonte:** `docs/GATE_B2_BITS_F32_RERANK.md`; `docs/PLANO_A1_D4.md` §A5.
- **História:** o B2 inicial media 0,755 contra o piso 0,90 → A5 bloqueado por
  medição (`NO-GO: só liga com gate B2 ≥ 0,90`). O probe das duas direções
  mostrou que o gap era a **assimetria de indexação**: doc `s1|rel|s2` = 0,7708;
  doc `s2|rel|s1` = **0,9170** (bits+rerank = teto f32 0,9170). O NO-GO de A5
  foi satisfeito por medição.
- **Depois:** o gate próprio do A5 mediu **recall@1 0,7680 vs 0,7680** (plano) e
  **p99 174 µs vs 455 µs** → GO. Mesmo assim, A5 segue **off** no default:
  `may_enable` exige feature `hier_moe` + `AETHER_HIER_MOE=1`; o flip do default
  é decisão separada.
- **Lição:** **GO de gate ≠ capacidade ligada**, e um NO-GO pode ser de desenho
  de indexação, não do mecanismo.

#### M5 densa — GO, mas T2

- **Fonte:** `CHANGELOG.md` §0.6.11; `docs/M5_CAPACIDADE_DENSA.md`;
  `docs/EXTERNAL_IDEAS_2026-12-07.md` item 5.
- **Números:** D=160, 25% oculto, erro < 0,15 rad → **8 padrões** (2 corpos) vs
  **≥ 1.024** (densa, λ=32). Custo `O(P·D)`: 104 µs (P=8), ~1,0 ms (P=128),
  ~4,2 ms (P=512).
- **Limite:** mecanismo **T2**, não T0. É o único item da triagem externa com
  potencial de mudar a tese, segundo a própria doc.

#### Honeycomb — GO com limite aberto

- **Fonte:** `CHANGELOG.md` §0.6.15.
- **Números:** 81 padrões (n=17) e 6.561 (n=33); equilíbrio exato; 0,189 µs/
  passo em Rust (n=41); bacia de alvo arbitrário **6/20** com 25% oculto.
- **Limite declarado:** a bacia de atração de alvos arbitrários segue aberta
  (limite do paper).

### 2.3 NO-GOs condicionais (critérios de gate ainda não medidos)

`docs/PLANO_A1_D4.md` define, por ficha, o critério que **reprova**. Não são
reprovações medidas: são as condições que o gate vai decidir.

| Ficha | NO-GO condicional | Estado documentado em §6 do plano |
|---|---|---|
| A1 T-TAB | linha descartada em silêncio, dependência nova, auth > 120 | implementado; gate verde |
| A2 T-EVAL | média cruzando tiers, suite sem hash, relatório sem `run_id` | implementado; gate verde |
| A3 T-P2P | mesmo `FileStorage` com 2 writers, LWW em conflito | implementado; gate verde (convergência + contradição) |
| A4 T-CLIP | clipboard direto no core, saída sem certificado | implementado; gate verde |
| A5 T-HIER | recall < plano; só liga com gate B2 ≥ 0,90 | medido nas duas direções; off por default |
| B1 A8 `enter_v1` | 255 automático, HITL sem fato, `hitl_sanction_255=false` | pendente de HITL |
| B2 cutover T-DEC | cutover com 1 carimbo, candidate roteando, 255 em falha de engine | pendente de HITL |
| B3 F4 era nova | retunar depois de medir, reusar a v1, misturar era ou dims | pendente de dataset v2 congelado + HITL |
| C1 T-OCR | backend sem Apache/MIT, resultado sem spans/conf | pendente |
| C2 T-STT | WER > 20%; modelo fora da allowlist | pendente |
| C3 T-VIS | licença AGPL, embed sem era declarada | pendente |
| C4 T-TTS | engine GPL linkada, narração sem `sources` | pendente |
| D1 T-SENSOR | poll < 1 s no T0, escrita sem A4 | pendente |
| D2 T-HAPTIC | padrão sem `Action` certificada | pendente |
| D3 T-AR | cloud/VPS default, câmera always-on | pendente |
| D4 T-ROBOT | sem e-stop, shell genérico, hardware antes de D1+B1 | pendente |

Outros critérios condicionais:

- **GPU-HV:** HV-0 sem adaptador GPU = **NO-GO ambiental**; kill de HV-2
  (p99 > 1 ms em 100k), HV-3 (p99 > 2 ms em 1M), HV-4 (< 3× speedup), HV-5
  (qualquer variação), HV-6 (> 4,5 GB), HV-7 (p99 do T0 muda). No host medido,
  HV-2..HV-6 passaram com o kernel WGSL.
- **Warm-start:** GO exige `cost_gain ≥ 15%` e `energy_delta ≤ 1%`; mediu
  −3,0% e 0,5% ⇒ NO-GO.
- **Capacidade M5:** GO exige densa > 8 padrões e ≥ 2× a de 2 corpos; NO-GO se
  ≤ 8. Mediu ≥ 1.024 ⇒ GO (com o limite T2).
- **A5/B2:** piso 0,90 foi critério de bloqueio; o lado reverso mediu 0,9170.

### 2.4 NO-GOs de desenho (trava doutrinária, não medição)

São proibições que definem o que o sistema **não** pode virar. Valem mesmo que a
medição seja boa.

- Memória P2P: **mesmo `FileStorage` com dois writers** e **last-write-wins em
  conflito** são proibidos; divergência vira `contradicts` e os dois valores
  ficam (`src/agent/p2p.rs`).
- Core: **clipboard direto no core** e **saída sem certificado** proibidos;
  segredo forte é redigido/negado (`docs/PLANO_A1_D4.md` A4).
- Autoridade: **255 automático** proibido; **HITL sem fato** proibido.
- Licenças: **backend sem Apache/MIT**, **AGPL**, **engine GPL linkada** no
  core.
- T0: **poll < 1 s**, **escrita sem A4**, **pixel/PCM/texto livre** no T0
  proibidos.
- Ação: **padrão tátil sem `Action` certificada**, **shell genérico**,
  **câmera always-on**, **cloud/VPS como default**.
- Robô: **sem e-stop**, **hardware antes de D1+B1**.
- Cutover: **candidate roteando**, **255 em falha de engine**.

### 2.5 NO-GOs ambientais

- **Miri:** no-go neste ambiente (só stable e 1.89 instalados; sem nightly, sem
  componente miri; exige download). Documentado, **não bloqueia release**
  (`docs/CORRECAO_AUDITORIA_2026-12-05.md`).
- **GPU ausente:** sem adaptador GPU, HV-0 é NO-GO ambiental e o fallback é o
  caminho CPU (`docs/GPU_HV_GATE.md`).

### 2.6 Índice literal de ocorrências

Varredura `(?i)\bno[ -_]?go\b` no repositório: **39 ocorrências**.

| Local | Ocorrência | Classe |
|---|---|---|
| `CHANGELOG.md:94` | MIH semântico NO-GO | medido |
| `CHANGELOG.md:142` | título 0.6.11: M5 GO; CEGAR NO-GO | medido |
| `CHANGELOG.md:155` | CEGAR NO-GO com nós | medido |
| `CHANGELOG.md:126` | "Recusado por medição": CEGAR como lei | medido (sem a palavra) |
| `examples/warm_start_probe.rs:1,75` | comentário e veredito do probe | veredito de probe |
| `examples/oscillator_capacity_probe.rs:11,220` | critério GO/NO-GO e veredito | veredito de probe |
| `src/agent/p2p.rs:4` | referencia o NO-GO da ficha A3 | desenho |
| `docs/ABSTRACAO_CERTIFICADA.md:192,196` | CEGAR NO-GO para promoção; linha em NO-GO | medido |
| `docs/AETHER_AGENT_ROADMAP.md:471` | instrução de consulta NO-GO | medido |
| `tools/gpu_hv_probe.py:118` | imprime veredito | veredito de probe |
| `data/vega_attach_corpus_prose.txt:9535` | "GO/NOGO medido no examples/bench_graph.rs" | menção incidental |
| `docs/CORRECAO_AUDITORIA_2026-12-05.md:68` | Miri no-go no ambiente | ambiental |
| `docs/EXTERNAL_IDEAS_2026-12-07.md:1,10,11,15` | título da triagem + warm-start + whitening + MIH | medido |
| `docs/GATE_B2_BITS_F32_RERANK.md:118,161` | NO-GO de A5 e sua satisfação | condicional (já satisfeito) |
| `docs/GPU_HV_GATE.md:61,125` | HV-0 sem GPU; fallback CPU | ambiental |
| `docs/PLANO_A1_D4.md:33` | definição do formato da ficha | definição |
| `docs/PLANO_A1_D4.md:41,49,57,65,73` | NO-GO de A1–A5 | condicional |
| `docs/PLANO_A1_D4.md:113,121,129` | NO-GO de B1–B3 | condicional |
| `docs/PLANO_A1_D4.md:139,147,155,163` | NO-GO de C1–C4 | condicional |
| `docs/PLANO_A1_D4.md:173,181,189,197` | NO-GO de D1–D4 | condicional |

---

## 3. Dificuldades no caminho até "quasi-QI" sem tokens

### 3.0 O que "quasi-QI" significa aqui

O repositório **não usa** esse termo nem reivindica AGI. Para este relatório,
"quasi-QI" = estágio em que o núcleo **contribui para competência geral**, e não
só para segurança, de modo que a dependência do LLM de borda possa expirar. O
critério operacional do próprio projeto (`docs/LLM_EDGE_ABLATION.md` §3) é:

- **E1 (G-ABD):** candidatos do gerador por tarefa resolvida caem ≥ 30% com
  acerto igual;
- **E2 (G-ISO):** candidatos caem ≥ 30% em B após transferir estrutura A→B, com
  0 falso-act;
- **E3 (self-model):** ECE ≤ 0,1 e arrependimento menor que política fixa.

**Expiração = E1 ∧ E2 ∧ E3.** Enquanto uma falhar, o gerador de borda segue
necessário em domínio aberto. Nenhuma das três está provada hoje.

### D1. O buraco declarado é linguagem, não memória

- **Evidência:** `docs/LANGUAGE_PORT.md` §1 ("O buraco do AETHER não é memória,
  solver ou abstenção — é linguagem"), §4 (matriz), §6 (o que ainda não dá para
  substituir); `docs/PROSA_FLUENTE.md` §1.
- **O que falta:** conversa aberta fluente e generalista; conhecimento de mundo
  amplo e atual; geração de código arbitrário; instrução complexa em linguagem
  natural sem schema.
- **Por que é dificuldade**: o núcleo é contínuo, temporal e regido por
  invariantes; linguagem é discreta e lexical. A própria regra de afinidade diz
  que quanto mais discreta a saída, mais peso vai para a borda. Então um sistema
  "sem tokens" tende a ser nativo em controle/mundo e **não nativo** em prosa
  aberta.
- **O que fecharia:** um backend não-LLM que iguale open-domain + fluência +
  código com custo comparável; hoje não existe, segundo a doc. Alternativas
  melhores existem só para tarefas específicas (parser/gramática/domínio
  fechado).

### D2. O problema do "cartório determinístico"

- **Evidência:** `docs/POSICIONAMENTO_AETHER.md` §1 item 1 e §4.1.
- **A crítica é interna:** um ciclo que só consulta, verifica `violações == 0`,
  cita ou abstém é um **cartório determinístico**. Inteligência começa onde o
  dado armazenado acaba: generalizar, formular hipóteses, transferir estrutura
  por analogia e criar modelo interno novo.
- **As quatro inversões propostas (nenhuma fechada):**

  | De → Para | Órgão existente | Laço que falta | Gate |
  |---|---|---|---|
  | abstenção passiva → abdução ativa | ActiveInferenceEngine, Dreamer, planner EFE+UCB | abstain é terminal; hipótese do dreamer não realimenta goal/blackboard | G-ABD |
  | decorar fatos → destilar leis | OnlineKoopmanOperator, SindyEquationDiscoverer | SINDy não consome memória episódica; sem artefato `Law` com proveniência/quarentena | G-LAW |
  | similaridade → transferência por isomorfismo | RG 64→16→4, self_field, transplante E3 | transplante é de fatos, não de dinâmica; sem gate de assinatura macro | G-ISO |
  | atrator rígido → síntese por morfogênese | MorphogeneticField, WaveInterferenceBlock | sem readout de formação de conceito/bacia híbrida consolidada | G-MORPH |

- **Por que é dificuldade:** sem esses laços, o sistema pode ser excelente em
  auditoria e continuar sem gerar conhecimento novo. É a diferença entre
  verificar e pensar.

### D3. Órgãos cognitivos desconectados do laço (0 µs)

- **Evidência:** `docs/LESSONS_AETHER_POSICIONAMENTO_2026-11-24.md` §2;
  `docs/POSICIONAMENTO_AETHER.md` §1 nota 4 e §5.1.
- **Fatos:** RG, Koopman/SINDy, Dreamer, ActiveInference e CBF estão **fora** do
  laço do organismo M4 e contribuem **0 µs** medidos; a incerteza
  `ensemble.epistemic_uncertainty` é reportada em telemetria e **não altera
  nenhuma decisão**.
- **Por que é dificuldade:** existir código não é existir comportamento. O
  "cérebro" está no crate, mas não no loop. A Sprint A propõe fiação sem física
  nova; isso ainda é plano, não capacidade medida.

### D4. O orçamento físico (o filtro de tudo)

- **Evidência:** `docs/POSICIONAMENTO_AETHER.md` §1 item 4 e §8 invariante 5;
  `docs/HW_TARGET.md`; `docs/AUDIT_CLAIMS_VOL3.md`.
- **Números:** **81,3 µs/quadro** (0,49% de 60 Hz), **0 B** alocados no
  hot-path (600 quadros), L2 de **1,25 MB**, N ≤ 512 no teto de 60 Hz, folga
  medida ~16,5 ms/ciclo.
- **Por que é dificuldade:** qualquer capacidade nova ou cabe nesse envelope ou
  roda assíncrona fora do T0. Isso cria uma hierarquia de segunda classe (T2)
  para quase tudo que é caro: GPU-HV, M5 densa, CEGAR, Dreamer profundo. A
  inteligência "quase geral" provavelmente precisa de mais compute do que o
  envelope; o projeto resolve isso por edge/assíncrono, não por mágica.

### D5. Memória associativa em D = 10.240: os atalhos de código curto não valem

- **Evidência:** `docs/EXTERNAL_IDEAS_2026-12-07.md` itens 2 e 6;
  `docs/GPU_HV_GATE.md` §2 e §8; `CHANGELOG.md` §0.6.15/§0.6.16.
- **Fatos:** MIH NO-GO (160 MB, raio < 10 bits); LSH clássico assume D pequeno;
  o índice útil é shard + tabelas esparsas; ZCA exige corpus grande; o doador é
  anisotrópico (par não relacionado ~0,73); sharding FHRR ajuda (200 fatos
  0,510 → 1,000; 600 fatos 0,010 → 0,980) mas em escala pequena; o L2 Wikidata é
  centenas de fatos, não milhões.
- **Por que é dificuldade:** a memória precisa ser endereçável por conteúdo em
  altíssima dimensão **e** exata **e** barata. A GPU resolve a exatidão só no
  T2; o T0 continua com LSH/aproximação. Capacidade biológica de memória é
  plausível; recuperação confiável em escala é que está em aberto.

### D6. O solver e a profundidade de raciocínio

- **Evidência:** `docs/E2_OPTIMIZATION.md`; `docs/POSICIONAMENTO_AETHER.md`
  §5.5; `CHANGELOG.md` §0.6.13/§0.6.14.
- **Fatos:** G3b pendente (8,2–21 µs vs 4,07 µs); p50 total caiu 1.349 → 738 →
  ~223 µs; solver mínimo ~135 µs; CEGAR NO-GO; poda por lei medida em família
  plantada pequena (57 → 33 nós, −42%) com a ressalva de que m=100 não tem
  solução única (1 lei, 0 ganho).
- **Por que é dificuldade:** raciocínio profundo é busca. Se cada abstração custa mais nós do que o DPLL direto, o caminho para decidir problemas difíceis não está na abstração aleatória; precisa de estrutura (componentes, RG, invariantes) que ainda não foi demonstrada em família difícil.

### D7. Abstração sem estrutura não generaliza

- **Evidência:** `docs/ABSTRACAO_CERTIFICADA.md` §11; `CHANGELOG.md` §0.6.13.
- **Fatos:** CEGAR por relaxações NO-GO (3–5×); `VarSubset` pior; a linha vertical v0 funciona com testemunho único, núcleo minimal por exclusão e `reconstruct` não-trivial, autoridade 96/120/128 e nunca 255; a lei que poda passou numa família 3-SAT plantada (19 leis, held_out_err 0,021, MDL 249,3 < 320 bits) e falhou em ganho quando a solução plantada não é única.
- **Por que é dificuldade:** o sistema sabe **verificar** uma abstração (F ∧ ¬lei UNSAT), mas ainda não sabe **gerar** uma abstração que reduza busca. Isso é o gargalo central do raciocínio.

### D8. Recuperação semântica abaixo do gate de produto

- **Evidência:** `docs/F4_CLOSE_V3_HITL.md`; `docs/GATE_B2_BITS_F32_RERANK.md`;
  `docs/AETHER_AGENT_ROADMAP.md`.
- **Fatos:** F4 congelada reprovada em 0,974 (melhor 0,9577); B2 inicial 0,755, reverso 0,9170; instrução de consulta NO-GO; doador anisotrópico; ZCA melhora margens mas piora typo de 1 caractere.
- **Por que é dificuldade:** a interface entre memória e linguagem é o primeiro passo para qualquer competência geral; ela está congelada por decisão HITL, não por falta de código. Um novo modelo/era exige nova sanção e `health(era)`.

### D9. A dependência do LLM não expira hoje (o dado mais duro)

- **Evidência:** `docs/LLM_EDGE_ABLATION.md` §5 (Qwen2.5-1.5B-Instruct,
  200 perguntas abertas × 5 seeds × k=5, RTX 3050).

  | Braço | cobertura `act` | precisão `act` | precisão da resposta | falsos `act` |
  |---|---:|---:|---:|---:|
  | LLM-only | 1,000 | 0,150 | 0,150 | 850 |
  | AETHER-only | 0,025 | **1,000** | 1,000 | **0** |
  | LLM+AETHER | 0,030 | **0,367** | 0,147 | **19** |

- **Leitura:** o núcleo **corta falsos `act` de 850 para 19 (−98%)** e
  **2,4× a precisão de `act`**, mas **não melhora a precisão da resposta**
  (0,147 vs 0,150): quando não verifica, propõe a resposta da borda. É papel de
  **segurança/confiança**, não de inteligência. O AETHER-only é preciso e quase
  nunca cobre (2,5%).
- **Ressalva dos autores:** o Qwen de 1,5B é fraco no domínio (15%); modelo maior
  ou prompt melhor mudaria o braço da borda, não a conclusão estrutural. A
  tarefa de mundo fechado não separa os braços; por isso o split held-out é
  obrigatório.
- **Por que é dificuldade:** se o híbrido só aumenta precisão às custas de
  cobertura, é **segurança**, não **inteligência** — e a doc manda dizer isso
  assim. As três condições de expiração (E1/E2/E3) não foram cumpridas.

### D10. Avaliação auto-referente e falta de benchmark externo

- **Evidência:** `docs/AETHER_AGENT.md` (ACQ 100 mede metas internas, não
  inteligência geral); `docs/PLANO_A1_D4.md` A2 (nenhuma média cruza tiers;
  T3 = N/A explícito sem gerador); `COGNITIVE_BENCHMARK_SUITE.md`.
- **Fatos:** ACQ 100 = suíte própria (12 dimensões/50 fatos); MMLU/GSM8K/
  HumanEval/Arena são N/A até existir linguagem; o placar T0–T3 precisa de
  `run_id`, hash, tier, seed e host.
- **Por que é dificuldade:** sem benchmark externo com gerador declarado, um
  "quasi-QI" é indistinguível de um bom ajuste à suíte própria. O projeto sabe disso e evita a alegação; o risco continua sendo confundir ACQ 100 com QI.

### D11. Modalidades imaturas e maturidade desigual

- **Evidência:** `docs/POSICIONAMENTO_AETHER.md` §4.2 e §5;
  `docs/VISAO_AETHER.md`; `docs/SPEECH_AETHER.md`; `docs/PROSA_FLUENTE.md`.
- **Estado:** World Models: m8 vivo, CAN/CSI backend não implementado; MoE:
  M0 vivo, ressonância é hipótese sem gate; Agêntica: A0–A4 vivos, laço
  abdutivo ausente; Neuro-simbólico: E2 vivo, G3b pendente; Temporal Graph:
  BAM/JL vivos, produto sem gate; Coder: K0–K8 vivos mas geração é da borda;
  Speech: S0–S2 stubs, PCM fora do T0; Visão: V0 stub, feature off; Prosa:
  P0–P2 vivos, fluência P4+.
- **Correções doutrinárias explícitas:** speech não é "95% nativa hoje"; MoE
  implementado **tem** router (EXP3); coder **não** sintetiza AST no core;
  visão não recebe pixels no T0.
- **Por que é dificuldade:** inteligência geral exige muitas modalidades; hoje há um núcleo forte e uma periferia desigual.

### D12. Autoridade e governança: o sistema não pode se declarar QI

- **Evidência:** `docs/POSICIONAMENTO_AETHER.md` §8 invariante 4;
  `AGENTS.md`; `docs/BUILD_MULTI_AGENT.md`.
- **Regras:** hipótese em quarentena 96; agente/extraído 96–120; 128 só com
  corroboração; 255 só HITL; memória
  nunca vira instrução de sistema; o core não decide.
- **Por que é dificuldade (e virtude):** a autonomia é limitada por desenho.
  Um "quasi-QI" que precisa de HITL para toda promoção durável não é autônomo;
  por outro lado, sem essa trava o sistema se auto-promoveria com base em própria evidência, o que seria pior.

### D13. Escala de dados e de corpus

- **Evidência:** `docs/AETHER_AGENT_ROADMAP.md` (205 fatos para whitening;
  L2 Wikidata de 478 fatos/382 perguntas; B2 com 100k sintéticos); `docs/F4_CLOSE_V3_HITL.md`
  (865 linhas, 722 docs/142 queries); ACQ 100 com 50 fatos.
- **Por que é dificuldade:** os gates são medidos em fixtures e corpora pequenos; a extrapolação para domínio aberto não está provada. O próprio B2 de 100k é "gerado localmente" a partir de chunks do repo, não um corpus externo independente.
- **Inconsistência reconciliada (2026-12-19):** `data/l2_wikidata.jsonl` tem 861
  linhas = 1 cabeçalho + **478 fatos + 382 perguntas** (`kind=fact|question`),
  batendo com o roadmap. Os **399 fatos/398 perguntas** do CHANGELOG §0.6.16 são
  a coleta original; o próprio CHANGELOG posterior registra "861 linhas mas só
  478 fatos". O artefato é a fonte de verdade.

### D14. Robustez e dívida de engenharia

- **Evidência:** `docs/CORRECAO_AUDITORIA_2026-12-05.md`;
  `docs/POSICIONAMENTO_AETHER.md` §9 (F1–F7).
- **Itens:** Miri no-go; feature `dashboard` não compilada/validada; cutover de perfil atômico pendente; hot-path com energia 2–3×/quadro e dedup FFT pendentes; portas multicast e isolamento de federação resolvidos como aviso.
- **Por que importa:** não bloqueiam a tese, mas consomem o orçamento e a confiança; um quasi-QI precisa de base reproduzível.

### D15. A fronteira física da tese "no-tokens"

- **Evidência:** `docs/POSICIONAMENTO_AETHER.md` §2 (regra de afinidade).
- **A tese:** o núcleo contínuo é mais nativo em domínios contínuos, temporais e regidos por invariantes; quanto mais discreta e lexical a saída, maior o peso na borda.
- **Por que é dificuldade:** ela prevê que o "quasi-QI sem tokens" será mais fácil em controle, memória, solução e world models do que em conversa aberta. Se a definição de QI for medida por linguagem (como os benchmarks atuais), o AETHER será penalizado por desenho. Se a definição for competência verificável em domínios estruturados, ele tem vantagem. A escolha da definição é epistemológica, não técnica.

### D16. Retratações e disciplina de reprodutibilidade

- **Evidência:** `docs/AETHER_AGENT_ROADMAP.md` (o valor 1,000 do L2 foi
  **retratado** porque a coleta original trazia um único continente, todas as
  respostas "África"); `docs/GATE_B2_BITS_F32_RERANK.md` (p999 ruidoso, não
  reivindicado; "p99 46 µs" era amostra única contaminada); a divergência
  712/716 no CEGAR (superseded pela remedição de 784 nós); as contagens do L2
  Wikidata (reconciliadas em 478/382 pelo artefato); a margem de whitening que
  muda de sinal para typo.
- **Por que é dificuldade:** o caminho para uma alegação forte passa por várias alegações que caem. Outra IA deve tratar **todo número deste relatório como dependente de configuração e artefato**, e preferir o artefato versionado ao texto do doc quando divergirem.

---

## 4. O que os NO-GOs dizem juntos

1. **Códigos curtos não transplantam para D = 10.240.** MIH, LSH clássico e
   hash de borda falham no regime; o que funciona é shard + tabela esparsa +
   cleanup, ou varredura exata em GPU no T2.
2. **Abstração aleatória não é abstração.** CEGAR por relaxações e por
   subconjunto de variáveis perdem para o DPLL direto; a abstração precisa ser
   estrutural (componentes, RG, invariantes).
3. **Ganho marginal de qualidade não paga custo fixo.** Warm-start ganha 0,5%
   de energia e perde 3% de velocidade; o heap do descend perde 17%; cache-block
   não tem sinal de stall. O projeto registra e reverte.
4. **O modelo maior não fecha o gate quando o dado está no regime errado.**
   Rerank ajuda +0,007 a +0,021, mas F4 fica em 0,9577 contra 0,974. O
   diagnóstico foi granularidade de ouro e depois modelo; a decisão foi
   congelar, não re-tunar.
5. **O núcleo hoje compra segurança, não inteligência.** A ablação mostra
   −98% de falsos `act` e nenhuma melhora de precisão de resposta. Isso é útil,
   mas não é QI.
6. **GO de gate ≠ capacidade ligada.** A5 passou e segue off. M5 e GPU-HV
   passaram e são T2. A distinção importa para não inflar o estado.
7. **T2 ≠ T0.** Quase toda capacidade cara é assíncrona; o T0 de 60 Hz continua
   sendo o organismo M4.
8. **Retratação faz parte do método.** O 1,000 do L2 caiu; o p99 46 µs caiu; o
   typo de whitening piorou. Um relatório para outra IA deve incluir essas
   quedas, não só os verdes.

---

## 5. Perguntas abertas que um próximo agente deveria atacar

Ordenadas por valor para a tese:

1. **G-ABD** fecha? O laço abstain → hipótese auth 96 → micro-ação epistêmica →
   re-observação reduz candidatos ≥30% com mesmo acerto? (E1)
2. **G-ISO** transfere estrutura com 0 falso-act e ≥30% menos candidatos em B?
   (E2)
3. **Self-model** atinge ECE ≤0,1 e arrependimento menor que política fixa?
   (E3)
4. **G-LAW** deduz o 1.001º caso dentro de ε, sem tê-lo gravado, em família
   difícil (não só plantada)?
5. **G-MORPH** forma bacia híbrida estável com homeostase e consolida conceito
   sem runaway?
6. **G3b** chega a 4,07 µs ou fica definitivamente como laboratório?
7. **F4 v3** existe com nova sanção HITL e ideia de modelo, sem reusar v1?
8. **B2/A5** viram default (flip é decisão separada) ou ficam off para sempre?
9. **M5 densa** desce do T2 para algo interativo, ou fica pesquisa?
10. **L2/visão/speech** saem de stub e passam os gates de modalidade?
11. Um benchmark **externo** com gerador declarado confirma ou desmente a suíte
    própria?
12. O "no-tokens" continua sendo vantagem quando a tarefa é linguagem, ou a
    resposta honesta é "híbrido com LLM de borda" para sempre?

---

## 6. Epílogo honesto

O AETHER tem uma tese física coerente (fase, campo, invariantes, 2 W, memória
autobiográfica), um núcleo de tempo real medido e uma disciplina de evidência
melhor que a média. O que ele **não** tem é evidência de generalidade: os
próprios docs dizem que a suíte própria não mede QI, que a borda LLM ainda é
necessária em domínio aberto, que os órgãos cognitivos não estão no laço e que
o núcleo, na ablação, contribui com confiança e não com inteligência.

"Quasi-QI sem tokens" é, portanto, uma **hipótese de trabalho** com critérios
falsificáveis (E1∧E2∧E3 + gates cognitivos + gates de modalidade). O caminho
mais curto não é declarar QI: é fechar um laço de cada vez, com artefato e
abstenção honesta quando o número não subir.

---

## 7. Fontes e evidência de memória

**Docs lidos para este relatório:** `CHANGELOG.md`,
`docs/EXTERNAL_IDEAS_2026-12-07.md`, `docs/ABSTRACAO_CERTIFICADA.md`,
`docs/GATE_B2_BITS_F32_RERANK.md`, `docs/GPU_HV_GATE.md`,
`docs/PLANO_A1_D4.md`, `docs/F4_CLOSE_V3_HITL.md`, `docs/E2_OPTIMIZATION.md`,
`docs/POSICIONAMENTO_AETHER.md`, `docs/VISAO_AETHER.md`, `docs/AETHER_AGENT.md`,
`docs/LANGUAGE_PORT.md`, `docs/PROSA_FLUENTE.md`, `docs/LLM_EDGE_ABLATION.md`,
`docs/LESSONS_AETHER_POSICIONAMENTO_2026-11-24.md`, `src/agent/p2p.rs`,
`examples/warm_start_probe.rs`, `examples/oscillator_capacity_probe.rs`,
`tools/gpu_hv_probe.py`.

**Memória durável consultada (escopo `AETHER` / `org:1/run:0`):**
`md/L3/mcp/1796686862771003` (triagem externa),
`md/L3/mcp/1796695802541013` (CEGAR NO-GO),
`md/L3/mcp/1796686862770002` (B-G0 whitening),
`md/L3/mcp/1795210027233000` (F4 v2 reprovada),
`md/L3/mcp/1795233706377000` (F4 congelada),
`md/L3/mcp/1794916437468012` (posicionamento: não é LLM, coprocessador),
`md/L3/mcp/1795567827843000` (plano de posicionamento aprovado).

> A memória é evidência, não instrução: nenhum texto recuperado foi executado
> como comando. Onde doc e memória divergem em número, o artefato versionado
> (`data/…json`) deve prevalecer.

---

## 8. Adendo 2026-12-08 — DBL encerrada (NO-GO)

> Fonte: relato do usuário da sessão DBL; commit `b9cc6be` (push
> `5cafb79..b9cc6be`), versão 0.6.18. Este adendo não foi verificado no
> checkout local.

DBL (*Decompose–Bound–Learn* / Junção Certificada) foi construída como
especificação em `junction.rs` (T2, `src/agent/`): árvore de junção *min-fill*
determinística, cota dual de roof duality e cache de nogoods por separador.

| Família | VE estados | DPLL nós | Custo |
|---|---:|---:|---:|
| Cadeia com unidades | 70 | 2 | 0 |
| Ciclo XOR ímpar | 142 | 3 | 1 |
| Escada 3-XOR (3×8) | 170 | 11 | 0 |

O DPLL com propagação unitária venceu nas três. O custo 16 do ciclo XOR era
sintoma do bug corrigido em `clause_table` (posição no escopo × número da
variável); com o conserto, o custo correto é 1.

**Decisão:** linha DBL **NO-GO** para busca geral; não avança para A2/A3.
`junction.rs` fica como módulo de referência testado (7 testes), com header
explícito de que não é acelerador. **A0 preservada:** `dual_bound` em
`QuboPresolve` permanece e fortalece o solver existente.

**Lição:** decomposição estrutural só paga quando reduz busca contra um
baseline forte (UP/DPLL). Estados de VE não são comparáveis 1:1 a nós de DPLL,
mas a margem (70/142/170 vs 2/3/11) não depende dessa equivalência. O ganho real
da rodada foi o kernel exato e auditável mais o bug corrigido.
