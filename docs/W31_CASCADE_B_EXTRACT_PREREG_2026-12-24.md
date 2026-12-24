# Pré-registro — Cascata B extract N0+MDL+conf — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. **Não é C-14 / GO_E1 produto.**

## Hipótese

Gate AbstractBeam-lite (`extract_after_n0`, N0=10) + filtro MDL Stitch-lite
(`extract_macros`: U>0 ∧ usos≥2) + conf real produz macros>0 com fa=0,
sem promover produto E1.

## Princípio web (quarentena)

- Stitch U(A)>0; AbstractBeam ≥2 tarefas / ≥2 ops

## Braços

| Braço | Regra |
|---|---|
| B0 | extract always (N0=0), sem filtro MDL extra |
| B1 | N0=10 (OOB-14) |
| B2 | N0=10 + `extract_macros` (MDL+ ∧ usos≥2) |

## Critérios sonda (5 seeds)

- B1 **ou** B2: `macros>0` em ≥4/5 seeds
- fa=0 em todos; ECE_T≤0,10 sob τ de C
- B2 não aumenta fa vs B1; B2 zerado → UNKNOWN no braço (não forçar GO)
- JSON: `promotes_e1_product: false`, `nota: nao_e_C14`

**Stop:** rotular GO_E1 / retunar C-12/C-13 → abortar.

## Artefato

- `data/cascade_b_extract_conf_2026-12-24.json`
- probe: `examples/cascade_b_extract_conf_probe.rs`
