# A1 — Triagem read-only do WT lab (2026-12-25)

> Autoridade ≤ 120. **Sem** `git add` / commit / push. HEAD `84e6abf` / `0.9.16`.
> Contrato: despacho assimetria + GO A1 inspeção.

## Colisões

| Alerta | Detalhe |
|---|---|
| Tracked `data/` com diff | Só `lab_cinto` + `lab_smoke` — **apenas `ts_utc`** (re-smoke). Métricas intactas. **Não** há rebaixamento tipo `aether_m5_capacity` / `aether_latent_reasoner`. |
| Hunks misturados código | `src/dashboard/mod.rs` — **limpo** (só re-export `try_load_lab_json`). `n6_oob.rs` — **100% engine/GI** (hard Amb/Exh + macro hard) → **fora** do pacote lab. |
| Docs mistos régua | `CONSOLIDACAO_GI` + `E1_CORTE` misturam narrativa lab-fork e freeze N6/E1 soft → **revisar** (não misturar no mesmo commit “lab L0–L6” sem decisão). |
| Binário | `data/l2d_real_e1_bank_2026-12-24.bin` (~1,25 MiB) regenerável via `examples/l2d_real_e1_bank_dump.rs` → preferir **fora** do 1º commit lab. |

## Proposta de commit (texto; **não** executar)

**Incluir (Balde 1 fechado):**

- `src/dashboard/lab_fork_view.rs`, `src/dashboard/mod.rs`
- `data/lab_cinto_2026-12-24.json`, `data/lab_smoke_2026-12-24.json`
- `data/lab_dense_am_l2b_2026-12-24.json`, `…_l2b_corr_fix_…`, `…_l2c_…`, `…_l2d_…`, `…_l2d_real_…`, `…_l2d_uz_accounting_…`
- `data/lab_embedport_uz_2026-12-24.json`, `…_uz_v2_…`
- `data/lab_gibbs_l3b_2026-12-24.json`, `data/lab_sandbox_l4b_2026-12-24.json`
- `data/lab_fork_l6_crosscheck_2026-12-24.json`
- `lab/bridge/l6_crosscheck.py`
- `lab/sandbox/curriculum_l4b.py`
- `lab/sidecar/dense_am_l2b.py`, `dense_am_l2b_corr_fix.py`, `dense_am_l2c.py`, `dense_am_l2d.py`, `dense_am_l2d_real.py`, `embedport_uz.py`, `embedport_uz_v2.py`
- `lab/sim/langevin_l3b.py`
- `docs/W_LAB_DENSE_AM_L2B_PREREG_…`, `…_L2B_CORR_FIX_…`, `…_L2C_…`, `…_L2D_…`, `…_L2D_REAL_…`
- `docs/W_LAB_EMBEDPORT_UZ_PREREG_…`, `…_UZ_V2_…`
- `docs/DESPACHO_ASSIMETRIA_LAB_ENGINE_2026-12-25.md` (opcional no mesmo commit ou follow-up)

**Mensagem sugerida:**

```
chore(lab): versionar L0–L6 medido + painel lab_fork_view

Persiste sidecars/sondas L2b–L2d/EmbedPort/L3b/L4b, crosscheck L6 e view do hub.
Propose-only; não promove gates. Artefatos LAB_* canônicos do painel.
```

**Deixar fora deste commit:** `n6_oob.rs`, hard_amb/macro_pass_hard*, hybrid ablation*, `.bin` E1 bank, docs CONSOLIDACAO/E1_CORTE/ADR_REGUA (até decisão de pacote régua), Balde 3/4.

## Teste

Não executado (A1 read-only; fila cargo intacta).
