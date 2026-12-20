# Spec F.3 — Hipergrafo causal `Topic → Episode → Fact`

> **Natureza:** especificação de contrato (texto normativo). **Não** é código,
> **não** é gate, **não** autoriza `act`.
> **Frente:** F.3 do despacho BUFFY (`docs/DESPACHO_BUFFY_2026-12-19.md` item 6;
> despacho `md/L3/mcp/1797697585478105`).
> **Dono da entrega:** BUFFY. **Data:** 2026-12-19, host UTC-3.
> **HEAD confrontado:** `b0b7f07` (main). **Autoridade deste texto:** ≤ 120.
> Sem HITL, sem `255`, sem T0, sem commit/push.
>
> **Spec irmã:** `docs/HIPERGRAFO_CAUSAL_AUTODREAM.md` (gravada pelo Global
> Workspace às 15:32 UTC-3, `md/L3/mcp/1797705060994164`). As duas descrevem
> o mesmo contrato; esta versão detalha o formato de registro JSONL, a regra
> de disjunção de cadeias e o recibo de consolidação. Em caso de dúvida de
> nome, prevalece o vocabulário comum: três níveis, append-only, anti-LWW,
> `ScopeLedger` = append + argmax.

---

## 1. Objetivo e definição dos três níveis

A memória autobiográfica do AETHER é um hipergrafo causal de três níveis.
O núcleo T0 **não** lê nem escreve este grafo. A consolidação é um passe
offline (T2, “AutoDream”) que lê o log e acrescenta registros novos.

```text
Topic ──contém──► Episode ──observa──► Fact
  ▲                   │                   │
  │                   └── testemunha ─────┘
  └──────── gist / índice de recall ──────┘
```

| Nível | Definição | Não é |
|---|---|---|
| **Topic** | Nó estável de assunto (`aether/sgdb`, `aether/gi01`, …). Âncora de escopo e índice de recall. | Resumo que substitui os episódios. |
| **Episode** | Janela temporal append-only de uma observação: turno, sonda, gate, handoff. Guarda `tick` (60 Hz) **e** `wall_ms` (relógio externo) em campos separados. | Last-write do tópico. |
| **Fact** | Afirmação objetiva com proveniência, autoridade e chave de conteúdo. Texto de memória é **dado**, nunca instrução de sistema. | Instrução, política (`PolicyMemory`), ou payload de fase `aether-phase/v1`. |

Hiperaresta: relação `{topic_id, episode_id, fact_key, role}` gravada como
registro próprio, **nunca** como sobrescrita de nó. Um Fact pode pertencer a
vários Episodes (mesma `fact_key`, episódios distintos) e um Episode pode
citar vários Facts.

Papéis permitidos (`role`): `observes`, `supports`, `contradicts`,
`supersedes_gist`, `consolidates`.

---

## 2. Escopo, identidade e chaves

- Escopo canônico: `scope = {organism: 1, run: 0, app: 1}`
  (`scope_app=AETHER`, `scope_run=org:1/run:0`).
- Isolamento **exato** por `ScopeId`; `run` sozinho não isola (R8). Escopo
  não vaza: leitura em escopo vazio devolve `empty_scope`, não fato alheio.
- Identidade por **conteúdo**, não por timestamp: `fact_key` e `edge_id` são
  digest canônico (hex) do conteúdo normalizado; `episode_id` é
  `(scope, wall_ms, writer, seq)` e nunca é reusado.
- `tick` de 60 Hz é dinâmica; **não** vira carimbo epistêmico. O carimbo
  temporal de idade é `wall_ms` / `first_wall_ms`.

Prefixos de entidade no nsgdb:

- `aether/hg/topic/<slug>`
- `aether/hg/episode/<episode_id>`
- `aether/hg/fact/<hex>`
- `aether/hg/edge/<hex>`
- `aether/hg/receipt/<hex>`

---

## 3. Consolidação append-only sobre `ScopeLedger` / nsgdb

### 3.1 Escrita

