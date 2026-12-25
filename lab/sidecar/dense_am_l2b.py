#!/usr/bin/env python3
"""L2b — DenseAM explicit_slots com ruído σ/√D e varredura até o penhasco.

Pré-reg: docs/W_LAB_DENSE_AM_L2B_PREREG_2026-12-24.md
Não sobrescreve data/lab_dense_am_2026-12-24.json.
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
MARGIN = 0.05
D_LIST = (64, 160)
K_LIST = (32, 1024, 16384)
SIGMAS = (0.35, 1.0, 1.5, 2.0)
N_SEEDS = 5


def _apply_noise(
    clean: torch.Tensor,
    *,
    model: str,
    sigma: float | None,
    dim: int,
) -> torch.Tensor:
    """Retorna consultas ruidosas (já normalizadas) a partir de limpos unitários."""
    if model == "sigma_over_sqrt_d":
        assert sigma is not None
        # ε ~ N(0, (σ/√D)²) por coordenada → E[‖ε‖²]=σ²
        scale = float(sigma) / math.sqrt(float(dim))
        return F.normalize(clean + scale * torch.randn_like(clean), dim=-1)
    if model == "angular_pm_pi4":
        # misturar com ortogonal: θ ~ U(-π/4, π/4)
        orth = torch.randn_like(clean)
        # Gram-Schmidt leve contra clean
        orth = orth - (orth * clean).sum(dim=-1, keepdim=True) * clean
        orth = F.normalize(orth, dim=-1)
        theta = (torch.rand(clean.shape[0], 1, device=clean.device) * 2.0 - 1.0) * (math.pi / 4.0)
        return F.normalize(torch.cos(theta) * clean + torch.sin(theta) * orth, dim=-1)
    if model == "corruption_25pct":
        mask = torch.rand_like(clean) < 0.25
        corrupted = clean.clone()
        corrupted[mask] = torch.randn_like(corrupted[mask])
        return F.normalize(corrupted, dim=-1)
    raise ValueError(model)


def _eval_one(
    *,
    seed: int,
    dim: int,
    k: int,
    model: str,
    sigma: float | None,
) -> dict[str, Any]:
    torch.manual_seed(seed)
    bank = F.normalize(torch.randn(k, dim), dim=-1)
    clean = bank
    noisy = _apply_noise(clean, model=model, sigma=sigma, dim=dim)

    # Consulta: scores = noisy @ bank.T  (K×K). Para K grande, chunk.
    t0 = time.perf_counter()
    if k <= 4096:
        scores = noisy @ bank.T
        # Evitar self-leak via identidade: queries são versões ruidosas, OK.
        top2 = torch.topk(scores, k=2, dim=-1)
        top1_idx = top2.indices[:, 0]
        top1 = top2.values[:, 0]
        top2v = top2.values[:, 1]
        query_ms = (time.perf_counter() - t0) * 1000.0 / float(k)
    else:
        # Chunked to limit peak RAM (~chunk × K floats)
        chunk = 512
        top1_idx = torch.empty(k, dtype=torch.long)
        top1 = torch.empty(k)
        top2v = torch.empty(k)
        n_q = 0
        for start in range(0, k, chunk):
            end = min(k, start + chunk)
            sc = noisy[start:end] @ bank.T
            t2 = torch.topk(sc, k=2, dim=-1)
            top1_idx[start:end] = t2.indices[:, 0]
            top1[start:end] = t2.values[:, 0]
            top2v[start:end] = t2.values[:, 1]
            n_q += end - start
        query_ms = (time.perf_counter() - t0) * 1000.0 / float(n_q)

    true = torch.arange(k)
    margin = top1 - top2v
    abstain = margin < MARGIN
    n_abstain = int(abstain.sum().item())
    acted = ~abstain
    n_acted = int(acted.sum().item())
    wrong = (top1_idx != true) & acted
    false_act = int(wrong.sum().item())
    # hit@1 entre todos (inclui abstidos como erro de recall clássico)
    hit = float((top1_idx == true).float().mean().item())
    coverage = 1.0 - n_abstain / float(k)

    cos_input = (clean * noisy).sum(dim=-1)
    retrieved = bank[top1_idx]
    cos_retr = (clean * retrieved).sum(dim=-1)

    bytes_bank = k * dim * 4
    return {
        "seed": seed,
        "hit_at_1": hit,
        "coverage": coverage,
        "n_abstain": n_abstain,
        "n_acted": n_acted,
        "false_act": false_act,
        "median_cos_input": float(cos_input.median().item()),
        "median_cos_retrieved": float(cos_retr.median().item()),
        "wall_ms_query_p50_est": query_ms,
        "bytes_bank": bytes_bank,
        "crosses_l2_1_25mb": bytes_bank > 1_250_000,
    }


def _agg(rows: list[dict[str, Any]]) -> dict[str, Any]:
    hits = sorted(r["hit_at_1"] for r in rows)
    covs = sorted(r["coverage"] for r in rows)
    fas = [r["false_act"] for r in rows]
    mci = sorted(r["median_cos_input"] for r in rows)
    mcr = sorted(r["median_cos_retrieved"] for r in rows)
    qms = sorted(r["wall_ms_query_p50_est"] for r in rows)
    mid = len(rows) // 2
    return {
        "n_seeds": len(rows),
        "hit_at_1_median": hits[mid],
        "hit_at_1_worst": hits[0],
        "coverage_median": covs[mid],
        "false_act_sum": int(sum(fas)),
        "false_act_max": int(max(fas)),
        "median_cos_input_median": mci[mid],
        "median_cos_retrieved_median": mcr[mid],
        "wall_ms_query_p50_est_median": qms[mid],
        "bytes_bank": rows[0]["bytes_bank"],
        "crosses_l2_1_25mb": rows[0]["crosses_l2_1_25mb"],
        "plumbing_go": (
            hits[mid] >= 0.90
            and covs[mid] >= 0.50
            and sum(fas) == 0
        ),
    }


def run(n_seeds: int = N_SEEDS) -> dict[str, Any]:
    cells: list[dict[str, Any]] = []
    configs: list[tuple[str, float | None]] = [
        ("sigma_over_sqrt_d", s) for s in SIGMAS
    ] + [
        ("angular_pm_pi4", None),
        ("corruption_25pct", None),
    ]

    for dim in D_LIST:
        for k in K_LIST:
            for model, sigma in configs:
                seed_rows = []
                for i in range(n_seeds):
                    seed = SEED_BASE + i
                    seed_rows.append(
                        _eval_one(seed=seed, dim=dim, k=k, model=model, sigma=sigma)
                    )
                agg = _agg(seed_rows)
                cells.append(
                    {
                        "D": dim,
                        "K": k,
                        "noise_model": model,
                        "sigma": sigma,
                        "memory_kind": "explicit_slots",
                        "pattern_dist": "isotropic_random",
                        "dtype": "f32",
                        "beta": "inf_argmax",
                        "abstain_margin": MARGIN,
                        "agg": agg,
                        "per_seed": seed_rows,
                    }
                )

    # GO agregado: encanamento σ=0.35 em D∈{64,160} K∈{32,1024}
    plumbing = [
        c
        for c in cells
        if c["noise_model"] == "sigma_over_sqrt_d"
        and c["sigma"] == 0.35
        and c["K"] in (32, 1024)
        and c["D"] in (64, 160)
    ]
    plumbing_ok = all(c["agg"]["plumbing_go"] for c in plumbing) and len(plumbing) == 4

    # Curva penhasco (resumo): hit mediano por σ em D=160 K=1024
    cliff = [
        {
            "sigma": c["sigma"],
            "hit_at_1_median": c["agg"]["hit_at_1_median"],
            "coverage_median": c["agg"]["coverage_median"],
            "false_act_sum": c["agg"]["false_act_sum"],
            "median_cos_input_median": c["agg"]["median_cos_input_median"],
        }
        for c in cells
        if c["D"] == 160
        and c["K"] == 1024
        and c["noise_model"] == "sigma_over_sqrt_d"
    ]
    cliff.sort(key=lambda x: x["sigma"] or 0.0)

    decisao = "GO" if plumbing_ok else "NOGO"
    return propose(
        {
            "op": "dense_am_l2b",
            "ok": True,
            "decisao": decisao,
            "justificativa": (
                "encanamento σ=0.35 D∈{64,160} K∈{32,1024} OK; curva penhasco reportada"
                if plumbing_ok
                else "falha encanamento σ=0.35 nos pontos obrigatórios"
            ),
            "metrics": {
                "seed_base": SEED_BASE,
                "n_seeds": n_seeds,
                "memory_kind": "explicit_slots",
                "pattern_dist": "isotropic_random",
                "beta": "inf_argmax",
                "abstain_margin": MARGIN,
                "l2_original_intact": "data/lab_dense_am_2026-12-24.json",
                "plumbing_cells_go": plumbing_ok,
                "cliff_D160_K1024_sigma_sweep": cliff,
                "n_cells": len(cells),
                "false_act_total": int(sum(c["agg"]["false_act_sum"] for c in cells)),
            },
            "cells": cells,
            "note": "LAB_DENSE_AM_L2B — L2c Hebbian fora; T0 intocado",
        },
        stack="pytorch-sidecar",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seeds", type=int, default=N_SEEDS)
    ap.add_argument("--out", type=str, default="data/lab_dense_am_l2b_2026-12-24.json")
    args = ap.parse_args()
    out = run(n_seeds=args.seeds)
    path = Path(args.out)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    # Resumo curto no stdout (não dump de 180 seeds)
    summary = {
        "decisao": out.get("decisao"),
        "justificativa": out.get("justificativa"),
        "plumbing_cells_go": out["metrics"]["plumbing_cells_go"],
        "cliff_D160_K1024_sigma_sweep": out["metrics"]["cliff_D160_K1024_sigma_sweep"],
        "n_cells": out["metrics"]["n_cells"],
        "false_act_total": out["metrics"]["false_act_total"],
        "artifact": args.out,
    }
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0 if out.get("decisao") == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
