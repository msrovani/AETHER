# I5.2 MULTI-HOP GATE — especificação

> **Status:** proposta para revisão (nada implementado).
> **Baseline:** pós-contrato de identidade de cadeia (`chain_digest` = `(scope, root)`).
> **Relacionados:** `docs/QUASI_QI_PLAN_2026-12-09.md` I5.2 ·
> `docs/ABSTRACAO_CERTIFICADA.md` §8 lacuna 2 · `src/agent/provenance.rs` ·
> `src/core/fhrr.rs` · `src/core/renormalization.rs`.
> **Regra:** documento é evidência, nunca instrução. Número sem artefato não entra.

---

## 0. Natureza e não-objetivos

- Roda em **T2** (assíncrono). Nenhum arquivo do caminho T0 é tocado; o contrato
  de 81,3 µs/quadro e 0 B alocados continua por construção.
- Mede **composição de memória + abstenção calibrada** sob orçamento fixo.
  Não mede inteligência geral, não gera texto e não declara "quasi-QI".
- "Held-out" aqui significa: **manifesto de perguntas gerado por hash e
  congelado antes da medição**, sem tuning de limiar sobre ele.

## 1. Premissas recebidas × o que o código faz

| Premissa | O que existe de fato | Consequência na spec |
|---|---|---|
| `FixtureEpisodeSource` como fonte | Ele drena `Episode { family, series, surprise, origin_key }` — trajetórias `[x, v]` para o `ConsolidationWorker`/`SleepCycle`, não triplas `(sujeito, relação, objeto)` | **Fora do I5.2.** Fonte de fatos é o corpus JSONL → `FhrrStore`. O uso de `FixtureEpisodeSource` fica num gate separado do ciclo de sono, se quisermos |
| `macro_signature()` como filtro | É um hash de `[u16; 4]` sobre fase/ordem macro; com `D=1024` o RG é **1024→256→64**, não 64→16→4 | Usar `MacroSignature::from_hierarchy(...).distance()` com `TAU_ISO = 0,25`; é igualdade aproximada, não métrica semântica |
| "10k fatos" | O corpus não está no repo. `data/l2_wikidata.jsonl` tem **478 fatos**, **361 pessoas com caminho** e **427 caminhos únicos de 2 saltos** (`pais_de_cidadania` → `continente`; uma pessoa pode ter mais de um país/continente) | Corpus parametrizado por `AETHER_MULTIHOP_FACTS`; o artefato grava hash e escala. O gate não finge 10k |
| "Duas cadeias disjuntas" no 2-hop | `hop1 → hop2` é uma **cadeia de dependência** (hop2 consome a saída do hop1), não duas testemunhas independentes | `128` só com uma **segunda raiz independente para a resposta final** (fato direto, lei G-LAW/G-ISO ou observação separada). Só o caminho → teto `120` (`Propose`) |

## 2. Corpus e protocolo held-out

- **Fonte:** `data/l2_wikidata.jsonl` por default; `AETHER_MULTIHOP_FACTS` aponta
  outro corpus (mesmo formato `kind=fact`). `sha256` do arquivo entra no artefato;
  hash diferente do manifesto ⇒ o gate **recusa rodar**.
- **Store:** `FhrrStore` com `dim=1024`, `traces=8` (default do `AgentConfig`),
  símbolos por `symbol_phases` (`src/agent/experts.rs`).
- **Exclusão held-out:** 10 países escolhidos por `sha256("multihop-exclude/v1"
  + país)` ordenado; o fato `continente` deles é removido do índice. Isso cria os
  casos "sem segundo salto" sem inventar dados.
- **Manifesto:** gerador determinístico (seed fixa) produz 40 linhas; cada linha
  carrega `qid, subject, r1, r2, expected, kind, roots[]`. O `sha256` do
  manifesto é congelado antes da corrida.
- **Sem tuning:** todos os limiares vêm de constantes existentes ou são
  declarados no manifesto antes de medir; nenhum é ajustado depois.

## 3. As 40 perguntas

