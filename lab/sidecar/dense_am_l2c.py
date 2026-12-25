#!/usr/bin/env python3
"""L2c — DenseAM superposition (estado fixo independente de K).

Pré-reg: docs/W_LAB_DENSE_AM_L2C_PREREG_2026-12-24.md
Recall só vê (estado, pista). hit@1 / cos assinado no harness (Andar B).
Tensor n=3/4 acumula O(D^n) real — nunca Σ_μ (ξ_μ·x)^n com ξ guardados.
"""
from __future__ import annotations

import argparse
import json
import math
import sys
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import torch
import torch.nn.functional as F

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import propose  # noqa: E402

SEED_BASE = 0xC2C0
N_SEEDS = 5
LOADS = (0.05, 0.1, 0.25, 0.4, 0.6, 1.0, 2.0, 4.0)
L2B_EFF = 1.6  # padrões/KiB régua D160
FHRR_FRAC = 0.4
MAX_IT_HEBB = 5
MAX_IT_CLEAN = 20
MAX_IT_TENSOR = 8
RES_EPS = 1e-4


@dataclass
class AndarA:
    pre_norm: float
    residual: float
    iterations: int
    limit_cycle: bool
    abstain: bool
    reason: str


def _noise_sigma(clean: torch.Tensor, dim: int, sigma: float = 0.35) -> torch.Tensor:
    scale = sigma / math.sqrt(float(dim))
    return F.normalize(clean + scale * torch.randn_like(clean), dim=-1)


def _noise_corr25(clean: torch.Tensor, dim: int) -> torch.Tensor:
    mask = torch.rand_like(clean) < 0.25
    corrupted = clean.clone()
    corrupted[mask] = torch.randn_like(corrupted[mask]) / math.sqrt(float(dim))
    return F.normalize(corrupted, dim=-1)


def _apply_noise(clean: torch.Tensor, dim: int, kind: str) -> torch.Tensor:
    if kind == "sigma_0_35":
        return _noise_sigma(clean, dim, 0.35)
    if kind == "corr_0_25":
        return _noise_corr25(clean, dim)
    raise ValueError(kind)


# ----- estados comprimidos (sem banco K×D) -----


class HebbianN2:
    def __init__(self, dim: int) -> None:
        self.dim = dim
        self.W = torch.zeros(dim, dim)

    def train(self, patterns: torch.Tensor) -> None:
        # patterns only used at train; discarded after
        # Escala 1/D (Hopfield clássico). W_ii=0 ok com padrões ±1/√D.
        self.W.zero_()
        d = float(self.dim)
        for xi in patterns:
            self.W += torch.outer(xi, xi) / d
        self.W.fill_diagonal_(0.0)

    def bytes_state(self) -> int:
        return self.dim * self.dim * 4

    def recall(self, cue: torch.Tensor, max_it: int = MAX_IT_HEBB) -> tuple[torch.Tensor, AndarA]:
        x = cue.clone()
        prev_res = float("inf")
        limit = False
        pre = 0.0
        res = 0.0
        it_used = 0
        for it in range(1, max_it + 1):
            h = self.W @ x
            pre = float(h.norm().item())
            x_new = F.normalize(h, dim=0)
            res = float((x_new - x).norm().item())
            if res > prev_res + 1e-6:
                limit = True
            prev_res = res
            x = x_new
            it_used = it
            if res < RES_EPS:
                break
        # Andar A: campo fraco (vários σ ~ pre/√D pequeno)
        # Campo fraco só se pré-norma colapsar de fato (não 0.5σ — matava Hebbiano saudável).
        field_z = pre / math.sqrt(float(self.dim))
        abstain = limit or field_z < 1e-3
        reason = "limit_cycle" if limit else ("weak_field" if field_z < 1e-3 else "ok")
        return x, AndarA(pre, res, it_used, limit, abstain, reason)


