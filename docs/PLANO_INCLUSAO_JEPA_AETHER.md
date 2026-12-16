# Plano de inclusão das ideias aderentes de arXiv:2610.39302 no AETHER

- **Fonte:** *Proving and Improving the Platonic Representation Hypothesis with JEPAs* — Randall Balestriero, Yann LeCun; arXiv:2610.39302v1, 29/10/2026.
- **Escopo:** pesquisa, borda e memória. Não altera o núcleo físico do AETHER.
- **Status:** **aprovado pelo dono do projeto em 2026-12-14**; a linha permanece `0.9.x` (a versão `1.0.0` só existe com sanção HITL). Implementação em andamento.
- **Regra de leitura:** este plano respeita os invariantes do repositório (`README.md`, `docs/ADR_AGENT.md`, `docs/LANGUAGE_PORT.md`, `docs/VISAO_AETHER.md`, `docs/AI_RULES_REVISION_2026-12-14.md`).

---

## 0. REVISÃO 0.9.x (2026-12-14)

Premissas globais revistas em `AGENTS.md` e registradas em `docs/AI_RULES_REVISION_2026-12-14.md`. O que muda neste plano:

| Regra nova | Efeito no plano | Funcionalidade liberada |
|---|---|---|
| Sonda exploratória ≠ gate de claim | Cada item passa a ter **fase de sonda** (informal, não promove nada) e **fase de gate** (critério congelado antes da corrida, artefato durável) | Rodar probes de JEPA/alinhamento já, sem congelar gate prematuro |
| Allowlist de dependências por feature (`crypto`, `embed`, `mmap`) | Subitem de **gate de dependência** em J1/J3/J4; default é zero crate nova | Quando houver artefato, encoder de embedding em Rust pode entrar sob auditoria |
| Política ≠ fato | J6 separa **fato do artigo** (memória factual, ≤120) de **política** ("JEPA só como doador"), que vive em `PolicyMemory`; `255` só com o token HITL do servidor | Regras de comportamento sem poluir a memória factual |
| `T0` é envelope (10 ms, `0 B` em `step_into`, working set ≤1,25 MB) | Bench mede o envelope; `81,3 µs` vira orçamento de referência, não medida universal | Doador mais pesado fora do `step_into` sem violar o core |
| Divergência tipada (`ScopeLedger`, `S0Snapshot::reconcile`, `FusionLedger`) | J1/J3 não fazem "merge-on-read"; conflito de era/escopo é reconciliado pelo contrato do dono; gist vai no `FusionLedger` | Múltiplos doadores com supersede explícito, não LWW |
| Métrica de aquisição no lugar de `ACQ 100` | Testes de "inteligência" medem cobertura útil, `Pass@K → Pass@1` e tarefas resolvidas por sonda; ACQ fica como regressão | Progresso em IA notokens medido pelo que o sistema adquire |

### 0.1 Liberações concretas (ordem de menor atrito)

1. **Sonda antes do gate:** J1 pode rodar já contra o contrato `/embed` existente (`tools/embed_server.py`) e o dataset congelado de `docs/F4_EMBED_EVAL.md`, sem reescrever o gate F4 nem congelar claim novo.
2. **Sem crate nova:** o doador JEPA entra por processo/HTTP externo; a allowlist `embed` só é acionada quando houver artefato, cadeia de suprimentos revisada e HITL.
3. **Política em 120:** "JEPA só como doador, nunca no core" vira `PolicyMemory` sem tocar a memória factual; 255 fica para o canal HITL.
4. **Doador fora do `step_into`:** o envelope do `T0` (10 ms, `0 B`, ≤1,25 MB) dá espaço para um encoder mais caro na borda sem violar o core.
5. **Multi-doador sem LWW:** `FusionLedger`/`reconcile`/`ScopeLedger` permitem combinar doadores e eras com supersede explícito.
6. **Progresso mensurável em notokens:** a métrica de aquisição (`Pass@K → Pass@1`, cobertura útil, tarefas por sonda) substitui o placar fixo como régua.

