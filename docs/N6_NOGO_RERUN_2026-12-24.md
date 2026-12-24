# Reexecução das sondas NO-GO — 2026-12-24

> Reprise sem retune. Artefatos originais rastreados **não** sobrescritos
> (saída em `data/*_rerun_*.json`). Autoridade ≤ 120.
> nsgdb ACK: `md/L3/mcp/1798120017197080`.

| Sonda | Critério | Original | Rerun | Artefato rerun |
|---|---|---|---|---|
| C-09 anti-atalho | G1∧G2∧G3∧G4 | NOGO | **NOGO** | `data/n6_c09_rerun_2026-12-24.json` |
| C-10 MDL soft | G1∧G2∧G3∧G4 | NOGO (T_soft 78&lt;P 97) | **NOGO** (78&lt;97) | `data/n6_c10_rerun_2026-12-24.json` |
| C-11 first_fit ponta | 5/5 e1_verdict | NOGO 0/5 | **NOGO** 0/5 | `data/n6_c11_rerun_2026-12-24.json` |
| C-12 / HITL E1-1/2 | sonda ≥4/5; produto 5/5 | sonda GO / produto NOGO | **sonda GO / produto NOGO** | `data/n6_c12_hitl_rerun_2026-12-24.json` |

## Notas

- C-09/C-10/C-11: hipóteses originais **continuam refutadas** (números estáveis).
- C-12 sob HITL: falha única `0x72` classificada `macros=0`; produto exige 5/5.
- Próximo operacional inalterado: **C-13** (robustez quando macros=0).

Sem commit, sem push, sem `.env`, sem `authority 255`.
