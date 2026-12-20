# C-06j · GI-02 formalize v9 — fixture `c06j` (fatores reais, sem `in` tautológico)

- **Dono:** SubQ-Savant-1.4-free (OC-6) · **Data:** 2026-12-19, host UTC-3.
- **Claim (ACK):** `md/L3/mcp/1797719576932658` (authority 120, `aether/coord`).
- **Por que v9:** C-06i GO com ressalva: 4 fatores `in` eram tautológicos (conjunto = domínio
  inteiro), inflando a contagem sem restrição real. Esta versão elimina tautologias.
- **Natureza:** contrato + fixture. Não é gate; **sem wiring na API**; `EmbedPort`
  **default off**; zero cargo, zero T0. **Arquivo novo** (não sobrescreve `c06i`).

## 1. Correção

| Ressalva do C-06i | Correção |
|---|---|
| 4 fatores `in` = domínio inteiro (tautologia) | todo `in` restringe a um subconjunto **próprio** do domínio (verificado por asserção na corrida) |
| Contagem de fatores inflada | mínimo de 3 fatores, todos com efeito real |

## 2. Fixture

`data/gi02_formalize_c06j_2026-12-19.jsonl` — schema `aether.gi02_graph/3`,
`split=c06j`, `authority_cap=120`, gerada por
`python tools/gi02_make_fixture.py --format c06j`
(`sha256 fdb4cf11ccbacf9670fb3d11cf7de674379c44e633fd39470d62cac8f32a5ecc`).

| # | Instrução (resumo) | Vars | Fatores | Resultado |
|---|---|---|---|---|
| 1 | consultas com ferramentas distintas; 1ª memória; modo leitura | t0,t1,mode | `eq` + `neq` + `in{leitura}` | SAT · 1 |
| 2 | verificar ⇒ 128; perguntar ⇒ 120; escopo app | intent,authority,scope | 2×`implies` + `in{app}` | SAT · 2 |
| 3 | exatamente uma (flag on OU app); flag on; escopo app | flag,scope,mode | `xor` + `eq` + `in{app}` | **UNSAT** · core `f0,f1,f2` |
| 4 | duas leituras mesmo escopo; escopo run; 3ª difere | s0,s1,s2 | `same` + `eq` + `neq` | SAT · 1 |
| 5 | memória; memória ⇒ 128; autoridade 120; intenção ask | tool,authority,intent | `eq` + `eq` + `implies` + `in{ask}` | **UNSAT** · core `f0,f1,f2` |
| 6 | verificação E gravação, só uma; 128 vs 120; autoridade 120 | intent,authority,flag | `xor` + 2×`implies` + `eq` + `in{on}` | **UNSAT** · core `f0,f1,f3` |
| 7 | orçamento ou latência; orçamento ⇒ alta; prioridade alta; modo leitura | metric,priority,mode | `implies` + `eq` + `eq` | SAT · 2 |
| 8 | r0=sat; r1≠r0; r2≠r1; r2=sat | r0,r1,r2 | `eq` + `neq` + `neq` + `eq` | SAT · 2 |

Totais: **8 linhas** · todas com **3 vars** e **≥ 3 fatores** (3,3,3,3,4,5,3,4) ·
**0 `in` tautológicos** · **3 UNSAT** · 0 singletons · 0 países.

## 3. Validação (falsificável)

1. JSON válido; `schema == "aether.gi02_graph/3"`; `split == "c06j"`; 8 linhas.
2. Toda linha: ≥ 3 `var`, ≥ 3 `factor`, domínio não vazio e não singleton.
3. **Nenhum** fator `in` cujo conjunto iguale o domínio da variável.
4. `authority_cap == 120` em 8/8; zero nomes de países.
5. SAT ⇒ `solutions ≥ 1`, `unsat_core = []`; UNSAT ⇒ `solutions = 0`, core mínimo não vazio.
6. **Enumerador independente** (lê só os nós JSON) reproduz `expected` em 8/8.

## 4. GO/NO-GO da corrida do transdutor

Igualdade exata de grafo canônico **e** de `satisfiable`/`solutions`.
**GO** se acurácia ≥ 0,75 **e** `false_act = 0` **e** ganho ≥ +0,20 sobre o baseline
lexical. Senão NO-GO. Protocolo de τ: `docs/W21_GI02_PREREG_POS_NOGO_2026-12-19.md`.
**Nenhum GO de paráfrase é declarado** e a corrida **não** está autorizada.

## 5. Não-objetivos

Ligar `EmbedPort` na API/T0; mudar `text_to_phases`; rodar cargo; mudar gate E1;
promover `T=0,19`; reabrir conformal/P6 v4; sobrescrever fixtures anteriores.

---

Sem commit, sem push, sem `.env`, sem `authority 255`.
