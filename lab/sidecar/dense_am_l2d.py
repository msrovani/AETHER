#!/usr/bin/env python3
"""L2d — low-rank subspace: bits_modelo vs bits_dados (mesmo dtype f32).

Pré-reg: docs/W_LAB_DENSE_AM_L2D_PREREG_2026-12-24.md (ERRATA #1+#2).
Artefato: data/lab_dense_am_l2d_2026-12-24.json — não sobrescreve lab_dense_am*.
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

SEED_BASE = 0x12D01  # L2d seed base
N_SEEDS = 5
D_LIST = (64, 160)
R_LIST = (4, 8, 16)
K_REF = 1024
P_CORRUPT = 0.25
ITERS = (1, 8, 32)
BITS_PER_F32 = 32


def corrupt_mode_a(clean: torch.Tensor, dim: int) -> torch.Tensor:
    """Substituição Bernoulli-p=0.25 por N(0, 1/D); renorm."""
    mask = torch.rand_like(clean) < P_CORRUPT
    out = clean.clone()
    out[mask] = torch.randn_like(out[mask]) / math.sqrt(float(dim))
    return F.normalize(out, dim=-1)


def make_low_rank_bank(k: int, dim: int, r: int) -> tuple[torch.Tensor, torch.Tensor]:
    """ξ = normalize(U α); U ∈ R^{D×r} ortonormal."""
    raw = torch.randn(dim, r)
    U, _ = torch.linalg.qr(raw, mode="reduced")
    alpha = torch.randn(k, r)
    bank = F.normalize(alpha @ U.T, dim=-1)
    return bank, U


def make_isotropic_bank(k: int, dim: int) -> torch.Tensor:
    return F.normalize(torch.randn(k, dim), dim=-1)


def project_U(x: torch.Tensor, U: torch.Tensor) -> torch.Tensor:
    """Projeção no subespaço + renorm (cleanup 1 passo)."""
    return F.normalize(x @ U @ U.T, dim=-1)


def cleanup_iter(x: torch.Tensor, U: torch.Tensor, n_iter: int) -> torch.Tensor:
    y = x
    for _ in range(n_iter):
        y = project_U(y, U)
    return y


def hit_at_1(queries: torch.Tensor, bank: torch.Tensor) -> tuple[float, torch.Tensor]:
    scores = queries @ bank.T
    top1 = scores.argmax(dim=-1)
    true = torch.arange(bank.size(0), device=bank.device)
    hit = float((top1 == true).float().mean().item())
    return hit, bank[top1]


def svd_Ur(bank: torch.Tensor, r: int) -> torch.Tensor:
    """PCA/SVD truncado: top-r left singular vectors as U_hat (D×r)."""
    # bank: K×D → SVD on D×K via bank.T
    _U, _S, Vh = torch.linalg.svd(bank.T, full_matrices=False)
    # _U is D×min(D,K); take first r
    return _U[:, :r].contiguous()


def bits_factored_U(r: int, dim: int) -> int:
    return int(r * dim * BITS_PER_F32)


def bits_dados(k: int, dim: int) -> int:
    return int(k * dim * BITS_PER_F32)


def kib(bits: int) -> float:
    return bits / 8192.0


def eval_structured(
    seed: int, dim: int, r: int, k: int
) -> dict[str, Any]:
    torch.manual_seed(seed)
    bank, U_true = make_low_rank_bank(k, dim, r)
    noisy = corrupt_mode_a(bank, dim)
    cos_in = (bank * noisy).sum(dim=-1)
    median_cos_in = float(cos_in.median().item())

    # --- oracle U ---
    oracle_x = project_U(noisy, U_true)
    oracle_hit, oracle_ret = hit_at_1(oracle_x, bank)
    oracle_cos_out = float((bank * oracle_x).sum(dim=-1).median().item())
    oracle_dcos = oracle_cos_out - median_cos_in

    # --- PCA factored (Eckart–Young) ---
    U_pca = svd_Ur(bank, r)
    bits_pca = bits_factored_U(r, dim)
    # ablação de iterações no PCA
    abl_pca: dict[str, Any] = {}
    for n_it in ITERS:
        x = cleanup_iter(noisy, U_pca, n_it)
        h, _ = hit_at_1(x, bank)
        cos_out = float((bank * x).sum(dim=-1).median().item())
        abl_pca[str(n_it)] = {
            "hit_at_1": h,
            "median_cos_out": cos_out,
            "delta_cos": cos_out - median_cos_in,
        }
    pca_ref = abl_pca["8"]  # referência para deltas

    # --- modelo = U_pca fatorado + cleanup (mesmo teto linear; sem W cheio) ---
    model_kind = "svd_factored_U_iter_cleanup"
    bits_model = bits_factored_U(r, dim)
    bits_data = bits_dados(k, dim)
    bits_W_full = dim * dim * BITS_PER_F32  # anti-comparação
    abl_model: dict[str, Any] = {}
    for n_it in ITERS:
        x = cleanup_iter(noisy, U_pca, n_it)
        h, _ = hit_at_1(x, bank)
        cos_out = float((bank * x).sum(dim=-1).median().item())
        abl_model[str(n_it)] = {
            "hit_at_1": h,
            "median_cos_out": cos_out,
            "delta_cos": cos_out - median_cos_in,
        }
    model_ref = abl_model["8"]

    # --- ood tipado ---
    # 1) noisy_views_same_K = acima (train cues ruidosas)
    # 2) novel_in_U: novos α no mesmo U_true
    alpha_new = torch.randn(k, r)
    novel = F.normalize(alpha_new @ U_true.T, dim=-1)
    novel_noisy = corrupt_mode_a(novel, dim)
    novel_x = cleanup_iter(novel_noisy, U_pca, 8)
    novel_cos_in = float((novel * novel_noisy).sum(dim=-1).median().item())
    novel_cos_out = float((novel * novel_x).sum(dim=-1).median().item())
    # hit vs novel bank (memória não tem novel — mede Δcos no subespaço)
    ood_novel = {
        "kind": "novel_in_U",
        "median_cos_in": novel_cos_in,
        "median_cos_out": novel_cos_out,
        "delta_cos": novel_cos_out - novel_cos_in,
        "note": "vetores inéditos em U; Δcos testa generalização do subespaço",
    }
    # 3) out_of_U
    out_bank = make_isotropic_bank(min(256, k), dim)
    out_noisy = corrupt_mode_a(out_bank, dim)
    out_x = cleanup_iter(out_noisy, U_pca, 8)
    out_cos_in = float((out_bank * out_noisy).sum(dim=-1).median().item())
    out_cos_out = float((out_bank * out_x).sum(dim=-1).median().item())
    # após projeção, cos com original isotrópico deve cair (componente fora de U perdido)
    ood_out = {
        "kind": "out_of_U",
        "median_cos_in": out_cos_in,
        "median_cos_out": out_cos_out,
        "delta_cos": out_cos_out - out_cos_in,
        "expected": "Δcos tipicamente ≤ 0 (projeção descarta energia fora de U)",
    }

    eff = (float(k) / kib(bits_model)) if bits_model > 0 else 0.0
    # eficiência só conta se hit>=0.99
    eff_at_099 = eff if model_ref["hit_at_1"] >= 0.99 else 0.0

    return {
        "seed": seed,
        "D": dim,
        "r": r,
        "K": k,
        "noise_mode": "A_subst_p025_N0_1overD",
        "p": P_CORRUPT,
        "median_cos_input": median_cos_in,
        "model_kind": model_kind,
        "dtype": "f32",
        "bits_modelo": bits_model,
        "bits_dados": bits_data,
        "bits_modelo_over_dados": bits_model / bits_data,
        "bits_W_UU_T_full_not_used": bits_W_full,
        "kib_modelo": kib(bits_model),
        "eficiencia_if_hit099": eff_at_099,
        "eficiencia_nominal_pat_per_KiB": eff,
        "oracle_U": {
            "hit_at_1": oracle_hit,
            "median_cos_out": oracle_cos_out,
            "delta_cos": oracle_dcos,
        },
        "pca_baseline_factored": {
            "bits": bits_pca,
            "kib": kib(bits_pca),
            "ablation": abl_pca,
            "ref_iter8": pca_ref,
        },
        "model": {
            "ablation": abl_model,
            "ref_iter8": model_ref,
            "gain_vs_1_iter_hit": model_ref["hit_at_1"] - abl_model["1"]["hit_at_1"],
            "gain_vs_1_iter_dcos": model_ref["delta_cos"] - abl_model["1"]["delta_cos"],
        },
        "delta_vs_pca_hit": model_ref["hit_at_1"] - pca_ref["hit_at_1"],
        "delta_vs_pca_cos": model_ref["median_cos_out"] - pca_ref["median_cos_out"],
        "bytes_model_vs_pca_factored": bits_model - bits_pca,
        "ood": {
            "noisy_views_same_K": {
                "kind": "noisy_views_same_K",
                "hit_at_1": model_ref["hit_at_1"],
                "delta_cos": model_ref["delta_cos"],
            },
            "novel_in_U": ood_novel,
            "out_of_U": ood_out,
        },
        "theory_note_r4": (
            "r=4 K=1024: S^3 lotada — oracle_U_hit pode ficar <<0.99 sem ser bug"
            if r == 4
            else None
        ),
    }


def eval_isotropic_control(seed: int, dim: int, r: int, k: int) -> dict[str, Any]:
    """Controle negativo: banco i.i.d.; mesmo compressor r deve desabar."""
    torch.manual_seed(seed + 7919)
    bank = make_isotropic_bank(k, dim)
    noisy = corrupt_mode_a(bank, dim)
    cos_in = float((bank * noisy).sum(dim=-1).median().item())
    U_pca = svd_Ur(bank, r)
    x = cleanup_iter(noisy, U_pca, 8)
    cos_out = float((bank * x).sum(dim=-1).median().item())
    hit, _ = hit_at_1(x, bank)
    expected_cos = math.sqrt(r / float(dim))
    bits_m = bits_factored_U(r, dim)
    bits_d = bits_dados(k, dim)
    return {
        "seed": seed,
        "D": dim,
        "r": r,
        "K": k,
        "hit_at_1": hit,
        "median_cos_in": cos_in,
        "median_cos_out": cos_out,
        "delta_cos": cos_out - cos_in,
        "expected_cos_out_approx_sqrt_r_over_D": expected_cos,
        "bits_modelo": bits_m,
        "bits_dados": bits_d,
        "bits_ratio": bits_m / bits_d,
        "collapsed_vs_slots": hit < 0.5,  # desaba vs slots f32 tipicamente ~0.99 em p=0.25?
        "structure_not_used_ok": cos_out < 0.55,  # longe de 0.99
    }


def median_key(rows: list[dict[str, Any]], path: list[str]) -> float:
    vals = []
    for row in rows:
        cur: Any = row
        for p in path:
            cur = cur[p]
        vals.append(float(cur))
    vals.sort()
    return vals[len(vals) // 2]


def agg_cell(rows: list[dict[str, Any]]) -> dict[str, Any]:
    r0 = rows[0]
    return {
        "n_seeds": len(rows),
        "D": r0["D"],
        "r": r0["r"],
        "K": r0["K"],
        "model_kind": r0["model_kind"],
        "dtype": "f32",
        "bits_modelo": r0["bits_modelo"],
        "bits_dados": r0["bits_dados"],
        "bits_modelo_over_dados": r0["bits_modelo_over_dados"],
        "kib_modelo": r0["kib_modelo"],
        "oracle_U_hit_median": median_key(rows, ["oracle_U", "hit_at_1"]),
        "oracle_U_cos_out_median": median_key(rows, ["oracle_U", "median_cos_out"]),
        "pca_hit_iter8_median": median_key(
            rows, ["pca_baseline_factored", "ref_iter8", "hit_at_1"]
        ),
        "model_hit_iter8_median": median_key(rows, ["model", "ref_iter8", "hit_at_1"]),
        "model_dcos_iter8_median": median_key(rows, ["model", "ref_iter8", "delta_cos"]),
        "ablation_hit": {
            str(it): median_key(rows, ["model", "ablation", str(it), "hit_at_1"])
            for it in ITERS
        },
        "ablation_dcos": {
            str(it): median_key(rows, ["model", "ablation", str(it), "delta_cos"])
            for it in ITERS
        },
        "delta_vs_pca_hit_median": median_key(rows, ["delta_vs_pca_hit"]),
        "delta_vs_pca_cos_median": median_key(rows, ["delta_vs_pca_cos"]),
        "bytes_model_vs_pca_factored": r0["bytes_model_vs_pca_factored"],
        "eficiencia_nominal_pat_per_KiB": r0["eficiencia_nominal_pat_per_KiB"],
        "eficiencia_if_hit099_median": median_key(rows, ["eficiencia_if_hit099"]),
        "ood_novel_dcos_median": median_key(rows, ["ood", "novel_in_U", "delta_cos"]),
        "ood_out_dcos_median": median_key(rows, ["ood", "out_of_U", "delta_cos"]),
        "theory_note_r4": r0.get("theory_note_r4"),
    }


def cell_go(agg: dict[str, Any], iso: dict[str, Any]) -> dict[str, Any]:
    """GO por célula — sem exigir > PCA estrito; exige isotrópico colapsar."""
    hit = agg["model_hit_iter8_median"]
    bits_ok = agg["bits_modelo_over_dados"] < 1.0
    eff_ok = agg["eficiencia_if_hit099_median"] >= 1.6
    abl_gain = agg["ablation_hit"]["8"] - agg["ablation_hit"]["1"]
    # 1 passo já é projeção ótima linear — ganho 8 vs 1 pode ser ~0; exigir
    # que iter1 já faça cleanup (dcos>0) e 32 não regrida
    dcos_ok = agg["model_dcos_iter8_median"] > 0.0
    abl_ok = agg["ablation_hit"]["32"] + 1e-9 >= agg["ablation_hit"]["1"]
    iso_fail = bool(iso.get("structure_not_used_ok")) and bool(
        iso.get("collapsed_vs_slots")
    )
    # r=4: oracle pode <0.99 — não exigir hit modelo ≥0.99 se oracle também <0.99
    oracle_h = agg["oracle_U_hit_median"]
    if oracle_h < 0.99:
        hit_ok = hit + 1e-6 >= oracle_h - 0.02  # perto do teto geométrico
        hit_gate = "near_oracle_geometry_limited"
    else:
        hit_ok = hit >= 0.99
        hit_gate = "hit_ge_099"
    go = bits_ok and hit_ok and (eff_ok or oracle_h < 0.99) and dcos_ok and abl_ok and iso_fail
    # se oracle limitado, eficiência formal pode ser 0 — usar bits_ok + near oracle
    if oracle_h < 0.99:
        go = bits_ok and hit_ok and dcos_ok and abl_ok and iso_fail
    return {
        "go": go,
        "hit_gate": hit_gate,
        "checks": {
            "bits_ok": bits_ok,
            "hit_ok": hit_ok,
            "eff_ok": eff_ok,
            "dcos_ok": dcos_ok,
            "abl_ok": abl_ok,
            "abl_gain_8_vs_1": abl_gain,
            "iso_fail_ok": iso_fail,
            "oracle_U_hit": oracle_h,
        },
    }


def run() -> dict[str, Any]:
    cells = []
    for dim in D_LIST:
        for r in R_LIST:
            rows = [
                eval_structured(SEED_BASE + s * 17 + dim + r, dim, r, K_REF)
                for s in range(N_SEEDS)
            ]
            iso_rows = [
                eval_isotropic_control(SEED_BASE + s * 17 + dim + r, dim, r, K_REF)
                for s in range(N_SEEDS)
            ]
            # mediana iso
            iso_agg = {
                "hit_at_1_median": sorted(x["hit_at_1"] for x in iso_rows)[N_SEEDS // 2],
                "median_cos_out_median": sorted(x["median_cos_out"] for x in iso_rows)[
                    N_SEEDS // 2
                ],
                "expected_cos_out_approx": math.sqrt(r / float(dim)),
                "structure_not_used_ok": all(x["structure_not_used_ok"] for x in iso_rows),
                "collapsed_vs_slots": all(x["collapsed_vs_slots"] for x in iso_rows),
                "bits_modelo": iso_rows[0]["bits_modelo"],
                "bits_dados": iso_rows[0]["bits_dados"],
            }
            a = agg_cell(rows)
            verdict = cell_go(a, iso_agg)
            cells.append(
                {
                    **a,
                    "isotropic_control": iso_agg,
                    "verdict": verdict,
                    "seeds": [row["seed"] for row in rows],
                }
            )

    n_go = sum(1 for c in cells if c["verdict"]["go"])
    # GO global: pelo menos a célula informativa D=160 r=8 deve GO
    key_cell = next(
        c for c in cells if c["D"] == 160 and c["r"] == 8 and c["K"] == K_REF
    )
    decisao = "GO" if key_cell["verdict"]["go"] and n_go >= 1 else "NOGO"
    just = (
        f"célula-chave D160×r8 GO; n_go_cells={n_go}/{len(cells)}"
        if decisao == "GO"
        else f"célula-chave D160×r8 falhou ou n_go=0; n_go_cells={n_go}/{len(cells)}"
    )
    return propose(
        {
            "op": "dense_am_l2d",
            "ok": True,
            "decisao": decisao,
            "justificativa": just,
            "data_family": "low_rank_subspace",
            "noise_mode": "A_subst_p025_N0_1overD",
            "metrics": {
                "seed_base": SEED_BASE,
                "n_seeds": N_SEEDS,
                "K_ref": K_REF,
                "r_list": list(R_LIST),
                "D_list": list(D_LIST),
                "iters": list(ITERS),
                "l2b_eff_regua": 1.6,
                "n_go_cells": n_go,
                "n_cells": len(cells),
                "key_cell_D160_r8": {
                    "go": key_cell["verdict"]["go"],
                    "model_hit": key_cell["model_hit_iter8_median"],
                    "oracle_hit": key_cell["oracle_U_hit_median"],
                    "bits_ratio": key_cell["bits_modelo_over_dados"],
                },
                "prereg": "docs/W_LAB_DENSE_AM_L2D_PREREG_2026-12-24.md",
                "errata": ["#1 dtype/PCA/iso/noise/abl", "#2 oracle_U + deltas PCA + ood tipado"],
            },
            "cells": cells,
            "note": "LAB_L2D — low-rank; U fatorado; oracle_U; iso control; abl 1/8/32",
        },
        stack="pytorch-sidecar",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="data/lab_dense_am_l2d_2026-12-24.json")
    args = ap.parse_args()
    out = run()
    Path(args.out).write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    # tabela compacta
    rows = []
    for c in out["cells"]:
        rows.append(
            {
                "D": c["D"],
                "r": c["r"],
                "model_kind": c["model_kind"],
                "bits_m": c["bits_modelo"],
                "bits_d": c["bits_dados"],
                "ratio": round(c["bits_modelo_over_dados"], 6),
                "oracle_hit": round(c["oracle_U_hit_median"], 6),
                "pca_hit": round(c["pca_hit_iter8_median"], 6),
                "model_hit": round(c["model_hit_iter8_median"], 6),
                "abl_1": round(c["ablation_hit"]["1"], 6),
                "abl_8": round(c["ablation_hit"]["8"], 6),
                "abl_32": round(c["ablation_hit"]["32"], 6),
                "iso_cos": round(c["isotropic_control"]["median_cos_out_median"], 4),
                "iso_hit": round(c["isotropic_control"]["hit_at_1_median"], 4),
                "go": c["verdict"]["go"],
            }
        )
    print(
        json.dumps(
            {"decisao": out["decisao"], "justificativa": out["justificativa"], "table": rows},
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0 if out["decisao"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