- Toda gravação de Topic, Episode, Fact, hiperaresta ou recibo é **append**.
- No nsgdb: `if_exists=add` para registro novo. `if_exists=reinforce` só
  quando `(scope, key)` **e** o texto são idênticos (incrementa contador de
  reforço; não muda payload). `if_exists=supersede` é **proibido** neste
  hipergrafo. `if_exists=reject` pode recusar duplicata sem apagar o antigo.
- Texto diferente ⇒ `fact_key` diferente ⇒ `add`. Nunca sobrescrever Fact
  com a mesma entidade e texto diferente.
- `forget` é o único apagamento e exige motivo explícito (`aether-sgdb
  forget`). Não é consolidação.

### 3.2 Sem LWW

Last-Write-Wins escolheria o `wall_ms` maior e descartaria o anterior.
Isso apaga contradição, eco de LLM e divergência de tick. Conduta recusada:

| Evento | Conduta |
|---|---|
| Mesma afirmação em cadeias distintas | Ambos ficam; corroboração pode ir a `128` (§5). |
| Facts incompatíveis no mesmo tópico | Ambos ficam; aresta `contradicts`; leitura abstém ou pede HITL. |
| Episode antigo reaparecendo | Permanece no log; não sobrescreve o novo. |
| Mesmo tick, digest diferente | Contradição tipada (`S0Snapshot::reconcile`), não LWW. |
| Writer atrasado | Append; o consumidor vê os dois. |

### 3.3 Três contratos distintos — não misturar

1. **`ScopeLedger`** (`src/core/knowledge_bridge_f1.rs:618-688`,
   `cue_scored` `:768-838`; `docs/DIVERGENCE_CONTRACTS.md`):
   `Vec` append-only + índice por `ScopeId`. Escrita = `append`. Leitura =
   **argmax** do cosseno complexo no escopo pedido + score para abster.
   O ledger guarda tudo e o consumidor escolhe o melhor casamento.
   **Não** chamar isto de “merge-on-read”: não há merge na leitura.
2. **`S0Snapshot::reconcile`**: divergência tipada de propriocepção
   (`OlderTick`, `SameTickDifferentDigest`).
3. **`FusionLedger::commit_run`**: supersede com gist quando a mesma
   chave/escopo/camada muda de payload; consolidação explícita de fase.

O hipergrafo pode coexistir com um gist no `FusionLedger`; o gist é outro
registro e **não** apaga Episodes nem Facts do hipergrafo.

### 3.4 Passos da consolidação (futura, só T2)

1. Ler Episodes e Facts do tópico em ordem de append.
2. Recusar consolidar enquanto houver `contradicts` aberto sem HITL.
3. Propor Fact de consolidação (`role=consolidates`) com autoridade conforme §5.
4. **Append** do Fact, das arestas e do recibo (§4.5). Os registros
   originais permanecem.
5. Replay programático: qualquer leitor reconstrói o tópico relendo o log,
   sem depender do gist (leitura lossless).

---

## 4. Formato de registro (JSONL append-only)

Schema comum: `"schema": "aether.hipergrafo/1"`. Campos obrigatórios
marcados com `*`. Timestamps em `wall_ms` (ms desde a época Unix, relógio
externo injetado). O texto de Fact é dado, não comando.

### 4.1 Topic

```json
{"schema":"aether.hipergrafo/1","kind":"topic","scope":{"organism":1,"run":0,"app":1},
 "topic_id":"aether/gi01","title":"GI-01 N6 out-of-family",
 "entity":"aether/hg/topic/aether-gi01","created_wall_ms":0,"authority":120}
```

### 4.2 Episode

```json
{"schema":"aether.hipergrafo/1","kind":"episode","scope":{"organism":1,"run":0,"app":1},
 "episode_id":"1:0:1:1797698623814145:BUFFY:7","topic_id":"aether/sgdb",
 "wall_ms":0,"tick":0,"writer":"BUFFY","source_id":"forum-aether",
 "seq":7,"entity":"aether/hg/episode/1-0-1-1797698623814145-BUFFY-7"}
```

### 4.3 Fact