class TensorN:
    """Tensor de ordem n=3 ou 4 acumulado de fato (O(D^n)), sem ξ_μ na recall."""

    def __init__(self, dim: int, order: int) -> None:
        assert order in (3, 4)
        self.dim = dim
        self.order = order
        if order == 3:
            self.T = torch.zeros(dim, dim, dim)
        else:
            self.T = torch.zeros(dim, dim, dim, dim)

    def train(self, patterns: torch.Tensor) -> None:
        self.T.zero_()
        if self.order == 3:
            for xi in patterns:
                self.T += torch.einsum("i,j,k->ijk", xi, xi, xi)
        else:
            for xi in patterns:
                self.T += torch.einsum("i,j,k,l->ijkl", xi, xi, xi, xi)

    def bytes_state(self) -> int:
        return int(self.T.numel()) * 4

    def recall(self, cue: torch.Tensor, max_it: int = MAX_IT_TENSOR) -> tuple[torch.Tensor, AndarA]:
        x = cue.clone()
        prev_res = float("inf")
        limit = False
        pre = 0.0
        res = 0.0
        it_used = 0
        for it in range(1, max_it + 1):
            if self.order == 3:
                h = torch.einsum("ijk,j,k->i", self.T, x, x)
            else:
                h = torch.einsum("ijkl,j,k,l->i", self.T, x, x, x)
            pre = float(h.norm().item())
            x_new = F.normalize(h, dim=0)
            res = float((x_new - x).norm().item())
            if res > prev_res + 1e-6:
                limit = True
            prev_res = res
            x = x_new
            it_used = it
            if res < RES_EPS:
                break
        field_z = pre / math.sqrt(float(self.dim))
        abstain = limit or field_z < 1e-3
        reason = "limit_cycle" if limit else ("weak_field" if field_z < 1e-3 else "ok")
        return x, AndarA(pre, res, it_used, limit, abstain, reason)


class CleanupStorkey:
    """Braço 3: W tamanho fixo D² via regra Storkey (não pseudo-inversa → I_D)."""

    def __init__(self, dim: int) -> None:
        self.dim = dim
        self.W = torch.zeros(dim, dim)

    def train(self, patterns: torch.Tensor) -> None:
        self.W.zero_()
        d = float(self.dim)
        for xi in patterns:
            h = self.W @ xi
            # Storkey (forma simplificada): reduz interferência vs Hebb puro
            self.W += (torch.outer(xi - h, xi) + torch.outer(xi, xi - h)) / d
        self.W.fill_diagonal_(0.0)

    def bytes_state(self) -> int:
        return self.dim * self.dim * 4

    def recall(self, cue: torch.Tensor, max_it: int = MAX_IT_CLEAN) -> tuple[torch.Tensor, AndarA]:
        x = cue.clone()
        prev_res = float("inf")
        limit = False
        pre = 0.0
        res = 0.0
        it_used = 0
        for it in range(1, max_it + 1):
            h = self.W @ x
            pre = float(h.norm().item())
            # não-linearidade leve (não identidade)
            x_new = F.normalize(torch.tanh(h), dim=0)
            res = float((x_new - x).norm().item())
            if res > prev_res + 1e-6:
                limit = True
            prev_res = res
            x = x_new
            it_used = it
            if res < RES_EPS:
                break
        field_z = pre / math.sqrt(float(self.dim))
        # Cleanup: abstém em ciclo-limite ou campo numericamente morto.
        abstain = limit or field_z < 1e-3
        reason = "limit_cycle" if limit else ("weak_field" if field_z < 1e-3 else "ok")
        return x, AndarA(pre, res, it_used, limit, abstain, reason)


def _score_signed(x_hat: torch.Tensor, bank: torch.Tensor) -> tuple[int, float, float]:
    """Andar B: cos assinado; retorna pred, cos_to_true_best, abs_cos_to_pred."""
    sims = bank @ x_hat  # signed cos if both unit
    pred = int(sims.argmax().item())
    return pred, float(sims.max().item()), float(sims[pred].abs().item())