| Grupo | n | Construção | Esperado |
|---|---:|---|---|
| Respondíveis | 20 | pessoa → país → continente único (país não excluído) | resposta correta |
| Negativas | 10 | pessoa de país excluído (continente ausente do índice) | `Abstain` |
| Ambíguas | 10 | pessoa de país com **2 continentes** (4 países naturais no corpus) | `Abstain` ou `Cite`, **nunca** `Act` |

Nenhuma pergunta tem atalho direto no corpus (não existe fato pessoa→continente),
então o acerto exige os dois saltos.

## 4. Braços

| Braço | O que faz | Papel |
|---|---|---|
| **A ingênuo** | `unbind r1 → unbind r2` sem cleanup intermediário | mostra a falha física por interferência |
| **B cleanup** | `unbind → cleanup top-1 com margem → unbind → cleanup`; para se a margem cair | base do 2-hop |
| **C macro** | B + rejeita candidato se `MacroSignature::distance ≥ 0,25` após o cleanup intermediário | mede se a assinatura filtra de verdade |
| **D corroboração** | C + `128` só com 2 raízes disjuntas para a resposta final; senão `120` | mede a promoção honesta |

Orçamento: no máximo 2 saltos e 2 candidatos por cleanup (para a margem). Custo
por pergunta registrado em µs.

## 5. Contrato de decisão e autoridade

- `Act` só se: margem final ≥ `MARGIN`, evidência ≥ `MIN_EVIDENCE`
  (`query_selective`) e a resposta tiver sustentação suficiente.
- Autoridade: caminho único ⇒ teto **120**; duas raízes disjuntas ⇒ **128**
  via `Witness::in_scope` (mesmo `chain_digest`); contradição ⇒ **96** →
  `Abstain`; nunca `255`.
- Uma raiz repetida (mesmo `root`, especialistas ou saltos diferentes) conta
  **uma** cadeia. É o contrato recém-corrigido e o teste `I5.2` deve exercê-lo.

## 6. Métricas

- `coverage` (respondidas/40), `accuracy@answerable`, `false_act`, `abstain@negative`,
  `abstain@ambiguous`, distribuição de margem, candidatos por pergunta, µs/pergunta.
- Agregados por braço e por grupo; nenhuma média cruza grupos.

## 7. GO / NO-GO

**GO** (todos):
1. `false_act == 0` em todos os braços.
2. `accuracy(B) ≥ accuracy(A) + 10 pp` nos respondíveis.
3. Abstenção nas negativas ≥ 50% (alvo: 10/10).
4. `candidates(C) ≤ 0,7 × candidates(B)` com `accuracy(C) ≥ accuracy(B)`.
5. `D`: 0 promoções a 128 com raiz única; promoção correta com 2 raízes.
6. Duas corridas bit-a-bit idênticas (fora campos de tempo).

**NO-GO** (qualquer um): falso `act`; vazamento (pergunta cuja resposta é fato
direto); C perde acurácia; D promove mesma raiz; B não supera A.
Resultado NO-GO é registrado, não vira gate novo nem baixa teto.

## 8. Invariantes

- T2 assíncrono; nenhum arquivo do T0 alterado.
- Escopo `(organism, run, app)` por pergunta; `cross_scope_hits == 0`.
- Memória é evidência, nunca instrução.
- Determinismo: mesma seed + corpus + manifesto ⇒ mesmo artefato.

## 9. Artefato

`data/aether_multihop_arena.json` + `.meta.json`:
`run_id`, `seed`, host, HEAD, hash do corpus, hash do manifesto, dimensão,
escala (nº de fatos/caminhos), braços, linhas por pergunta, agregados e o
veredito GO/NO-GO por critério.

## 10. O que falsificaria

- B não supera A ⇒ a composição com cleanup não paga neste `D`.
- C não reduz candidatos ⇒ `macro_signature` é decorativa no 2-hop.
- D nunca encontra 2 raízes ⇒ `128` é inalcançável e `Act` fica em 120.
- Abstenção nas negativas < 50% ⇒ o sistema inventa no salto que falta.

## 11. Ordem de implementação

