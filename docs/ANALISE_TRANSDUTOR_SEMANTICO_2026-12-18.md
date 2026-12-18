# Transdutor semântico (I5.0) — análise profunda do código e das possibilidades

> **Data:** 2026-12-18 · **Baseline:** v0.9.14, `main` · **Escopo:** `AETHER` · `org:1/run:0`
> **Natureza:** análise de engenharia e pesquisa. Não é alegação de QI ou AGI.
> **Regra:** números vêm de artefatos; sem artefato, o item é conjectura marcada.

---

## 0. Resumo

O I5.0 está **NO-GO** não por falta de mecanismo, mas porque três camadas
diferentes foram medidas e nenhuma transformou o sinal do doador em semântica
melhor: branqueamento (ZCA), temperamento espectral e métrica supervisionada.
O gargalo se decompõe em: (a) o doador é o teto no instrumento escolhido;
(b) o instrumento mede uma tarefa diferente do uso real; (c) o consumidor da
semântica no núcleo (PLH) ainda cai em fases determinísticas por id quando não
recebe codebook. A única frente que coloca semântica **dentro do núcleo** é
(c), e ela é executável.

---

## 1. Histórico medido (cronologia das evidências)

| Data | Experimento | Número | Veredito |
|---|---|---|---|
| 2026-12-09 | ZCA com corpus de 478 fatos (< 768 dims) | rank-deficiente por construção | recusa tipada |
| 2026-12-09 | Qwen3-Embedding 0.6B + ZCA, 1.000 PAWS | cru 0,7050 · ZCA 0,6928 · baseline 0,6909 no IC | INCONCLUSIVO |
| 2026-12-09 | SpecTemp (`Λ^{−α}`) + Canberra, 1.000 | 0,7075 · baseline no IC | sem separação |
| 2026-12-13 | 5.000 PAWS (2.500 held-out) | cru 0,6892 · ZCA 0,6866 · baseline no IC | **NO-GO** |
| 2026-12-13 | Gate E1 PAWS consistency (n=5.000) | AUC 0,5983 < piso 0,60 (doador 0,6909) | achado negativo honesto |
| 2026-12-13 | Borda semântica (E1–E3 do currículo) | E1 NO-GO: ECE 0,2045 (ZCA) vs 0,0655 (cru), OOD 0,9667, falso-act 2, suporte 0,9833 · E2 GO 50/50 · E3 GO 42,5→5,8 | E1 NO-GO |
| 2026-12-16 | Sonda de OOD declarado | τ 0,6694 · suporte **0,000** · todas as classes rejeitadas | o "OOD" declarado sobrepõe o in-distribution |
| 2026-12-18 | **RCA supervisionada** (métrica aprendida só no treino, 1.000 PAWS, 500/500) | **cru 0,7050 · ZCA 0,6928 · RCA 0,7056** | nenhuma métrica linear supera o cru |

Artefato novo: `data/aether_zca_donor_rca.json`.

**Leitura:** branqueamento cego, temperamento espectral e métrica supervisionada
linear chegam todos ao mesmo lugar (~0,69–0,71). Isso é o esperado: transformação
linear não cria informação que o embedding do doador não tem.

---

## 2. Mapa do código do caminho semântico

| Módulo | Papel | Ponto de atenção |
|---|---|---|
| `src/agent/language.rs` | borda textual: parser calibrado (C1), `EdgeMemory`, `AdaptivePort` | já fechado (P1); não é o gargalo semântico |
| `src/quasi_qi/semantic_edge.rs` | ZCA completo → projeção Rademacher esparsa 1024→320 (32 toques) → 160 fases → S-Hop; Platt; `conformal_tau` | a projeção e a calibração são as alavancas baratas |
| `src/quasi_qi/zca.rs` | branqueamento simétrico com guarda de posto | pronta; ganho medido ≈ 0 |
| `src/agent/embed.rs` | `EmbedPort`/`EmbedBank`: eras, candidata nunca roteia, cutover HITL | F4 congelada; `EmbedPort` off por default |
| `src/agent/semantic.rs` | casamento de rótulo com normalização (sem hash, mas léxico) | é um matcher exato, não um transdutor |
| `src/agent/plh.rs` | índice PLH: codebooks entidade/verbo, shards 24×≤48, consulta S-Hop/ACF | **fallback de fase por id** quando falta codebook |
| `src/core/phase_language.rs` | binding/unbinding/cleanup em fase (`D`, âncoras, traços) | contrato do núcleo; não muda sem gate |
| `src/agent/jepa.rs` | doadores (`HashDonor`, `HostDonor`), `ConceptPort`, `SpectralJepa`, gate V7 | liga embedding à borda; nunca ao T0 |
| `src/agent/law_pruning.rs` | leis/invariantes (lado simbólico) | independente da semântica vetorial |
| `src/quasi_qi/branching_policy.rs` | heurística de ramificação (GO −32,5%) | ganho simbólico real, fora do T0 |

