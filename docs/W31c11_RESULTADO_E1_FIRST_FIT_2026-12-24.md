# C-11 · Resultado: E1 `first_fit` + custo de busca — **NO-GO** (2026-12-24)

> Pré-registro: `docs/W31c11_PREREG_E1_FIRST_FIT_2026-12-24.md`
> (`md/L3/mcp/1798118268626072`). Artefato:
> `data/n6_c11_e1_first_fit_2026-12-24.json`. Autoridade ≤ 120.
> Não promove gate E1 / N6. Sem retune pós-dado.

## Decisão

**NO-GO** — `go_seeds = 0/5`, `false_act_total = 0`.

## Números por seed

| Seed | a1_comp | a2_yoked | a1≥0,50? | a2&lt;0,50? | a2&lt;a1? | macros | verdict |
|---|---|---|---|---|---|---|---|
| `0x61` | 0,5625 | 0,5312 | sim | **não** | sim | 2 | NoGo |
| `0x62` | 0,1772 | 0,1772 | não | — | não | 3 | NoGo |
| `0x63` | 0,0972 | 0,0417 | não | — | sim | 1 | NoGo |
| `0x64` | 0,9743 | 0,9743 | sim | **não** | não | 6 | NoGo |
| `0x65` | 0,6389 | 0,6389 | sim | **não** | não | 2 | NoGo |

Solved ≈ 49–50/50 em todos os braços. Curvas mostram queda pontual para
posições ~13–14 após extração (átomo-macro), mas o controle yoked **acompanha**
sempre que A1 ≥ 0,50.

## Diagnóstico (pós-corrida, sem alterar critério)

1. **Yoked fraco sob `first_fit`:** nas 3 seeds com `a1_comp ≥ 0,50`, A2 também
   ≥ 0,50 (em 2 delas A1≡A2). O crivo `yoked < 0,50` mata o GO mesmo com
   compressão aprendida aparente.
2. **Artefato de ordem dos motivos (seed `0x64`):** A0 (sem extração) já tem
   compressão 0,974 — `busca_1` e `busca_50` caem em motivos distintos do
   ciclo `i % 4`, não em aprendizado. A razão `1 − busca_50/busca_1` na suíte
   de motivos fixos mistura **dificuldade do motivo da ponta** com compressão
   real.
3. **Sinal parcial útil:** false_act = 0; macros selecionadas por custo
   aparecem; posições ~13 confirmam átomo-macro no espaço. Isso **não** é
   `GO_C11`.

## O que NÃO fazer a seguir

- Não afrouxar 0,50 nem dropar o braço yoked em silêncio.
- Não declarar GO_E1 / N6.
- Próximo slice só com **hipótese nova pré-registrada** (ex.: normalizar
  `first_fit/|espaço|`, ou fixar o mesmo motivo nas pontas da curva, ou
  yoked que preserve cardinalidade do espaço sem corpo invertido).

Sem commit, sem push, sem `.env`, sem `authority 255`.
