#!/usr/bin/env python3
"""L2d→real — régua U+Z em dump E1/PLH (D_eff=320, concat re|im).

Pré-reg: docs/W_LAB_DENSE_AM_L2D_REAL_PREREG_2026-12-24.md
Entrada: data/l2d_real_e1_bank_{bin,meta}_2026-12-24.*
Saída: data/lab_dense_am_l2d_real_2026-12-24.json
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path
from typing import Any

import torch
import torch.nn.functional as F

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import propose  # noqa: E402

SEED_BASE = 0x12D0EA11
N_SEEDS = 5
R_LIST = (4, 8, 16, 32, 64)
P_CORRUPT = 0.25
ITERS = (1, 8, 32)
BITS_F32 = 32


def load_bank(meta_path: Path) -> tuple[torch.Tensor, dict[str, Any]]:
    meta = json.loads(meta_path.read_text(encoding="utf-8"))
    d_eff = int(meta["realification"]["D_eff"])
    n = int(meta["N_total"])
    raw = Path(meta["bin"])
    if not raw.is_file():
        raw = ROOT.parent / meta["bin"]
    buf = raw.read_bytes()
    expect = n * d_eff * 4
    assert len(buf) == expect, f"bin size {len(buf)} != {expect}"
    x = torch.frombuffer(bytearray(buf), dtype=torch.float32).clone().reshape(n, d_eff)
    x = F.normalize(x, dim=-1)
    return x, meta


def corrupt_mode_a(clean: torch.Tensor, d_eff: int) -> torch.Tensor:
    mask = torch.rand_like(clean) < P_CORRUPT
    out = clean.clone()
    out[mask] = torch.randn_like(out[mask]) / math.sqrt(float(d_eff))
    return F.normalize(out, dim=-1)


def svd_U(x: torch.Tensor, r: int) -> tuple[torch.Tensor, torch.Tensor]:
    # x: N×D → SVD on D×N via x.T
    U, S, _Vh = torch.linalg.svd(x.T, full_matrices=False)
    r = min(r, U.size(1))
    return U[:, :r].contiguous(), S


def project(x: torch.Tensor, U: torch.Tensor) -> torch.Tensor:
    return F.normalize(x @ U @ U.T, dim=-1)


def cleanup_iter(x: torch.Tensor, U: torch.Tensor, n: int) -> torch.Tensor:
    y = x
    for _ in range(n):
        y = project(y, U)
    return y


def hit_nn(queries: torch.Tensor, bank: torch.Tensor) -> float:
    # bank rows are identities; queries same order
    scores = queries @ bank.T
    top1 = scores.argmax(dim=-1)
    true = torch.arange(bank.size(0))
    return float((top1 == true).float().mean().item())


def residual_energy(x: torch.Tensor, U: torch.Tensor) -> float:
    proj = x @ U @ U.T
    resid = x - proj
    # fraction of energy outside span
    e_x = (x * x).sum(dim=-1)
    e_r = (resid * resid).sum(dim=-1)
    return float((e_r / e_x.clamp_min(1e-12)).median().item())


def spectrum_report(S: torch.Tensor, d_eff: int) -> dict[str, Any]:
    s = S.detach().cpu().double()
    s2 = s * s
    tot = float(s2.sum().item())
    cum = []
    for r in R_LIST:
        rr = min(r, s.numel())
        cum.append(
            {
                "r": r,
                "explained_var": float(s2[:rr].sum().item() / tot) if tot > 0 else 0.0,
            }
        )
    # participation ratio: (sum s^2)^2 / sum s^4
    s4 = s2 * s2
    denom = float(s4.sum().item())
    pr = float((tot * tot) / max(denom, 1e-30)) if tot > 0 else 0.0
    # effective rank / participation on singular values
    return {
        "s_top64": [float(x) for x in s[:64].tolist()],
        "explained_var_by_r": cum,
        "participation_ratio": pr,
        "n_singular": int(s.numel()),
        "D_eff": d_eff,
        "spectral_flatness_hint": (
            "near_isotropic"
            if cum[2]["explained_var"] < 0.35
            else ("template_low_rank" if cum[0]["explained_var"] > 0.5 else "mixed")
        ),
    }


def bits_uz(r: int, d_eff: int, n: int) -> dict[str, Any]:
    bits_u = r * d_eff * BITS_F32
    bits_z = n * r * BITS_F32
    bits_d = n * d_eff * BITS_F32
    kib = lambda b: b / 8192.0
    return {
        "N": n,
        "r": r,
        "D_eff": d_eff,
        "bits_U": bits_u,
        "bits_Z": bits_z,
        "bits_U_plus_Z": bits_u + bits_z,
        "bits_dados": bits_d,
        "kib_U": kib(bits_u),
        "kib_Z": kib(bits_z),
        "kib_U_plus_Z": kib(bits_u + bits_z),
        "kib_dados": kib(bits_d),
        "ratio_U_only_diagnostic": bits_u / bits_d,
        "ratio_U_plus_Z": (bits_u + bits_z) / bits_d,
        "eff_slots_pat_per_KiB": n / kib(bits_d),
        "eff_uz_if_hit099": None,  # filled later
    }


def run_cell(
    bank: torch.Tensor,
    meta: dict[str, Any],
    r: int,
    seed: int,
) -> dict[str, Any]:
    torch.manual_seed(seed)
    d_eff = bank.size(1)
    idx_fit = meta["idx_fit"]
    idx_eval = meta["idx_eval_id"]
    idx_rec = meta["idx_eval_novel_recombo"]
    idx_atoms = meta["idx_eval_novel_atoms"]

    X_fit = bank[idx_fit]
    X_eval = bank[idx_eval]
    X_rec = bank[idx_rec]
    X_atoms = bank[idx_atoms]

    U, S = svd_U(X_fit, max(R_LIST))
    spec = spectrum_report(S, d_eff)
    U_r = U[:, :r]

    # oracle = same U_r (fit SVD is the "oracle" for real data — no true U)
    noisy = corrupt_mode_a(X_eval, d_eff)
    cos_in = float((X_eval * noisy).sum(dim=-1).median().item())

    abl = {}
    for it in ITERS:
        xh = cleanup_iter(noisy, U_r, it)
        h = hit_nn(xh, X_eval)
        cos_out = float((X_eval * xh).sum(dim=-1).median().item())
        abl[str(it)] = {
            "hit_at_1": h,
            "median_cos_out": cos_out,
            "delta_cos": cos_out - cos_in,
        }
    ref = abl["8"]
    resid = residual_energy(X_eval, U_r)

    # novel recombo / atoms (Δcos + optional hit within that bank)
    def ood_block(X: torch.Tensor, kind: str) -> dict[str, Any]:
        if X.size(0) == 0:
            return {"kind": kind, "empty": True}
        nsy = corrupt_mode_a(X, d_eff)
        ci = float((X * nsy).sum(dim=-1).median().item())
        xh = cleanup_iter(nsy, U_r, 8)
        co = float((X * xh).sum(dim=-1).median().item())
        return {
            "kind": kind,
            "N": int(X.size(0)),
            "median_cos_in": ci,
            "median_cos_out": co,
            "delta_cos": co - ci,
            "hit_at_1_within_bank": hit_nn(xh, X),
            "residual_energy": residual_energy(X, U_r),
        }

    # iso_heldout: fit U on iid A, eval on iid B (anti Marchenko–Pastur)
    n_iso_fit = int(meta["N_iso_fit"])
    n_iso_eval = int(meta["N_iso_eval"])
    torch.manual_seed(seed + 99991)
    iso_a = F.normalize(torch.randn(n_iso_fit, d_eff), dim=-1)
    iso_b = F.normalize(torch.randn(n_iso_eval, d_eff), dim=-1)
    U_iso, _ = svd_U(iso_a, r)
    iso_noisy = corrupt_mode_a(iso_b, d_eff)
    iso_xh = cleanup_iter(iso_noisy, U_iso, 8)
    iso_cos_in = float((iso_b * iso_noisy).sum(dim=-1).median().item())
    iso_cos_out = float((iso_b * iso_xh).sum(dim=-1).median().item())
    iso_hit = hit_nn(iso_xh, iso_b)
    expected_clean = math.sqrt(r / float(d_eff))

    n_mem = len(idx_fit)  # amortize U+Z over N_fit stored identities
    acc = bits_uz(r, d_eff, n_mem)
    hit = ref["hit_at_1"]
    kib_uz = acc["kib_U_plus_Z"]
    acc["eff_uz_if_hit099"] = (n_mem / kib_uz) if hit >= 0.99 else 0.0
    acc["N_fit"] = len(idx_fit)
    acc["N_eval"] = len(idx_eval)

    return {
        "seed": seed,
        "r": r,
        "D_eff": d_eff,
        "realification": meta["realification"],
        "median_cos_input": cos_in,
        "ablation": abl,
        "model_hit_iter8": hit,
        "model_dcos_iter8": ref["delta_cos"],
        "oracle_U_hit": hit,  # fit-SVD is the attainable linear oracle on this dump
        "oracle_note": "oracle_U := SVD on fit (no synthetic ground-truth U)",
        "delta_vs_pca_hit": 0.0,
        "delta_vs_pca_cos": 0.0,
        "residual_energy_eval": resid,
        "spectrum": spec,
        "accounting_U_plus_Z": acc,
        "ood": {
            "noisy_views_eval_id": {
                "kind": "noisy_views_same_phrases",
                "hit_at_1": hit,
                "delta_cos": ref["delta_cos"],
                "N": len(idx_eval),
            },
            "novel_recombo_same_atoms": ood_block(X_rec, "novel_recombo_same_atoms"),
            "novel_atoms": ood_block(X_atoms, "novel_atoms"),
        },
        "iso_heldout": {
            "U_fit_on": "iid_batch_A",
            "eval_on": "iid_batch_B_disjoint",
            "N_iso_fit": n_iso_fit,
            "N_iso_eval": n_iso_eval,
            "hit_at_1": iso_hit,
            "median_cos_in": iso_cos_in,
            "median_cos_out": iso_cos_out,
            "expected_cos_clean_approx_sqrt_r_over_D": expected_clean,
            "structure_not_used_ok": iso_cos_out < 0.55 and iso_hit < 0.5,
        },
    }


def median(xs: list[float]) -> float:
    ys = sorted(xs)
    return ys[len(ys) // 2]


def agg_r(rows: list[dict[str, Any]]) -> dict[str, Any]:
    r0 = rows[0]
    hit = median([x["model_hit_iter8"] for x in rows])
    acc = dict(r0["accounting_U_plus_Z"])
    acc["eff_uz_if_hit099"] = (
        acc["N"] / acc["kib_U_plus_Z"] if hit >= 0.99 else 0.0
    )
    return {
        "r": r0["r"],
        "D_eff": r0["D_eff"],
        "N_fit": acc["N_fit"],
        "N_eval": acc["N_eval"],
        "model_hit_iter8_median": hit,
        "oracle_U_hit_median": hit,
        "model_dcos_median": median([x["model_dcos_iter8"] for x in rows]),
        "residual_energy_median": median([x["residual_energy_eval"] for x in rows]),
        "ablation_hit": {
            str(it): median([x["ablation"][str(it)]["hit_at_1"] for x in rows])
            for it in ITERS
        },
        "spectrum": r0["spectrum"],  # deterministic given fit set
        "accounting_U_plus_Z": acc,
        "iso_heldout": {
            "hit_median": median([x["iso_heldout"]["hit_at_1"] for x in rows]),
            "cos_out_median": median(
                [x["iso_heldout"]["median_cos_out"] for x in rows]
            ),
            "structure_not_used_ok": all(
                x["iso_heldout"]["structure_not_used_ok"] for x in rows
            ),
            "expected_cos_clean": r0["iso_heldout"][
                "expected_cos_clean_approx_sqrt_r_over_D"
            ],
        },
        "ood_recombo_hit_median": median(
            [
                x["ood"]["novel_recombo_same_atoms"].get("hit_at_1_within_bank", 0.0)
                for x in rows
            ]
        ),
        "ood_atoms_hit_median": median(
            [x["ood"]["novel_atoms"].get("hit_at_1_within_bank", 0.0) for x in rows]
        ),
        "ood_atoms_dcos_median": median(
            [x["ood"]["novel_atoms"].get("delta_cos", 0.0) for x in rows]
        ),
        "eff_slots": acc["eff_slots_pat_per_KiB"],
        "eff_uz": acc["eff_uz_if_hit099"],
        "ratio_U_plus_Z": acc["ratio_U_plus_Z"],
    }


def cell_go(a: dict[str, Any]) -> dict[str, Any]:
    hit_ok = a["model_hit_iter8_median"] >= 0.99
    bits_ok = a["ratio_U_plus_Z"] < 1.0
    eff_ok = a["eff_uz"] >= 0.8  # régua no D_eff=320 é 0.8 pat/KiB (não 1.6)
    # also compare to classic 1.6 only as diagnostic
    iso_ok = a["iso_heldout"]["structure_not_used_ok"]
    dcos_ok = a["model_dcos_median"] > 0.0
    go = hit_ok and bits_ok and eff_ok and iso_ok and dcos_ok
    return {
        "go": go,
        "checks": {
            "hit_ge_099": hit_ok,
            "ratio_uz_lt_1": bits_ok,
            "eff_uz_ge_eff_slots_0_8": eff_ok,
            "eff_uz_ge_1_6_diagnostic": a["eff_uz"] >= 1.6,
            "iso_heldout_collapsed": iso_ok,
            "dcos_positive": dcos_ok,
        },
        "regua_note": "D_eff=320 → slots=0.8 pat/KiB (1280 B/pat); L2b 1.6 era D=160 real",
    }


def run(meta_path: Path) -> dict[str, Any]:
    bank, meta = load_bank(meta_path)
    cells = []
    for r in (4, 8, 16):  # GO grade; 32/64 only in spectrum
        rows = [
            run_cell(bank, meta, r, SEED_BASE + 17 * s + r)
            for s in range(N_SEEDS)
        ]
        a = agg_r(rows)
        # attach full spectrum once from r=16 cell (same fit SVD max)
        if r == 16:
            # recompute spectrum with full S for report root
            pass
        v = cell_go(a)
        cells.append({**a, "verdict": v})

    # spectrum from one fit
    X_fit = bank[meta["idx_fit"]]
    _U, S = svd_U(X_fit, max(R_LIST))
    spectrum = spectrum_report(S, bank.size(1))

    key = next(c for c in cells if c["r"] == 8)
    # GO global: key cell + evidence structure is not just template
    # If spectrum near_isotropic and hit fails → honest NOGO (border has no geometry)
    decisao = "GO" if key["verdict"]["go"] else "NOGO"
    if spectrum["spectral_flatness_hint"] == "near_isotropic" and not key["verdict"]["go"]:
        just = (
            "NOGO legítimo: espectro quase plano + hit<0.99 — borda PLH PRNG "
            "sem geometria semântica; U+Z não comprime identidades"
        )
    elif key["verdict"]["go"]:
        just = (
            f"GO D_eff=320 r=8: hit={key['model_hit_iter8_median']:.4f} "
            f"ratio_UZ={key['ratio_U_plus_Z']:.4f} eff_uz={key['eff_uz']:.2f} "
            f"(régua slots={key['eff_slots']:.2f})"
        )
    else:
        just = (
            f"NOGO r=8: hit={key['model_hit_iter8_median']:.4f} "
            f"checks={key['verdict']['checks']} spectrum={spectrum['spectral_flatness_hint']}"
        )

    # residual vs L2e recommendation
    resid = key["residual_energy_median"]
    hint = spectrum["spectral_flatness_hint"]
    hit_k = key["model_hit_iter8_median"]
    # template_low_rank + hit baixo = boilerplate de âncoras/verbos, não lei útil
    open_l2e = bool(
        hit_k >= 0.90
        and resid > 0.15
        and hint == "mixed"
    )
    if hint == "template_low_rank" and hit_k < 0.5:
        l2e_reason = (
            "template_low_rank (PR baixo, var@r4 alta) com hit<<0.99: boilerplate "
            "de âncoras/papéis, não geometria semântica — L2e NÃO cria significado; "
            "próximo salto = EmbedPort / codebook com métrica, não DenseAM não-linear"
        )
    elif hint == "near_isotropic":
        l2e_reason = (
            "espectro quase plano / hash PRNG — U+Z e L2e não inventam geometria; "
            "priorizar EmbedPort"
        )
    elif open_l2e:
        l2e_reason = "hit alto + residual + espectro mixed → L2e pode testar não-linear"
    else:
        l2e_reason = "L2e adiável (hit/residual/espectro não justificam)"
    l2e = {
        "recommend_open_l2e": open_l2e,
        "reason": l2e_reason,
        "residual_energy_r8": resid,
        "spectrum_hint": hint,
    }

    return propose(
        {
            "op": "dense_am_l2d_real",
            "ok": True,
            "decisao": decisao,
            "justificativa": just,
            "metrics": {
                "prereg": "docs/W_LAB_DENSE_AM_L2D_REAL_PREREG_2026-12-24.md",
                "seed_base": SEED_BASE,
                "n_seeds": N_SEEDS,
                "noise_mode": "A_subst_p025_N0_1overDeff",
                "realification": meta["realification"],
                "D_eff": bank.size(1),
                "bytes_per_pattern": meta["bytes_per_pattern"],
                "eff_slots_pat_per_KiB": meta["eff_slots_pat_per_KiB"],
                "N_fit": meta["N_fit"],
                "N_eval_id": meta["N_eval_id"],
                "N_eval_novel_recombo": meta["N_eval_novel_recombo"],
                "N_eval_novel_atoms": meta["N_eval_novel_atoms"],
                "spectrum": spectrum,
                "l2e_gate": l2e,
                "bank_meta": str(meta_path),
                "split_definitions": {
                    "fit": "SVD/U on encode_sentence phrases (ent[0,200))",
                    "eval_id": "noisy_views of held-out phrases (same atom pool, unseen combos)",
                    "eval_novel_recombo": "unseen combos same atoms",
                    "eval_novel_atoms": "entities[200,400) never in fit",
                    "iso_heldout": "U fit on iid A; eval iid B (no refit)",
                },
            },
            "cells": cells,
            "note": "LAB_L2D_REAL — E1 PLH dump; U+Z; D_eff=320 concat re|im",
        },
        stack="pytorch-sidecar",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--meta",
        default="data/l2d_real_e1_bank_meta_2026-12-24.json",
    )
    ap.add_argument("--out", default="data/lab_dense_am_l2d_real_2026-12-24.json")
    args = ap.parse_args()
    out = run(Path(args.meta))
    Path(args.out).write_text(
        json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    table = []
    for c in out["cells"]:
        table.append(
            {
                "r": c["r"],
                "D_eff": c["D_eff"],
                "N_fit": c["N_fit"],
                "N_eval": c["N_eval"],
                "ratio_UZ": round(c["ratio_U_plus_Z"], 4),
                "eff_uz": round(c["eff_uz"], 3),
                "eff_slots": round(c["eff_slots"], 3),
                "oracle_hit": round(c["oracle_U_hit_median"], 4),
                "model_hit": round(c["model_hit_iter8_median"], 4),
                "resid": round(c["residual_energy_median"], 4),
                "iso_hit": round(c["iso_heldout"]["hit_median"], 4),
                "iso_cos": round(c["iso_heldout"]["cos_out_median"], 4),
                "ood_atoms_hit": round(c["ood_atoms_hit_median"], 4),
                "go": c["verdict"]["go"],
            }
        )
    print(
        json.dumps(
            {
                "decisao": out["decisao"],
                "justificativa": out["justificativa"],
                "spectrum_hint": out["metrics"]["spectrum"]["spectral_flatness_hint"],
                "explained_var": out["metrics"]["spectrum"]["explained_var_by_r"],
                "participation_ratio": out["metrics"]["spectrum"]["participation_ratio"],
                "l2e_gate": out["metrics"]["l2e_gate"],
                "table": table,
            },
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0 if out["decisao"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
