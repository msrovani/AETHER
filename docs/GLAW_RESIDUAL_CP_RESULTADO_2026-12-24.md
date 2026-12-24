# Resultado — G-LAW residual conformal — 2026-12-24

> `promotes_gate: false`. Pré-reg: [`W31_GLAW_RESIDUAL_CP_PREREG_2026-12-24.md`](W31_GLAW_RESIDUAL_CP_PREREG_2026-12-24.md).

## Veredito

**SONDA_NOGO** — `seeds_ok=0/5` (critério pré-registrado: form_ok ∧ coverage≥0,90).

Artefato: [`data/glaw_residual_cp_2026-12-24.json`](../data/glaw_residual_cp_2026-12-24.json)

## Números

| Eixo | Resultado |
|---|---|
| `test_mean_err < 0,04` (form_ok) | **5/5** (OOB-06 / Cascata C baseline intacto) |
| cobertura split-CP ≥ 0,90 | **0/5** (máx observado ~0,83) |
| bootstrap linhas (diagnóstico) | mediana ≫ 0,04 em 5/5 (reproduz Cascata C) |

## Leitura

1. **G-LAW contínuo continua válido** no piso 0,04 — o NOGO não é “SINDy morto”.
2. **Split conformal clássico falha** nesta planta por dependência temporal (cal cedo vs test tarde; `q_cal` apertado demais) — alinhado ao aviso de papers E-SINDy+CP / SPCI (quarentena).
3. **Bootstrap de linhas** segue destruindo held-out — não reabrir como GO.

## O que **não** fazer a seguir (kill)

- Afrouxar cobertura pós-fato para pintar GO.
- Claim Fast-J→SINDy.
- Promover gate / mexer T0.

## Próximo passo único (se abrir nova sonda)

Pré-reg **novo** com residual conformal **adaptativo** (janela deslizante / EnbPI-lite) **antes** de medir — não reescrever este critério.