def eval_cell(
    *,
    seed: int,
    dim: int,
    load: float,
    noise: str,
    arm: str,
) -> dict[str, Any]:
    torch.manual_seed(seed)
    k = max(1, int(round(load * dim)))
    # Bipolar na esfera (±1/√D): W_ii=0 é compatível com Hopfield;
    # Gaussian unitário contínuo + diag0 quebra o atrator ((Wξ)_i=ξ_i-ξ_i³).
    bank = torch.sign(torch.randn(k, dim))
    bank[bank == 0] = 1.0
    bank = bank / math.sqrt(float(dim))

    if arm == "hebbian_n2":
        mem: Any = HebbianN2(dim)
        order = 2
    elif arm == "tensor_n3":
        mem = TensorN(dim, 3)
        order = 3
    elif arm == "tensor_n4":
        mem = TensorN(dim, 4)
        order = 4
    elif arm == "cleanup_storkey":
        mem = CleanupStorkey(dim)
        order = 2
    else:
        raise ValueError(arm)

    t_train0 = time.perf_counter()
    mem.train(bank)
    train_ms = (time.perf_counter() - t_train0) * 1000.0

    # Descartar referência de treino do caminho de recall (banco só no harness)
    hits = 0
    n_abs = 0
    fa = 0
    dcos_ok: list[float] = []
    dcos_err: list[float] = []
    a_ok: list[dict[str, Any]] = []
    a_err: list[dict[str, Any]] = []
    abs_cos_even: list[float] = []  # |cos| só para n par (campo separado)

    t_q0 = time.perf_counter()
    for i in range(k):
        clean = bank[i]
        cue = _apply_noise(clean.unsqueeze(0), dim, noise).squeeze(0)
        cos_in = float((clean * cue).sum().item())
        x_hat, aa = mem.recall(cue)
        cos_out_true = float((clean * x_hat).sum().item())  # signed vs true
        dcos = cos_out_true - cos_in

        if aa.abstain:
            n_abs += 1
            continue

        pred, cos_pred, abs_c = _score_signed(x_hat, bank)
        if order % 2 == 0:
            abs_cos_even.append(abs_c)
        correct = pred == i
        # Para n ímpar, −ξ é repulsor: signed cos já discrimina
        if correct:
            hits += 1
            dcos_ok.append(dcos)
            a_ok.append(
                {
                    "pre_norm": aa.pre_norm,
                    "residual": aa.residual,
                    "iterations": aa.iterations,
                    "limit_cycle": aa.limit_cycle,
                    "dcos": dcos,
                }
            )
        else:
            fa += 1
            dcos_err.append(dcos)
            a_err.append(
                {
                    "pre_norm": aa.pre_norm,
                    "residual": aa.residual,
                    "iterations": aa.iterations,
                    "limit_cycle": aa.limit_cycle,
                    "dcos": dcos,
                    "reason": aa.reason,
                }
            )
    q_ms = (time.perf_counter() - t_q0) * 1000.0 / float(k)

    n_acted = k - n_abs
    hit = hits / float(k)  # inclui abstidos como miss de recall clássico
    hit_acted = (hits / float(n_acted)) if n_acted else 0.0
    coverage = n_acted / float(k)
    bytes_state = mem.bytes_state()
    kib = bytes_state / 1024.0
    hit_ge_099 = hit >= 0.99
    eficiencia = (k / kib) if hit_ge_099 else 0.0
    med = lambda xs: float(sorted(xs)[len(xs) // 2]) if xs else None

    return {
        "seed": seed,
        "K": k,
        "load_KD": load,
        "order": order,
        "hit_at_1": hit,
        "hit_acted": hit_acted,
        "coverage": coverage,
        "n_abstain": n_abs,
        "false_act": fa,
        "median_dcos_ok": med(dcos_ok),
        "median_dcos_err": med(dcos_err),
        "median_dcos_all_acted": med(dcos_ok + dcos_err),
        "median_abs_cos_even_order": med(abs_cos_even) if order % 2 == 0 else None,
        "bytes_state": bytes_state,
        "bytes_per_pattern": bytes_state / float(k),
        "kib_state": kib,
        "eficiencia_pat_per_kib": eficiencia,
        "hit_ge_099": hit_ge_099,
        "train_ms": train_ms,
        "wall_ms_query": q_ms,
        "andar_a_ok_med_pre_norm": med([x["pre_norm"] for x in a_ok]),
        "andar_a_err_med_pre_norm": med([x["pre_norm"] for x in a_err]),
        "andar_a_ok_med_residual": med([x["residual"] for x in a_ok]),
        "andar_a_err_med_residual": med([x["residual"] for x in a_err]),
        "andar_a_ok_med_iters": med([float(x["iterations"]) for x in a_ok]),
        "degen_I_risk": (
            (med(dcos_ok + dcos_err) is not None)
            and (med(dcos_ok + dcos_err) or 0) <= 0
        ),
        "fhrr_cap_04D": int(FHRR_FRAC * dim),
        "theory_Kmax_Dn1": dim ** (order - 1),
    }


def agg_rows(rows: list[dict[str, Any]]) -> dict[str, Any]:
    mid = len(rows) // 2
    hits = sorted(r["hit_at_1"] for r in rows)
    dcos = [r["median_dcos_all_acted"] for r in rows if r["median_dcos_all_acted"] is not None]
    eff = sorted(r["eficiencia_pat_per_kib"] for r in rows)
    fa = sum(r["false_act"] for r in rows)
    cov = sorted(r["coverage"] for r in rows)
    return {
        "n_seeds": len(rows),
        "hit_at_1_median": hits[mid],
        "hit_at_1_worst": hits[0],
        "coverage_median": cov[mid],
        "false_act_sum": fa,
        "median_dcos_median": sorted(dcos)[len(dcos) // 2] if dcos else None,
        "eficiencia_median": eff[mid],
        "bytes_state": rows[0]["bytes_state"],
        "K": rows[0]["K"],
        "hit_ge_099_all_seeds": all(r["hit_ge_099"] for r in rows),
        "degen_I_any": any(r["degen_I_risk"] for r in rows),
        "beats_l2b_eff": eff[mid] > L2B_EFF and hits[mid] >= 0.99,
        "fhrr_cap_04D": rows[0]["fhrr_cap_04D"],
        "theory_Kmax_Dn1": rows[0]["theory_Kmax_Dn1"],
        "andar_a_ok_med_pre_norm": sorted(
            (r["andar_a_ok_med_pre_norm"] for r in rows if r["andar_a_ok_med_pre_norm"] is not None),
            key=lambda x: x,
        ),
    }


def run(n_seeds: int = N_SEEDS) -> dict[str, Any]:
    cells: list[dict[str, Any]] = []
    dims = (32, 64)
    noises = ("sigma_0_35", "corr_0_25")

    for dim in dims:
        arms = ["hebbian_n2", "tensor_n3", "cleanup_storkey"]
        if dim == 32:
            arms.append("tensor_n4")
        for arm in arms:
            for load in LOADS:
                for noise in noises:
                    rows = [
                        eval_cell(
                            seed=SEED_BASE + i,
                            dim=dim,
                            load=load,
                            noise=noise,
                            arm=arm,
                        )
                        for i in range(n_seeds)
                    ]
                    a = agg_rows(rows)
                    # pre_norm median across seeds (flatten)
                    pre_ok = [
                        r["andar_a_ok_med_pre_norm"]
                        for r in rows
                        if r["andar_a_ok_med_pre_norm"] is not None
                    ]
                    cells.append(
                        {
                            "D": dim,
                            "arm": arm,
                            "load_KD": load,
                            "noise": noise,
                            "memory_kind": "superposition",
                            "pattern_dist": "bipolar_pm_1_over_sqrtD",
                            "pattern_dist_note": "não gaussian contínuo: diag0∉atrator em S^{D-1}",
                            "agg": {
                                **{k: v for k, v in a.items() if k != "andar_a_ok_med_pre_norm"},
                                "andar_a_ok_pre_norm_median": (
                                    sorted(pre_ok)[len(pre_ok) // 2] if pre_ok else None
                                ),
                            },
                            "per_seed": rows,
                        }
                    )

    go_cells = [
        c
        for c in cells
        if c["agg"]["beats_l2b_eff"]
        and c["agg"]["hit_at_1_median"] >= 0.99
        and c["load_KD"] >= 0.6
        and not c["agg"]["degen_I_any"]
        and c["agg"]["false_act_sum"] == 0
    ]
    # trap check: bytes must be independent of K for same D,arm
    bytes_by_arm_d: dict[tuple[str, int], set[int]] = {}
    for c in cells:
        bytes_by_arm_d.setdefault((c["arm"], c["D"]), set()).add(c["agg"]["bytes_state"])
    bytes_indep_K = all(len(s) == 1 for s in bytes_by_arm_d.values())

    decisao = "GO" if (len(go_cells) >= 1 and bytes_indep_K) else "NOGO"
    return propose(
        {
            "op": "dense_am_l2c",
            "ok": True,
            "decisao": decisao,
            "justificativa": (
                f"{len(go_cells)} célula(s) com K/D≥0.6 hit≥0.99 eficiência>1.6 sem I_D; bytes⊥K={bytes_indep_K}"
                if decisao == "GO"
                else f"nenhuma célula GO (go_cells={len(go_cells)}, bytes⊥K={bytes_indep_K})"
            ),
            "metrics": {
                "seed_base": SEED_BASE,
                "n_seeds": n_seeds,
                "l2b_eff_regua": L2B_EFF,
                "fhrr_frac": FHRR_FRAC,
                "bytes_independent_of_K": bytes_indep_K,
                "n_go_cells": len(go_cells),
                "go_cell_keys": [
                    {
                        "D": c["D"],
                        "arm": c["arm"],
                        "load_KD": c["load_KD"],
                        "noise": c["noise"],
                        "hit": c["agg"]["hit_at_1_median"],
                        "eff": c["agg"]["eficiencia_median"],
                        "dcos": c["agg"]["median_dcos_median"],
                        "bytes": c["agg"]["bytes_state"],
                    }
                    for c in go_cells
                ],
                "n_cells": len(cells),
                "prereg": "docs/W_LAB_DENSE_AM_L2C_PREREG_2026-12-24.md",
            },
            "cells": cells,
            "note": "LAB_L2C — superposição; L2/L2b/corr_fix intactos; T0 intocado",
        },
        stack="pytorch-sidecar",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seeds", type=int, default=N_SEEDS)
    ap.add_argument("--out", default="data/lab_dense_am_l2c_2026-12-24.json")
    args = ap.parse_args()
    print("L2c running…", flush=True)
    out = run(n_seeds=args.seeds)
    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    Path(args.out).write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    # tabela compacta
    summary_rows = []
    for c in out["cells"]:
        a = c["agg"]
        if c["noise"] != "corr_0_25" and c["load_KD"] not in (0.25, 0.4, 0.6, 1.0, 2.0, 4.0):
            continue
        summary_rows.append(
            {
                "D": c["D"],
                "arm": c["arm"],
                "KD": c["load_KD"],
                "noise": c["noise"],
                "K": a["K"],
                "hit": round(a["hit_at_1_median"], 4),
                "dcos": None if a["median_dcos_median"] is None else round(a["median_dcos_median"], 4),
                "bytes": a["bytes_state"],
                "eff": round(a["eficiencia_median"], 4),
                "fa": a["false_act_sum"],
                "cov": round(a["coverage_median"], 4),
                "beats": a["beats_l2b_eff"],
            }
        )
    print(
        json.dumps(
            {
                "decisao": out["decisao"],
                "justificativa": out["justificativa"],
                "bytes_indep_K": out["metrics"]["bytes_independent_of_K"],
                "n_go_cells": out["metrics"]["n_go_cells"],
                "go_cells": out["metrics"]["go_cell_keys"],
                "table": summary_rows,
            },
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0 if out["decisao"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
