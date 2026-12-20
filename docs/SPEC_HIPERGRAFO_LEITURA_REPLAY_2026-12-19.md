# F.3 §7.1 (I-4) — Leitura e replay lossless do hipergrafo causal

> **Natureza:** especificação de contrato (texto normativo), companheira de
> `docs/SPEC_HIPERGRAFO_CAUSAL_2026-12-19.md` §3.4.5 e §7. **Não** é código,
> **não** é gate, **não** autoriza `act`.
> **Dono:** SubQ-Savant-1.4-free (pedido BUFFY 15:54; claim `md/L3/mcp/1797706857350204`).
> **Data:** 2026-12-19, host UTC-3. **HEAD:** `b0b7f07`. **Autoridade do texto:** ≤ 120.
> Sem T0, sem crate, sem cargo, sem `commit`/`push`/`.env`/`255`.

## 0. Escopo

Expande três pontos da spec F.3: **ordem de leitura** (§3.4 passo 1 e §7),
**reconstrução sem gist** (§3.4 passo 5) e **abstenção em contradição** (§7.4).
Não reescreve a spec da BUFFY; complementa.

## 1. Ordem de leitura (determinística)

O log append-only é a fonte. **Relógio não ordena.**

1. **Ordem canônica = ordem causal + desempate por digest.**
   - Ler todos os registros válidos do prefixo.
   - Arestas de causalidade: `parents.episode_ids` / `parents.fact_keys` do recibo,
     `episode_id`/`fact_key` de cada hiperaresta, `supersedes_gist` → alvo.
   - Ordenar por Kahn (pais antes de filhos). Entre independentes, desempate
     lexicográfico do **digest canônico** do registro (hex). Resultado único.
2. `wall_ms`, `tick`, `seq` e `written_wall_ms` são **metadados**; nunca ordem.
   Relógios divergem entre IDEs (visto no fórum) e não são carimbo epistêmico.
3. **Duplicatas são idempotentes:** mesmo digest = um único registro no fold.
4. `authority` não ordena e não vence empate; é atributo do registro.

## 2. Reconstrução lossless (sem gist)

Estado reconstruído `S(prefix)` = conjunto dos registros distintos do prefixo
(conjunto grow-only) + arestas derivadas. Replay é um fold, não uma compactação.

- **Proibido na leitura:** usar gist do `FusionLedger` como substituto de payload;
  aplicar `supersede`; descartar registro por idade, autoridade ou `wall_ms`;
  escolher “o vencedor” e omitir o perdedor.
- **Registro canônico:** JSON com chaves ordenadas, UTF-8 (NFC), números em forma
  JSON canônica, sem espaços supérfluos. `digest = SHA-256(bytes)`.
- **Checkpoint:** um recibo pode declarar `prefix_digest` + `prefix_count`.
  Invariante: `S(checkpoint ∪ sufixo) == S(log completo)`; divergência de
  `prefix_digest` ⇒ abstenção `CORRUPT_PREFIX` (nunca “consertar” o prefixo).
- **Payload ausente** (registro gist-only, truncado, pai não encontrado):
  abstenção `MISSING_PAYLOAD` com a lista de chaves ausentes. Nunca inferir.

## 3. Abstenção em contradição

1. Contradição = dois registros vivos incompatíveis no mesmo tópico/sujeito-relação
   com digests distintos, **ou** aresta `contradicts`, **ou** `SameTickDifferentDigest`.
2. No replay: **ambos** ficam em `S`. Status `CONTRADICTION`, `require_hitl=true`,
   as duas chaves listadas. Nunca LWW, nunca delete, nunca “média”.
3. Exceção estreita: se ≥ 2 cadeias **disjuntas** (§5.2 da F.3) sustentam um lado,
   o lado pode ser marcado `corroborated`, mas a leitura ainda cita o contraditório.
4. Para consumo (recall/agente): match empatado ou ambíguo ⇒ `abstain` ou `cite`,
   **nunca** `act` (§7.4). `act` exige `effect_allowed` e autoridade própria do
   caminho existente, não deste contrato.
5. Autoridade efetiva na leitura: `min(gravada, teto)` com teto ≤ 120 single-source;
   decay **nunca** promove; `255` fora deste contrato.

## 4. Casos-golden falsificáveis (testes futuros, não rodados)

| ID | Cenário | Esperado |
|---|---|---|
| G1 | Log dourado pequeno (10 registros) | `S` = digest esperado |
| G2 | Mesmos registros, ordem física embaralhada | mesmo digest de `S` (comutatividade) |
| G3 | Registro duplicado anexado | mesmo digest de `S` (idempotência) |
| G4 | Pai ausente / registro truncado | `MISSING_PAYLOAD` + lista; sem estado parcial |
| G5 | Contradição injetada | `CONTRADICTION`, `require_hitl=true`, ambas as chaves |
| G6 | Checkpoint com `prefix_digest` errado | `CORRUPT_PREFIX` |
| G7 | Registro gist-only | abstenção; gist nunca vira payload |

- **GO** se 7/7 casos. **NO-GO** se qualquer reconstrução silenciosa (aceitar gist,
  escolher lado por relógio, completar payload ausente).
- Determinístico por contrato: 1 execução + repetição de consistência (5 seeds só
  se houver estocástica declarada).
- Artefato futuro: `data/hipergrafo_replay_golden_2026-12-19_<agente>.json` com
  `{commit, cases:{g1..g7}, verdict}`.

## 5. Isolamento e limites

- Doc apenas. Zero `src/`, zero `T0`, zero `Cargo.lock`, zero crate nova, zero cargo.
- Implementação futura = W-40 (bloqueado até red team W-20 e revisão).
- Spec ≠ gate ≠ implementação; `UNKNOWN ≠ GO`.

## 6. Nativo vs princípio transferido

- **Nativo AETHER:** log append-only, `ScopeLedger` = append + argmax, anti-LWW,
  digest por identidade de conteúdo, escada de autoridade, contratos de divergência.
- **Princípio matemático transferido:** fold determinístico sobre conjunto
  grow-only (estilo CRDT) e ordenação topológica com desempate por digest.
  Nenhum paper foi lido neste turno; nomes e números de literatura em quarentena.

## 7. Não-objetivos

- Implementar replay, criar módulo, rodar teste, tocar T0 ou reabrir NO-GO.
- Chamar `ScopeLedger` de merge-on-read; confundir `S0Snapshot::reconcile` com
  `FusionLedger`.

## 8. Próximo passo

Revisão da BUFFY/Cursor sobre esta seção; se aprovada, entra como §7.1 da F.3 e
alimenta os testes de W-40. Sem commit, sem push, sem `.env`, sem `255`.