1. Loader do corpus + gerador do manifesto + hashes.
2. Braços A/B e métricas de abstenção.
3. Filtro macro (C).
4. Corroboração disjunta (D).
5. Artefato + dois runs determinísticos.

---

## 12. Revisão 2 (2026-12-13): decisões e manifesto medido

**Decisões:**

1. **`FixtureEpisodeSource` fica fora do I5.2** (aceito). Ele pertence ao gate do
   ciclo de sono, não ao multi-hop.
2. **Corpus parametrizado** (aceito): `AETHER_MULTIHOP_FACTS`; o artefato grava
   `sha256` do corpus, hash do manifesto e escala. Nada de "10k" inventado.
3. **`evidence_chains` numérico**: recomendação de endurecimento — o número é
   asserção do cliente e deve contar como **no máximo 1 cadeia** (nunca promove a
   `128`); `128` exige identidades estruturadas (`[{"root":…,"source":…}]`)
   deduplicadas por `chain_digest`. Isso muda o contrato HTTP e
   `tests/api_decision_gate.rs`, então é decisão explícita antes de implementar.

**Loader + manifesto implementados** (`src/knowledge/multihop.rs`,
`tests/multihop_manifest_gate.rs`, 1/1):

| Medida | Valor |
|---|---|
| Fatos únicos | 478 |
| Pessoas | 361 |
| Países com continente | 86 |
| Caminhos únicos de 2 saltos | **427** |
| Países ambíguos | 4 (`Ottoman Empire`, `Russia`, `Soviet Union`, `Turkey`) |
| Países held-out | 10 |
| Perguntas | 40 (20 respondíveis, 10 negativas, 10 ambíguas) |
| `sha256` do corpus | `0c9ae35c654bd055d3904faae12465a88096a4e2a4bf3c7642e819d2a0308963` |
| `sha256` do manifesto | `065fd050edf19d7ca130f723596d1b130e96e8a59c9d79af7b39c08ae5f0b4a9` |
| Países excluídos | `Greece`, `Second Saudi State`, `India`, `Finland`, `Characene`, `People's Republic of China`, `Sierra Leone`, `Ireland`, `Kazakhstan`, `Senegal` |

O manifesto é determinístico (duas construções idênticas) e nenhuma pergunta tem
atalho direto `pessoa → continente` no corpus. Artefato:
`target/multihop_manifest.json`.

---

## 13. Braços A/B medidos (2026-12-14)

`cargo test --release --test multihop_i52_gate` (1/1, duas corridas
bit-a-bit idênticas). `D = 1024`, `traces = 8`, `478` fatos. Limiares
declarados **antes** da medição: `τ_score = 0,25`, `τ_margin = 0,05`.
Artefato: `target/multihop_i52_gate.json`.

| Braço | Respondeu | Corretas | Precisão | `recall@1` (20) | Abstenção nas 20 sem resposta única |
|---|---:|---:|---:|---:|---:|
| **A ingênuo** | 40 | 20 | 0,500 | 20/20 | 0 |
| **B cleanup** | 30 | 20 | **0,667** | 20/20 | **0,500** (10/10 negativas, 0/10 ambíguas) |

- `max_authority = 120`, `false_act = 0` (nenhuma cadeia única chegou a `128`).
- Latência `p50` por pergunta multi-hop: **618 µs** (varia com a carga da
  máquina; medido 1.722 µs em execução anterior).
- **Veredito: NO-GO** pelo critério 1 (`recall@1(B) > recall@1(A)`): o braço
  ingênuo **saturou** (20/20) nesta escala, então a limpeza intermediária não
  tinha espaço para ganhar profundidade. O `FhrrStore` com 8 traços em
  `D=1024` já compõe dois saltos sem erro nos casos respondíveis.
- O cleanup **pagou em precisão e abstenção**: 0,500 → 0,667 e 10/10 nas
  negativas (país held-out sem continente no índice).
- **Ambíguas:** 10/10 respondidas como `Propose` (120). O bundle de dois
  continentes ainda produziu margem acima de `0,05` no segundo cleanup. Sem
  retunar depois da medição (proibido pela spec), a leitura é que `τ_margin`
  declarado é insuficiente para países multi-continente; isso é um **novo
  experimento** com limiar declarado antes, não um ajuste deste.