---

## 3. Decomposição das causas (o que realmente limita)

1. **O doador é o teto no instrumento.** Qwen3-Embedding-0,6B fica em ~0,69–0,71
   nos pares PAWS. Nenhuma transformação linear (ZCA, SpecTemp, RCA) mudou isso
   de forma significativa. Sem informação nova, o teto é o doador.
2. **O instrumento não mede o uso.** PAWS mede paráfrase de sentenças; o PLH
   consome semelhança entre **entidades** e entre **relações** para montar
   triplas em fase. Um doador medíocre em paráfrase pode ser bom no que o PLH
   precisa (e os probes relacionais sugerem que é: país→continente 0,97–1,00
   com BGE-M3).
3. **O corpus de branqueamento era menor que a dimensão** (478 < 768) na
   primeira rodada; com 1.478 textos deixou de ser, e o ZCA continuou sem ganho.
4. **A projeção esparsa é agressiva**: 32 toques por linha de 1024 é uma JL
   muito esparsa; pode destruir estrutura que o ZCA preservou.
5. **A leitura por fase perde magnitude** no caminho S-Hop (o score usa o vetor
   real projetado, mas a memória associativa usa fase pura).
6. **Calibração de uma feature** (Platt sobre o score) não modela incerteza de
   OOD, e o conjunto OOD declarado mistura classes que são in-distribution
   (amplitude ×2, ruído alto) com classes que não são.
7. **O codebook do PLH cai no fallback determinístico por id** quando não há
   fases semânticas: o núcleo guarda fatos com átomos arbitrários. É o ponto em
   que o "transdutor" não chega ao consumidor real da semântica.
8. **O retrieval não é limitado pelo embedding**: na F4 o teto de candidatos é
   140/142 e o melhor seletor simbólico barato chegou a 0,9718 contra gate 0,974.

---

## 4. Possibilidades esmiuçadas

Cada uma traz o discriminador barato e o que ela não resolve. Ordenadas por
valor esperado para o conjunto da IA do AETHER.

### P1 · Codebook PLH semântico (fecha o X4) — **a mais alinhada à tese**

- **Ideia:** gerar as fases de entidade/verbo a partir de embeddings do doador
  (projetados pela `SemanticEdge`) e carregar no `PlhIndex` via
  `PlhCodebook::from_json`/`from_codebook`, em vez do fallback por id.
- **Onde:** `src/agent/plh.rs` (`PlhCodebook`, `from_phases`, `fallback_phases`).
- **Evidência:** `X4` está PENDENTE no backlog e depende de `B6` (FEITO). O PLH
  já tem todo o contrato; falta gerar o artefato.
- **Discriminador barato:** com o codebook semântico vs aleatório, medir
  `query()` na fixture de fatos (acerto e margem `sim_obj/sim_mod`). Se a margem
  não subir, o PLH não aproveita semântica e o item morre com número.
- **Custo:** médio (embed das entidades + um exemplo/CLI para gravar o codebook).
- **Não resolve:** o doador ruim em PAWS; resolve o "hash dentro do núcleo".

### P2 · Trocar o instrumento de avaliação do mapa semântico

- **Ideia:** avaliar o mapa em **probes relacionais** (país→continente,
  pessoa→país, pessoa→continente) em vez de paráfrase PAWS; pré-registrar e
  reportar os dois.
- **Evidência:** BGE-M3 mediu país→continente 0,97 e pessoa→continente 0,68;
  PAWS dá 0,69 para o mesmo doador. O instrumento atual subestima o uso.
- **Discriminador:** AUC por probe com IC bootstrap; comparação com o doador
  no mesmo probe.
- **Custo:** baixo (scripts existem).
- **Risco:** parece "redefinir o gate". Só vale com pré-registro e com os dois
  números publicados; a decisão é do dono.

### P3 · Projeção e regularização da borda

- **Ideia:** 64 toques (ou projeção Hadamard completa), `SEM_PROJ` maior,
  `ε` do ZCA ajustado no treino.
- **Onde:** `semantic_edge.rs` (`SEM_TAPS`, `SEM_PROJ`), `zca.rs` (`ε`).
- **Discriminador:** ECE/falso-act do gate E1 com o mesmo split.
- **Custo:** baixo. **Esperado:** pequeno (o ZCA já mostrou que a via linear satura).

### P4 · Fusão de doadores e instrução de consulta

- **Ideia:** concatenar/média de similaridades de Qwen3 + BGE-M3; usar prefixo de
  instrução na consulta (o F4 mostrou 0,9366 com instrução vs 0,8451 sem).
- **Discriminador:** AUC held-out por combinação; custo de re-embed.
- **Custo:** médio. **Esperado:** moderado se os doadores errarem em casos distintos.

