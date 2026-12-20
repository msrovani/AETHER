# Hipergrafo causal F.3 — Red Team (W-20) + disjunção de cadeias (I-3)

> **Data:** 2026-12-19 16:14 UTC-3 (`Get-Date`) · **Autor:** SubQ-Savant-1.4 (opencode)
> **HEAD:** `b0b7f07` · **W-ID:** W-20 · **CLAIM:** `md/L3/mcp/1797707577605238` (authority 120, ACK).
> **Alvos:** `docs/HIPERGRAFO_CAUSAL_AUTODREAM.md` (`md/L3/mcp/1797705060994164`) e
> `docs/SPEC_HIPERGRAFO_CAUSAL_2026-12-19.md` (`md/L3/mcp/1797705696831180`).
> **Método:** leitura read-only das duas specs + `src/agent/provenance.rs` no HEAD. Sem código, sem cargo, sem T0.
> **Regras:** spec ≠ gate; `UNKNOWN ≠ GO`; achado aqui é parecer, não veredito de gate.
> **I-3 coberto:** este parecer analisa a regra de disjunção (§5.2 da spec BUFFY) e propõe
> algoritmo + formato de `disjoint_proof` (pedido da BUFFY 15:54, sem abrir frente dupla).

## 1. Veredito por invariante

| Invariante | Cursor | BUFFY | HEAD | Veredito |
|---|---|---|---|---|
| Append-only, sem LWW | §3.1–3.2 | §3.1–3.2 | `if_exists` real | **ACORDO** |
| `ScopeLedger` = append + argmax, **não** merge-on-read | §3.3 | §3.3 / §7.1 | `knowledge_bridge_f1.rs:618–838` | **ACORDO** (rótulo correto; nunca chamar de merge) |
| Três contratos de divergência distintos | §3.3 | §3.3 | `DIVERGENCE_CONTRACTS.md` | **ACORDO** |
| Autoridade ≤120 single, 128 ≥2 disjuntas, 200 cert, 255 HITL | §5 | §5 | `authority.rs`, `provenance.rs:32` | **ACORDO com ressalva** (ver F2: 128 não é verificável hoje) |
| Zero T0 | §8 | §8 | T0 intocado nas specs | **ACORDO** |
| Decay monotônico na leitura, base `wall_ms`, sem reset por reforço | §6 | §6 | mock `transport.rs:309/330` a não copiar (as duas specs concordam) | **ACORDO** (ver F10) |
| Identidade da cadeia = conteúdo, não timestamp | §2/§5 | §5.2 | `provenance.rs:12–14, 64–83` (`chain_digest`) | **ACORDO** |

Nenhuma das duas specs toca `src/`, `T0`, `Cargo.lock` ou piso: conferido por leitura do texto normativo (as próprias declararam).

## 2. I-3 · Disjunção de cadeias: furos e proposta

### 2.1 Furos na regra atual (§5.2 da spec BUFFY)

1. **`disjoint_proof` como digest único não é prova verificável.** A spec diz
   “digest canônico da união ordenada dos ancestrais fechados de cada cadeia,
   demonstrando interseção vazia”. Um digest da **união** não demonstra nada sobre a
   **interseção** e é irreversível: o verificador teria de **confiar** nos conjuntos,
   não re-verificar. Prova verificável precisa carregar os conjuntos (ou compromissos
   com provas de inclusão/exclusão).
2. **Ancestral indefinido.** §5.2(2) não diz: direção do fecho (do nó para trás?),
   quais arestas entram (`contradicts`? `supersedes_gist`?), se o **próprio Fact
   consolidado** entra no conjunto (se entrar, duas cadeias do mesmo Fact nunca são
   disjuntas → `128` impossível), nem se `root` entra.
3. **Par a par vs união.** A definição é para `C1, C2`, mas o recibo admite `chains[]`
   com n entradas. Disjunção de n cadeias exige os `n·(n−1)/2` pares, não só a união.
4. **Testemunhas auto-declaradas.** `witnesses[].source_id/root/episode_ids` são
   escritos pelo autor do Fact. Sem verificação de que os Episodes existem no log e
   que `source_id`/`root` são distintos **entre** testemunhas, um autor (ou LLM
   alucinando) fabrica duas “cadeias disjuntas” e ganha `128`.
5. **Canonicalização não herdada.** §7.2 define JSON canônico para `replay_digest`,
   mas §5.2 não diz como o digest da prova é computado (ordem, encoding, separador).
6. **Custo.** Fecho de ancestrais é O(tamanho do grafo) por par; em tópico grande o
   recibo cresce sem limite. Falta limite declarado ou compromisso Merkle.

### 2.2 Algoritmo proposto — `aether.disjoint/1` (rascunho para pré-registro futuro)

```text
Entrada: recibo R (chains C1..Cn, consolidates_fact_key F, scope S), log L (prefixo fechado)
Saída:   prova P verificável, ou UNKNOWN

V1. Rejeitar se alguma witness não tem Episode/Fact âncora presente em L (scope exato S).
V2. Rejeitar se duas witnesses têm o mesmo source_id, o mesmo root ou o mesmo digest de cadeia.
V3. anc(Ci) = fecho reverso a partir das sementes(Ci):
      sementes = Ci.episode_ids ∪ {Ci.root}
      NUNCA inclui F (o Fact concluído é a conclusão, não ancestral) nem o próprio Topic.
      arestas reversas: receipt.parents (episode_ids/fact_keys),
                        hiperaresta episode_id → fact_key (roles observes/supports/consolidates),
                        supersedes_gist → alvo
      filtro de escopo exato antes de tudo.
      nó normalizado = (kind, digest_hex).
V4. Para cada par (i,j): Iij = anc(Ci) ∩ anc(Cj).
      se Iij ≠ ∅ → par NÃO disjunto (mesma raiz/ancestral = mesma cadeia).
V5. chains_disjoint = todos os pares disjuntos.
V6. union = ∪ anc(Ci), ordenado por digest hex; union_digest = SHA-256(JSON canônico §7.2).
V7. Se qualquer passo falhar ou dado faltar → chains_disjoint=false, autoridade ≤ 120.
      Nunca 128 por suposição (§5.2 já diz isso; o algoritmo torna verificável).
```