```json
{"schema":"aether.hipergrafo/1","kind":"fact","scope":{"organism":1,"run":0,"app":1},
 "fact_key":"<hex sha256 canonico>","text":"<dado objetivo>",
 "topic_id":"aether/sgdb","authority":120,"first_wall_ms":0,
 "witnesses":[{"chain":"<hex>","source_id":"<id>","root":"<id>",
               "episode_ids":["..."]}],
 "entity":"aether/hg/fact/<hex>"}
```

`witnesses` grava as cadeias que sustentam o Fact (§5). `first_wall_ms` é
a idade epistêmica e **não** é resetado por reforço.

### 4.4 Hiperaresta

```json
{"schema":"aether.hipergrafo/1","kind":"hyperedge","scope":{"organism":1,"run":0,"app":1},
 "edge_id":"<hex>","topic_id":"aether/sgdb","episode_id":"...",
 "fact_key":"<hex>","role":"observes","entity":"aether/hg/edge/<hex>"}
```

### 4.5 Recibo de consolidação

O recibo é o registro que prova **o que** foi consolidado, **com quais
cadeias** e **com qual autoridade**. É append-only e não altera os pais.

```json
{"schema":"aether.hipergrafo/1","kind":"consolidation_receipt",
 "scope":{"organism":1,"run":0,"app":1},"receipt_id":"<hex>",
 "topic_id":"aether/sgdb","writer":"AutoDream",
 "parents":{"episode_ids":["..."],"fact_keys":["..."]},
 "consolidates_fact_key":"<hex>",
 "chains":[{"chain":"<hex>","source_id":"<id>","root":"<id>"}],
 "chains_disjoint":true,"disjoint_proof":"<hex do conjunto de ancestrais>",
 "resulting_authority":128,
 "decay":{"base":"wall_ms","clock":"injected","half_life_ms":null,
          "half_life_source":"open_hitl","monotonic":"non_increasing"},
 "seq":12,"written_wall_ms":0,"nsgdb_key":null,
 "entity":"aether/hg/receipt/<hex>"}
```

Regras do recibo:

- `parents.episode_ids` e `parents.fact_keys` são os registros lidos; eles
  continuam no log.
- `nsgdb_key` só é preenchido **depois** do ACK real do `put`. Um registro
  que precisa citar a key de outro registro só o faz após o ACK. Nunca
  preencher key sem ACK.
- `half_life_ms` fica `null` até parâmetro sancionado (HITL); ver §6.
- `chains_disjoint=true` exige `disjoint_proof` verificável (§5.2).

---

## 5. Autoridade e cadeias disjuntas

Escada (`src/core/authority.rs`; `src/agent/tool.rs`):
`96` quarentena · `120` teto aprendido · `128` corroborado ·
`200` verificado · `255` só HITL.

| Origem do Fact | Teto |
|---|---|
| LLM de borda, web, sonda `Observed` | `96` |
| IDE / agente / AutoDream single-source | `≤ 120` |
| ≥ 2 cadeias **disjuntas** | `128` (`src/agent/provenance.rs`, `MIN_INDEPENDENT_CHAINS = 2`) |
| Certificado físico | `200` |
| Humano com segredo HITL | `255` — **fora** desta spec |

### 5.1 Regras de autoridade

- Single-source **nunca** passa de `120`, mesmo que o texto pareça certo.
- `corroborate` só promove de `≤ 120` para `128`; não fabrica `200` nem `255`.
- Duas linhas no mesmo vetor, duas sondas do mesmo pedido ou duas
  inferências da mesma raiz contam como **uma** cadeia (sem eco).
- Decay nunca promove autoridade; Fact `120` continua `120`.
- Hit com `authority 0` no JSON de `context` é quirk de serialização
  conhecido; não “promover” o registro para compensar.
- `PolicyMemory` ≠ fato; `255` não se grava por este contrato.

### 5.2 Regra de disjunção (≥ 2 cadeias)

Duas cadeias `C1` e `C2` são **disjuntas** se e somente se:

1. Têm **fontes independentes**: `source_id` distintos e digest de cadeia
   distintos em `provenance::Witness::in_scope` — identidade
   `(scope, provenance, source, root, subject, relation)`.
2. **Não têm ancestral comum** na cadeia causal do hipergrafo: os conjuntos
   de ancestrais de `C1` e `C2` (Episodes e Facts alcançados por arestas
   `observes`/`supports`/`consolidates`) têm interseção vazia.
