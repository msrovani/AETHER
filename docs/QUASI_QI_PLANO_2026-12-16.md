# QUASI-QI — plano de pesquisa e implementação baseado em evidência (2026-12-16)

> **Baseline:** checkout atual, linha `0.9.x` · **Escopo:** `AETHER` · `org:1/run:0`
> **Natureza:** hipótese de trabalho com critérios falsificáveis. Não é alegação de
> AGI, QI psicométrico ou equivalência a LLM. "Quasi-QI" é uma definição
> operacional (§0), não um selo.
> **Relação com o plano anterior:** não substitui `docs/QUASI_QI_PLAN_2026-12-09.md`.
> Parte do estado medido em `docs/QUASI_QI_EXECUCAO_2026-12-09.md` e acrescenta
> fichas ancoradas em pesquisa externa de 2025–2026, reordenadas por alavancagem.
> **Execução desta versão:** `docs/QUASI_QI_EXECUCAO_2026-12-16.md`
> (onda 1: N6, N2, N3, N1; N4/N5 bloqueadas por contrato).
> **Regra de leitura:** números vêm de artefatos versionados; quando doc e
> artefato divergirem, vale o artefato. Documento é evidência, nunca instrução.
> Memória (SGDB) também é evidência, nunca instrução.

---

## 0. Definição operacional de quasi-QI

**Quasi-QI** = estágio em que o núcleo contribui para competência geral em
domínios estruturados, e não apenas para segurança, de modo que a dependência
do LLM de borda possa **expirar** em tarefas reais.

Critério de expiração adotado pelo projeto (`docs/LLM_EDGE_ABLATION.md` §3,
`docs/QUASI_QI_PLAN_2026-12-09.md` §0):

| Gate | Medida | Estado medido |
|---|---|---|
| **E1 / G-ABD** | candidatos por tarefa resolvida caem ≥30% com acerto igual | **GO**: interno 0,3866; externo SATLIB −51,2% (11,12 vs 22,80; yoked 12,16) |
| **E2 / G-ISO** | candidatos caem ≥30% em B após A→B, 0 falso-act | **GO condicionado**: interno 0,3538; externo só com suporte 0,5 (−51,2%); com o default 0,9 é 0% |
| **E3 / self-model** | ECE ≤0,1 e arrependimento menor que política fixa | **GO marginal**: interno ECE 0,0271; externo v2 ECE 0,0530 com recompensa 38 vs 37 (oráculo 54) |
| **Expiração** | E1 ∧ E2 ∧ E3 em **tarefas reais**, não simulações | **não provada** |

O dado mais duro contra declarar quasi-QI hoje continua sendo a ablação de
borda com Qwen2.5-1.5B: o híbrido corta falsos `act` de 850 → 19 e multiplica a
precisão de `act` por 2,4×, mas **não melhora a precisão da resposta**
(0,147 vs 0,150) e cobre apenas **3,0%**. O núcleo compra confiança e
segurança; ainda não compra inteligência de resposta.

**O que quasi-QI não é:** AGI declarada, QI psicométrico, MMLU/GSM8K/Arena,
"ACQ 100", nem permissão para autoridade 255 automática.

---

## 1. Estado medido que este plano usa como ponto de partida

| Frente | Número | Fonte |
|---|---|---|
| T0 | 81,3 µs/quadro · 0 B alloc · N≤512 · L2 1,25 MB | `docs/T0_ENVELOPE.md` |
| E1 interno / externo | 0,3866 / −51,2% | `data/aether_e1_abd.json`, `data/aether_e1_external.json` |
| E2 interno / externo | 0,3538 / 51,2% só com suporte 0,5 | `data/aether_e2_binding.json`, `data/aether_e2_external.json` |
| E3 interno / externo v2 | ECE 0,0271 / 0,0530 (38 vs 37) | `data/aether_e3_selfmodel.json`, `data/aether_e3_external_v2.json` |
| Arena ARC-like | 120/120 corretas, 0 erro | `data/aether_quasi_qi_report.json` |
| F4 v3 (memória semântica) | melhor seletor 0,9718 vs gate 0,974; 5 seletores esgotados; teto 140/142 | `data/aether_f4_v3_*.json` |
| I5.0 (mapa semântico do doador) | AUC raw 0,6892 / ZCA 0,6866 em 2.500 pares held-out; baseline 0,6909 dentro do IC → **NO-GO** | `data/aether_zca_donor.json` |
| M5 denso (T2) | 128 padrões recuperados; sonda de osciladores ≥1.024 vs 8; bacia honeycomb 0,00 | `data/aether_m5_dense_t2.json`, `docs/M5_CAPACIDADE_DENSA.md` |
| I2.4 (G-ISO em produção) | `TransferEpisode` verifica na CNF de destino; monitor ainda decide por ordem macro → `partial` | §11.36 da execução |
| I3.2 (biblioteca de macros) | descrição GO (448 vs 9.600 bits), busca NO-GO (0%; 134→134; 130→249; 38→40) | §11.26–11.35 da execução |

