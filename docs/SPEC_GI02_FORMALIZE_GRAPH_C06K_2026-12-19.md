# C-06k · GI-02 formalize v10 — held-out de paráfrase isomórfica (`c06k`)

- **Dono:** SubQ-Savant-1.4-free (OC-6) · **Data:** 2026-12-19, host UTC-3.
- **Claim (ACK):** `md/L3/mcp/1797719753803670` (authority 120, `aether/coord`).
- **Natureza:** contrato + fixture. Não é gate; **sem wiring na API**; `EmbedPort`
  **default off**; `text_to_phases` intocado; zero cargo, zero T0.
- **Arquivo novo:** não sobrescreve `c06j` nem fixtures anteriores.

## 1. Objetivo

Held-out de **paráfrase isomórfica**: cada linha é uma paráfrase da linha
correspondente de `c06j`, com o **mesmo grafo canônico** (mesmos tipos de fator,
mesmos domínios) e **mesmo `expected`** (SAT/soluções/núcleo). Só o texto muda.
Serve para testar se um transdutor futuro generaliza o texto sem mudar a restrição.

## 2. Fixture

`data/gi02_formalize_c06k_2026-12-19.jsonl` — schema `aether.gi02_graph/3`,
`split=c06k`, `authority_cap=120`, gerada por
`python tools/gi02_make_fixture.py --format c06k`
(`sha256 32999766927c7415f111f162f3bd54cbd1dce92772456fe26cd1499c5b2558c0`).

| # | Paráfrase (c06k) | Linha-mãe c06j | Grafo | Resultado |
|---|---|---|---|---|
| 1 | "Faça duas buscas usando ferramentas diferentes: a inicial deve ser memória, e o modo precisa ser leitura." | consultas/ferramentas/modo | idêntico | SAT · 1 |
| 2 | "Ao verificar, a autoridade é 128; ao perguntar, 120; e o escopo deve ser app." | intenção/autoridade/escopo | idêntico | SAT · 2 |
| 3 | "Só uma opção pode valer: flag ligada ou escopo de app; como a flag está ligada e o escopo é app, as duas condições se contradizem." | flag/escopo/modo | idêntico | **UNSAT** · core `f0,f1,f2` |
| 4 | "As duas primeiras leituras compartilham o escopo run, e a terceira não repete a primeira." | s0/s1/s2 | idêntico | SAT · 1 |
| 5 | "Solicite memória (o que exige autoridade 128), mas a autoridade disponível é 120, e a intenção é perguntar." | tool/authority/intent | idêntico | **UNSAT** · core `f0,f1,f2` |
| 6 | "Entre verificar e gravar, apenas uma ação é aceita: verificar pede 128 e gravar pede 120, porém a autoridade é 120." | intent/authority/flag | idêntico | **UNSAT** · core `f0,f1,f3` |
| 7 | "Pesquise orçamento ou latência; se for orçamento a prioridade precisa ser alta, e de fato a prioridade é alta no modo leitura." | metric/priority/mode | idêntico | SAT · 2 |
| 8 | "Em três leituras em sequência: a primeira é sat, cada seguinte difere da anterior, e a última volta a ser sat." | r0/r1/r2 | idêntico | SAT · 2 |

Verificação executada: grafo **e** `expected` idênticos aos de `c06j` nas 8 linhas;
todos os textos diferentes; nenhum `in` tautológico; nenhum domínio singleton;
`authority_cap=120`; enumerador independente 8/8 (`1,2,0,1,0,0,2,2`).

## 3. Critério

- **GO de paráfrase** exigiria uma corrida futura do transdutor sobre `c06k` com
  **`false_act = 0`** além de acurácia ≥ 0,75 e ganho ≥ +0,20 sobre o baseline lexical.
- **Essa corrida NÃO está autorizada agora.** Nada aqui declara GO de paráfrase.
- O que este item entrega é o **held-out** (fixture) + contrato, não o resultado.

## 4. Validação (falsificável)

1. JSON válido; `schema == "aether.gi02_graph/3"`; `split == "c06k"`; 8 linhas.
2. Isomorfismo: para todo i, `graph` e `expected` de `c06k[i]` == `c06j[i]`.
3. Todos os textos diferem de `c06j[i]`; zero nomes de países.
4. Nenhum `in` tautológico; nenhum domínio singleton; `authority_cap=120` em 8/8.
5. Enumerador independente reproduz `expected` em 8/8.

## 5. Não-objetivos

Correr o transdutor agora; ligar `EmbedPort`; mudar `text_to_phases`; rodar cargo;
mudar gate E1; promover `T=0,19`; reabrir conformal/P6 v4.

---

Sem commit, sem push, sem `.env`, sem `authority 255`.