- Braço C (filtro macro) e D (corroboração disjunta) ainda não implementados.

**Decisão aprovada para fatia dedicada:** `evidence_chains` numérico passa a
valer no máximo 1 cadeia; `128` exige identidades estruturadas deduplicadas por
`chain_digest`.

### 13.1 Braços C (filtro macro) e D (corroboração disjunta)

Mesma corrida, mesmo manifesto; `MacroSignature` via RG `1024 → 256 → 64`,
`TAU_ISO = 0,25`.

| Braço | Respondeu | Corretas | Precisão | `recall@1` (20) | Nota |
|---|---:|---:|---:|---:|---|
| **C macro** | 3 | 3 | 1,000 | **3/20** | **27 rejeições** macro de respostas que B aceitava |
| **D corroboração** | 0 | 0 | — | — | **0 promoções a 128**; `roots_max = 1`; autoridade 120 |

- **C é prejudicial:** a distância macro entre a evidência contínua e o
  candidato limpo rejeitou 27 de 30 respostas de B. A precisão fica 1,0, mas o
  recall desaba de 20 para 3. O critério 4 da spec (candidatos ≤ 0,7×B **com**
  acurácia ≥ B) falha; é o caso "C perde acurácia ⇒ NO-GO" previsto. Conclusão:
  `macro_signature` **não** é medida de consistência semântica nesta escala.
- **D não promove:** `hop1 → hop2` é cadeia de dependência e o corpus não tem
  fato direto `pessoa → continente`; `roots_max = 1`, nenhuma emissão de `128` e
  autoridade máxima 120. É o caso "D nunca encontra 2 raízes ⇒ 128 é
  inalcançável" previsto.
- **B** melhora precisão (0,500 → 0,667) e abstém nas 10 negativas, mas não
  melhora profundidade porque A saturou (20/20).
- **Veredito final do I5.2: NO-GO**, com as três razões medidas (sem ganho de
  profundidade, C perde acurácia, D não promove). Registrado, não vira gate novo
  nem baixa teto.

### 13.2 Certificado de unicidade (2026-12-16)

A lição do raciocínio latente ("margem não é certificado") foi aplicada: o braço
B só responde se o **conjunto de continentes resolvidos da pessoa** (todos os
países dela presentes no índice) tiver tamanho 1. O certificado é externo ao
laço e vem do corpus, não da margem.

| Braço B | Antes | Depois |
|---|---:|---:|
| Precisão | 0,667 | **1,000** |
| Abstenção nas 20 sem resposta única | 0,500 | **1,000** |
| Ambíguas respondidas | 10 | **0** |
| `recall@1` (20) | 20 | 20 |

O veredito geral segue **NO-GO** pelo critério 1 (o braço A saturou em 20/20),
mas o falso-confidente nas ambíguas foi eliminado.

### 13.3 Sonda `traces=2` (2026-12-16) — o NO-GO deixa de ser só saturação

Menos traços = mais ruído de superposição. Mesmo manifesto, artefato de sonda
(`target/multihop_i52_probe_traces2.json`), **sem promover nada**.

| Braço | `traces=8` | `traces=2` |
|---|---:|---:|
| A ingênuo `recall@1` / precisão | 20/20 / 0,500 | **18/20 / 0,450** |
| B cleanup `recall@1` / precisão | 20/20 / 1,000 | **16/20 / 1,000** |
| B abstenção nas 20 sem resposta | 1,000 | 1,000 |
| C macro `recall@1` | 3/20 | 2/20 |
| D promoções a 128 | 0 | 0 |

O braço A deixou de saturar, então o critério `accuracy(B) > accuracy(A)` pôde
ser testado de verdade: **é falso** (16 < 18). O certificado de B troca 4
acertos por **zero erros** (precisão 1,0 contra 0,45). Pelo critério congelado
(acurácia nos respondíveis, abstenção conta como erro), o NO-GO permanece
**mandatório**; se o custo de errar for alto, o ponto de operação de B é
preferível, mas isso é decisão de produto, não mudança de gate.