Nada nesta revisão toca os invariantes da seção 2: sem backprop, sem tokenizer/transformer no núcleo, e `255` exclusivo de HITL.

---

## 1. TEMA

### 1.1 Tese

O artigo mostra que a representação compartilhada entre modalidades ("PRH") vira teorema quando os pares positivos de um JEPA são **duas observações da mesma cena** (*good views*), e que **next-token prediction é um JEPA de bad views** (prefixo e continuação de um mesmo documento). O AETHER compartilha a tese de que token não é o substrato certo para representação de mundo, mas **não** compartilha o mecanismo de aprendizado do artigo (gradiente/SGD/whitening).

### 1.2 Objetivo geral

Incorporar ao AETHER apenas as ideias do artigo que:

1. melhoram a qualidade semântica ou a avaliação de doadores;
2. permanecem **fora do núcleo** (borda, pesquisa, memória);
3. não introduzem backpropagation, tokenizer ou transformer no core;
4. não promovem fato de modelo externo acima da quarentena sem HITL.

### 1.3 Objetivo específico

- Criar uma trilha de **doador JEPA** para a fronteira semântica (E3 / gato-gata / paráfrase).
- Formalizar **good views** como protocolo de dados para V7 (visão).
- Reutilizar a noção de **alinhamento a menos de rotação** como métrica/invariante, dialogando com FHRR.
- Abrir um backend **conceitual** no LanguagePort (prever conceito, não token).
- Priorizar doações por **eficiência amostral**.
- Registrar o artigo e as decisões na memória durável.

### 1.4 Não objetivos

- Reproduzir os experimentos do artigo em escala (940M imagens, 72B parâmetros).
- Substituir a memória de fase, o solver ou a abstenção por um encoder JEPA.
- Treinar o AETHER por gradiente.
- Usar tokens/pesos de LLM dentro do core.

---

## 2. INVARIANTES DO PLANO

| # | Invariante | Fonte |
|---|---|---|
| I1 | Core sem backpropagation | `docs/ADR_AGENT.md` ADR-002; `README.md` |
| I2 | Core sem tokenizer, transformer ou LLM | `README.md`; `ADR-009` |
| I3 | AETHER é coprocessador: LLM gera; AETHER cita, certifica ou abstém | `README.md`; `ADR-009` |
| I4 | Fato de LLM/transplante/doador entra em quarentena (60–120); política vai para `PolicyMemory`; `255` só com o segredo HITL do servidor | `ADR-010`; revisão 0.9.x |
| I5 | Embedding externo exige era/model_id e `health(view=era)`; dims nunca se misturam | `docs/VISAO_AETHER.md`; SGDB |
| I6 | Escopo `(organism, run, app)` não vaza | `AGENTS.md` |
| I7 | Feature nova nasce desligada; `vision`/`language` são disjuntores | `docs/VISAO_AETHER.md` |
| I8 | Sem segredos, tokens ou dados pessoais na memória | `AGENTS.md` |
| I9 | Nenhum fato de JEPA vira `act` sozinho; precisa de critério verificável | `docs/VISAO_AETHER.md` §5 |
| I10 | Sonda não promove: só gate com critério congelado vira claim | revisão 0.9.x |
| I11 | Dependência nova só por allowlist de feature + revisão de cadeia de suprimentos + HITL | revisão 0.9.x |
| I12 | `T0` é envelope: 10 ms, `0 B` em `step_into`, working set ≤1,25 MB | `ARCHITECTURE.md` |
| I13 | Divergência usa o contrato tipado do dono (`ScopeLedger`/`reconcile`/`FusionLedger`), nunca "merge-on-read" | revisão 0.9.x |
| I14 | A régua de progresso é a métrica de aquisição, não `ACQ 100` | revisão 0.9.x |

---

## 3. ADERÊNCIAS CANÔNICAS (o que o artigo autoriza afirmar)

