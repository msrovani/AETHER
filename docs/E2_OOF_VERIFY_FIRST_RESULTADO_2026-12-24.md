# Resultado — E2 OOF verify-first — 2026-12-24

> `promotes_gate: false`. Pré-reg: [`W31_E2_OOF_VERIFY_FIRST_PREREG_2026-12-24.md`](W31_E2_OOF_VERIFY_FIRST_PREREG_2026-12-24.md).
> Consolidação: [`CONSOLIDACAO_GI_2026-12-24.md`](CONSOLIDACAO_GI_2026-12-24.md).

## Veredito

**SONDA_GO** — mediana_ratio **42,0** (piso 1,30); fa=0; yoked_oof=0.

Artefato: [`data/e2_oof_verify_first_2026-12-24.json`](../data/e2_oof_verify_first_2026-12-24.json)

## Antes → Depois

| Métrica | OOB-03 E2 (antigo) | Verify-first |
|---|---|---|
| mediana_ratio | 0,977 | **42,0** |
| decisão | SONDA_NOGO | **SONDA_GO** |
| causa | busca varre espaço inteiro | custo=1 se prog valida iso |

## Leitura

Avanço finalístico de **medição/transferência**: isomorfismo de cores + verify-first
comprova compressão de busca. Não é hunting E1; não usa conf. Controlo família
OOF (`E2_OOF_LIB`) sem falso-ato de transferência.
