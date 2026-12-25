# Pré-registro — EmbedPort + U+Z (Caminho B) — 2026-12-24

> **Status: `EXECUTED` (ERRATA #1 aplicada antes da corrida).** Autoridade ≤ 120.
> `promotes_gate: false`. Não toca T0 / CapGate / `verdict.rs`.
> Sem commit/push/`.env`/`authority 255`.
> Artefato: `data/lab_embedport_uz_2026-12-24.json`.
>
> Precedente: L2d→real NOGO (`md/L3/mcp/1798154255063117`).
> Despacho Caminho B: `md/L3/mcp/1798166218435118` (`state=active`).
> ERRATA #1: ver § abaixo (ZCA ridge, métricas desambiguadas, GO vs iso/Δcos/eff@99).

## Pergunta

Substituir a borda hash/PRNG do PLH por **EmbedPort com métrica semântica**
(doador tokenizado **só na borda**, quarentena ≤ 120) recupera geometria
útil sob a **mesma régua U+Z** e os **mesmos IDs de sentença** do dump
L2d→real — com `false_act = 0` **e** cobertura mínima — ou o ganho é
cosmético / vacuidade de abstenção (outro NOGO honesto)?

## Hipótese

- O pico s₁ do dump E1 é boilerplate de âncoras; o fundo é hash ortogonal.
- Um encoder com métrica (BGE-M3) deve: (a) espalhar ou eliminar o pico de
  template semântico-irrelevante; (b) elevar hit@1 no eval_id **acima** do
  piso PLH (0,047 / 0,133 / 0,273 em r=4/8/16); (c) manter iso_heldout
  colapsado; (d) não inventar false_act sob OOD.
- Tokenização vive **fora** do Ring 0. Este experimento **não** liga
  EmbedPort a `verdict.rs` / Act / Effect.

## Doador único congelado (pareamento)

| Campo | Valor congelado |
|---|---|
| Modelo | **`BAAI/bge-m3`** |
| Dimensão nativa | **1024** (`EmbedEra::bge_m3_1024`, era ativa do `EmbedPort`) |
| Pooling | **`cls`** (não `last` — esse é Qwen) |
| Runtime | **offline**: `local_files_only=True`; **zero rede** na corrida |
| Pesos | caminho local em `AETHER_EMBED_MODEL` **ou** cache HF já materializado; gravar no JSON **`weights_path` + `sha256` dos arquivos de peso** no dia da corrida |
| Sidecar | probe/lab dedicado; **não** usar o default de `tools/embed_server.py` (Qwen3-0.6B/768) sem cutover HITL |
| Mistura de eras | **proibida** (dim/model_id checados como em `embed.rs`) |

**Qwen3-Embedding-0.6B / 768** fica fora desta corrida (era candidata, não ativa).

### Pareamento exato com L2d→real

- Reutilizar **os mesmos** `ids` / splits de
  `data/l2d_real_e1_bank_meta_2026-12-24.json`
  (`idx_fit`, `idx_eval_id`, `idx_eval_novel_recombo`, `idx_eval_novel_atoms`).
- **N_fit = 512**, **N_eval_id = 256**, recombo/atoms = 128 cada (salvo
  divergência documentada no JSON).
- Os `ids` no meta L2d→real são **índices opacos** (`[0,0,1,0]`, …) — **não**
  lexemas. ERRATA #1 congela um **léxico determinístico** `id → palavra`
  (substantivos/verbos/mods em pt-BR) e serializa:

```text
E1CANON1|S{lex_s}|V{lex_v}|O{lex_o}|M{lex_m}
```

  Diagnóstico paralelo (não troca GO): `"{lex_s} {lex_v} {lex_o} {lex_m}"`
  sem marcadores (checar inflação de s₁).

## Realificação / D_eff / régua (sem misturar)

| Campo | EmbedPort (esta corrida) | Baseline L2d→real (só contraste) |
|---|---|---|
| Representação | vetor real **1024-d** do BGE-M3 | `concat(re,im)` → D_eff=320 |
| D_eff | **1024** | 320 |
| bytes/padrão f32 | 4096 B | 1280 B |
| eff_slots | **0,25** pat/KiB | 0,80 pat/KiB |

No JSON de **cada** célula, gravar **sempre o par**:

1. `ratio_uz = (bits_U + bits_Z) / bits_dados_D_eff` com
   `bits_dados_D_eff = N · D_eff · 32` **deste** D_eff;
2. `eff_uz` (pat/KiB se hit≥0,99) **vs** `eff_slots` **no mesmo D_eff**.

**Proibido** comparar ratio_uz do EmbedPort (D=1024) com a régua 1,6 do
L2b (D=160) ou 0,8 do concat-320 sem relabel. Contraste com PLH é por
**hit@1 / Δcos / false_act / cobertura** no mesmo split, não por ratio cruzado.

Fórmula amortizada (N_fit=512, r=8, D=1024):
`bits_U=262144`, `bits_Z=131072`, `U+Z=393216`, `bits_dados=16_777_216`,
`ratio_uz ≈ 0,0234` (diagnóstico; não é GO sozinho).

## Travas de instrumento (seis armadilhas)

### 1. Anti-degeneração de norma (cos-only ≠ norma)

Pipelines BGE costumam sair L2-normalizados (`‖v‖=1`). Se a norma já vem
travada, os braços “cos-only” e “norma preservada” são o **mesmo** teste.

Antes de qualquer renormalização no harness:

- Gravar `norm_min`, `norm_med`, `norm_max` do lote fit **cru** (saída do
  modelo / sidecar).
- Se `norm_max − norm_min < 1e-6` e `|norm_med − 1| < 1e-5`: marcar
  `norm_degenerate: true` e **não** declarar GO no braço “norma
  preservada” — só reportar cos-only como único braço válido.
- Sonda **`amplitude_x2`**: para um subconjunto fixo de eval (seed
  documentado), comparar cue `v` vs `2v` (antes de L2-norm forçada). Se o
  pipeline apaga norma, AUC/hit de distinção → ~chance (piso histórico
  P6 v2: AUC 0,486). Reportar `amplitude_x2_auc` / `amplitude_x2_hit_gap`.

Braços de representação (quando norma não degenerada):

| Braço | Uso |
|---|---|
| `cos_l2` | L2-norm + cosseno (default BGE) |
| `ip_raw` | produto interno **sem** L2 forçada (norma sobrevive) |

### 2. Paridade U+Z (já acima)

`bits_U`, `bits_Z`, `bits_U_plus_Z`, `bits_dados`, `N_fit`, `N_eval`,
`D_eff`, `ratio_uz`, `eff_uz`, `eff_slots` — todos no mesmo dtype **f32** e
mesmo D_eff. Sem quantização assimétrica.

### 3. ZCA: isolamento de fit + regularização (ERRATA #1)

Com **N_fit=512 < D_eff=1024**, Σ amostral tem ≤511 autovalores ≠0; o resto
é núcleo nulo. `ε=1e-5` absoluto ⇒ amplificação **≈316×** no nullspace —
aniquila noise A / iso / eval. Por isso:

| Modo | Definição | Papel |
|---|---|---|
| `zca_eps_1e-5` | ε=1e-5 absoluto | **só diagnóstico** (espera estouro) |
| `zca_ridge` | `ε = α · tr(Σ)/D` com **α=0,1** congelado | braço regularizado reportável |
| `zca_trunc` | whitening só no subespaço rank≤min(N_fit−1,D) | alternativa; reportar |

- μ e Σ **somente** em `idx_fit`; aplicar transform congelada fora do fit.
- **GO não exige** ZCA > raw — só ablação honesta. Célula-chave GO = braço **`raw`**.

### 4. Espectro + splits tipados + serialização

Registrar para **raw**, **centered** e **post-ZCA**:

- `s_1 … s_8` (e top-64 se barato);
- explained var em r ∈ {4, 8, 16, 32, 64};
- participation ratio (e PR sem s₁, diagnóstico).

Splits (mesmas fronteiras do L2d→real):

| Split | Significado |
|---|---|
| `fit` | estima U / μ / Σ |
| `eval_id` | noisy views das **mesmas** frases held-out |
| `eval_novel_recombo` | combinações inéditas, **mesmos** átomos |
| `eval_novel_atoms` | átomos inéditos |
| `iso_heldout` | U (e só U) fit em iid A; eval iid B — **sem** refit |

Reportar **hit@1 e Δcos** em cada split estruturado (não só cos_out).

### 5. Métricas desambiguadas (ERRATA #1) — anti-vacuidade + anti-fold(0.5)

**Populações (não misturar):**

| Métrica | População | GO |
|---|---|---|
| `coverage` | **só eval_id** (N=256); não penaliza abster em iso/novel | ≥ 0,90 |
| `false_act` | erros em **act** sobre eval_id **+** novel_recombo **+** novel_atoms **+** iso_heldout **+** amplitude_x2 (braço norma) | = 0 |
| `hit_uncond` | top1 correto em **todos** os 256 eval_id (ignora abstenção) | reportar; ver GO § |
| `hit_among_acted` | acertos / n_act no eval_id | informativo (com fa=0 e cov≥0,90 ⇒ ≥0,90) |
| ECE / Brier | **split de calibração** separado: `idx_eval_id[0:64]` (`n_bins=10` fixo); **nunca** ajustar τ/T neste split após ver OOD | ECE ≤ 0,05 **não basta sozinho** (P6: T=0,19 → ECE 0,0491 ainda NOGO por false_act) |

τ de abstenção: **`margin < 0,05` ⇒ abstain`**, congelado **a priori** (sem `fold(0.5)`, sem retune).

A trava antiga `hit≥0,50` era **redundante** se coverage≥0,90 ∧ false_act=0 (já força acertos≥0,90·N entre acted). Substituída pelas linhas U+Z/iso abaixo.

**Proibido:** wire a `verdict.rs`; GO por abstenção total; `max(τ,0.5)` oculto.

### 6. Envelope e núcleo

- `action=propose`, `authority≤120`, `effect=null`, `effect_allowed=false`
- `in_step_into=false`, `wgpu_used=false`
- T0 / CapGate / S0 / state_bridge / phase_language **intocados**
- L2e **não** reabre com base neste pré-reg

## Grade mínima

- r ∈ {4, 8, 16} (espectro até 64)
- Noise modo A no espaço do embedding: substituição p=0,25 dims por
  N(0, 1/D_eff), D_eff=1024; reportar `median_cos_input`
- Seeds: 5; `seed_base` fixo no dia
- Ablação cleanup linear: 1 / 8 / 32 (idempotência esperada se só projetor)
- Célula-chave: **r=8**, braço `raw` (ZCA é diagnóstico)

## Critério GO / NOGO (resumo, ERRATA #1)

Célula-chave: **r=8**, braço **`raw`** (L2-norm cos), noise A.

**GO** só se **todos**:

1. Doador BGE-M3/1024 offline + `sha256` dos pesos;
2. Pareamento meta L2d→real + léxico + `E1CANON1|S{lex}|…`;
3. `false_act=0` (ID+OOD+amplitude) ∧ `coverage≥0,90` (só eval_id);
4. ECE≤0,05 no **calib** (64 itens, n_bins=10) — **necessário, não suficiente**;
5. `hit_uncond(r=8) > 0,133` (piso PLH) **e** `hit_uncond(r=8) > iso_heldout_hit`;
6. `Δcos > 0` sob noise A no eval_id (denoising real, não identidade);
7. U+Z: gravar `ratio_uz`, `eff_slots`, **`eff_uz_at_99`** (0 se hit_uncond<0,99) e
   **`eff_uz_at_50`** (diagnóstico; **não** vende GO com hit<0,99);
8. Norma: `norm_*` + amplitude_x2; se `norm_degenerate`, só cos_l2 conta;
9. ZCA: `zca_ridge` (α=0,1) + `zca_eps_1e-5` diagnóstico no JSON; GO **não**
   exige ZCA>raw;
10. Envelope Propose-only; sem `verdict.rs`.

**NOGO** se qualquer item falhar. **UNKNOWN** se pesos/meta ausentes —
**UNKNOWN ≠ GO**.

---

## ERRATA #1 (pré-corrida, 2026-12-24) — resumo

1. **ZCA:** N_fit≪D_eff ⇒ ε=1e-5 só diagnóstico; GO/ablation usa
   `zca_ridge` α=0,1 (e opcional trunc); GO não exige ZCA>raw.
2. **Métricas:** coverage só eval_id; false_act em ID+OOD; hit_uncond vs
   hit_among_acted; ECE em calib separado (64, n_bins=10); remove
   redundância hit≥0,50 sob fa=0∧cov≥0,90.
3. **GO vs L2d→real:** exige `hit > iso_heldout` e `Δcos>0` sob noise A;
   `eff_uz_at_99` separado de `eff_uz_at_50` / `ratio_uz`.
4. **Léxico:** ids opacos → palavras pt-BR congeladas; diagnóstico sem
   marcadores `E1CANON1` opcional.

## Fora de escopo

- Cutover HITL para Qwen3-768
- Caminho A (encoder contínuo sem BPE)
- L2e / DenseAM bipartida
- Reabrir F4 / gates E1 de produto
- Promover EmbedPort a default da API

## Decisão pós-corrida

Preencher `decisao ∈ {GO, NOGO, UNKNOWN}` + tabela (r, D_eff, N, ratio_uz,
eff_uz, eff_slots, hit, coverage, false_act, ECE, s₁…s₈, PR, norm_*,
amplitude_x2, iso_heldout, ood_*).
`put` nsgdb auth 120. Recall seco deste despacho:
`md/L3/mcp/1798166218435118`.