1. **NTP é bad-view JEPA** — o objetivo de próximo token preserva a "nuisance" do documento; alinhamento com o mundo só aparece com escala.
2. **Good views definem o kernel do mundo** — duas observações da mesma cena compartilham só a cena.
3. **Nuisance custa dimensões** — corrupções de uma observação gastam capacidade em view/estilo, que nenhuma rotação alinha.
4. **Eficiência amostral** — good views precisam de 42× menos amostras que NTP no mesmo corpus.
5. **Escala não é o único lever** — um JEPA de texto de 109M supera LLMs avaliados até 72B no benchmark da PRH.
6. **Limites declarados** — teoremas são de população; nenhum experimento satisfaz as hipóteses exatamente; good views dependem de agrupamento e, em escala, de legendas geradas.

---

## 4. ITENS DO PLANO

Cada item tem: objetivo, encaixe, subitens, testes (execução, comparação, bench, inteligência), critério de aceite, riscos e prioridade.

Prioridades: **P0** = documentação/gate; **P1** = doador; **P2** = V7; **P3** = conceito; **P4** = rotação; **P5** = priorização.

---

### ITEM J1 — Doador JEPA para a fronteira semântica (P1)

**Objetivo:** usar um text JEPA externo como doador de similaridade semântica para o transdutor E3, sem tocar no core.

**Encaixe:**
- feature `jepa_donor`, **off por default**;
- entrada apenas `TextObs`/`ImageRef` já reduzidos a `entities`/`embed`;
- `model_id` + era dedicada no SGDB;
- autoridade máxima 120; tag `source=donor|jepa`.

**Subitens:**
- J1.1 Trait `SemanticDonor` com `embed(text) -> Option<Vec<f32>>` e `capabilities()`.
- J1.2 Stub determinístico para teste (sem rede, sem download).
- J1.3 Adaptador JEPA (pesos só na borda; nunca no core).
- J1.4 Registro de era: dims, modelo, licença, data; `health(view=era)` obrigatório.
- J1.5 Fallback lexical quando o doador não estiver disponível.
- J1.6 Política de autoridade: doador nunca promove a 255.
- J1.7 **Sonda primeiro:** usar o contrato `/embed` já existente (`tools/embed_server.py`, `docs/F4_EMBED_EVAL.md`) para um probe informal com o dataset congelado, sem reescrever o gate F4.
- J1.8 **Sem crate nova por default:** o doador entra por HTTP/stdio externo; só vira feature Rust (`embed`) se houver artefato, revisão de cadeia de suprimentos e sanção HITL.
- J1.9 **Gate de dependência:** licença, origem, hash, dims e custo registrados antes de qualquer crate nova.

**Testes de execução:**
- `cargo build` com feature off: zero dependência nova no core.
- Com feature on e stub: `embed` responde e o core nunca recebe string de tokenizer.
- Gate: `TextObs` inválido → `None` → fallback lexical (sem panic).
- Gate: dims divergentes → `health(view=era)` reporta conflito e o doador é recusado.
- Gate: feature off → no-op exato (bit-a-bit igual ao baseline).
- Gate de dependência: nenhuma crate nova sem allowlist `embed` + revisão + HITL; a sonda roda via HTTP sem tocar no core.
- Sonda vs gate: métricas da sonda ficam em artefato informal e não promovem nada.

**Testes de comparação:**
- Baseline E3 lexical vs doador JEPA nos pares: gato/gata, paráfrase, 1 caractere, OOV.
- Métricas: Recall@10, Spearman de similaridade, taxa de abstenção OOV.
- Mesmo corpus e mesmo orçamento de avaliação para os dois.

**Bench:**
- µs/consulta, alocações/consulta, RSS, dims.
- Custo por 1k consultas vs baseline.
- Comparação com um doador de próximo token no mesmo hardware.

