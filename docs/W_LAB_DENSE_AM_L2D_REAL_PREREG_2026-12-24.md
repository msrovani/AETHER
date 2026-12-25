# Pré-registro — LAB DenseAM L2d→real (régua U+Z em dado AETHER) — 2026-12-24

> **Status: `EXECUTED` (ver artefato).** Autoridade ≤ 120. `promotes_gate: false`.
> Não toca T0/CapGate. Sem commit/push/`.env`/`authority 255`.
> Artefato: `data/lab_dense_am_l2d_real_2026-12-24.json`
> Dump: `data/l2d_real_e1_bank_2026-12-24.bin` + `_meta_…json`.
> Realificação: **concat(re,im) → D_eff=320** (régua slots **0,8** pat/KiB).
> **Não** sobrescrever `lab_dense_am_l2d_2026-12-24.json` nem a conta U+Z.
>
> Precedente sintético GO: L2d D160×r=8 · ERRATA #3 U+Z
> (`md/L3/mcp/1798153270592114`, `…3520804115`).
> Despacho: **dado real antes de L2e** (`md/L3/mcp/1798153520804115`).

## Por que esta fonte (e não “export nsgdb” cego)

O `aether-sgdb export` no escopo canônico devolveu **0 documentos de fase**
(2026-12-24): o nsgdb guarda fatos textuais L3/L4, não um banco contínuo
K×D pronto para a régua. Tratar o MCP como fonte de vetores sem dump tipado
seria UNKNOWN disfarçado.

**Fonte primária congelada:** vetores do caminho E1 / PLH já no HEAD —

| Campo | Valor |
|---|---|
| Módulo | `src/core/phase_language.rs` (`D = 160`) |
| Geração | `Codebooks` + `encode_sentence` (bundles de sentença) e/ou átomos de entidade |
| Dimensão | **D = 160** f32 (mesma do L2d / E1b) |
| Extração | probe isolado (`examples/` ou `lab/`) que **só lê** o gerador E1; zero edição T0 |

**Fonte secundária (ablacão de estrutura):** banco `harmonic_pattern` do E1b
(`tests/e1b_capacity.rs`) — estrutura periódica distinta do PLH; reportar
separado, não misturar na célula GO.

**Controle isotrópico:** N(0,1/D) i.i.d. mesmos D,K — deve falhar a régua
(como L2d r=8).

## Pergunta

Os vetores reais do E1/PLH (D=160) têm posto efetivo baixo o bastante para
**U + Z** (mesmo dtype f32) bater a régua L2b (≥ 1,6 pat/KiB) com
`hit@1 ≥ 0,99` sob noise modo A, **sem** reabrir o banco K×D no recall —
ou o espectro é perto-isotrópico e a compressão L2d sintético **não**
transfere?

## Hipótese

- Bundles `encode_sentence` vivem perto de uma união de órbitas de codebook
  (átomos + binding) → posto efetivo ≪ 160, U+Z comprime.
- Se o espectro de singularidade for flat (Marchenko–Pastur puro), U+Z
  falha no hit ou no iso — **NOGO honesto** e L2e só depois com evidência
  de residual não-linear.

## Conta obrigatória (ERRATA #3 — não misturar)

Para a célula reportada:

| Símbolo | Bits (f32) | Significado |
|---|---|---|
| `bits_U` | `r · D · 32` | só o projetor / cleanup |
| `bits_Z` | `K · r · 32` | coordenadas Z = X U |
| `bits_U_plus_Z` | soma | **memória completa sem banco K×D** |
| `bits_dados` | `K · D · 32` | slots explícitos |
| `ratio_U_only` | — | **diagnóstico**; não vende compressão de identidades |
| `ratio_U_plus_Z` | — | **régua de GO** |
| `eff_U_plus_Z` | `K / kib(U+Z)` se hit≥0,99 | comparar a **1,6** |

Proibido declarar GO com ratio U-only (o 0,0078 / 128× do L2d sintético).

## Splits (higiene Marchenko–Pastur)

Fit da SVD/PCA **nunca** no mesmo conjunto do iso/eval:

1. `train_fit` — estima U (e opcionalmente codebook Z de treino)
2. `eval_id` — identidades/vistas ruidosas **held-out** (noisy_views)
3. `eval_novel` — combinações de papéis / entidades **não vistas** no fit
   (`novel_in_span` se projetáveis; senão marcar)
4. `iso_heldout` — i.i.d. gerados **após** U fixo; U **não** refitado no iso
5. `out_of_span` — pistas ortogonais ao U estimado (abstenção / Δcos ≤ 0)

Reportar `gamma = D/K_fit` e não interpretar iso_cos inflado por SVD no
próprio iso (lição L2d).

## Ruído e ablação

- **Noise modo A (GO):** substituição p=0,25 × N(0, 1/D); cos_in ≈ 0,75
- Ablação cleanup: **1 / 8 / 32** — se flat, registrar
  `projector_idempotent: true` (não confundir com pause tokens)
- `oracle_U` (U do fit no train, aplicado no eval) + `pca_baseline` + deltas
  (não exigir > estrito)
- Seeds: 5; `seed_base` fixo no dia da corrida

## Grade mínima

| D | K alvo | r varredura | Nota |
|---|---|---|---|
| 160 | ≥ 256 (ideal 512–1024 via grade de sentenças) | {4, 8, 16} (+ r\* por energia 90%/99% se útil) | Célula-chave espelha L2d: **r=8** se posto permitir |

Se o vocabulário E1 não atingir K=1024 sem repetir átomos, reportar K real e
**não** inventar padding isotrópico no banco estruturado.

## Critério GO / NOGO

| Check | GO |
|---|---|
| `dtype` | f32 = f32 |
| `ratio_U_plus_Z` | < 1 |
| `eff_U_plus_Z` | ≥ 1,6 com hit@1_median ≥ 0,99 no eval_id |
| `fails_isotropic_heldout` | iso hit baixo / cos≈√(r/D) sem refit |
| `ood` | novel e out_of_span tipados no JSON |
| `delta_vs_pca_*` | logado; ≈0 ok |
| envelope | Propose-only, auth≤120, effect=null, promotes_gate=false |

**UNKNOWN ≠ GO.** Sem dump E1 reproduzível → sem gate.

## Fora de escopo (esta corrida)

- L2e não-linear / DenseAM bipartida / AE com gradiente
- Reabrir L2c tensor O(Dⁿ)
- Tocar `phase_language` / CapGate / T0
- Declarar transferência para nsgdb textual sem vetor contínuo

## Decisão pós-corrida

`decisao ∈ {GO, NOGO, UNKNOWN}` + tabela (r, bits_U, bits_Z, bits_U+Z,
bits_dados, oracle, pca, model, abl 1/8/32, iso_heldout).
`put` nsgdb auth 120. Se NOGO por espectro flat → **não** abrir L2e sem novo
pré-reg que cite o residual. Se GO → próximo despacho: L2e só se residual
não-linear restante for grande; senão promover régua U+Z como ferramenta
de laboratório (ainda Propose-only).
