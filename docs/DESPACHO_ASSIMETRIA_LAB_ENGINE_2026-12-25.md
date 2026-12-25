# Despacho — assimetria lab vs engine (2026-12-25)

> Autoridade ≤ 120. Não promove gates. HEAD confrontado: `84e6abf` / `0.9.16`.
> Premissa: lab Propose-only; T0 / CapGate / `.env` / `255` intocados sem HITL.

## Assimetria explícita

Os 4 desafios do lab **não** têm o mesmo impacto no produto. Mesmo que amanhã
uma memória densa batasse ~1,6 pat/KiB ou um Langevin cruzasse barreira, **nenhum
dos dois moveria sozinho** a cobertura útil ~3–4% da ablação com Qwen
(remedida 2026-12-25: hybrid `act_cov=0,039` —
`data/hybrid_ablation_qwen_remeasure_2026-12-25.json`; histórico 0,030 em
2026-12-08).

O produto está engasgado em **cobertura real com `false_act == 0`**, não em
comprimir vetores densos nem em escape térmico a T fixa.

## Estacionar vs investir

| Eixo | Leitura (artefatos) | Decisão |
|---|---|---|
| Memória densa > slots (Lab #1) | EmbedPort v2: random_lex > plain em r=32; ambos < iso_heldout (crowding + FA); L2d→real: boilerplate ($s_1$, PR) | **Estacionar** busca linear/tensorial. Preferir composição discreta sobre slots. |
| Langevin / L3b (Lab #2) | frac+ $t=1{,}28\to10{,}24$: assinatura Kramers (escape raro) | **Estacionar** Langevin a T fixa. Só reabrir com mecanismo novo (PT / moves globais) em classe onde bSB/DPLL falham. |
| Sandbox hostil (Lab #3) | L4b = funil CPython; introspecção ainda escapa | **Não** endurecer Python. T-CODE futuro → wasmi/wasi ou isolamento SO. |
| Mundo aberto + E1/P6 (Engine) | FA 850→19, prec act↑, acerto bruto empatado/perde (~3% cobertura); P6 T=0,19 ECE OK mas 2 FA heavy_noise | **Prioridade máxima** de mecanismo novo. |

N6-lab permanece **congelado** (`freeze_n6_lab`). N5 `induce_pass2_selective` **default-off**.

## Trilho A — Fechamento limpo 0.9.16 (ROI, zero risco T0)

1. Triar/versionar WT lab (artefatos L0–L6 + `lab_fork_view`).
2. Drift `claims_gate.py` ↔ `tool.rs` + residual auth 60 em docs históricos.
3. GI-03 read-only pós C4/C4b + leitor `hier_moe` (mapa vivo vs 0 µs).
4. UG-01: `/dev/shm` Linux + cauda NTFS sob carga (fsync amortizado Windows já −81,9% p50).

## Trilho B — Mecanismos novos (1 pré-reg por vez)

1. **P6 v5** — norma fora de faixa ≠ limiar condicional (Mondrian/conformal); GO: FA heavy_noise = 0 ∧ suporte ≥ 0,90 ∧ ECE ≤ 0,05 (sem T=0,19 global nem piso 0,5).
2. **Decomposição verificável na borda** — sub-passos ≤120 + checker fail-closed + contraexemplo; ataca os 3% sem negociar FA.
3. **A5 hier_moe** — A/B roteamento vs plano; decide `may_enable` ou NOGO barato.
4. N6-lab: **não reabrir** sem OOF genuína.

## Kill switch

- Reabrir L2 linear/L3b T-fixa/N6-lab/E1 hunting sem mecanismo + pré-reg → **corte**.
- `UNKNOWN ≠ GO`. Sonda ≠ gate.
