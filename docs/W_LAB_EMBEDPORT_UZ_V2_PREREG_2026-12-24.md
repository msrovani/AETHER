# Pré-registro — EmbedPort U+Z v2 (centered + serialização + controle léxico) — 2026-12-24

> **Status: `EXECUTED`.** Autoridade ≤ 120. `promotes_gate: false`.
> Não toca T0 / CapGate / `verdict.rs`. **Não afrouxa τ** (`margin < 0,05`).
> Sem commit/push/`.env`/`authority 255`.
> Artefato: `data/lab_embedport_uz_v2_2026-12-24.json`.
> Noise A sobre **`centered_unit`**; `bits_mu` explícito; p=clamp(top1 cos).
>
> Precedente: EmbedPort+U+Z v1 NOGO (`md/L3/mcp/1798166621205121`) —
> raw r=8 sob cone s₁≈84,7% (PR=1,39); coverage=0; hit 0,141 < iso 0,191;
> Δcos=+0,209 enganoso; zca_eps/ridge mortos em r=8.
> Leitura: NOGO matou **raw+cone**, não a métrica BGE em si.
> Despacho Caminho B: `md/L3/mcp/1798166218435118`.

## Pergunta

Removendo o cone (média de fit só; centered unit-norm) e o prefixo
`E1CANON1|…`, o BGE-M3/1024 sob U+Z em r∈{8,16,32,64} supera iso_heldout
com Δcos>0, coverage>0 sob o **mesmo** τ=0,05 — ou o PR=21,3 centered é
só léxico finito repetido (controle aleatório)?

## Escopo estrito (sonda curta)

| Inclui | Exclui |
|---|---|
| Braço **centered** (μ só em fit; subtrai em todos os splits; renorm) | Reabrir raw como célula GO |
| r ∈ {**8, 16, 32, 64**} | zca_eps_1e-5 / zca_ridge truncado (já mortos) |
| Serialização **primária GO**: `"{lex_s} {lex_v} {lex_o} {lex_m}"` | Afrouxar τ; wire a verdict.rs |
| Diagnóstico: `E1CANON1|…` (v1) lado a lado | L2e; Qwen; cutover HITL |
| Controle **léxico aleatório**: mesmos slots, palavras embaralhadas sem agrupamento semântico (seed fixo) | Mudar N_fit/eval / IDs do meta |

## Congelados (herdados de ERRATA #1 / v1)

- Doador: `BAAI/bge-m3` 1024d, CLS, offline+sha256, `normalize_embeddings=False` na extração
- Pareamento: `data/l2d_real_e1_bank_meta_2026-12-24.json`
- τ_margin = **0,05** a priori (anti-fold(0.5))
- Noise A: p=0,25 × N(0, 1/D_eff), D_eff=1024
- Métricas: coverage só eval_id; false_act ID+OOD; hit_uncond; ECE calib 64 / n_bins=10
- U+Z: `ratio_uz`, `eff_uz_at_99`, `eff_uz_at_50` no D_eff=1024
- Confiança p no scorer: **top1 cosine** pós-cleanup (documentar no JSON; checar ECE)

## Controles

1. **Centered vs raw (diagnóstico):** repetir r=8 raw só para âncora (já conhecido).
2. **Serialização:** plain (GO) vs E1CANON1 (diagnóstico) — mesma grade r.
3. **Léxico aleatório:** permutar o mapa id→palavra com seed `0xLEXCTL1`; esperar PR≈isotrópico / hit≈iso se o sinal era só vocabulário finito.

## GO / NOGO (célula-chave)

Célula-chave: **centered + plain + r=32** (compromisso ratio_uz=0,09375) **e**
reportar r=8/16/64.

**GO** se **todos** em pelo menos uma de {r=16,32,64} no braço centered+plain:

1. `hit_uncond > iso_heldout_hit`
2. `Δcos > 0` sob noise A
3. `coverage ≥ 0,50` sob τ=0,05 (piso anti-vacuidade **abaixo** de 0,90 —
   v1 teve 0,0 por cone; v2 exige recuperação parcial sem afrouxar τ;
   **coverage ≥ 0,90 ∧ false_act=0** continua meta forte / relatório)
4. `false_act` reportado; se coverage≥0,90 então exige false_act=0 para GO forte
5. ECE reportado; ECE≤0,05 **não suficiente** sozinho
6. Controle léxico aleatório: hit **não** replica o centered semântico
   (senão NOGO — sinal = vocabulário, não métrica)

**NOGO** se centered+plain ainda perde para iso em todo r∈{8..64}, ou se
controle aleatório iguala o semântico.

**UNKNOWN** se pesos/meta ausentes.

## Fora

- Afrouxar τ; verdict.rs; ZCA como GO; L2e; enterrar BGE sem esta sonda.

## Pós-corrida

Tabela: r × (centered plain | E1CANON1 | lex_random) com hit, Δcos, coverage,
iso_hit, PR, ratio_uz, eff_uz_at_99/50, ECE, fórmula de p.
`put` nsgdb auth 120.
