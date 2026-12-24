# C-09 · Resultado: corpus anti-atalho (2026-12-24)

> Pré-registro: `docs/W31c09_PREREG_ANTI_ATALHO_2026-12-24.md`
> (`md/L3/mcp/1798117517146067`). Uma corrida, critério inalterado.
> Artefato: `data/n6_c09_anti_atalho_2026-12-24.json`
> (SHA-256 `3D1BC61DF98A20129D4BD84F18B7A7757D63E0E675AA1F98ACA1B1E525C272E6`).
> Resultado nsgdb: `md/L3/mcp/1798117695664068`. Autoridade ≤ 120.

## Veredito: NO-GO (G3 e G4 falharam; hipótese refutada). E1/N6 segue NO-GO.

10/10 seeds válidas (`0x4E360041..4A`); `over_budget=0`.

| Braço | Acertos | Falsos-atos |
|---|---|---|
| P: primitivas, depth ≤ 6 | **94** | 2 |
| T_all: extract em todas as provas | **75** | 1 |
| T_long: extract só `len ≥ 3` | **69** | 1 |
| U_long: macros de outra seed | **3** | 0 |
| O: motivos verdadeiros (descritivo) | **96** | 0 |

- **G1 PASS (10/10):** T_long > U_long em todas as seeds.
- **G2 PASS (10/10):** razão (treino+T_long)/P ≤ 0,50 em todas.
- **G3 FAIL:** T_long (69) &lt; P (94) **e** T_long (69) &lt; T_all (75) —
  filtrar atalhos **piorou** o alcance vs baseline.
- **G4 FAIL:** falsos-atos(T_long) = 1 (≠ 0).

## O que foi refutado

A hipótese C-09 — que descartar provas curtas (`len < 3`) antes de
`extract_macros` recupera motivos e fecha o alcance — é **falsa** neste
protocolo. O filtro remove provas e macros úteis; T_long não supera T_all
nem P.

## Próxima causa (ainda não medida) — C-10 candidato

Diagnóstico C-08 item (2): piso MDL / `uses` corta motivos raros nas provas
já simplificadas. Não afrouxar G3 aqui; novo pré-registro antes de qualquer
corrida C-10.

Sem commit, sem push, sem `.env`, sem `authority 255`.