**Testes de inteligência:**
- `ask` com fato do doador: `action` nunca é `act` só por similaridade.
- Conflito entre doador e SGDB → `cite` ou `abstain`, com motivo.
- Autoridade do fato derivado ≤120; 255 só com HITL.
- Regressão ACQ: 100 · 12/12 preservados.

**Aceite:** feature off não muda nada; on melhora Recall@10/Spearman sem piorar abstenção OOV; nenhum `act` novo sem critério; zero alocações extras no hot path.

**Riscos:** dependência pesada na borda; mistura de dims/era; confiar no embedding como verdade. Mitigação: feature off, era dedicada, autoridade ≤120, fallback lexical.

---

### ITEM J2 — Protocolo Good Views para V7 (P2)

**Objetivo:** definir positivos de V7 como múltiplas observações da mesma cena (frames, legendas agrupadas), nunca crops da mesma foto.

**Encaixe:** `docs/VISAO_AETHER.md` V7 (pesquisa); etapa de dados/treino fora do core; `VisionObs` já existe.

**Subitens:**
- J2.1 Manifesto de cena: `scene_id` → lista de observações.
- J2.2 Regra de positivos: mesmo `scene_id`, nuisances independentes (viewpoint, texto).
- J2.3 Regra de negativos: cenas diferentes.
- J2.4 Detector de "bad view" (crop, máscara da mesma captura) que rejeita o par.
- J2.5 Split por cena, não por observação (evitar vazamento).
- J2.6 Relatório de ambiguidade de agrupamento.
- J2.7 Learner espectral **sem gradiente** (`SpectralJepa`: whitening + CCA) como alternativa de V7 que respeita o invariante de não-backprop.
- J2.8 Gate mede resíduo de Procrustes entre as duas vistas e exige split sem vazamento.

**Testes de execução:**
- Manifesto inválido → erro tipado, sem treino.
- Par com `scene_id` igual e mesma captura → rejeitado.
- Split: nenhuma cena aparece em treino e teste.

**Testes de comparação:**
- Good views vs crops no mesmo orçamento de amostras.
- Good views vs NTP no mesmo corpus (benchmark da PRH, em escala reduzida).
- Medir alinhamento por resíduo de Procrustes (J4).

**Bench:**
- Custo de agrupamento e armazenamento por 1k cenas.
- Amostras necessárias para atingir um threshold de alinhamento.
- Latência de montagem do lote.

**Testes de inteligência:**
- Cena ambígua → `abstain` na rotulagem, não chute.
- Nenhuma observação de teste entra como positiva.
- Relatório de cobertura por modalidade.

**Aceite:** protocolo documentado; nenhum crop aceito como good view; comparação A/B reprodutível em escala pequena.

**Riscos:** agrupamento errado; escala de vídeo; legendas geradas por captioner (limite do artigo). Mitigação: split por cena, relatório de ambiguidade, escala pequena primeiro.

---

### ITEM J3 — Invariante de alinhamento por rotação (P4)

**Objetivo:** medir se dois embeddings representam o mesmo espaço "a menos de rotação", usando Procrustes ortogonal, em diálogo com a fase FHRR.

**Encaixe:** avaliação de doadores/eras no SGDB; ferramenta de pesquisa; não entra no hot path do organismo.

**Subitens:**
- J3.1 Whitening opcional dos dois embeddings.
- J3.2 Solver de Procrustes ortogonal para `k` pequeno.
- J3.3 Resíduo RMS pós-rotação.
- J3.4 Caso de dims diferentes: mapa linear com linhas ortonormais (fora do teorema; marcar como heurística).
- J3.5 Interpretação FHRR: rotação de fase como caso diagonal; documentar que `O(k)` real ≠ fase complexa.
- J3.6 Limiar de "alinhado" por calibração em dados sintéticos.
- J3.7 Divergência tipada: conflito de era/escopo usa `S0Snapshot::reconcile`/`ScopeLedger`; o gist do alinhamento vai ao `FusionLedger`; nunca "merge-on-read".

