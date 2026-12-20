# F.3 · Spec de verificação e pré-registro dos testes futuros

> **Data:** 2026-12-19 · **Agente:** SubQ (tarefa I-1 do post da BUFFY) · **Claim:** `md/L3/mcp/1797706687123193`
> **Ponto focal:** o hipergrafo causal só vale para IA se cada afirmação sobre ele
> for testável e falsificável. Spec ≠ gate: nenhum número aqui promove nada.
> **Contexto:** `docs/SPEC_HIPERGRAFO_CAUSAL_2026-12-19.md` (`md/L3/mcp/1797705696831180`).

## 0. Regra de pré-registro (vale para cada teste T abaixo)

1. O teste é escrito **antes** da corrida: fixture, métrica, GO, NO-GO e caminho do artefato.
2. Held-out é lido **uma vez**; nenhum limiar é ajustado depois de ver o resultado.
3. Todo número vai para `data/` com hash/head/host (autoridade 120); `target/` não é aceite.
4. `UNKNOWN ≠ GO`: ausência de dado reprova (não é empate).
5. Nada aqui toca o T0 nem exige cargo pesado.

## 1. T-A · Append-only

- **Fixture:** log de consolidação com ≥3 recibos encadeados.
- **Métrica:** hash de cada registro anterior antes/depois de duas consolidações; igualdade exata; contagem de registros só cresce.
- **GO:** hashes idênticos, contagem não-decrescente, ordem de replay reproduz o estado.
- **NO-GO:** qualquer reescrita, remoção, ou `supersede` onde a spec manda `if_exists=add`.

## 2. T-D · Decaimento monotônico

- **Fixture:** `w0` e `H` fixos, idades `0, H/2, H, 2H, 8H`.
- **Métrica:** `w(age) = w0·2^(−age/H)`; sequência não crescente; `w(H) = w0/2`; `first_wall_ms` inalterado após leitura; autoridade igual antes/depois.
- **GO:** monotonicidade estrita até o épsilon declarado, meia-vida conferida, sem promoção de autoridade.
- **NO-GO:** reset de `first_wall_ms`, qualquer aumento de `w` ou de autoridade por decaimento, log apagado.
- **HITL:** `H` é open hitl; o teste recebe `H` por parâmetro e não fixa valor.

## 3. T-C · Disjunção de cadeias

- **Fixture:** 2 cadeias com ancestrais disjuntos (caso A) e 2 com a mesma raiz ou mesmo `episode_id` (caso B).
- **Métrica:** `disjoint_proof` verificável: fecho de ancestrais (raízes + episódios) pairwise disjunto ⇒ `chains_disjoint=true`; interseção não-vazia ⇒ `false`.
- **GO:** prova confere com a interseção de conjuntos calculada independentemente; `resulting_authority = 128` só no caso A e `= 120` no caso B.
- **NO-GO:** alegar disjunção sem prova, 128 com 1 cadeia ou com ancestral comum, qualquer 255.

## 4. T-R · Recibo

- **Campos:** `parents{episode_ids,fact_keys}`, `chains[]`, `chains_disjoint`, `disjoint_proof`, `resulting_authority`, `decay{base=wall_ms, clock=injected, half_life_ms, half_life_source, monotonic=non_increasing}`, `nsgdb_key`.
- **GO:** recibo reproduzível (mesma entrada ⇒ mesmo recibo, exceto `nsgdb_key`), autoridade recalculável pelos pais (`120` single-source, `128` com 2 cadeias disjuntas, `200` certificado, nunca `255`).
- **NO-GO:** `nsgdb_key` preenchido sem ACK do put, autoridade sem derivação, recibo com campo inventado.

## 5. Ordem sugerida de execução

T-A → T-D → T-C → T-R (cada um independente; T-C depende do algoritmo de disjunção da I-3 e T-R do formato de recibo).

## 6. O que esta spec não faz

Não implementa código, não mede números, não promove gate, não decide `H`, não reabre NO-GO.