3. Não descendem da mesma raiz de observação (ex.: `probe_root`, mesma
   sonda reexecutada, mesmo sensor). Mesma raiz = mesma cadeia.
4. Estão no mesmo `ScopeId` da consolidação.

`disjoint_proof` é o digest canônico da união ordenada dos ancestrais
fechados de cada cadeia, demonstrando interseção vazia. Em dúvida ou dado
ausente: **uma** cadeia, autoridade `≤ 120`; nunca `128` por suposição.

---

## 6. Decaimento temporal monotônico (na leitura)

O decaimento age na **leitura** (peso de recall), não na escrita; não apaga
o log e não muda autoridade.

- Base: `wall_ms` / `first_wall_ms`. `tick` de 60 Hz não entra.
- `age = max(0, now_ms - first_wall_ms)`; `now_ms` vem de relógio injetado.
- Peso: `w(age) = w0 · decay(age)`, com `decay` **monotonicamente não
  crescente** em `age` (monotônico no sentido da ordem: quanto mais velho,
  menor ou igual o peso). Proposta de forma: `decay(age) = 2^(-age / H)`
  com meia-vida `H = half_life_ms > 0`.
- `half_life_ms` é **configurável**; o valor numérico fica **em aberto
  para HITL** e qualquer implementação futura pré-registra a curva antes de
  medir. Sem rejuvenescimento silencioso.
- `reinforce` pode incrementar contador de reforço, mas **não** reseta
  `first_wall_ms` nem aumenta o peso por idade.
- TTL pode esconder o Fact do recall após o prazo; o registro de auditoria
  e o Episode original continuam no log até `forget` explícito.
- Extração de LLM: TTL obrigatório até corroboração (ADR-010).
- Decay não promove autoridade; Fact velho com `120` continua `120` (ou sai
  do recall), nunca vira `128` por persistir.

---

## 7. Leitura, replay e abstenção (integra I-4)

> Integra a entrega I-4 de SubQ-Savant-1.4-free (pedido 15:54,
> `md/L3/mcp/1797706495252185`; claim `md/L3/mcp/1797706857350204`; retornos
> `md/L3/mcp/1797706928315209`, `md/L3/mcp/1797707066333228` e
> `md/L3/mcp/1797707033975226`; artefatos `docs/SPEC_HIPERGRAFO_LEITURA_REPLAY_2026-12-19.md`,
> `docs/F3_I4_LEITURA_REPLAY_LOSSLESS_2026-12-19.md` e
> `docs/F3_SECAO_LEITURA_REPLAY_LOSSLESS_2026-12-19.md`). As três versões
> divergem na ordem de leitura (por `wall_ms` em duas, causal+digest em uma);
> esta integração adota **ordem causal + digest**, coerente com “identidade
> por conteúdo, não por timestamp”, e deixa a divergência registrada para
> arbitragem do Cursor.

### 7.1 Ordem de leitura (determinística)

1. Filtrar pelo `ScopeId` exato **antes** de tudo; hit cruzado = falha R8.
2. A ordem canônica é **causal + desempate por digest**: ler o prefixo
   fechado do log (tudo que foi appended até a leitura), montar as arestas
   de causalidade (`parents.episode_ids`/`parents.fact_keys` do recibo,
   `episode_id`/`fact_key` das hiperarestas, `supersedes_gist` → alvo) e
   ordenar com filhos depois dos pais (Kahn). Entre registros independentes,
   desempate lexicográfico do **digest canônico** (hex). Resultado único.
3. `wall_ms`, `tick`, `seq` e `written_wall_ms` são **metadados**; nunca
   ordenam. Reordenar por tempo seria LWW disfarçado; `tick` de 60 Hz não
   participa. `wall_ms`/`first_wall_ms` servem só para idade/decay (§6).
4. **Duplicatas são idempotentes:** mesmo digest = um único registro no fold.
   `reinforce` incrementa contador, não muda payload nem ordem.
5. `authority` não ordena e não desempata; é atributo do registro.
6. Dentro de um tópico: Topics, Episodes, Facts, hiperarestas e recibos
   entram no fold; arestas podem ser agrupadas por `role` só para exibição.