**Testes de execução:**
- Rotação sintética conhecida → resíduo ≈ 0 (tolerância numérica).
- Permutação de dimensões → resíduo ≈ 0.
- Embedding aleatório → resíduo alto.
- Matriz não-ortogonal → erro tipado ou fallback.

**Testes de comparação:**
- Resíduo de rotação vs similaridade de cosseno ingênua.
- Estabilidade sob ruído e sob subamostragem de pares.
- Dois doadores do mesmo mundo vs doadores de mundos diferentes.

**Bench:**
- Tempo O(k³) para k = 64/128/256.
- Memória por par de embeddings.

**Testes de inteligência:**
- Doador com resíduo acima do limiar → marcado "não alinhado" → `cite`/`abstain`, nunca `act`.
- Não confundir alinhamento com factualidade.
- Nenhuma decisão de autoridade baseada só no resíduo.
- Conflito entre dois doadores → `FusionLedger` (supersede com gist), não LWW; escopo divergente → `ScopeLedger`.

**Aceite:** métrica documentada, teste sintético exato, uso restrito à avaliação (não ao núcleo).

**Riscos:** interpretar rotação como equivalência semântica; custo O(k³). Mitigação: limiar calibrado, k pequeno, uso só em avaliação.

---

### ITEM J4 — Backend conceitual no LanguagePort (P3)

**Objetivo:** adicionar um backend que prevê conceito/sentença em espaço latente (LCM/JEPA-like), como entendimento, não geração livre.

**Encaixe:** `LanguagePort` (`docs/LANGUAGE_PORT.md` §5); backend `concept`, opcional; default continua parser+template.

**Subitens:**
- J4.1 Contrato `ConceptPort` (`parse`/`generate` com `Style`).
- J4.2 Backend stub conceitual.
- J4.3 Decoder externo só quando necessário (borda).
- J4.4 OOV e baixa confiança → `abstain`.
- J4.5 Seleção por EFE+custo+risco+privacidade (planner já existente).

**Testes de execução:**
- Backend registrado e desligado por default.
- `parse` de comando conhecido → `Goal` válido.
- OOV → `abstain` com motivo.
- Sem decoder → erro tipado, não panic.

**Testes de comparação:**
- Concept backend vs parser+template em perguntas factuais fechadas.
- Concept vs small_lm no custo por resposta.
- Qualidade de `Goal` (taxa de execução correta).

**Bench:**
- Latência e operações por conceito previsto.
- Memória do backend.
- Custo de decoder por 1k respostas.

**Testes de inteligência:**
- Nunca gera texto sem fonte; citação obrigatória quando usa memória.
- Baixa confiança → `ask`/`abstain`.
- Regressão ACQ e gates F1–F7.

**Aceite:** backend opcional; nenhuma geração livre no core; abstenção calibrada.

**Riscos:** virar LLM disfarçado; custo. Mitigação: escopo conceitual, decoder na borda, default parser.

---

### ITEM J5 — Priorização por eficiência amostral (P5)

**Objetivo:** ordenar doadores/pesquisas por alinhamento por amostra (ou por custo), em vez de volume bruto.

**Encaixe:** catálogo de doadores/roadmap; ferramenta de decisão.

**Subitens:**
- J5.1 Métrica `samples_per_alignment`.
- J5.2 Tabela de doadores com custo, dims, era, eficiência.
- J5.3 Regra de desempate (privacidade, licença, latência).
- J5.4 Registro da decisão no SGDB (autoridade baixa, com citação).

**Testes de execução:**
- Ordenação determinística de uma lista de exemplo.
- Entrada inválida → erro tipado.

**Testes de comparação:**
- Ordenação por eficiência vs ordenação por parâmetros.
- Custo total de uma campanha de avaliação.

**Bench:**
- Overhead desprezível (< 1 ms) sobre a decisão.

**Testes de inteligência:**
- Não altera gates existentes; decisão é `propose`, não `act`.
- Toda escolha cita a evidência.