### P5 · Métrica não-linear com dados
- **Ideia:** encoder/projeção treinada nos pares (contrastiva) em vez de métrica
  linear.
- **Custo:** alto (stack de treino na borda). **Risco:** overfit em 500 pares.
- **Discriminador:** AUC held-out com IC; só entra se superar o cru por margem.

### P6 · Calibração e OOD

- **Ideia:** regressão logística com `(score, margem)`; OOD por classe declarada
  com permutabilidade verificada; `conformal_tau` por classe.
- **Discriminador:** ECE e falso-act no gate (hoje 0,2045 e 2).
- **Custo:** baixo. **Risco:** o escore atual é fraco (a sonda de OOD declarado já rejeitou tudo).

### P7 · Magnitude na memória associativa

- **Ideia:** alimentar o S-Hop com vetor real (ou fase + magnitude) em vez de
  fase pura.
- **Onde:** `semantic_edge.rs` (`project_into` → memória).
- **Discriminador:** recall@1 da memória de suportes com e sem magnitude.
- **Custo:** baixo/médio (o contrato do `SHopMemory` é de fase).

### P8 · Retrieval híbrido como fonte do transdutor

- **Ideia:** usar o ensemble BM25+denso (0,9718 na F4) para propor candidatos e
  deixar o núcleo verificar (já é o desenho do G-ISO).
- **Evidência:** o embedding não é o gargalo do retrieval; o seletor é.
- **Custo:** baixo. **Não resolve:** a semântica do PLH.

---

## 5. O que não vai resolver (com evidência)

- Mais variantes de branqueamento/temperamento no mesmo doador: ZCA, SpecTemp e
  RCA supervisionada já empataram no cru.
- Aumentar dimensão sem aumentar dados: o ZCA exige `n ≥ dim` e o corpus é 478.
- Relaxar o piso do gate: proibido pela regra do projeto (piso é piso).
- Declarar GO com IC sobreposto ao baseline: já foi recusado duas vezes.

---

## 7. Pesquisa externa (triagem 2026-12-18)

| Fonte | Achado | Encaixe |
|---|---|---|
| *Holographic Memory for Zero-Shot Compositional Reasoning in KG: Where and Why It Fails* (arXiv:2606.24948) | compara HRR real vs FHRR só-fase com cleanup Hopfield em FB15k-237, 5 seeds; estuda onde e por que falha | evidência de que fase pura perde e que o cleanup é decisivo → P7 e cleanup no PLH |
| *Phase-Coded Memory and Morphological Resonance* (arXiv:2511.11848) | mapeia embedding real para amplitude `|v|` e fase (sign→0/π); argumenta que similaridade só de magnitude é frágil | P7 (magnitude) |
| *Comparative study of cleanup rules in resonator networks* (Frontiers AI 2026) | compara sign/ReLU/poli/softmax; métrica de confiança = gap entre 1º e 2º | P1/P6 (codebook + margem) |
| *THDC: Training HDC with Backpropagation* (ESANN 2026) | embeddings treináveis na HDC | P5 |
| *NysHD* (arXiv:2608.06860) | HDC ≈ kernel via Nyström; o encoder é desenho, não acaso | P3 |
| Detecção de paráfrase com embeddings calibrados (KONVENS 2026) | calibração simples é competitiva em PARAPHRASUS | P6: o ganho pode estar na calibração, não no branqueamento |
| Fine-tuning contrastivo em domínio <5k pares | overfita em 1–2 épocas | risco de P5 |
| PMNet, Phasor Transformer, PhasorFlow | dinâmica fasorial unitária e modelos nativos de fase | arquitetura de longo prazo |

**Cautela de citação:** IDs arXiv de 2026 são candidatos de triagem; nenhum
gate deste projeto se apoia neles como fundamento.

**Efeito na recomendação:** a evidência externa reforça P7 (magnitude +
cleanup) e P6 (calibração/margem), e mantém P1 como o primeiro passo porque é o
único que leva semântica ao consumidor no núcleo.

---

## 6. Recomendação de sequência

1. **P1** (codebook PLH semântico) — é o único que leva semântica ao núcleo e
   tem discriminador barato.
2. **P6** (calibração 2-features + OOD por classe) em paralelo, barato.
3. **P2** (instrumento relacional) só com decisão do dono e pré-registro.
4. **P3** e **P4** conforme o resultado de P1.
5. **P5** por último: caro e só se P1–P4 mostrarem que o teto é do doador.

**Conclusão:** o caminho mais promissor não é mais pós-processamento do
embedding, é **fazer a semântica chegar ao consumidor no núcleo** (PLH) e medir
o ganho lá. Se o PLH com codebook semântico não melhorar a memória, o
transdutor semântico deve ser declarado NO-GO de escopo, não reaberto por
variação de branqueamento.