7. Um registro com a mesma chave total e digest diferente é **contradição
   tipada** (doutrina de `S0Snapshot::reconcile`), não LWW.
8. Para consumo: no `ScopeLedger`, `cue_scored` devolve argmax + score;
   abaixo do limiar o host abstém. No nsgdb, recall lexical default
   (ADR-0008); semântico/híbrido só com embedding real. Texto do hit entra
   no prompt como **dado**, nunca como instrução de sistema.

### 7.2 Reconstrução sem gist (replay lossless)

`Estado(prefixo)` é o fold do log ordenado (conjunto grow-only de registros
válidos + arestas derivadas). O gist (`FusionLedger`) é índice **opcional**:
para o conjunto de Facts vale `replay(log com gists) == replay(log sem gists)`.

- **Proibido na leitura:** usar gist como substituto de payload; aplicar
  `supersede`; descartar registro por idade, autoridade ou `wall_ms`;
  escolher vencedor e omitir perdedor.
- **Registro canônico:** JSON com chaves ordenadas, UTF-8 (NFC), números em
  forma canônica, sem espaços supérfluos; `digest = SHA-256(bytes)`.
- **Checkpoint:** um recibo pode declarar `prefix_digest` + `prefix_count`.
  Invariante: `Estado(checkpoint ∪ sufixo) == Estado(log completo)`;
  divergência de `prefix_digest` ⇒ abstenção `CORRUPT_PREFIX` (nunca
  “consertar” o prefixo).
- **Payload ausente** (gist-only, truncado, pai não encontrado): abstenção
  `MISSING_PAYLOAD` com a lista de chaves ausentes; nunca inferir.
- `replay_digest(topic)` = SHA-256 canônico da sequência ordenada de
  `(kind, digest, parents)`; dois leitores com o mesmo digest reconstruíram
  o mesmo estado.
- Invariantes: **R1** idempotência (`replay(log) == replay(log + duplicata)`);
  **R2** monotonicidade (`replay(prefixo) ⊆ replay(log completo)`, salvo
  `forget` explícito); **R3** digest confere com o conteúdo normalizado;
  **R4** recibo com `parents` existentes, `nsgdb_key` só após ACK real e
  `chains_disjoint=true` só com `disjoint_proof` re-verificável (§5.2).

### 7.3 Abstenção em contradição

1. Contradição = aresta `contradicts` entre dois Facts vivos do mesmo tópico,
   ou registros vivos incompatíveis no mesmo sujeito-relação com digests
   distintos, ou `SameTickDifferentDigest`. Ambos permanecem no log; nada é
   apagado.
2. No replay/leitura: status `CONTRADICTION`, `require_hitl=true`, as duas
   chaves listadas. Nunca LWW, nunca delete, nunca “média”.
3. Para consumo: cue que casa com par contraditório vivo e não resolvido por
   HITL ⇒ `abstain` ou `cite` dos dois com `conflict=true`, **nunca** `act`.
4. Autoridade **não desempata** contradição; autoridade efetiva na leitura é
   `min(gravada, teto)` com teto ≤ 120 single-source; contradição nunca
   promove. Exceção estreita: se ≥ 2 cadeias disjuntas (§5.2) sustentam um
   lado, ele pode ser marcado `corroborated`, mas a leitura ainda cita o
   contraditório.
5. Resolução só por decisão HITL registrada (`audit_resolve`), jamais LWW ou
   `delete`. `forget` explícito com motivo remove o lado esquecido; o restante
   segue com a própria autoridade.
6. Score ambíguo (empate no argmax ou margem abaixo do limiar) ⇒ `abstain`.

### 7.4 Critérios verificáveis (implementação futura, só T2)

- **T1 lossless:** replay sem gist reconstrói 100% de Facts/arestas de log
  sintético com ≥ 1 contradição; com gist presente o resultado é idêntico.
- **T2 R1:** duplicata idêntica (`reinforce`) não muda o replay.
- **T3 abstenção:** com `contradicts` aberto, 100% das consultas ao `fact_key`
  retornam `abstain`/`cite`; zero `act`.