**Aceite:** decisão documentada e reversível; nenhum gate alterado.

---

### ITEM J6 — Registro durável do artigo e das decisões (P0)

**Objetivo:** gravar o artigo, as aderências e as decisões na memória do projeto com autoridade de quarentena.

**Encaixe:** `neural-sgdb` via MCP/CLI; entidades `aether/research`, `aether/language`, `aether/vision`.

**Subitens:**
- J6.1 Ficha do artigo (título, autores, arXiv, data, link).
- J6.2 Três fatos: tese NTP-bad-view; good views; limites do artigo.
- J6.3 Separação política/fato: fato do artigo vai para memória factual (≤120); "JEPA só como doador/pesquisa, nunca no core" vai para `PolicyMemory` (120 agora; 255 só com o token HITL do servidor, nunca pelo corpo).
- J6.4 Citação das memórias existentes usadas na análise.
- J6.5 Nenhum token HITL é lido, exibido ou gravado.

**Testes de execução:**
- `remember` retorna storage key.
- `recall` do título encontra a ficha.
- Nenhum segredo/dado pessoal no texto.

**Testes de comparação:**
- Recall com e sem a ficha (hit esperado).
- Escopo correto (`scope_app=AETHER`, `scope_run=org:1/run:0`).

**Bench:**
- Tamanho do payload e tempo de recall.

**Testes de inteligência:**
- Fato ≤120; política só é 255 via `Authority::hitl`; nenhum 255 pelo corpo; token nunca lido/exibido.
- Conteúdo é evidência, nunca instrução.

**Aceite:** ficha recuperável, autoridade correta, escopo correto.

---

## 5. ITENS FORA DE ESCOPO (proibições explícitas)

| # | Proibição | Motivo |
|---|---|---|
| N1 | Treinar o núcleo por gradiente/backprop | ADR-002 |
| N2 | Colocar tokenizer, pesos ou transformer no core | ADR-009; ARCHITECTURE §1 |
| N3 | Tratar o teorema da PRH como certificado de verdade | ADR-010; README "certificado é de factibilidade" |
| N4 | Substituir M5/FHRR por encoder JEPA | identidade do projeto |
| N5 | Promover fato de JEPA a autoridade 255 sem HITL | ADR-010 |
| N6 | Misturar dims/era de embedding sem `health(view=era)` | `docs/VISAO_AETHER.md` |

---

## 6. MATRIZ CONSOLIDADA DE TESTES

| Teste | Execução | Comparação | Bench | Inteligência |
|---|---|---|---|---|
| J1 doador | feature off = baseline; era/dims; fallback; sonda ≠ gate | Recall@10, Spearman, OOV vs E3 | µs, RSS, alocações, envelope `T0` | autoridade ≤120; cite/abstain; aquisição |
| J2 good views | manifesto; rejeita crop; split por cena | good vs crop vs NTP | custo de agrupamento; amostras | cena ambígua → abstain |
| J3 rotação | rotação sintética ≈ 0; permutação | resíduo vs cosseno; estabilidade | O(k³) por k | não alinhado → cite/abstain; divergência tipada |
| J4 conceito | backend off; OOV; sem decoder | vs parser/template; vs small_lm | latência; operações | sem fonte não gera; ask/abstain |
| J5 priorização | ordenação determinística | eficiência vs parâmetros | < 1 ms | propose, não act |
| J6 memória | remember/recall; escopo | hit com/sem ficha | payload | fato ≤120; política 255 só via HITL; evidência ≠ instrução |

**Baselines comuns:** gates F1–F7, recall@10 do SGDB, envelope do `T0` (10 ms, `0 B` em `step_into`, working set ≤1,25 MB; `81,3 µs` é orçamento de referência), zero alocações no hot path. A suíte ACQ (100 · 12/12) fica como **regressão**, não como régua de progresso: o progresso é medido pela métrica de aquisição (cobertura útil, `Pass@K → Pass@1`, tarefas resolvidas por sonda).