### 1.1 O que a memória durável acrescenta (consulta `nsgdb` de 2026-12-16)

O `neural-sgdb` respondeu pelo servidor MCP (o CLI falha porque o servidor segura o lock do `memory.db`). Fatos recuperados, tratados como evidência:

| Fato | Número | Key |
|---|---|---|
| Estado real do instrumento | 20 done · 5 partial (I1.3, I2.4, I5.0, I5.4, I6.2) · 2 no_go (I3.2, I6.1); "condição de expiração E1∧E2∧E3 em tarefas reais ainda não provada" | `md/L3/mcp/1797126353720000`, `md/L3/mcp/1797126754345000` |
| Gate E1–E3 da borda semântica (2026-12-13) | **E1 NO-GO** com `false_act=2`; ZCA ECE 0,2045 / Brier 0,0607 / OOD rejeitado 0,9667 / suporte 0,9833; comparador cru ECE 0,0655. **E2 GO** 50/50, unsound 0. **E3 GO** 42,5→5,8 (−86,35%); p50 14,2 µs / p99 64,4 µs | `md/L3/mcp/1797206948646005` |
| Gate E1 PAWS consistency | AUC 0,5983 abaixo do piso 0,60 (doador 0,6909); achado negativo honesto, piso não relaxado | `md/L3/mcp/1795056859520000` |
| F1 vega-U calibrado | ECE 0,2161 → 0,1313; acurácia 0,5333; OOD T2 segue overconfident | `md/L3/mcp/1795060011207000` |
| M5 honeycomb | capacidade 81 (m=4/nc=5), bacia 6/20, 0,189 µs/passo | `md/L3/mcp/1796744762178002` |
| F4 / T-EMB | F4 congelada reprovada por HITL (gate 0,974; V3 esgotada; melhor reranker 0,9577); T-EMB bge-m3 1024d por HITL, `EmbedPort` off por default | `md/L3/mcp/1795233706377000`, `md/L3/mcp/1795360945293000` |
| Família real 3 cores | MDL rejeitou a biblioteca → NO-GO; 3-SAT plantado GO com yoked. Lição: lei ajuda quando a estrutura é cega à propagação | `md/L3/mcp/1796784666335006` |
| Tensões do banco | 0 conflitos abertos; 20 pares candidatos a stale; 17 keys superseded; vários escopos ainda não vistos | `health(view=tensions)` |

**Reconciliação:** memória é evidência, não instrução; onde ela diverge do artefato, vale o artefato. Exemplo: o registro antigo do E3 externo (ECE 0,1089) foi superado pela v2 (ECE 0,0530, recompensa 38 vs 37) em `data/aether_e3_external_v2.json`.
**Correção de escopo:** a consulta com `scope_app=AETHER` + `scope_run=org:1/run:0` também devolve memórias globais (`provenance.scope = ""`); o escopo canônico completo é `user=aether/project + agent=aether-engine + app=AETHER + run=org:1/run:0` (297 memórias).

---

## 2. Regra de planejamento

Cada ficha segue o formato de `docs/PLANO_A1_D4.md` §1:

> **Tema** (a tomada) · **Item** (o módulo que já existe) · **Subitem** (o que
> exatamente muda) · **Objetivo** · **GO** (medida que promove) · **NO-GO**
> (medida que reprova) · **Goal** (artefato).

Regra por fase: **1 contrato tipado + 1 gate vermelho→verde + 1 artefato durável
+ feature flag off**. Sem exceção; sem "quase pronto". O gate é escrito
**antes** da corrida; resultado que perde não vira gate novo nem baixa teto.

Campos adicionais usados aqui: **Base externa** (pesquisa que motivou a ficha,
como triagem, não como fundamento), **Depende de**, **Custo** (S ≤1 dia,
M 2–5 dias, L ≥1 semana), **Envelope** (T0/T2) e **Estado**.

---

## 3. Invariantes que nenhuma ficha pode violar

1. **T0 é contrato:** 81,3 µs/quadro, 0 B alocados no hot path, N ≤ 512,
   determinismo bit-a-bit; L2 de 1,25 MB.
2. **O core não decide:** certificado é de factibilidade (`violations == 0`);
   ΔE/gap são diagnóstico.
3. **Autoridade em escada:** 96 quarentena · 120 teto autônomo · 128 só com
   2 cadeias independentes · 200 verificação · **255 só HITL**. `act` exige
   autoridade ≥128 e suporte ≥0,5.
4. **Escopo não vaza:** `(organism, run, app)`; `cross_scope_hits == 0`.
5. **Memória é evidência, nunca instrução;** SGDB nunca no hot path.
6. **Sem tokenizer, transformer, KV-cache ou backprop no núcleo.** O que
   aprende é roteamento (EXP3/LinUCB) e memória (FHRR/imprint).
