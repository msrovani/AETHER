#!/usr/bin/env python3
"""L2b corr_fix — corrupção Bernoulli-p com N(0, 1/D); L2b JSON intocado.

Pré-reg: docs/W_LAB_DENSE_AM_L2B_CORR_FIX_PREREG_2026-12-24.md
"""
from __future__ import annotations

import argparse
import json
import math
import sys
import time
from pathlib import Path
from typing import Any

import torch
import torch.nn.functional as F

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import propose  # noqa: E402

SEED_BASE = 0xA71B
N_SEEDS = 5
P_LIST = (0.25, 0.50, 0.65, 0.75)
D_LIST = (64, 160)
K_LIST = (1024, 16384)
MARGIN_FIXED = 0.05
MARGIN_C = 0.4  # margem escalada = MARGIN_C / √D


def corrupt_calibrated(clean: torch.Tensor, p: float, dim: int) -> torch.Tensor:
    """Troca coords Bernoulli-p por N(0, 1/D); mask_mode=bernoulli_p."""
    mask = torch.rand_like(clean) < p
    corrupted = clean.clone()
    corrupted[mask] = torch.randn_like(corrupted[mask]) / math.sqrt(float(dim))
    return F.normalize(corrupted, dim=-1)


def eval_cell(seed: int, dim: int, k: int, p: float) -> dict[str, Any]:
    torch.manual_seed(seed)
    bank = F.normalize(torch.randn(k, dim), dim=-1)
    clean = bank
    noisy = corrupt_calibrated(clean, p, dim)
    cos_in = (clean * noisy).sum(dim=-1)

    t0 = time.perf_counter()
    if k <= 4096:
        scores = noisy @ bank.T
        top2 = torch.topk(scores, k=2, dim=-1)
        top1_idx, top1, top2v = top2.indices[:, 0], top2.values[:, 0], top2.values[:, 1]
        ms = (time.perf_counter() - t0) * 1000.0 / float(k)
    else:
        chunk = 512
        top1_idx = torch.empty(k, dtype=torch.long)
        top1 = torch.empty(k)
        top2v = torch.empty(k)
        for start in range(0, k, chunk):
            end = min(k, start + chunk)
            sc = noisy[start:end] @ bank.T
            t2 = torch.topk(sc, k=2, dim=-1)
            top1_idx[start:end] = t2.indices[:, 0]
            top1[start:end] = t2.values[:, 0]
            top2v[start:end] = t2.values[:, 1]
        ms = (time.perf_counter() - t0) * 1000.0 / float(k)

    true = torch.arange(k)
    hit = float((top1_idx == true).float().mean().item())
    retrieved = bank[top1_idx]
    cos_ret = (clean * retrieved).sum(dim=-1)
    margin = top1 - top2v

    # Gate A: margem fixa 0.05
    abstain_f = margin < MARGIN_FIXED
    fa_f = int(((top1_idx != true) & ~abstain_f).sum().item())
    cov_f = 1.0 - float(abstain_f.float().mean().item())

    # Gate B: margem c/√D + piso top1 ≈ √(2 ln K / D)
    margin_s = MARGIN_C / math.sqrt(float(dim))
    top1_floor = math.sqrt(2.0 * math.log(float(k)) / float(dim))
    abstain_s = (margin < margin_s) | (top1 < top1_floor)
    fa_s = int(((top1_idx != true) & ~abstain_s).sum().item())
    cov_s = 1.0 - float(abstain_s.float().mean().item())

    return {
        "seed": seed,
        "hit_at_1": hit,
        "median_cos_input": float(cos_in.median().item()),
        "median_cos_retrieved": float(cos_ret.median().item()),
        "wall_ms_query": ms,
        "gate_fixed_0_05": {
            "coverage": cov_f,
            "n_abstain": int(abstain_f.sum().item()),
            "false_act": fa_f,
        },
        "gate_scaled_sqrtD": {
            "margin": margin_s,
            "top1_floor": top1_floor,
            "coverage": cov_s,
            "n_abstain": int(abstain_s.sum().item()),
            "false_act": fa_s,
        },
    }