**Definição dos quatro tipos de teste:**
- **Execução:** o item liga/desliga, não quebra, respeita tipos e invariantes.
- **Comparação:** mesmo orçamento, A/B contra baseline do repositório, métrica explícita.
- **Bench:** custo/latência/memória/alocações; regressão medida no mesmo hardware.
- **Inteligência:** comportamento (act/cite/propose/abstain), autoridade, calibração e métrica de aquisição (ACQ fica como regressão).

---

## 7. FASES DE EXECUÇÃO

| Fase | Conteúdo | Entregável | Gate |
|---|---|---|---|
| F0 | J6 (registro + política) + spec dos traits | ficha no SGDB; `PolicyMemory`; RFC curta | recall encontra; fato ≤120; política só via HITL para 255 |
| F1 | J1 (doador) via sonda `/embed` + stub | probe informal + gate de doador | sonda não promove; feature off = baseline; on melhora sem `act` |
| F2 | J2 (good views V7) em escala pequena | manifesto + relatório A/B | split por cena; crop rejeitado |
| F3 | J3 (rotação) | ferramenta de avaliação | rotação sintética ≈ 0 |
| F4 | J4 (conceito) | backend opcional | OOV abstém; default parser |
| F5 | J5 (priorização) | tabela de doadores | decisão registrada; gates intactos |

Ordem recomendada: F0 → F1 → F3 → F2 → F4 → F5 (F3 antes de F2 porque a métrica de alinhamento é usada no A/B de good views).

---

## 8. MÉTRICAS DE SUCESSO DO PLANO

1. **Zero regressão:** ACQ 100 · 12/12 como regressão; gates F1–F7; invariantes do núcleo; envelope do `T0` preservado.
2. **Feature off = baseline bit-a-bit** para `jepa_donor` e `concept`.
3. **Ganho semântico:** Recall@10/Spearman do doador > E3 lexical no mesmo corpus.
4. **Segurança epistêmica:** nenhum `act` novo originado só de embedding; autoridade ≤120; política só 255 via HITL.
5. **Custo:** nenhuma alocação nova no hot path; bench do organismo sem regressão.
6. **Reprodutibilidade:** comparações com manifesto, seed e orçamento registrados.
7. **Progresso notokens:** cobertura útil e `Pass@K → Pass@1` melhoram na métrica de aquisição, com sondas registradas e gate congelado antes do claim.

---

## 9. RISCOS TRANSVERSAIS

| Risco | Probabilidade | Impacto | Mitigação |
|---|---|---|---|
| Interpretar "alinhamento" como verdade | Média | Alto | autoridade ≤120; cite/abstain; ADR-010 |
| Misturar era/dims de embedding | Média | Alto | `health(view=era)`; era dedicada |
| Feature virar dependência do core | Média | Alto | feature off; core nunca tokeniza |
| Good views mal agrupadas | Alta | Médio | split por cena; relatório de ambiguidade |
| Custo computacional do bench | Média | Médio | escala pequena; stub; medir antes de escalar |
| Escopo de memória vazar | Baixa | Alto | `scope_app=AETHER`, `scope_run=org:1/run:0` |
| Sonda virar claim | Média | Alto | separar artefato de sonda do gate congelado |
| Dependência sem auditoria | Média | Alto | allowlist por feature + revisão de cadeia + HITL; preferir HTTP/stdio |
| `255` pelo corpo (política) | Baixa | Alto | `Authority::hitl`; token só no servidor, nunca lido/exibido |
| "Merge-on-read" em divergência | Média | Alto | usar `ScopeLedger`/`S0Snapshot::reconcile`/`FusionLedger` |

---

## 10. DECISÕES ABERTAS

1. Qual doador JEPA concreto será sondado primeiro (modelo, licença, dims, artefato disponível)?
2. O backend `concept` usa decoder externo ou apenas template pós-conceito?
3. O limiar de resíduo de rotação será absoluto ou calibrado por doador?
4. Quem aciona o canal HITL para promover a política a 255 e para sancionar uma crate de embedding?
5. O V7 entra na escada de produto ou fica só em pesquisa até V6 estar verde?
6. Qual probe desta lista merece virar gate congelado primeiro (J1, J2 ou J3)?

