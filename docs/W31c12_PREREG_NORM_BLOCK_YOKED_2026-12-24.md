# C-12 · Pré-registro: norm + mediana de bloco + yoked cross-seed (2026-12-24)

> Escrito **ANTES** da implementação e da corrida. `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Default-off; `run_e1` / extrator de produção intocados. Não afrouxa 0,50.
> Base: plano `docs/E1_PLANO_REFINAMENTO_MECANISMO_2026-12-24.md` e C-11 NO-GO
> (`md/L3/mcp/1798118542965073`): yoked-invertido fraco; ponta-a-ponta absoluta
> com artefato de ordem de motivos (A0≥0,50).
> nsgdb ACK: `md/L3/mcp/1798118756867075`.

## Pergunta

`norm_i = first_fit_i / |espaço_i|`, compressão =
`1 − med(norm_[n−K..n)) / med(norm_[0..K))` com **K=10**, e A2 = macros da
**seed vizinha** `(s+1) mod 5` (corpos sem inverter) fecham a forma GO_E1
com `A0 < 0,50` em 5/5 seeds?

## Mecanismo (default-off)

1. **Unidade:** `first_fit` test-free (C-02n/C-11). Não lê `task.test`.
2. **Norma:** `norm_i = first_fit_i / space_size_i` (0 se space=0).
3. **Compressão de bloco:** mediana (elemento central superior) dos K
   primeiros norms vs K últimos; `comp = 1 − med_last / med_first`.
4. **Seleção:** `select_macros_by_search_cost` 1-a-1 (C-11) — sem seleção
   de conjunto (C-13).
5. **A0:** sem extração.
6. **A1:** extração + seleção na própria seed.
7. **A2:** biblioteca final de macros da seed `(s+1) mod 5`, aplicada à
   curva da seed `s` **sem** inverter corpos (controle de conteúdo).

## Currículo e seeds

- 50 tarefas, 4 motivos × 3 ops, train8/val3, depth3, period10.
- Seeds novas: `0x4E360071..75`.
- Smoke: `AETHER_N6_C12_SMOKE=1` (seeds `0x71`/`0x72`, sem artefato).

## Critério congelado

Por seed:

```text
GO_seed ⇔ comp_A1 ≥ 0,50
        ∧ comp_A2 < comp_A1
        ∧ comp_A2 < 0,50
        ∧ comp_A0 < 0,50
        ∧ false_act(A0+A1+A2) = 0
```

**GO_C12 = 5/5 GO_seed.**

**Stop / NO-GO:** A0≥0,50 em ≥2 seeds (artefato); A1≡A2 (6 dec) em ≥3 seeds
com A1≥0,50 (controle morto); &lt;5 seeds válidas ⇒ `UNKNOWN`.

Uma corrida, sem retunar. Se NO-GO só por A0 → C-12b (não nesta fatia).

Artefato: `data/n6_c12_norm_block_yoked_cross_2026-12-24.json`.

Sem commit, sem push, sem `.env`, sem `authority 255`.
