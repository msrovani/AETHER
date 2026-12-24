# C-10 · Resultado: piso MDL soft (2026-12-24)

> Pré-registro: `docs/W31c10_PREREG_MDL_SOFT_2026-12-24.md`
> (`md/L3/mcp/1798117761723069`). Uma corrida, critério inalterado.
> Artefato: `data/n6_c10_mdl_soft_2026-12-24.json`
> (SHA-256 `C6D971FF5B34C20A6F31B782D98F01694AADB85C241A045B42FDAB41F51AB20C`).
> Resultado nsgdb: `md/L3/mcp/1798118005959070`. Autoridade ≤ 120.

## Veredito: NO-GO (G3 falhou). E1/N6 segue NO-GO.

10/10 seeds válidas (`0x4E360051..5A`); `over_budget=0`; falsos-atos = 0
em todos os braços.

| Braço | Acertos | Falsos-atos | Macros (média aprox.) |
|---|---|---|---|
| P: primitivas, depth ≤ 6 | **97** | 0 | — |
| T_mdl: `extract_macros` estrito | **65** | 0 | ~5–8/seed |
| T_soft: `extract_macros_soft` | **78** | 0 | ~6–12/seed |
| U_soft: soft de outra seed | **6** | 0 | — |
| O: motivos verdadeiros | **99** | 0 | — |

- **G1 PASS (10/10):** T_soft > U_soft.
- **G2 PASS (10/10):** razão (treino+T_soft)/P ≤ 0,50.
- **G3 FAIL:** T_soft (78) > T_mdl (65) — ganho parcial sobre o estrito —
  mas T_soft (78) **&lt;** P (97). Alcance incompleto.
- **G4 PASS:** falsos-atos(T_soft) = 0.

## Leitura

Afrouxar o MDL para corpos de 3 ops com `uses ≥ 2` **aumenta** macros e
acertos vs o extrator estrito (+13), sem inventar falso-ato. Não fecha o
alcance até P nem O. A hipótese “só o piso MDL impede o GO_C” é **parcialmente
confirmada como direção** e **refutada como critério GO_C10** (exige T ≥ P).

## Próximo (não medido aqui)

O gap restante (~19 acertos até P) aponta para **espaço de busca com macros
ainda insuficiente** (depth ≤ 3 no braço T vs depth ≤ 6 em P) ou motivos
ainda ausentes do corpus de provas — não novo afrouxamento de MDL sem
pré-registro. C-11 só com hipótese nova escrita antes da corrida.

Sem commit, sem push, sem `.env`, sem `authority 255`.
