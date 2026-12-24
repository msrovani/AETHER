# C-12 · Resultado: norm + bloco + yoked cross-seed — **NO-GO** (2026-12-24)

> Pré-registro: `docs/W31c12_PREREG_NORM_BLOCK_YOKED_2026-12-24.md`
> (`md/L3/mcp/1798118756867075`). Artefato:
> `data/n6_c12_norm_block_yoked_cross_2026-12-24.json`. Autoridade ≤ 120.
> Não promove gate E1 / N6. Sem retune pós-dado.

## Decisão

**NO-GO** (pré-reg original, quórum **5/5**) — `go_seeds = 4/5`,
`false_act_total = 0`, `a0_high = 0`, `a1_eq_a2 = 0`.

Stops de artefato (A0≥0,50 / A1≡A2) **não** dispararam → **C-12b não abre**.

### ERRATA classificação sonda (HITL-E1-2, 2026-12-24)

O JSON do artefato **não** é reescrito. Sob a spec emendada (HITL-E1-1/2):
os mesmos números classificam-se como **`GO_sonda`** (≥4/5, falha `0x72`
= `macros=0`). Gate de produto/CI permanece 5/5; N6 pleno **não** promovido.
Ver `docs/HITL_E1_SANCAO_2026-12-24.md`.

## Números por seed

| Seed | a0 | a1 | a2 | macros_a1 | seed_go |
|---|---|---|---|---|---|
| `0x71` | 0,0000 | 0,9951 | 0,0000 | 8 | sim |
| `0x72` | 0,0000 | 0,0000 | 0,0000 | **0** | **não** |
| `0x73` | 0,0000 | 0,5409 | 0,0000 | 3 | sim |
| `0x74` | 0,0000 | 0,9324 | 0,0000 | 3 | sim |
| `0x75` | 0,0000 | 0,9877 | 0,0000 | 6 | sim |

## Diagnóstico (pós-corrida)

1. **Métrica + yoked cross-seed funcionam quando há macros:** nas 4 seeds
   com lib não vazia, A1 ≥ 0,50, A2 = 0 (doador cruzado não ajuda), A0 = 0
   (bloco normado remove o artefato ponta-a-ponta do C-11).
2. **Falha única:** seed `0x72` — extrator+seleção devolveram **0 macros**;
   compressão A1 colapsa a 0. Não é degeneração de certificado nem yoked
   eco.
3. **C-12b (pontas iguais):** não indicado (`a0_high=0`).

## Próximo (plano, não executado aqui)

C-13 (seleção de conjunto / robustez de extração) ou diagnosticar por que
`0x72` não gera candidatas MDL+custo — **nova hipótese pré-registrada**,
sem retunar C-12.

Sem commit, sem push, sem `.env`, sem `authority 255`.