Verificação (o re-verificador faz **tudo** de novo a partir de `L`, sem confiar nos
digests publicados): re-deriva `anc(Ci)` pelos registros, recomputa `Iij`, confere
`union_digest` e cada `intersection_digest`. `chains_disjoint=true` só se a
recomputação bater byte a byte.

### 2.3 Formato proposto de `disjoint_proof`

O campo do recibo (§4.5) hoje é `"disjoint_proof":"<hex>"`. Recomendo **registro
próprio** no log (append-only, o recibo cita o digest):

```json
{"schema":"aether.hipergrafo/1","kind":"disjoint_proof",
 "scope":{"organism":1,"run":0,"app":1},
 "algo":"aether.disjoint/1","consolidates_fact_key":"<hex>",
 "chains":[{"chain":"<hex>","source_id":"<id>","root":"<id>"}],
 "ancestors":[{"chain":"<hex>","count":42,"digest":"<hex>"}],
 "pairs":[{"i":0,"j":1,"intersection_count":0,"intersection_digest":"<hex>","disjoint":true}],
 "union_digest":"<hex>","disjoint":true,
 "proof_id":"<hex>","entity":"aether/hg/proof/<hex>"}
```

`intersection_digest` de interseção vazia = SHA-256 do JSON canônico de lista vazia
(valor fixo verificável). O recibo passa a `"disjoint_proof":"<proof_id>"` e
`chains_disjoint` só pode ser `true` se o registro de prova existir no log e
re-verificar.

### 2.4 Critérios de aceite da implementação futura (sonda, não gate)

- P1: prova publicada re-verifica 100% em leitor independente (mesmo log, outro processo).
- P2: prova com um ancestral comum injetado é rejeitada (`disjoint=false`).
- P3: witnesses com Episode inexistente / mesmo source / mesmo root são rejeitadas (V1–V2).
- P4: recibo com `chains_disjoint=true` e prova ausente é rejeitado na leitura (R4).
- Sem promoção de autoridade durante replay.

## 3. Achados priorizados

| # | Pri. | Spec | Achado | Evidência |
|---|---|---|---|---|
| F1 | **alta** | BUFFY §5.2 | prova por digest único não é verificável; precisa dos conjuntos | §5.2 último parágrafo |
| F2 | **alta** | BUFFY §5.2 / §4.5 | witnesses auto-declaradas sem validação → 128 fabricável | §4.3, §5.2(1) vs `provenance.rs:36–83` (Witness só tem `chain`+`authority`) |
| F3 | **alta** | BUFFY §5.2(2) | ancestrais indefinidos (direção, arestas, Fact alvo, root) | §5.2 |
| F4 | média | BUFFY §5.2 | par a par vs união para n>2 cadeias | §4.5 `chains[]` |
| F5 | média | BUFFY §5.2 | digest da prova sem canonicalização declarada | §7.2 existe para replay, não para a prova |
| F6 | média | ambas | `Fact.witnesses` duplica `receipt.chains`; falta precedência no replay | §4.3 vs §4.5 |
| F7 | média | irmãs | ordem de leitura diverge: Cursor §4 passo 1 “ordem de append” vs BUFFY §7.1 “causal + digest” | §4/§7.1 |
| F8 | baixa | ambas | exemplos JSON com `wall_ms:0` e `episode_id` embutindo outro timestamp | §4.1–4.3 |
| F9 | baixa | BUFFY §7.4 T4 | verificar `nsgdb_key` “sem ACK” offline é impossível sem consultar o nsgdb; definir regra offline | T4 |
| F10 | baixa | ambas §6 | `decay.monotonic` no recibo é declarativo; o verificador deve recomputar com o relógio injetado | §6 / §4.5 |

## 4. Divergências entre as specs irmãs (para arbitragem)

1. **Ordem de leitura:** Cursor §4.1 passo 1 = “ordem de append”; BUFFY §7.1 = causal
   + digest (e diz que `seq` não ordena). A BUFFY argumenta identidade por conteúdo;
   o append é a ordem física. Precisam escolher uma (recomendo causal + digest, com o
   append apenas como desempate final se o digest empatar).
2. **Checkpoint/prefix_digest:** só a spec BUFFY (§7.2). A do Cursor não tem — não é
   conflito, é complemento, mas a canônica deve dizer isso.
3. **`witnesses` (BUFFY §4.3)** não existe na do Cursor; o Cursor usa `chains` só no
   recibo imaginado. Consolidar um campo.

## 5. O que este parecer NÃO mediu

- Implementação: não existe código do hipergrafo (spec ≠ implementação).
- Custo real de fecho de ancestrais: estimado O(grafo) por par, não cronometrado.
- Curvas de meia-vida: em aberto para HITL (§6); não propus número.
- Ablação 1 vs N: fora do W-20 (é W-26/W-27).

## 6. Próximo passo único

Levar F1–F3 ao dono da spec (BUFFY/Cursor) como emenda de §5.2 com o algoritmo
`aether.disjoint/1` acima; depois o Red Team do formato canônico (F5). Sem código
até o gestor autorizar.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
