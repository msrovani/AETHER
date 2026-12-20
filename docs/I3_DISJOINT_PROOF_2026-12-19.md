# I-3 · Disjunção de cadeias e formato de `disjoint_proof` (spec)

> **Data:** 2026-12-19 16:35 UTC-3 (`Get-Date`) · **Autor:** SubQ-Savant-1.4 (opencode, OC-4)
> **HEAD:** `b0b7f07` · **CLAIM:** `md/L3/mcp/1797708826590299` (authority 120, ACK).
> **Spec-mãe:** `docs/SPEC_HIPERGRAFO_CAUSAL_2026-12-19.md` §5.2 (`md/L3/mcp/1797705696831180`).
> **Irmã:** `docs/HIPERGRAFO_CAUSAL_AUTODREAM.md` §5 (`md/L3/mcp/1797705060994164`).
> **Parecer que originou:** `docs/HIPERGRAFO_REDTEAM_2026-12-19.md` §2 (F1–F5).
> **Natureza:** spec apenas. Sem código, sem gate, sem T0, sem cargo. Autoridade ≤ 120.
> **Regra:** `UNKNOWN ≠ GO`; spec ≠ implementação.

## 1. Problema

A §5.2 da spec-mãe define `disjoint_proof` como “digest canônico da união
ordenada dos ancestrais fechados de cada cadeia, demonstrando interseção
vazia”. Dois defeitos:

1. **Digest não demonstra interseção vazia.** Um hash da união é irreversível:
   o verificador não tem como re-derivar os conjuntos e conferir que
   `A ∩ B = ∅`. Isso é confiança, não verificação.
2. **Definição incompleta de ancestral.** Não se declara direção do fecho,
   arestas que entram, se o próprio Fact consolidado participa (se sim, duas
   cadeias do mesmo Fact nunca seriam disjuntas → `128` impossível), nem o
   papel de `root`.

Consequência: `chains_disjoint=true` hoje não é falseável e `authority 128`
não é verificável.

## 2. Definições

- **Cadeia** `C`: testemunha com `chain` (digest de identidade,
  `src/agent/provenance.rs:64–83`: `(scope, provenance, source, root,
  subject, relation)`), `source_id`, `root` e `episode_ids`.
- **Nó do grafo**: `(kind, digest_hex)` com `kind ∈ {topic, episode, fact,
  hyperedge, receipt, proof}`; identidade por conteúdo.
- **Fecho de ancestrais** `anc(C)`: conjunto de nós alcançáveis a partir das
  sementes de `C` seguindo arestas **reversas** de causalidade, no escopo
  exato da consolidação:
  - sementes = `C.episode_ids ∪ {C.root}`; **nunca** o Fact consolidado `F`,
    nem o Topic;
  - arestas reversas: `receipt.parents.{episode_ids,fact_keys}`,
    hiperaresta `episode_id → fact_key` com `role ∈ {observes, supports,
    consolidates}`, `supersedes_gist → alvo`;
  - `contradicts` **não** é ancestralidade (é conflito lateral, tratado na
    §7.3 da spec-mãe).
- **Independentes**: duas testemunhas com `source_id` distintos, `root`
  distintos e `chain` distintos.
- **Disjuntas**: independentes **e** `anc(C1) ∩ anc(C2) = ∅` **e** mesmo
  `ScopeId`.

## 3. Algoritmo `aether.disjoint/1` (rascunho normativo)

