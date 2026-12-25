# Pré-registro — LAB DenseAM L2c (superposition) — 2026-12-24

> **Status: `EXECUTED → NOGO`.** Autoridade ≤ 120. `promotes_gate: false`.
> Não toca T0/CapGate. Sem commit/push/`.env`/`authority 255` neste registro.
> Artefato: `data/lab_dense_am_l2c_2026-12-24.json` · nsgdb `md/L3/mcp/1798152070923108`.
> Baseline slots: L2b + `l2b_corr_fix` (corrupção calibrada N(0,1/D)).
> Régua eficiência L2b (D=160×K=16384, p=0,25, hit=1): **1,6 padrão/KiB**
> (10 MiB). nsgdb corr_fix: `md/L3/mcp/1798151675486107`.

## Pergunta

Alta ordem / cleanup em **estado comprimido independente de K** quebra o teto
linear ≈ `0,4·D` (FHRR) com eficiência (padrões≥99% / KiB) superior a
`explicit_slots`, sem trapear com banco `K×D` em RAM?

## Hipótese

- Modern Hopfield `softmax(β X q)` com `X` explícito = L2b disfarçado → **fora**.
- Hebbian 2-corpos = baseline linear O(D²).
- Tensor ordem n=3 (e n=4 em D=32) testa `K_max ~ D^{n-1}` com preço físico real.
- Cleanup em estado fixo só conta se `Δcos > 0` (não degenera em `I_D`).

## Travas (antes de qualquer código)

### 1. Isolamento estrito da função de recall

A rotina de recuperação **só** recebe `(estado_comprimido, pista_ruidosa)`.
**Nunca** a matriz `K×D` dos padrões originais. `hit@1` é calculado **fora**,
no scorer do harness, depois que `x_hat` está congelado. Reportar:

- `median_cos_input`
- `median_cos_retrieved`
- `Δcos = cos_out − cos_in`

### 2. Anti-degeneração `W → I_D` (braço 3)

Se cleanup usar projeção / pseudo-inversa `W = X(XᵀX)⁻¹Xᵀ`, para `K ≥ D`
colapsa em `I_D` e devolve a pista sem corrigir. Exigir:

- `Δcos > 0` e `cos_retrieved > cos_input`
- No Hebbian n=2: **zerar diagonal** (`W_ii = 0`) — sem auto-reforço trivial

### 3. Tamanhos exatos de estado (f32)

| D | n=2 Hebbian | n=3 tensor | n=4 tensor |
|---|---|---|---|
| 32 | 4 KiB (`D²`) | 128 KiB (`D³`) | 4 MiB (`D⁴`) — **no escopo** |
| 64 | 16 KiB | 1 MiB (raspa L2 1,25 MB) | 64 MiB — **fora** (CPU) |

Simetria: n=ímpar → `ξ` atrator, `−ξ` repulsor; n=par → ±ξ simétricos.
Registrar no JSON.

## Braços (mesmo D, mesmas 5 seeds)

1. **Hebbian 2-corpos** — `W ∈ R^{D×D}`, O(D²), diagonal zero.
2. **Tensor ordem n=3** (e n=4 só em D=32) — lei `K_max ~ D^{n-1}`.
3. **Cleanup iterativo / não-linear** sobre estado de tamanho **fixo**
   (projeção/Storkey/sign-softmax) — desde que não seja `I_D`.

## Carga e ruído

- Varredura `K/D ∈ {0.05, 0.1, 0.25, 0.4, 0.6, 1.0, 2.0, 4.0}`
- Ruído: `σ/√D = 0.35` **e** corrupção 25% com `N(0, 1/D)` (linha do
  `l2b_corr_fix`, não o bug `N(0,1)`)
- Seeds: 5, base a fixar no dia da corrida (não `0xA71B` obrigatório, mas
  reportar)

## Onde mora o gate de false_act (dois andares)

`recall(estado_comprimido, pista)` **não** vê o banco `K×D`. Logo
`top1−top2` / piso Gumbel **não existem dentro** da memória — só no
**readout/scorer externo** quando `x_hat` já congelado é comparado ao
codebook (harness).

| Andar | Onde | Sinal de abstenção |
|---|---|---|
| **A — recall comprimida** | dentro de `recall(...)` | norma/energia pré-normalização do campo; resíduo; nº de iterações; ciclo-limite; coerência pista↔campo — **sem** codebook |
| **B — scorer externo** | harness pós-`x_hat` | `hit@1` vs padrões; opcionalmente margem/piso só para métrica de calibração — **não** alimenta de volta a W |

`false_act` conta só entre consultas em que o andar A **não** abstive.
Parâmetro `c=0,4` do corr_fix ficou **frouxo** (Gumbel: lacuna tipica
`~σ/√(2 ln K)`); no L2c o andar A deve mirar limiar na casa de **vários σ**
(alinhado ao espírito `<5σ` de `RecallConfidence::should_abstain` no PLH),
não reutilizar c=0,4 como porta de produto.

## Métricas e GO/NOGO

Por célula: `recall@1` / `hit_med`, iterações, `Δcos`, abstenção **andar A**,
`false_act` (só pós-A), `bytes_state`, `bytes_per_pattern`,
**`eficiencia = padrões_com_hit≥0.99 / KiB`** (comparar a **1,6** do L2b
em D=160).

| Critério | GO sonda L2c | NOGO |
|---|---|---|
| Trapaça K×D | — | qualquer path que materialize banco de padrões **na recall** |
| Degeneração I_D | — | `Δcos ≤ 0` no braço cleanup |
| Capacidade | algum braço com `K/D ≥ 0.6` e hit_med≥0.99 **e** eficiencia > 1,6 padrão/KiB (régua L2b D160) | só empate ou pior que slots / FHRR 0.4·D sem ganho de KiB |
| false_act | 0 sob gate **andar A** na região GO | false_act>0 com cobertura≥0.5 |

`UNKNOWN ≠ GO`. Sonda ≠ gate de produto.

## Fora de escopo

- T0 / CapGate / `src/core/`
- `wasmi` no engine
- Commit / push / authority 255
- Execução neste turno (`prereg_only_not_run`)

## Dependência

Corrida L2c só após `l2b_corr_fix` fechar a linha de base de corrupção
calibrada (artefato `data/lab_dense_am_l2b_corr_fix_2026-12-24.json`).