def agg(rows: list[dict[str, Any]]) -> dict[str, Any]:
    mid = len(rows) // 2
    hits = sorted(r["hit_at_1"] for r in rows)
    ci = sorted(r["median_cos_input"] for r in rows)
    cr = sorted(r["median_cos_retrieved"] for r in rows)
    return {
        "n_seeds": len(rows),
        "hit_at_1_median": hits[mid],
        "hit_at_1_worst": hits[0],
        "median_cos_input_median": ci[mid],
        "median_cos_retrieved_median": cr[mid],
        "false_act_fixed_sum": int(sum(r["gate_fixed_0_05"]["false_act"] for r in rows)),
        "false_act_scaled_sum": int(sum(r["gate_scaled_sqrtD"]["false_act"] for r in rows)),
        "coverage_fixed_median": sorted(r["gate_fixed_0_05"]["coverage"] for r in rows)[mid],
        "coverage_scaled_median": sorted(r["gate_scaled_sqrtD"]["coverage"] for r in rows)[mid],
        "expected_cos_approx": None,  # filled by caller with 1-p
    }


def run(n_seeds: int = N_SEEDS) -> dict[str, Any]:
    cells = []
    for dim in D_LIST:
        for k in K_LIST:
            for p in P_LIST:
                rows = [
                    eval_cell(SEED_BASE + i, dim, k, p) for i in range(n_seeds)
                ]
                a = agg(rows)
                a["expected_cos_approx"] = 1.0 - p
                cells.append(
                    {
                        "D": dim,
                        "K": k,
                        "p": p,
                        "mask_mode": "bernoulli_p",
                        "noise": "N(0,1)/sqrt(D)_on_masked",
                        "memory_kind": "explicit_slots",
                        "pattern_dist": "isotropic_random",
                        "agg": a,
                        "per_seed": rows,
                    }
                )

    # GO: p=0.25 hit_med>=0.99 em todas as 4 células D×K; D160 >= D64 em p=0.75 K=1024
    p25 = [c for c in cells if c["p"] == 0.25]
    p25_ok = all(c["agg"]["hit_at_1_median"] >= 0.99 for c in p25)
    d64_p75 = next(
        c["agg"]["hit_at_1_median"]
        for c in cells
        if c["D"] == 64 and c["K"] == 1024 and c["p"] == 0.75
    )
    d160_p75 = next(
        c["agg"]["hit_at_1_median"]
        for c in cells
        if c["D"] == 160 and c["K"] == 1024 and c["p"] == 0.75
    )
    inversion_fixed = d160_p75 >= d64_p75  # vantagem D maior na cauda

    decisao = "GO" if p25_ok and inversion_fixed else "NOGO"
    return propose(
        {
            "op": "dense_am_l2b_corr_fix",
            "ok": True,
            "decisao": decisao,
            "justificativa": (
                "p=0.25 hit≈1 com N(0,1/D); D160≥D64 na cauda p=0.75"
                if decisao == "GO"
                else "falha calibração corr ou inversão D persiste"
            ),
            "metrics": {
                "seed_base": SEED_BASE,
                "n_seeds": n_seeds,
                "l2b_original_intact": "data/lab_dense_am_l2b_2026-12-24.json",
                "bug_was": "randn without 1/sqrt(D) at dense_am_l2b.py:57",
                "p25_all_hit_ge_0_99": p25_ok,
                "d160_ge_d64_at_p75_K1024": inversion_fixed,
                "d64_p75_K1024_hit": d64_p75,
                "d160_p75_K1024_hit": d160_p75,
                "n_cells": len(cells),
            },
            "cells": cells,
            "note": "LAB_L2B_CORR_FIX — penhasco calibrado; L2b JSON intocado",
        },
        stack="pytorch-sidecar",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seeds", type=int, default=N_SEEDS)
    ap.add_argument("--out", default="data/lab_dense_am_l2b_corr_fix_2026-12-24.json")
    args = ap.parse_args()
    out = run(n_seeds=args.seeds)
    Path(args.out).write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    # resumo
    lines = []
    for c in out["cells"]:
        a = c["agg"]
        lines.append(
            {
                "D": c["D"],
                "K": c["K"],
                "p": c["p"],
                "E_cos": a["expected_cos_approx"],
                "cos_in": a["median_cos_input_median"],
                "hit_med": a["hit_at_1_median"],
                "hit_worst": a["hit_at_1_worst"],
                "fa_fixed": a["false_act_fixed_sum"],
                "fa_scaled": a["false_act_scaled_sum"],
                "cov_fixed": a["coverage_fixed_median"],
                "cov_scaled": a["coverage_scaled_median"],
            }
        )
    print(
        json.dumps(
            {
                "decisao": out["decisao"],
                "justificativa": out["justificativa"],
                "p25_ok": out["metrics"]["p25_all_hit_ge_0_99"],
                "d160_ge_d64_p75": out["metrics"]["d160_ge_d64_at_p75_K1024"],
                "cells": lines,
            },
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0 if out["decisao"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