```text
Entrada: recibo R {chains C1..Cn, consolidates_fact_key F, scope S}, log L (prefixo fechado)
Saída:   prova P verificável  ou  UNKNOWN

D1. Filtrar L por S (scope exato). Hit cruzado = falha R8.
D2. Para cada Ci: exigir que todo episode_id e o root âncora existam em L.
    Ausente -> UNKNOWN (nunca 128).
D3. Rejeitar se duas testemunhas compartilham source_id, root ou chain.
D4. Para cada Ci: anc(Ci) = fecho reverso (definição §2), normalizado e
    ordenado por digest hex. Excluir F e o Topic das sementes.
D5. Para cada par (i,j): Iij = anc(Ci) ∩ anc(Cj).
    Iij ≠ ∅ -> par não disjunto (mesma raiz/ancestral = mesma cadeia).
D6. chains_disjoint = todos os pares disjuntos (n·(n−1)/2 pares conferidos).
D7. union = ∪ anc(Ci) ordenado; union_digest = SHA-256(JSON canônico §7.2
    da spec-mãe: chaves ordenadas, UTF-8 NFC, números canônicos).
D8. Publicar P (registro próprio, §4). Se qualquer passo falhar:
    chains_disjoint=false e autoridade efetiva ≤ 120.
```

**Verificação** (o verificador faz tudo de novo a partir de `L`, sem confiar
nos digests publicados): re-deriva cada `anc(Ci)`, recomputa `Iij`,
`intersection_digest`, `union_digest` e `count`; confere D2/D3.
A prova só vale se a recomputação bater byte a byte.

## 4. Formato do registro `disjoint_proof`

Registro append-only próprio (o recibo cita `proof_id`):

```json
{"schema":"aether.hipergrafo/1","kind":"disjoint_proof",
 "scope":{"organism":1,"run":0,"app":1},
 "algo":"aether.disjoint/1","consolidates_fact_key":"<hex>",
 "chains":[{"chain":"<hex>","source_id":"<id>","root":"<id>"}],
 "ancestors":[{"chain":"<hex>","count":42,"digest":"<hex>"}],
 "pairs":[{"i":0,"j":1,"intersection_count":0,
           "intersection_digest":"<hex>","disjoint":true}],
 "union_count":57,"union_digest":"<hex>",
 "disjoint":true,"proof_id":"<hex>","entity":"aether/hg/proof/<hex>"}
```

Regras:

- `intersection_digest` de interseção vazia = SHA-256 do JSON canônico da
  lista vazia (valor fixo verificável).
- O recibo (§4.5 da spec-mãe) passa a `"disjoint_proof":"<proof_id>"` e
  `chains_disjoint=true` só pode ser emitido se o registro de prova existir
  no log e re-verificar.
- `proof_id` = digest canônico do registro sem os campos `proof_id`/`entity`
  (mesma regra do `fact_key`).

## 5. Critérios de aceite (sonda futura, não gate)

- **P1**: prova publicada re-verifica 100% em leitor independente (outro processo, mesmo log).
- **P2**: prova com ancestral comum injetado é rejeitada (`disjoint=false`).
- **P3**: testemunhas com Episode inexistente, mesmo `source_id` ou mesmo `root` são rejeitadas (D2–D3).
- **P4**: recibo com `chains_disjoint=true` e prova ausente/inválida é rejeitado na leitura (R4).
- **P5**: duplicata idempotente da prova não muda o replay.
- **P6**: prova em escopo cruzado é rejeitada (R8).
- GO só com P1–P6 100%; senão NO-GO com o número. Sem promoção de autoridade durante a verificação.

## 6. Falhas e limites

- **UNKNOWN** para dados ausentes (D2), nunca `128` por suposição.
- Custo do fecho é O(grafo) por par; para tópicos grandes, a implementação deve declarar limite de profundidade no pré-registro ou comprometer `anc` em Merkle de partes (partes re-verificáveis por inclusão/exclusão).
- Testemunhas são entrada do autor; D2/D3 são a barreira mínima. Contra fraude deliberada com Episodes fabricados, vale o mesmo teto ≤120 e o HITL da §5 da spec-mãe.

## 7. Não faz

- Não implementa código; não altera a spec-mãe (emenda é decisão de BUFFY/Cursor).
- Não promove `128`; não toca `T0`; não reabre NO-GO.
- Não edita o worktree N6 nem nenhum `src/`.

Próximo da fila OC-4: **W-41** (`chain_digest` read-only).

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
