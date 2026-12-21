# F4 v3 — especificação do dataset (A19, para sanção HITL)

Estado atual: F4 **congelada como REPROVADA** (`docs/F4_CLOSE_V3_HITL.md`, autoridade
255). Melhor número da fila V3: **0,9577** (136/142) contra gate **0,974**
(139/142). Regra do projeto: NO-GO medido só reabre com **ideia nova e nova
medição**. Este documento define o que uma v3 precisa ser para valer como
medição nova.

## 1. O problema que a v3 tem de resolver: poder estatístico

Com `n = 142` consultas e `hit@5`, o desvio-padrão da estimativa é
`√(p(1−p)/n) ≈ 0,017` para `p ≈ 0,96`. A margem que o gate exige é de
**1,6 pontos percentuais** (0,9577 → 0,974) — menor que 1 desvio. Ou seja, uma
v3 do mesmo tamanho apenas re-rola ruído: um modelo idêntico pode "passar" ou
"reprovar" por sorte.

Para detectar 1,6 pp com 80% de poder e `α = 0,05` unicaudal:
`n ≈ 2·(1,645+0,84)²·p(1−p)/Δ² ≈ 1.900` casos. **Requisito**: a v3 declara o
poder que entrega e tem `n ≥ 1.900` no braço de gate, ou declara explicitamente
que não consegue resolver a margem e só replica o resultado anterior.

## 2. Contrato do arquivo

Mesmo formato do v2 (`data/embed_eval_set_v2.jsonl`, 865 linhas), para reusar
`tools/embed_eval.py` sem tuning:

- linha 1: `{"type": "meta", "protocol": "...", "sources": [...],
  "n_docs": N, "n_queries": M, "gate": {"hit5": 0.974, "k": 5, "k_rrf": 60}}`
  com `gate` **inalterado**;
- demais linhas: documentos e consultas no schema do v2;
- SHA-256 do arquivo registrado em `data/reports/` **antes** da primeira corrida.

## 3. Coleta (o que torna v3 uma medição nova)

1. **Casos novos**, não derivados do v2: nada de editar queries do v2 nem
   reusar os mesmos pares com ouro reescrito (lição 1 do fechamento: cirurgia no
   ouro não resolve).
2. **Proveniência por caso**: cada consulta traz fonte (arquivo#seção, fato,
   dump) e autor. Sem caso sem origem.
3. **Estratos declarados** e preservados: idioma (pt/en/misto), tipo de
   consulta (fato direto, multi-hop, paráfrase, negação, escopo), dificuldade.
   O relatório final publica hit@5 por estrato, não só a média.
4. **Sem contaminação conhecida**: nenhum caso copiado de prompts de treino do
   modelo avaliado; se não for possível garantir, declarar a limitação.
5. **Documentos**: `n_docs` ≥ o do v2 (722) e cobrindo as mesmas fontes
   declaradas, para que o recall@5 não mude por tamanho de corpus.

## 4. Split dev / gate (anti-overfitting)

- **dev**: até 30% dos casos, público, usado para iterar modelos/prompts.
- **gate**: ≥ 70%, congelado, hash publicado antes, **nunca visto** durante o
  desenvolvimento. O veredito sai só do gate.
- O gate usa o mesmo protocolo do v2: `hit@5`, `k=5`, `RRF 60`, sem pós-tunning
  depois do número.

## 5. Pré-registro e sanções

1. Sanção HITL da **especificação** (este documento) antes de coletar.
2. Sanção HITL do **modelo por família** antes da corrida (um modelo por
   família: denso, híbrido, rerank), sem trocar depois de ver o número.
3. Corrida única por modelo sancionado; placares versionados em
   `data/reports/`.
4. Autoridade 255 só pelo canal humano (chat/fórum), nunca pelo corpo.

## 6. O que o flip A5 provaria — e o que não provaria

- **Provaria**: que, num conjunto novo e com poder suficiente, o melhor
  sistema sancionado atinge hit@5 ≥ 0,974 sem baixar o teto.
- **Não provaria**: qualidade em produção, latência, nem generalização para
  outro domínio de consultas; eval ≠ produto (lição 4).
- **Não reabre**: G7, esparso/ColBERT do BGE, Embedding 4B/8B nem reescrita do
  ouro sem sanção nova.

## 7. Custo estimado

Embedding de `n_docs + n_queries` a 1024d é barato; o rerank é o custo
dominante (pares do pool 50). Com `n ≈ 1.900`, o rerank cresce ~13× sobre os
7.100 pares do v2 — declarar o orçamento antes da corrida e rodar só se
sancionado.

## 8. Pendência de decisão

Este documento precisa da sua sanção para virar execução. Sem ele, A19
permanece bloqueada e F4 continua congelada.

## 9. Estado da coleta (2026-12-20, sancionada)

Coleta executada por `tools/gen_f4_v3.py` (seed `0xF403`, split 30/70 **por
documento de origem**), corpus de 1.878 documentos:

| Conjunto | n | lexical | semantic | hard | SHA-256 |
|---|---:|---:|---:|---:|---|
| dev | 2.038 | 795 | 812 | 431 | `0d7a9b4808e06bab26b60e9c9a96c9ae35ec666a60f5f97e948c50f809289c58` |
| gate | 4.899 | 1.787 | 2.038 | 1.074 | `b6126df83af633c4eb7e42e072210ddbdfcea945c25fce3f3a4107990bd21c98` |

- Nenhuma consulta é cópia normalizada de uma consulta do v2.
- O dump do nsgdb foi reconstruído do corpus congelado do v2 (`target/` é
  efêmero); `gen_f4_v3.py` o recria.
- Linha de base lexical (BM25) no gate: **hit@5 = 0,9259** (lexical 1,0000;
  hard 0,9879; semantic 0,8283) — `data/reports/f4_v3_bm25_baseline.json`.
- **Pendente**: correm os 3 sistemas sancionados (BGE-M3 denso, híbrido RRF,
  rerank) com o embedder real; isso exige o servidor de embedding e o hash
  acima publicado. Sem essa corrida, A19 segue aberto.
- **Peso**: cada arquivo carrega o corpus inteiro porque o harness lê os
  documentos do próprio set; dev+gate somam ~6,2 MB, com o corpus idêntico nos
  dois (só as consultas diferem).

### Corrida 1 (2026-12-21, BGE-M3 em CPU) — NO-GO medido

| Sistema | hit@5 | hard | lexical | semantic |
|---|---:|---:|---:|---:|
| BM25 | 0,9259 | 0,9879 | 1,0000 | 0,8283 |
| BGE-M3 denso (1024d) | **0,5356** | 0,7970 | 0,0588 | 0,8160 |
| Híbrido RRF60 | **0,9367** | 0,9348 | 1,0000 | 0,8822 |

Gate 0,974: `embed_pass=false`, `hybrid_pass=false`, `beats_lexical=false`.
Latência: BM25 12 s; embedding 1.609 s (CPU). Artefato:
`data/reports/f4_v3_bge_m3_eval.json`; servidor de embedding via
`tools/embed_http.py`.

Leitura: o estrato lexical (token puro) derruba o denso (0,0588) porque um
token isolado não carrega contexto; o híbrido recupera o lexical (1,0000) mas
ainda fica 3,7 pp abaixo do gate. Pela regra do projeto o NO-GO fica registrado
com números — o dataset não é ajustado depois de ver o placar. O rerank
sancionado segue como próximo teste (a fila V3 do v2 ganhava +0,007…+0,021
sobre o denso, não sobre o híbrido).

