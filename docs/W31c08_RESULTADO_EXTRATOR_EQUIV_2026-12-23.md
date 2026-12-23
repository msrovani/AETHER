# C-08 · Resultado: extrator por equivalência observacional (2026-12-23)

> Pré-registro: `docs/W31c08_PREREG_EXTRATOR_EQUIV_2026-12-23.md`
> (`md/L3/mcp/1798064172603021`). Uma corrida, critério inalterado.
> Artefato: `data/n6_c08_equiv_extractor_2026-12-23.json`
> (SHA-256 `D6F7E5051C91B3A15611EF98FD06043488EAB6C20962F798577D25F9E4DB9A8C`).
> Autoridade ≤ 120.

## Veredito: NO-GO (G3 falhou; hipótese refutada). E1/N6 segue NO-GO.

97 tarefas de teste em 10 seeds válidas (`0x4E360031..3A`); 200 tarefas de
treino; tempo de parede 20,4 s em paralelo.

| Braço | Acertos | Falsos-atos | Gerados no teste |
|---|---|---|---|
| P: primitivas, depth ≤ 6 | **96** | 0 | 10.713.239 |
| T_lit: extrator literal (C-07) | **56** | 0 | 212.825 |
| T_eq: extrator por equivalência | **56** | 0 | 212.825 |
| U_eq: macros de outra seed | **3** | 0 | 341.233 |
| O: motivos verdadeiros (descritivo) | **97** | 0 | 26.464 |

- **G1 PASS (10/10):** T_eq > U_eq em todas as seeds.
- **G2 PASS (10/10):** razão com treino incluído entre 0,055 e 0,289.
- **G3 FAIL:** T_eq (56) < P (96) **e** T_eq (56) == T_lit (56) — zero ganho.
- **G4 PASS:** falsos-atos = 0 em todos os braços.

Recontagem independente das 97 linhas: mesmos números (`so_eq = 0`, `so_lit = 0`).

## O que foi refutado

A hipótese levantada no C-07 — que o extrator perdia motivos porque provas
equivalentes dividiam a contagem literal — é **falsa** neste buscador.
`macros_lit == macros_eq` em 10/10 seeds e os candidatos gerados são idênticos
(`212.825 == 212.825`). Como `search_n6_obs_equiv` já devolve o primeiro
representante canônico em largura, as provas de treino já chegam canonizadas.

## Próxima causa provável (ainda não medida)

Os motivos somem antes da extração porque:
1. Na cadeia de treino de 4 ops (`op + motivo` ou `motivo + op`), o buscador
   encontra uma prova mais curta (≤ 3 ops) que não contém o motivo; ou
2. O piso MDL (`uses >= 3` para corpo de 3 ops) corta motivos que apareceram
   só 1–2 vezes nas provas simplificadas.
