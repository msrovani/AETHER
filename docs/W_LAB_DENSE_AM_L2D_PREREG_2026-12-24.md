# Pré-registro — LAB DenseAM L2d (bits_modelo < bits_dados) — 2026-12-24

> **Status: `EXECUTED` (ver artefato; ERRATA #1+#2).** Autoridade ≤ 120.
> `promotes_gate: false`. Não toca T0/CapGate. Sem commit/push/`.env`/`authority 255`.
> Artefato: `data/lab_dense_am_l2d_2026-12-24.json` (não sobrescreve lab_dense_am*
> anteriores, cinto, gibbs*, sandbox*, L6).
>
> Pré-condição: tríade L3b→L4b→L6 fechada
> (`md/L3/mcp/1798152532232109`, `…5422110`, `…5707111`).
> Baseline slots: L2b + `l2b_corr_fix` (régua **1,6 pat/KiB** em D=160 f32).
> L2c NOGO: eff âncora `0.037109375` (D64×K38).
>
> **ERRATA #1:** dtype_parity + PCA + isotrópico; noise A; ablação 1/8/32; ood.
> **ERRATA #2 (pré-corrida):** (a) r=4 K=1024 — esfera S³ lotada: registrar
> `oracle_U_hit` ao lado de pca; hit baixo ≠ bug do compressor.
> (b) `beats_pca` **não** é > estrito — logar `delta_vs_pca_*` e
> `bytes_model_vs_pca_factored`; comparar U fatorado (r·D), nunca W=UUᵀ cheio.
> ood tipado: `noisy_views_same_K` | `novel_in_U` | `out_of_U`.
> Família: **subespaço de baixo posto**.
>
> **ERRATA #3 (pós-corrida, leitura):** `bits_modelo=40960` (5 KiB) é só o
> operador U, não as 1024 identidades. Conta completa sem banco K×D:
> **U + Z** com Z=XU → 40960+262144=303104 bits (37 KiB) vs 5242880 (640 KiB)
> → ratio **0,0578** (17,3×), **27,7 pat/KiB** (≥ régua 1,6). Não vender
> 128× (U-only) como memória das identidades. Ver
> `data/lab_dense_am_l2d_uz_accounting_2026-12-24.json`.

## Pergunta

Existe compressão **estruturada/correlacionada** (não tensor O(Dⁿ) nem slots
K×D) tal que o modelo aprenda a estrutura do gerador com
`bits_modelo < bits_dados` **no mesmo dtype**, `hit@1 ≥ 0,99` sob a corrupção
da linha `l2b_corr_fix`, e bata a régua de eficiência **sem** ganho trivial
por quantização assimétrica?

## Família de dados (congelada — 1ª corrida)

**Subespaço de baixo posto** (posto intrínseco `r ≪ D` fixo e reportado).

- Gerador: ξ = U α, `U ∈ R^{D×r}` com colunas ortonormais, α ∈ R^r
  (Gaussian ou bipolar normalizado); opcional jitter pequeno no subespaço.
- **Por quê esta e não as outras agora:**
  - Casa direto com o baseline linear obrigatório (PCA/SVD truncado no mesmo `r`).
  - Evita confundir “dinâmica de escape” (L3b: Kramers lento) com compressão
    de memória — trajetórias dinâmicas ficam **fora** desta corrida.
  - Protótipos+ruído ficam como **braço B opcional** só se o subespaço fechar
    GO ou precisar de ablação de estrutura (não misturar na célula GO primária).
- Reportar no JSON: `data_family=low_rank_subspace`, `r`, `D`, `K`,
  `intrinsic_dim=r`.

**Zero tokens** na geração dos dados e no modelo (só tensores contínuos /
fases; sem LLM, sem strings no caminho quente do lab).

## Hipótese

- L2c falhou porque estado denso paga D³/D⁴ sem eficiência byte.
- L2d: estado = código do gerador low-rank (`U` + coeficientes / codebook
  no subespaço), não a tabela K×D.
- Em dados **estruturados** (posto `r`), um modelo que captura `U` deve
  compressar e cleanup; em dados **isotrópicos** (controle negativo) deve
  **falhar** em bater slots — senão o “GO” é artefato de contagem de bits.

## Critério GO / NOGO (congelado antes da corrida)

| Campo | GO |
|---|---|
| `dtype_parity` | `bits_modelo` e `bits_dados` no **mesmo** dtype efetivo (default **f32**); se o modelo quantizar, `bits_dados` deve ser recontado na **mesma** quantização/zlib-equivalente antes da razão |
| `bits_modelo / bits_dados_same_dtype` | **< 1** |
| `hit_at_1_median` (5 seeds) | ≥ 0,99 na célula de referência **estruturada** |
| `eficiencia_median` (pat≥99% / KiB estado, mesmo dtype) | ≥ **1,6** |
| `oracle_U_hit` | oráculo com U verdadeiro (teto geométrico); **não** confundir lotação S^{r−1} com bug |
| `vs_pca` | logar `delta_vs_pca_hit`, `delta_vs_pca_cos`, `bytes_model_vs_pca_factored`; GO se modelo ≈ PCA (não exigir > estrito — Eckart–Young) |
| `fails_isotropic_control` | i.i.d. mesmos D,K: compressor r **desaba** (cos_out≈√(r/D)); senão estrutura não foi usada |
| `ablation_iterations` | reportar hit/Δcos em **1 / 8 / 32** passos; GO exige ganho real vs 1 passo (não identidade/pausa) |
| `delta_cos_median` | `cos_out − cos_in > 0` na célula GO (cleanup real) |
| `ood_cues` | pistas/exemplos **fora da amostra** de treino do modelo: hit@1 e Δcos separados de `train_cues` (memorização ≠ generalização) |
| `false_act` (Andar A não-abstido) | = 0 |
| `in_step_into` / `wgpu_used` | false / false |
| `promotes_gate` | false |
| envelope | Propose-only, auth ≤ 120, effect=null |

**UNKNOWN ≠ GO.** Sem artefato JSON → sem gate.

### Identidade algébrica D=160 (trava anti-susto L2/L2b)

Em D=160 f32, 1 padrão = 640 B = 5120 bits → **1,6 pat/KiB ⇔ bits_modelo ≤ 5120·K = bits_dados_f32**.
As desigualdades `eficiência ≥ 1,6` e `bits_modelo ≤ bits_dados` são a **mesma**
em f32. Por isso o GO **não** pode depender só dessa equivalência:

1. Paridade de dtype (acima) — proibido “vencer” com int8/1-bit contra
   `bits_dados` ainda em f32.
2. Baseline **PCA/SVD truncado** (mesmo `r`) + slots f32 explícitos.
3. Controle negativo **isotrópico** (mesmos D, K) onde o modelo **deve**
   falhar em bater slots sob a mesma régua.

## Ruído (explícito — uma linha primária)

| Modo | Definição | cos esperado (aprox.) | Uso nesta corrida |
|---|---|---|---|
| **A — substituição 25%** | p=0,25 dims trocadas por N(0, **1/D**) | ≈ 0,75 | **Primário** (= `l2b_corr_fix`) |
| B — aditivo σ=0,35/√D | x ← x + σ·ε, ε~N(0,I), renorm | ≈ 0,944 | Diagnóstico opcional |
| C — aditivo σ=1,0/√D | idem | ≈ 0,707 | Diagnóstico duro (não fecha GO sozinho) |

Célula GO usa **somente modo A**. Reportar `noise_mode`, `p` ou `sigma`,
`median_cos_input`.

## Célula de referência (mínima)

- D ∈ {64, 160}; K ∈ {1024, 4096, 16384} (subconjunto; reportar todos)
- `r ∈ {4, 8, 16}` com `r ≪ D` (fixar e gravar)
- Seeds: 5, `seed_base` fixo no dia da corrida
- Braço modelo (1 por corrida): fatoração / projeção no subespaço aprendido
  (Û, codebook no R^r) — **sem** reabrir PLH single-factor NO-GO
- Ablação de iterações de cleanup: **1 vs 8 vs 32** (obrigatória no JSON)
- Scorer externo: recall só vê `(estado_modelo, pista)`; hit@1 fora

## Travas

1. `bits_dados_f32 = K * D * 32`; se `dtype_modelo ≠ f32`, recalcular
   `bits_dados_equiv` no mesmo dtype antes de `bits_modelo / bits_dados`.
2. Recall: `(estado_modelo, pista)` apenas; hit@1 / margem no harness.
3. Não reabrir cleanup S-Hop single-factor (`38/478`).
4. Não tocar T0 / CapGate / S0 / state_bridge / verdict.
5. Não declarar GO se o controle isotrópico também “passa” a régua de bits
   (estrutura não foi usada).

## Decisão pós-corrida

Preencher `decisao ∈ {GO, NOGO, UNKNOWN}` + `justificativa` no JSON;
`put` nsgdb auth 120; **não** promover gate E1/N6/T0.