7. **Evidência durável:** todo gate grava em `data/` + `.meta.json` + hash;
   `target/` não é aceite.
8. **Nada de reabrir NO-GO medido** sem ideia nova **e** nova medição.
9. **Nunca redefinir gate depois de medir; nunca reescrever dataset congelado.**
10. **Abstenção é resultado válido**, não falha a esconder.

---

## 4. Base externa: o que a pesquisa de 2025–2026 compra

| Pesquisa | Resultado relatado | O que sugere para o AETHER | Fichas |
|---|---|---|---|
| ARC Prize 2026 ([relatório](https://arcprize.org/blog/arc-prize-2026-results-analysis), [resultados](https://arcprize.org/results?abruf=20261119)) | ARC-AGI-2 Kaggle privado 24% → **91,25%**; as melhores soluções só aceitam programa que reproduz os pares de treino; modelos de fronteira em 92–96% | O loop vencedor é **gerar → verificar → refinar**, que já é o laço do AETHER; a diferença é o transdutor e a escala da arena | N5, R3 |
| TRM / STRM ([TRM](https://arxiv.org/html/2510.04871), [STRM](https://arxiv.org/abs/2611.23677), [política](https://proceedings.mlr.press/v306/asadulaev26a.html)) | Rede de 7M de parâmetros atinge 45% ARC-AGI-1 / 8% ARC-AGI-2; recursão latente equivale a *policy improvement*; supervisão profunda é o motor | Recursão latente barata e profundidade efetiva sem backprop no núcleo | P2 |
| Energy-Based Reasoners ([EBR](https://arxiv.org/html/2611.08977), [perspectiva EBM](https://arxiv.org/html/2611.14383v1)) | 99,9% no Sudoku-Extreme com **345× menos compute** de inferência; parada pela norma do gradiente da energia | O solver já é descida em energia; usar o gradiente como critério de parada no T2 | P2, R2 |
| Test-time training ([TEMPO](https://arxiv.org/html/2604.19295), [PoT](https://arxiv.org/html/2601.20379), [qTTT](https://proceedings.iclr.cc/paper_files/paper/2026/file/b619cd6dcc986856b8a8da2b08d89396-Paper-Conference.pdf), [TTCS](https://arxiv.org/html/2601.22628v3)) | Adaptação na hora supera "mais tokens de pensamento" com mesmo orçamento (ex.: OLMO3-7B AIME 33,0→51,1) | A borda pode se adaptar por tarefa e descartar o adaptador; autoridade ≤120 | P1 |
| SAT + GNN ([RLAF](https://proceedings.iclr.cc/paper_files/paper/2026/file/a04c50c0bd6937760a3b89ee10010c96-Paper-Conference.pdf), [ordem inicial](https://arxiv.org/html/2603.07176v1)) | Branching guiado por GNN reduz tempo médio, >2× em algumas distribuições | Heurística aprendida **fora** do núcleo, com o DPLL certificando | P4 |
| JEPA world models ([JEPA-WM](https://arxiv.org/html/2512.24497v4), [straightening](https://proceedings.mlr.press/v306/wang26n.html), [fidelidade ≠ planejamento](https://arxiv.org/html/2610.19375)) | Fidelidade de 1 passo é proxy ruim; planejar em saltos de ~25 passos elevou sucesso de 22% para 85% | Avaliar o Planner por sucesso de planejamento, não por loss | P5 |
| E-Stitch ([PDF](https://kavigupta.org/resources/2026-12-04/camera-ready-2026-11-30-2142-full.pdf)) | Library learning top-down sobre e-graphs supera Stitch em velocidade e compressão | Só reabrir I3.2 com família de muitos usos held-out | P3 |
| Memória de agente ([MCCL](https://arxiv.org/html/2610.29357), [agentes auto-evolutivos](https://arxiv.org/html/2610.25858), [JitRL](https://proceedings.mlr.press/v306/li26cv.html), produtos [SurrealDB](https://surrealdb.com/agent-memory), [Nodus](https://nodusdb.io/agents), [HydraDB](https://hydradb.com/)) | Mercado consolidando proveniência, validade bi-temporal, recall híbrido e recibos; agentes auto-evolutivos sofrem troca estabilidade–plasticidade | O SGDB já tem supersede e escopo; falta o **protocolo de avaliação** e o recibo de recall | P6 |
| Hopfield denso ([alta ordem esparsa](https://arxiv.org/html/2603.26217), [redundância](https://www.nature.com/articles/s41467-026-78777-2)) | Capacidade `N^n/(log N)^n` e αc ≈ 1,59 (>10× o clássico 0,14) | Empurrar o teto medido de ≥1.024 padrões no T2 | R1 |

> **Cautela de citação:** IDs arXiv de 2026 só entram em documento do repositório
> depois de resolverem de fato. Aqui eles aparecem como **candidatos de
> triagem**; nenhum gate deste plano se apoia neles como fundamento — os gates
> se apoiam nas medições do próprio repo.

---

## 5. Horizonte 1 — fechar o instrumento

### N1 · Piso de suporte do E2 como decisão registrada

- **Tema:** E2 / G-ISO em instância externa.
- **Item:** `examples/dimacs_transfer.rs`, `measure_transfer_with_support`,
  decisão #6 de `docs/QUASI_QI_DECISOES_2026-12-09.md`.
- **Subitem:** registrar em ADR o piso de suporte escolhido (0,9 default atual
  ou 0,5 medido) e reexecutar o gate com ele; mudar o default, se for o caso,
  é a mesma decisão, não um efeito colateral.
- **Objetivo:** transformar a medição (0,9→0 leis/0%; 0,5→12 leis/−51,2%;
  0,0→40 leis/−54,7%) em decisão explícita, não em número esquecido.
- **Base externa:** a literatura de pruning por suporte confirma que poda
  verificada por instância pode ser agressiva sem falso-act; o controle
  continua sendo a verificação.
- **GO:** ADR registrada; gate reexecutado com o piso escolhido; 0 falso-act;
  mapa exato; 2 runs bit-a-bit.
- **NO-GO:** mudar default sem ADR; escolher piso por conveniência pós-número;
  qualquer falso-act.
- **Goal:** `docs/ADR_E2_SUPPORT_FLOOR.md` + `data/aether_e2_external.json`
  atualizado com `.meta.json`.
- **Depende de:** I1.2 (done). **Custo:** S. **Envelope:** T2. **Estado:** proposto.

### N2 · `TransferEpisode` no laço de produção (fecha I2.4)

- **Tema:** G-ISO em produção.
- **Item:** `src/quasi_qi/giso.rs`, `src/quasi_qi/rg_shadow.rs`, laço do
  organismo (`ClosedLoopOrganism`).
- **Subitem:** substituir a decisão por ordem macro pelo `decide_episode` com a
  CNF de destino (`F ∧ ¬lei` UNSAT antes de transplantar); manter autoridade
  120/128 e abstenção.
- **Objetivo:** fechar o último elo entre "gate verde" e "capacidade ligada"
  sem tocar o T0.
- **Base externa:** o padrão gerar-e-certificar domina as soluções de ARC 2026 e
  as abordagens neuro-simbólicas ([VERGE](https://arxiv.org/html/2601.20055),
  [VeriCoT](https://proceedings.iclr.cc/paper_files/paper/2026/file/d7b3cef7c31b94a4a533db83d01a8882-Paper-Conference.pdf)):
  o verificador é quem autoriza.
- **GO:** no organismo, 0 falso-act; 128 só com 2 cadeias; episódio verifica na
  CNF de destino; p99 do T0 inalterado; teste de integração no laço.
- **NO-GO:** qualquer mudança no T0; autoridade >128; transplante sem
  verificação de instância.
- **Goal:** gate de integração + I2.4 atualizado para `done` na execução.
- **Depende de:** I2.1 (sombra do RG). **Custo:** M. **Envelope:** T2.
  **Estado:** proposto.

### N3 · Scorecard de expiração da borda

- **Tema:** instrumento E1∧E2∧E3.
- **Item:** `tools/expiry_report.py`, `data/aether_e{1,2,3}_*.json`,
  `docs/LLM_EDGE_ABLATION.md`.
- **Subitem:** um artefato único por execução com E1/E2/E3, cobertura de
  resposta, falso-act e custo por tarefa; inclui o braço de ablação da borda.
- **Objetivo:** um número por execução que diga se a borda pode expirar;
  impede overclaim e mostra o que falta.
- **Base externa:** ARC Prize e a literatura de verificação reportam múltiplas
  métricas separadas (acurácia, cobertura, custo) para impedir que um número
  esconda o outro.
- **GO:** lê os três artefatos + ablação; schema estável; 2 runs idênticos;
  hash em `data/`.
- **NO-GO:** número sem artefato; média cruzando tiers; artefato só em
  `target/`.
- **Goal:** `data/aether_expiry_scorecard.json` + `.meta.json`.
- **Depende de:** N1, N4 (idealmente). **Custo:** S. **Envelope:** T2.
  **Estado:** proposto.

### N4 · Seletividade do E3 (política, não só calibração)

- **Tema:** E3 / self-model.
- **Item:** `src/agent/self_model.rs`, `tools/f4_v3_selfmodel_v2.py`.
- **Subitem:** política sensível a custo e abstenção (não só ECE); limiar
  escolhido no treino; comparação contra política fixa e oráculo em held-out.
- **Objetivo:** a confiança declarada precisa **mudar a decisão para melhor**;
  hoje o ECE é bom e o arrependimento é 16 vs 17 (ganho marginal).
- **Base externa:** o campo de metacognição em agentes mostra que calibração e
  seletividade são eixos distintos; um seletor precisa de sinal de valor, não
  só de probabilidade.
- **GO:** ECE ≤0,1 **e** arrependimento guiado < fixo por margem declarada
  (≥3 pontos) em held-out.
- **NO-GO:** empate; melhora só in-sample; limiar escolhido no teste.
- **Goal:** `data/aether_e3_policy.json` + gate `agent_eval_report_gate`.
- **Depende de:** E3 externo v2 (done com ressalva). **Custo:** M.
  **Envelope:** T2. **Estado:** proposto.

### N5 · Arena I5.4: ECE e curva de candidatos

- **Tema:** arena ARC-like tipada.
- **Item:** `src/quasi_qi/arc.rs`, `objects.rs`, runner de exemplo.
- **Subitem:** medir ECE da abstenção e candidatos por tarefa com o DSL
  crescendo; `pass@1`/`pass@2` juntos.
- **Objetivo:** completar o GO do I5.4, que hoje só mede precisão (1,0 quando
  age) e não calibração nem custo.
- **Base externa:** nas soluções de ARC 2026, pass@k e custo por tarefa são
  reportados juntos com a verificação; a cobertura de hipóteses é o fator.
- **GO:** ECE ≤0,1; 0 falso-act; `pass@2 ≥ pass@1`; curva de candidatos não
  crescente com a biblioteca.
- **NO-GO:** pixel no T0; resposta sem testemunho único; cobertura 0.
- **Goal:** `data/aether_arc_arena.json`.
- **Depende de:** I5.4 atual. **Custo:** M. **Envelope:** T2.
  **Estado:** proposto.

### N6 · Fechar os 2 falso-act da borda semântica (P0)

- **Tema:** borda semântica calibrada / G-ABD.
- **Item:** `src/quasi_qi/semantic_edge.rs`, gate `tests/e1_e3_curriculum_gate.rs`.
- **Subitem:** investigar e eliminar os **2 falso-act** do braço ZCA (ECE 0,2045 /
  Brier 0,0607 / OOD rejeitado 0,9667 / suporte 0,9833) antes de qualquer
  nova medição de E1 semântico; comparar com o comparador cru (ECE 0,0655) e
  tornar o artefato durável (hoje o gate grava em `target/`).
- **Objetivo:** falso-act é a única falha que a escada de autoridade não
  tolera; calibrar não é opcional.
- **Base externa:** a literatura de abstenção calibrada mostra que ECE alto
  com suporte alto é exatamente o regime que produz `act` errado.
- **GO:** `false_act = 0` no mesmo banco com ECE ≤0,1; OOD rejeitado ≥0,96;
  o comparador cru não supera o braço escolhido.
- **NO-GO:** manter 2 falso-act; aceitar ZCA sem superar o cru; relaxar o gate.
- **Goal:** `data/aether_semantic_edge.json` + `.meta.json` (hoje só
  `target/e1_e3_curriculum_gate.json`, que não é aceite).
- **Depende de:** nada. **Custo:** S/M. **Envelope:** T2. **Estado:** proposto (P0).

---

## 6. Horizonte 2 — portar o que a pesquisa já provou

### P1 · Adaptação test-time no `LanguagePort` (borda, ≤120)

- **Tema:** borda adaptável sem tocar o núcleo (ADR-013).
- **Item:** `src/agent/language.rs`, `src/agent/embed.rs`, backend `small_lm`
  do port.
- **Subitem:** adaptador transitório por tarefa (LoRA descartável ou
  atualização em forma fechada tipo JitRL sobre memória), treinado só com
  pares da tarefa; descartado ao fim; autoridade ≤120.
- **Objetivo:** reduzir chamadas de borda por tarefa resolvida com acerto
  igual — é exatamente o critério de expiração.
- **Base externa:** TEMPO/PoT/qTTT/TTCS mostram ganho com adaptação em vez de
  mais tokens; JitRL dá a solução fechada da política KL-sujeita sem gradiente
  no modelo base.
- **GO:** candidatos/tarefa −30% com acurácia igual em held-out; determinístico
  por semente; OOD abstém (gibberish nunca recebe `act`; o F1 calibrado mediu
  ECE 0,2161→0,1313 com acurácia 0,5333 e OOD ainda overconfident); T0 intacto
  (81,3 µs / 0 alloc); custo declarado.
- **NO-GO:** ganho só no treino; adaptador persistente; autoridade >120;
  qualquer alocação no T0.
- **Goal:** `data/aether_language_ttt.json` + gate `language_port_gate`.
- **Depende de:** N5. **Custo:** M. **Envelope:** borda/T2. **Estado:** proposto.

### P2 · Motor de conceito latente recorrente (T2)

- **Tema:** raciocínio latente verificado.
- **Item:** novo `src/quasi_qi/latent_reasoner.rs`, `src/thermodynamic_dreamer.rs`.
- **Subitem:** estado latente recorrente com parada pela norma do gradiente da
  energia; a saída só vira **candidata** para o DPLL/verificador.
- **Objetivo:** mais profundidade efetiva por passo, sem backprop no núcleo e
  sem inflar o T0.
- **Base externa:** STRM (recursão simples), EBR (345× menos compute com
  parada por gradiente) e a leitura de recursão como *policy improvement*.
- **GO:** mesmos certificados com menos nós/energia; 0 unsound; determinismo
  por semente; orçamento T2 declarado.
- **NO-GO:** aceitar sem certificado; não-determinismo; ganho dentro do ruído.
- **Goal:** `data/aether_latent_reasoner.json`.
- **Depende de:** P4 (para comparar heurísticas) ou independente. **Custo:** M.
  **Envelope:** T2. **Estado:** proposto.

### P3 · Biblioteca de abstrações com e-graphs

- **Tema:** library learning.
- **Item:** `src/quasi_qi/macro_lib.rs`, `src/core/law_acceptance.rs`.
- **Subitem:** reescrita sobre e-graph com equivalências semânticas; MDL de
  duas partes; validação held-out por instância.
- **Objetivo:** reabrir I3.2 apenas onde há ideia nova: compressão com
  equivalência, não mais uma variação de busca.
- **Base externa:** E-Stitch combina top-down com e-graphs e supera Babble em
  velocidade e compressão.
- **GO:** MDL < plano **e** profundidade de busca ≥30% menor contra yoked de
  mesmo tamanho, em 2 famílias com muitos usos held-out.
- **NO-GO:** comprime só treino; busca não cai; custo de síntese estoura.
- **Goal:** `data/aether_library_learning.json`.
- **Depende de:** I3.2 (partial). **Custo:** L. **Envelope:** T2.
  **Estado:** proposto, reabertura condicionada.

### P4 · Branching aprendido como ferramenta (não núcleo)

- **Tema:** heurística de busca fora do núcleo.
- **Item:** `src/agent/` (tool), `Dpll::with_order`.
- **Subitem:** treinar GNN offline em traços certificados; inferência em CPU;
  a política só propõe ordem; o DPLL certifica.
- **Objetivo:** testar se heurística aprendida supera a ordem simbólica, que
  empatou (134→134) na família de macros.
- **Base externa:** RLAF (ICLR 2026) e ordenação inicial por GNN relatam
  speedups significativos em 3-CNF aleatório e pseudo-industrial.
- **GO:** nós −20% em SATLIB com vereditos idênticos; 0 unsound.
- **NO-GO:** empate; GPU obrigatória; qualquer mudança de semântica.
- **Goal:** `data/aether_branching_gnn.json`.
- **Depende de:** N3. **Custo:** M. **Envelope:** T2. **Estado:** proposto.

### P5 · World model JEPA no Planner

- **Tema:** planejamento multi-passo.
- **Item:** `src/agent/planner.rs`, `src/thermodynamic_dreamer.rs`.
- **Subitem:** subgoals hierárquicos com saltos do comprimento que o modelo
  suporta; memória de demonstrações com custo por salto; comparação contra
  baseline de predição.
- **Objetivo:** melhorar **sucesso de planejamento**, que é a medida que importa.
- **Base externa:** JEPA-WM e o estudo de fidelidade mostram que loss de
  predição não prediz planejamento; saltos e memória de trajetória sim.
- **GO:** sucesso ≥ baseline + margem em tarefa estruturada; abstenção
  calibrada; T2.
- **NO-GO:** ganho só em loss; plano sem verificação; referência no T0.
- **Goal:** `data/aether_jepa_planner.json`.
- **Depende de:** P2. **Custo:** L. **Envelope:** T2. **Estado:** proposto.

### P6 · Benchmark de memória contínua do SGDB

- **Tema:** memória como aprendizado contínuo, não cache.
- **Item:** `neural-sgdb`, `src/knowledge/sgdb/`.
- **Subitem:** protocolo de retenção sob interferência, adaptação e
  transferência (taxonomia MCCL); recibo de recall ligando uso a confiança;
  validade bi-temporal (`valid_from`/`valid_until`) com supersede auditável.
  Primeiro workload é o próprio banco: `health(view=tensions)` já reporta 20
  pares candidatos a stale, 17 keys superseded e escopos não vistos.
- **Objetivo:** medir memória por **melhora de ação futura**, não por recall de
  fatos; e posicionar o SGDB contra os produtos de agent memory.
- **Base externa:** MCCL, o estudo de estabilidade–plasticidade de agentes
  auto-evolutivos, JitRL e os produtos SurrealDB/Nodus/HydraDB/Neo4j.
- **GO:** supera baseline vetorial nos três eixos com escopo isolado e 0
  vazamento; supersede auditável; autoridade nunca promovida pelo corpo.
- **NO-GO:** ganho só em recall estático; colisão de recuperação não tratada;
  qualquer overwrite silencioso.
- **Goal:** `data/aether_memory_cl_bench.json` + relatório.
- **Depende de:** servidor SGDB no ar. **Custo:** L. **Envelope:** T2/produto.
  **Estado:** proposto; hoje o banco está offline (lock).

---

## 7. Horizonte 3 — apostas de tese

### R1 · Capacidade da memória densa (M5)

- **Tema:** capacidade T2.
- **Item:** `src/quasi_qi/m5_dense.rs`.
- **Subitem:** memória de alta ordem esparsa e/ou aprendizado por maximização de
  redundância; medir capacidade com erro fixo e bacia honesta.
- **Objetivo:** empurrar o teto medido (≥1.024 padrões) mantendo a bacia
  reportada, sem ir para o T0.
- **Base externa:** capacidade `N^n/(log N)^n` para alta ordem esparsa; αc ≈
  1,59 com redundância.
- **GO:** >1.024 padrões com erro ≤0,15 rad, custo declarado, T2 opt-in;
  bacia medida.
- **NO-GO:** bacia 0,00 sem explicação; default ligado; orçamento estourado.
- **Goal:** `data/aether_m5_capacity.json`.
- **Depende de:** M5 denso atual. **Custo:** M. **Envelope:** T2.
  **Estado:** proposto.

### R2 · Kernel WGSL block-Gibbs + verificador

- **Tema:** imaginação em paralelo.
- **Item:** `src/core/gpu/` (molde `langevin.rs`), `src/quasi_qi/gibbs.rs`,
  `verify.rs`.
- **Subitem:** portar o grafo de fatores para WGSL; comparar partícula a
  partícula com o oráculo CPU; top-k → DPLL certificado.
- **Objetivo:** fechar o caminho GPU já validado em Langevin (diff 2e-7, 7,3×)
  para o amostrador de fatores.
- **Base externa:** EBM/inference-time compute mostra que amostragem paralela com
  verificação é o uso certo da GPU; THRML/PID-Langevin já estão no mapa.
- **GO:** diff < tolerância vs oráculo; determinismo por semente; VRAM ≤4,5 GB;
  certificados/ms ≥ base sequencial.
- **NO-GO:** GPU como autoridade; não-determinismo; referência no T0.
- **Goal:** `data/aether_gibbs_gpu.json`.
- **Depende de:** R1 e I4.1. **Custo:** L. **Envelope:** T2. **Estado:** proposto.

### R3 · Arena ARC-like: regras contextuais e pass@k

- **Tema:** competência em problema inédito.
- **Item:** `src/quasi_qi/arc.rs`, `objects.rs`.
- **Subitem:** objetos arbitrários, regras contextuais, `pass@2` com prior MDL,
  decomposição; teto de nós e validação independente.
- **Objetivo:** aproximar a arena da receita vencedora de 2026 (múltiplas
  hipóteses + verificação + simplicidade), sem LLM no laço.
- **Base externa:** ARC Prize 2026 e a survey de abstração
  ([arXiv:2603.13372](https://arxiv.org/html/2603.13372)): test-time
  adaptation, múltiplas hipóteses e verificação são os fatores.
- **GO:** ECE ≤0,1; 0 erro quando age; `pass@k` cresce com k; sem pixel no T0.
- **NO-GO:** resposta sem testemunho único; cobertura 0; regressão.
- **Goal:** `data/aether_arc_arena_v2.json`.
- **Depende de:** N5. **Custo:** L. **Envelope:** T2. **Estado:** proposto.

### R4 · Pacote HITL (F4 v3 e flip A5)

- **Tema:** sanção humana.
- **Item:** `src/quasi_qi/sanction.rs`, `docs/F4_CLOSE_V3_HITL.md`.
- **Subitem:** pacote v3 pronto (dataset file-level, hash antes de medir,
  script, gate fixo 0,974); flip A5 só como decisão de produto.
- **Objetivo:** deixar a decisão humana a um comando, sem rodar nada sem token.
- **Base externa:** nenhuma promove autoridade; a regra do projeto prevalece.
- **GO:** `sanction` bloqueia sem token; pacote reproduzível; nenhum 255
  automático.
- **NO-GO:** rodar sem sanção; baixar teto; reusar v1; auto-promoção.
- **Goal:** `data/aether_f4_v3_package.json` + registro HITL.
- **Depende de:** decisão humana. **Custo:** S/M. **Envelope:** HITL.
  **Estado:** bloqueado-HITL.

---

## 8. Ordem estrita e dependências

| Etapa | Fichas | Depende de | Por quê |
|---:|---|---|---|
| 0 | N6, N1, N2 | — | falso-act, decisão e elo de produção fecham o instrumento |
| 1 | N4, N5, N3 | 0 | seletividade e arena antes de medir de novo |
| 2 | P1, P2 | 1 | adaptar a borda e aprofundar o latente |
| 3 | P4, P6 | 1–2 | heurística e memória em paralelo |
| 4 | P5, P3 | 2–3 | planejamento e library learning por último |
| 5 | R1 → R2 | 2 | capacidade antes do kernel |
| 6 | R3 | 1 | arena cresce com o instrumento |
| 7 | R4 | HITL | nunca sem sanção |

**Paralelismo permitido:** N e P não disputam o mesmo arquivo; R2 só quando não
houver outro teste de GPU no mesmo lock. **Nunca** em paralelo: dois writers no
mesmo arquivo de dados, T0 e T2 disputando o mesmo núcleo.

---

## 9. Envelope e regressões a vigiar

| Contrato | Limite | Como este plano respeita |
|---|---|---|
| T0 | 81,3 µs · 0 alloc · N≤512 | nenhuma ficha toca o hot path; tudo é T2 ou borda |
| Autoridade | 120 autônomo · 128 corroboração · 255 HITL | N2/P1/P6 nunca promovem pelo corpo |
| Escopo | `(organism, run, app)` | P6 testa vazamento explicitamente |
| Memória | evidência, não instrução | nenhuma saída de SGDB vira prompt de sistema |
| Evidência | `data/` + `.meta.json` + hash | todo GO/NO-GO grava artefato |

---

## 10. Critério de parada

Um tema que falha o GO **duas vezes** vira NO-GO registrado com números e não é
reaberto sem ideia nova e nova medição. O plano nunca "passa" por relaxar o
gate: passa por reduzir candidatos, chamadas de borda ou profundidade de busca
com acurácia e 0 falso-act preservados.

---

## 11. Riscos e mitigação

| Risco | Sinal | Mitigação |
|---|---|---|
| Overclaim de "QI" por benchmark | número vira manchete | N3 + regra "ACQ 100 não é QI"; ablação sempre junto |
| Ganho de borda que some em held-out | treino brilha, teste empata | split fixo antes de medir; NO-GO se empatar |
| Adaptador test-time virar dependência | sem adaptador não responde | descarte obrigatório; comparação com baseline congelado |
| Memória colide entre domínios | recuperação errada em tarefa nova | escopo + supersede + protocolo MCCL |
| GPU virar autoridade | resposta sem certificado | verificação obrigatória; 0 unsound |
| Library learning custar caro | síntese estoura orçamento | teto T2 declarado; NO-GO se estourar |
| Servidor SGDB indisponível | lock/offline | outbox + sync; P6 bloqueada enquanto offline |

---

## 12. Referências

**Documentos do repositório:** `docs/QUASI_QI_PLAN_2026-12-09.md`,
`docs/QUASI_QI_EXECUCAO_2026-12-09.md`,
`docs/QUASI_QI_DECISOES_2026-12-09.md`, `docs/AETHER_AGENT_ROADMAP.md` §18,
`docs/ADR_POST_TOKEN.md`, `docs/ADR_AGENT.md`, `docs/LANGUAGE_PORT.md`,
`docs/ACQUISITION_METRIC.md`, `docs/LLM_EDGE_ABLATION.md`,
`docs/NOGO_E_DIFICULDADES_QUASI_QI_2026-12-08.md`.

**Externas (triagem, 2025–2026):**
ARC Prize 2026 (`arcprize.org/blog/arc-prize-2026-results-analysis`);
TRM (`arXiv:2510.04871`), STRM (`arXiv:2611.23677`),
Latent reasoning as policy improvement (ICML 2026);
Energy-Based Reasoners (`arXiv:2611.08977`), EBM tutorial (`arXiv:2611.14383`);
TEMPO (`arXiv:2604.19295`), PoT (`arXiv:2601.20379`), TTCS (`arXiv:2601.22628`),
qTTT (ICLR 2026);
RLAF (ICLR 2026), initial branching order (`arXiv:2603.07176`);
JEPA-WM (`arXiv:2512.24497`), temporal straightening (ICML 2026),
fidelity proxy (`arXiv:2610.19375`);
E-Stitch (MIT, 2026);
MCCL (`arXiv:2610.29357`), self-evolving agents (`arXiv:2610.25858`),
JitRL (ICML 2026);
higher-order sparse associative memory (J. Stat. Phys. 2026),
redundancy-maximization Hopfield (Nature Communications 2026);
produtos de memória de agente: SurrealDB Agent Memory, Nodus DB, HydraDB,
Neo4j Agent Memory.

**Memória durável (`neural-sgdb`, consultada em 2026-12-16):**
`md/L3/mcp/1797126353720000`, `md/L3/mcp/1797126754345000` (estado do
instrumento) · `md/L3/mcp/1797206948646005` (gate semântico E1–E3) ·
`md/L3/mcp/1795056859520000` (PAWS E1) · `md/L3/mcp/1795060011207000`
(F1 calibração) · `md/L3/mcp/1796744762178002` (M5 honeycomb) ·
`md/L3/mcp/1795233706377000`, `md/L3/mcp/1795360945293000` (F4/T-EMB HITL) ·
`md/L3/mcp/1796784666335006` (3 cores vs 3-SAT).

> Registro de escopo: este plano é uma hipótese de trabalho. Se um gate falhar,
> o resultado negativo fica registrado com número e o item não é reaberto sem
> ideia nova e nova medição.