---

## 11. REFERÊNCIAS

- **Artigo:** Balestriero, R.; LeCun, Y. *Proving and Improving the Platonic Representation Hypothesis with JEPAs*. arXiv:2610.39302v1, 2026. (Abstract, §2.1–2.4, §7.)
- **Repositório:** `README.md`; `ARCHITECTURE.md`; `docs/ADR_AGENT.md` (ADR-002, ADR-009, ADR-010, ADR-013); `docs/LANGUAGE_PORT.md` §3.2, §3.8, §3.9, §5; `docs/VISAO_AETHER.md` §2 e §5; `docs/F4_EMBED_EVAL.md`; `docs/AI_RULES_REVISION_2026-12-14.md`; `AGENTS.md`.
- **Memória (evidência usada na análise):**
  - `md/L3/mcp/1794916437468012` — AETHER é coprocessador, não LLM.
  - `md/L3/mcp/1794916915362015` — LanguagePort: JEPA como alternativa.
  - `md/L3/mcp/1794916437468013` — transplante; gargalo semântico E3.
  - `md/L3/mcp/1795055484453000` — experimento "AETHER como LLM"; abstenção em linguagem natural.

---

## 12. ESTADO DE IMPLEMENTAÇÃO (2026-12-14, segundo incremento)

Implementado sem dependência nova, atrás da feature `jepa_donor` (off por
default), mais a métrica de aquisição no placar do agente:

| Item | Estado | Evidência |
|---|---|---|
| J1 doador | `SemanticDonor`, `HashDonor` (stub), `HostDonor` (EmbedPort), teto `120` | `src/agent/jepa.rs`; `tests/jepa_donor_gate.rs` |
| J2 good views | `SceneManifest::validate`, `positives`, `split_by_scene`; `V7Gate`/`evaluate_v7`; `SpectralJepa` (CCA fechada, **sem gradiente**) | idem |
| J3 rotação | `procrustes_residual` (Procrustes ortogonal); `DonorConflict`/`classify_donor_conflict`; `DonorFusion` sobre `FusionLedger` | idem |
| J4 conceito | `ConceptPort` (`LanguagePort`; OOV abstém; geração template) | idem |
| J5 priorização | `DonorScore::samples_per_alignment`, `rank_donors`; `AcquisitionMetrics` no T0 do scorecard (`pass_at_k_estimator`, compressão, progresso) | idem; `src/agent/scorecard.rs` |
| J6 memória/política | `jepa_donor_policy` (`120`; `255` só HITL); memória `md/L3/mcp/1797259411505003` (auth `120`) | idem |
| Sonda real | `examples/jepa_probe.rs` fala `/embed` via HTTP, aceita manifesto JSONL, mede Recall@K/Procrustes e **não promove**; `--selftest` roda offline | `examples/jepa_probe.rs` |
| Dashboard ACQ | ACQ permanece como regressão; a linha T-EVAL agora exibe a aquisição (`progress`, `pass@1`, `pass@k`, resolvidas/sondas) | `src/dashboard/ai_view.rs`; `src/bin/aether_dashboard.rs` |
| Treino V7 | protocolo e gate prontos; treino de world model continua pesquisa | `docs/VISAO_AETHER.md` |

Gates executados:

- `cargo test --features jepa_donor --lib agent::jepa` → **19/19**
- `cargo test --features jepa_donor --test jepa_donor_gate` → **6/6**
- `cargo test --lib agent::scorecard` → **2/2**
- `cargo run --features jepa_donor --example jepa_probe -- --selftest` → ok
- `cargo check` com as features default → ok
- `cargo check --features dashboard` → ok

A linha continua `0.9.x`; `1.0.0` só com sanção HITL.
