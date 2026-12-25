#!/usr/bin/env python3
"""EmbedPort U+Z v2 — centered_unit + plain GO + lex control.

Pré-reg: docs/W_LAB_EMBEDPORT_UZ_V2_PREREG_2026-12-24.md
Artefato: data/lab_embedport_uz_v2_2026-12-24.json
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import sys
from pathlib import Path
from typing import Any

import torch
import torch.nn.functional as F

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent  # lab/
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(HERE))

from contracts.envelope import propose  # noqa: E402

from embedport_uz import (  # noqa: E402
    MODS,
    NOUNS,
    VERBS,
    find_bge_path,
    load_bge,
    embed_cls_raw,
    sha256_file,
    ece_brier,
    spectrum,
    svd_U,
    project,
    hit_nn,
)

SEED_BASE = 0xEBED02
D_EFF = 1024
R_LIST = (8, 16, 32, 64)
P_CORRUPT = 0.25
TAU_MARGIN = 0.05
BITS = 32
CALIB_N = 64
N_BINS = 10
LEX_CTL_SEED = 0x1E7C7101


def lex_plain(ids: list[int], nouns, verbs, mods) -> str:
    s, v, o, m = ids
    return f"{nouns[s % len(nouns)]} {verbs[v % len(verbs)]} {nouns[o % len(nouns)]} {mods[m % len(mods)]}"


def lex_canon(ids: list[int], nouns, verbs, mods) -> str:
    s, v, o, m = ids
    return (
        f"E1CANON1|S{nouns[s % len(nouns)]}|V{verbs[v % len(verbs)]}"
        f"|O{nouns[o % len(nouns)]}|M{mods[m % len(mods)]}"
    )


def shuffle_lex(seed: int) -> tuple[list[str], list[str], list[str]]:
    g = torch.Generator().manual_seed(seed)
    n = list(NOUNS)
    v = list(VERBS)
    m = list(MODS)
    # fisher-yates via randperm
    n = [n[i] for i in torch.randperm(len(n), generator=g).tolist()]
    v = [v[i] for i in torch.randperm(len(v), generator=g).tolist()]
    m = [m[i] for i in torch.randperm(len(m), generator=g).tolist()]
    return n, v, m


def corrupt_a(x: torch.Tensor) -> torch.Tensor:
    d = x.size(-1)
    mask = torch.rand_like(x) < P_CORRUPT
    out = x.clone()
    out[mask] = torch.randn_like(out[mask]) / math.sqrt(float(d))
    return F.normalize(out, dim=-1)


def center_unit(X: torch.Tensor, mu: torch.Tensor) -> torch.Tensor:
    return F.normalize(X - mu, dim=-1)


def bits_pack(r: int, n: int, d: int) -> dict[str, Any]:
    bu = r * d * BITS
    bz = n * r * BITS
    bmu = d * BITS  # μ_fit ∈ R^D
    bd = n * d * BITS
    kib = lambda b: b / 8192.0
    return {
        "N": n,
        "r": r,
        "D_eff": d,
        "bits_U": bu,
        "bits_Z": bz,
        "bits_mu": bmu,
        "bits_U_plus_Z": bu + bz,
        "bits_U_plus_mu_plus_Z": bu + bz + bmu,
        "bits_dados": bd,
        "ratio_uz": (bu + bz) / bd,
        "ratio_u_mu_z": (bu + bz + bmu) / bd,
        "eff_slots": n / kib(bd),
        "kib_U": kib(bu),
        "kib_Z": kib(bz),
        "kib_mu": kib(bmu),
        "kib_U_Z": kib(bu + bz),
        "kib_U_mu_Z": kib(bu + bz + bmu),
        "kib_dados": kib(bd),
    }


def eval_arm(
    X_raw: torch.Tensor,
    meta: dict[str, Any],
    arm: str,
    seed: int,
) -> dict[str, Any]:
    """X_raw: N×D CLS bruto (sem L2)."""
    idx_fit = meta["idx_fit"]
    idx_eval = meta["idx_eval_id"]
    idx_rec = meta["idx_eval_novel_recombo"]
    idx_atoms = meta["idx_eval_novel_atoms"]

    # μ exclusively on fit (raw space, before unit)
    mu = X_raw[idx_fit].mean(dim=0, keepdim=True)
    # centered_unit on all rows
    X = center_unit(X_raw, mu)

    X_fit = X[idx_fit]
    X_eval = X[idx_eval]
    X_rec = X[idx_rec]
    X_atoms = X[idx_atoms]

    _Uf, S = svd_U(X_fit, 64)
    spec = spectrum(S)

    cells = []
    for r in R_LIST:
        torch.manual_seed(seed + r * 17)
        U, _ = svd_U(X_fit, r)

        # noise A ON centered_unit (critical)
        noisy = corrupt_a(X_eval)
        cos_in = float((X_eval * noisy).sum(-1).median().item())
        cleaned = project(noisy, U)
        cos_out = float((X_eval * cleaned).sum(-1).median().item())
        dcos = cos_out - cos_in
        hit_u, hit_vec, margin = hit_nn(cleaned, X_eval)

        act = margin >= TAU_MARGIN
        coverage = float(act.float().mean().item())
        fa_eval = int(((hit_vec < 0.5) & act).sum().item())

        def split_metrics(Xo: torch.Tensor, kind: str) -> dict[str, Any]:
            nsy = corrupt_a(Xo)
            ci = float((Xo * nsy).sum(-1).median().item())
            cl = project(nsy, U)
            co = float((Xo * cl).sum(-1).median().item())
            h, hv, mg = hit_nn(cl, Xo)
            fa = int(((hv < 0.5) & (mg >= TAU_MARGIN)).sum().item())
            return {
                "kind": kind,
                "N": int(Xo.size(0)),
                "cos_in": ci,
                "cos_out": co,
                "delta_cos": co - ci,
                "hit_at_1": h,
                "false_act_local": fa,
            }

        ood_rec = split_metrics(X_rec, "recombo")
        ood_at = split_metrics(X_atoms, "novel_atoms")

        # iso: centered-style iid already unit; fit U on A, eval B
        n_a, n_b = int(meta["N_iso_fit"]), int(meta["N_iso_eval"])
        iso_a = F.normalize(torch.randn(n_a, D_EFF), dim=-1)
        iso_b = F.normalize(torch.randn(n_b, D_EFF), dim=-1)
        U_iso, _ = svd_U(iso_a, r)
        iso_nsy = corrupt_a(iso_b)
        iso_ci = float((iso_b * iso_nsy).sum(-1).median().item())
        iso_cl = project(iso_nsy, U_iso)
        iso_co = float((iso_b * iso_cl).sum(-1).median().item())
        iso_hit, iso_hv, iso_mg = hit_nn(iso_cl, iso_b)
        fa_iso = int(((iso_hv < 0.5) & (iso_mg >= TAU_MARGIN)).sum().item())

        false_act = fa_eval + ood_rec["false_act_local"] + ood_at["false_act_local"] + fa_iso

        # confidence p = top1 cosine after cleanup vs bank (document formula)
        scores = cleaned @ X_eval.T
        p_conf = scores.max(dim=-1).values.clamp(0, 1)  # cosine in [-1,1] → clamp for ECE
        # Also store raw top1 before clamp for audit
        p_raw_top1 = scores.max(dim=-1).values
        calib = list(range(min(CALIB_N, X_eval.size(0))))
        ece = ece_brier(p_conf[calib], hit_vec[calib], N_BINS)

        acc = bits_pack(r, len(idx_fit), D_EFF)
        kib_full = acc["kib_U_mu_Z"]
        n = acc["N"]
        eff99 = (n / kib_full) if hit_u >= 0.99 else 0.0
        eff50 = (n / kib_full) if hit_u >= 0.50 else 0.0

        cells.append(
            {
                "r": r,
                "arm": arm,
                "noise_applied_to": "centered_unit",
                "cos_in_eval": cos_in,
                "cos_out_eval": cos_out,
                "delta_cos": dcos,
                "hit_uncond": hit_u,
                "coverage": coverage,
                "false_act": false_act,
                "false_act_breakdown": {
                    "eval_id": fa_eval,
                    "recombo": ood_rec["false_act_local"],
                    "atoms": ood_at["false_act_local"],
                    "iso": fa_iso,
                },
                "iso_heldout": {
                    "hit": iso_hit,
                    "cos_in": iso_ci,
                    "cos_out": iso_co,
                    "delta_cos": iso_co - iso_ci,
                    "beats_iso": hit_u > iso_hit,
                },
                "ood_recombo": ood_rec,
                "ood_atoms": ood_at,
                "confidence_formula": (
                    "p = clamp(max_j cos(cleaned_i, bank_j), 0, 1) "
                    "after U-projection of noise-A(centered_unit); n_bins=10; calib=eval[0:64]"
                ),
                "p_top1_median_raw": float(p_raw_top1.median().item()),
                "p_top1_median_clamped": float(p_conf.median().item()),
                "ece_calib": ece,
                "accounting": {
                    **acc,
                    "eff_uz_mu_at_99": eff99,
                    "eff_uz_mu_at_50": eff50,
                },
                "spectrum_PR": spec["participation_ratio"],
                "spectrum_s_top8": spec["s_top8"],
            }
        )

    return {
        "arm": arm,
        "mu_fit_norm": float(mu.norm().item()),
        "spectrum": spec,
        "cells": cells,
    }


def run(meta_path: Path, model_path: Path) -> dict[str, Any]:
    meta = json.loads(meta_path.read_text(encoding="utf-8"))
    ids = meta["ids"]
    n_rand, v_rand, m_rand = shuffle_lex(LEX_CTL_SEED)

    texts = {
        "plain": [lex_plain(ids[i], NOUNS, VERBS, MODS) for i in range(len(ids))],
        "E1CANON1": [lex_canon(ids[i], NOUNS, VERBS, MODS) for i in range(len(ids))],
        "random_lex": [lex_plain(ids[i], n_rand, v_rand, m_rand) for i in range(len(ids))],
    }

    w_files = list(model_path.glob("*.safetensors"))[:4]
    w_hash = {p.name: sha256_file(p) for p in w_files}

    print("loading BGE-M3…", flush=True)
    tok, model = load_bge(model_path)

    arms_out = {}
    for arm, txs in texts.items():
        print(f"embedding {arm}…", flush=True)
        X_raw = embed_cls_raw(tok, model, txs)
        assert X_raw.size(1) == D_EFF
        arms_out[arm] = eval_arm(X_raw, meta, arm, SEED_BASE + hash(arm) % 10007)

    # GO: centered+plain, prefer r=32
    plain = arms_out["plain"]
    key = next(c for c in plain["cells"] if c["r"] == 32)
    # strong GO if any of r=16,32,64 beats iso with dcos>0 and coverage>=0.5
    candidates = [c for c in plain["cells"] if c["r"] in (16, 32, 64)]
    any_ok = any(
        c["iso_heldout"]["beats_iso"] and c["delta_cos"] > 0 and c["coverage"] >= 0.5
        for c in candidates
    )
    # random_lex must not replicate semantic (hit of plain key >> random at same r)
    rnd32 = next(c for c in arms_out["random_lex"]["cells"] if c["r"] == 32)
    lex_sep = key["hit_uncond"] > rnd32["hit_uncond"] + 0.05
    strong = (
        key["iso_heldout"]["beats_iso"]
        and key["delta_cos"] > 0
        and key["coverage"] >= 0.90
        and key["false_act"] == 0
        and key["ece_calib"]["ece"] <= 0.05
        and lex_sep
    )
    if strong:
        decisao = "GO"
    elif any_ok and lex_sep:
        decisao = "GO"
        # partial recovery GO per prereg (coverage>=0.5)
    else:
        decisao = "NOGO"

    checks = {
        "key_r32_beats_iso": key["iso_heldout"]["beats_iso"],
        "key_r32_dcos_pos": key["delta_cos"] > 0,
        "key_r32_cov_ge_050": key["coverage"] >= 0.5,
        "any_r1664_partial": any_ok,
        "lex_control_separated": lex_sep,
        "noise_on_centered_unit": True,
        "tau_005_intact": True,
        "no_zca": True,
        "no_verdict_wire": True,
    }

    return propose(
        {
            "op": "embedport_uz_v2",
            "ok": True,
            "decisao": decisao,
            "justificativa": (
                f"plain r32 hit={key['hit_uncond']:.4f} iso={key['iso_heldout']['hit']:.4f} "
                f"dcos={key['delta_cos']:.4f} cov={key['coverage']:.3f} fa={key['false_act']} "
                f"ece={key['ece_calib']['ece']:.4f} lex_sep={lex_sep} checks={checks}"
            ),
            "metrics": {
                "prereg": "docs/W_LAB_EMBEDPORT_UZ_V2_PREREG_2026-12-24.md",
                "donor": {
                    "model_id": "BAAI/bge-m3",
                    "dim": D_EFF,
                    "pooling": "cls",
                    "weights_path": str(model_path),
                    "weights_sha256": w_hash,
                },
                "noise_applied_to": "centered_unit",
                "tau_margin": TAU_MARGIN,
                "tau_note": "0.05 ≈ 1.6σ em D_eff=1024 (informativo)",
                "confidence_formula": (
                    "p = clamp(max_j cos(cleaned_i, bank_j), 0, 1); "
                    "cleaned = U U^T noise_A(centered_unit); calib=eval_id[0:64]; n_bins=10"
                ),
                "go_checks": checks,
                "key_cell": "centered+plain r=32",
            },
            "arms": arms_out,
            "note": "LAB_EMBEDPORT_UZ_V2 — centered_unit noise; bits_mu; plain GO; lex control",
        },
        stack="pytorch-sidecar",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--meta", default="data/l2d_real_e1_bank_meta_2026-12-24.json")
    ap.add_argument("--out", default="data/lab_embedport_uz_v2_2026-12-24.json")
    ap.add_argument("--model", default="")
    args = ap.parse_args()
    model = Path(args.model) if args.model else find_bge_path()
    out = run(Path(args.meta), model)
    Path(args.out).write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    table = []
    for arm_name, arm in out["arms"].items():
        for c in arm["cells"]:
            table.append(
                {
                    "arm": arm_name,
                    "r": c["r"],
                    "PR": round(c["spectrum_PR"], 2),
                    "cos_in": round(c["cos_in_eval"], 4),
                    "dcos": round(c["delta_cos"], 4),
                    "hit": round(c["hit_uncond"], 4),
                    "iso": round(c["iso_heldout"]["hit"], 4),
                    "recombo": round(c["ood_recombo"]["hit_at_1"], 4),
                    "atoms": round(c["ood_atoms"]["hit_at_1"], 4),
                    "cov": round(c["coverage"], 4),
                    "fa": c["false_act"],
                    "ece": round(c["ece_calib"]["ece"], 4),
                    "brier": round(c["ece_calib"]["brier"], 4),
                    "ratio_u_mu_z": round(c["accounting"]["ratio_u_mu_z"], 5),
                    "kib_U_mu_Z": round(c["accounting"]["kib_U_mu_Z"], 2),
                    "eff99": round(c["accounting"]["eff_uz_mu_at_99"], 3),
                    "noise": c["noise_applied_to"],
                }
            )
    print(
        json.dumps(
            {"decisao": out["decisao"], "justificativa": out["justificativa"], "table": table},
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0 if out["decisao"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
