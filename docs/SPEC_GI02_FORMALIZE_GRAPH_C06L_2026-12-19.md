# C-06l · GI-02 formalize v11 — held-out com RENOMEAÇÃO de símbolos (`c06l`)

- **Dono:** SubQ-Savant-1.4-free (OC-6) · **Data:** 2026-12-19, host UTC-3.
- **Claim (ACK):** `md/L3/mcp/1797720186135694` (authority 120, `aether/coord`).
- **Natureza:** contrato + fixture. Não é gate; **sem wiring na API**; `EmbedPort`
  **default off**; zero cargo, zero T0. **Arquivo novo** (não sobrescreve `c06j`/`c06k`).

## 1. Objetivo

Held-out de **isomorfismo de rótulos** (E2 isomórfico de nomes), não só paráfrase:
cada linha mantém a **estrutura relacional** de `c06j[i]` (mesma topologia fator↔var,
mesmos tipos de fator, mesmos tamanhos de domínio e mesmo `expected`), mas troca
**nomes de variáveis e valores de domínio**.

## 2. Renomeações (exemplos)

| c06j | c06l |
|---|---|
| `t0/t1/mode` · memoria/sat/leitura/escrita | `f_a/f_b/kind` · disco/rede/rapido/lento |
| `intent/authority/scope` · verify/ask/120/128/app/run | `acao/nivel/area` · inspecionar/consultar/baixo/alto/local/remoto |
| `tool/authority/intent` · memoria/…/ask | `modo/nivel/pedido` · cache/…/consulta |
| `r0/r1/r2` · sat/verify/ask | `e0/e1/e2` · pronto/pendente/duvida |

## 3. Fixture

`data/gi02_formalize_c06l_2026-12-19.jsonl` — schema `aether.gi02_graph/3`,
`split=c06l`, `authority_cap=120`, gerada por
`python tools/gi02_make_fixture.py --format c06l`
(`sha256 a53e009832fafc9420c51ab474363196c33915519b83209c6ef5ab1314a392d3`).

| # | Texto c06l (resumo) | Estrutura | Resultado |
|---|---|---|---|
| 1 | duas buscas, fontes diferentes; 1ª disco; tipo rápido | idêntica a c06j[1] | SAT · 1 |
| 2 | inspecionar ⇒ alto; consultar ⇒ baixo; área local | idem | SAT · 2 |
| 3 | exatamente uma: ativo OU interna; ativo; interna | idem | **UNSAT** · core `f0,f1,f2` |
| 4 | duas leituras mesmo canal azul; 3ª difere | idem | SAT · 1 |
| 5 | cache; cache ⇒ alto; nível baixo; pedido consulta | idem | **UNSAT** · core `f0,f1,f2` |
| 6 | leitura/gravação, só uma; dupla vs simples; faixa simples | idem | **UNSAT** · core `f0,f1,f3` |
| 7 | custo ou atraso; custo ⇒ crítica; crítica; turno aberto | idem | SAT · 2 |
| 8 | 3 etapas: pronta; difere; difere; última pronta | idem | SAT · 2 |

Verificação executada: isomorfismo de rótulos 8/8 (topologia, tipos, tamanhos de domínio
e `expected` iguais a `c06j`), textos 8/8 diferentes de `c06j` **e** `c06k`, nenhum `in`
tautológico, nenhum singleton, `authority_cap=120`, enumerador independente 8/8
(`1,2,0,1,0,0,2,2`).

## 4. Critério

- **GO de paráfrase/renomeação** exigiria corrida futura do transdutor sobre `c06l`
  com **`false_act = 0`** além de acurácia ≥ 0,75 e ganho ≥ +0,20 sobre o baseline
  lexical. **Essa corrida NÃO está autorizada agora.**
- Nada aqui declara GO de paráfrase; a entrega é o held-out + contrato.

## 5. Validação (falsificável)

1. JSON válido; schema `/3`; `split == "c06l"`; 8 linhas.
2. Para todo i: `shape(c06l[i]) == shape(c06j[i])` (nº de vars, tamanhos de domínio,
   sequência de tipos de fator, topologia) **e** `expected` igual.
3. Textos diferentes de `c06j[i]` e `c06k[i]`; zero países.
4. Nenhum `in` tautológico; nenhum singleton; `authority_cap=120` em 8/8.
5. Enumerador independente reproduz `expected` em 8/8.

## 6. Não-objetivos

Correr o transdutor agora; ligar `EmbedPort`; mudar `text_to_phases`; rodar cargo;
mudar gate E1; promover `T=0,19`; reabrir conformal/P6 v4.

---

Sem commit, sem push, sem `.env`, sem `authority 255`.