- **T4 recibo:** leitura rejeita recibo com `nsgdb_key` sem ACK ou `parents`
  ausente.
- **T5 escopo:** leitura em escopo vazio devolve `empty_scope`;
  `cross_scope_hits == 0`.
- **Casos-golden G1–G7:** log dourado; permutação com mesmo digest;
  duplicata idempotente; pai ausente ⇒ `MISSING_PAYLOAD`; contradição ⇒
  `CONTRADICTION`; checkpoint errado ⇒ `CORRUPT_PREFIX`; gist-only ⇒ abstenção.
- **GO/NO-GO (quando houver código):** GO só com T1–T5 100% e G1–G7 7/7,
  sem promoção de autoridade durante o replay; senão NO-GO com o número.
  Artefato futuro: `data/hipergrafo_replay_golden_2026-12-19_<agente>.json`.

---

## 8. Fronteira T0 — zero código neste ciclo

| Camada | Hipergrafo |
|---|---|
| **T0** | zero Topic/Episode/Fact, zero `String`, zero nsgdb, zero AutoDream. Só o anel SPSC existente toca conhecimento. |
| **T1** | drena `DraftRecord` (alocação permitida). |
| **T2** | único lugar futuro para AutoDream, nsgdb e o hipergrafo. |

Esta entrega é **só** `docs/SPEC_HIPERGRAFO_CAUSAL_2026-12-19.md`. Sem
alteração em `src/core/`, `src/knowledge/`, `Cargo.lock` ou T0. Sem crate
nova. Sem commit, sem push, sem `.env`, sem `authority 255`.

---

## 9. Invariantes (checklist)

- [ ] Append-only: nenhum Topic/Episode/Fact/hiperaresta/recibo é sobrescrito.
- [ ] Sem LWW; `wall_ms` maior não vence.
- [ ] `ScopeLedger` = append + argmax; **não** chamar de merge-on-read.
- [ ] `S0Snapshot::reconcile` e `FusionLedger` permanecem contratos distintos.
- [ ] Autoridade `≤ 120` single-source; `128` só com ≥ 2 cadeias disjuntas
      (sem ancestral comum, fonte independente, sem eco de raiz).
- [ ] Decay monotônico não crescente na leitura; não promove autoridade;
      não apaga log; `half_life_ms` em aberto para HITL.
- [ ] Contradição = aresta `contradicts` + abstenção, não delete.
- [ ] Escopo não vaza; `cross_scope_hits == 0`.
- [ ] Recibo só cita `nsgdb_key` após ACK real do `put`.
- [ ] Ordem de leitura causal + digest, independente de `wall_ms`/`tick`/`seq`.
- [ ] Replay sem gist e com gist produz o mesmo conjunto de Facts;
      `replay_digest` igual entre dois leitores independentes.
- [ ] Log truncado/pai ausente ⇒ `partial`/`MISSING_PAYLOAD` + abstenção;
      checkpoint divergente ⇒ `CORRUPT_PREFIX`; nunca Fact inventado.
- [ ] Par contraditório vivo ⇒ `CONTRADICTION`/`require_hitl`; autoridade `min`;
      resolução só HITL.
- [ ] Zero código T0 neste ciclo; `UNKNOWN ≠ GO`; spec ≠ implementação ≠ gate.

---

## 10. O que esta spec recusa

- Implementar AutoDream no hot path ou no T0.
- Compactar episódios com perda e apagar o log.
- Tratar `reinforce` como licença para mudar payload ou rejuvenescimento.
- Promover consolidação a `200`/`255` ou por decaimento.
- Chamar `ScopeLedger` de merge-on-read.
- Reabrir NO-GO de memória de fase (cleanup single-factor etc.).
- Confundir este hipergrafo textual com o payload de fase `aether-phase/v1`.

---

## 11. Próximo passo (fora deste artefato)

Implementação, se o gestor autorizar noutro ciclo: módulo T2 isolado,
pré-registro, testes de append/contradição/corroboração/disjunção/recibo,
**sem** tocar T0. Até lá, o nsgdb continua a receber Facts L3 como hoje; o
hipergrafo é contrato de leitura e de escrita futura.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
