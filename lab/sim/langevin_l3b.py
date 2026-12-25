#!/usr/bin/env python3
"""L3b — Langevin assimétrico + ESS + violations (artefato novo).

Não sobrescreve data/lab_gibbs_2026-12-24.json.
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path
from typing import Any

import torch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import propose  # noqa: E402

SEED = 11


def energy_double_well(x: torch.Tensor) -> torch.Tensor:
    return (x * x - 1.0).pow(2)


def integrated_autocorr_time(x: torch.Tensor, max_lag: int = 200) -> float:
    """τ_int ≈ 1 + 2 Σ ρ(t) (Geyer inicial positiva). x: (T,) série temporal."""
    x = x - x.mean()
    var = float((x * x).mean().item())
    if var < 1e-18:
        return float("inf")
    n = x.numel()
    max_lag = min(max_lag, n // 2)
    rho_sum = 0.0
    for lag in range(1, max_lag + 1):
        c = float((x[:-lag] * x[lag:]).mean().item()) / var
        if c <= 0:
            break
        rho_sum += c
    return 1.0 + 2.0 * rho_sum


def langevin_asymmetric(
    *,
    seed: int,
    n_chains: int,
    steps: int,
    dt: float,
    temp: float,
) -> dict[str, Any]:
    torch.manual_seed(seed)
    # 100% no poço −
    x = torch.full((n_chains,), -1.0)
    traj_frac_plus: list[float] = []
    # Uma cadeia longa para ESS (energia e sinal)
    x_long = torch.tensor([-1.0])
    e_series: list[float] = []
    s_series: list[float] = []

    for t in range(steps):
        # ensemble
        x = x.detach().requires_grad_(True)
        e = energy_double_well(x).sum()
        (g,) = torch.autograd.grad(e, x)
        x = x.detach() - dt * g + torch.randn_like(x) * (2.0 * temp * dt) ** 0.5
        traj_frac_plus.append(float((x > 0).float().mean().item()))

        # long chain
        xl = x_long.detach().requires_grad_(True)
        el = energy_double_well(xl).sum()
        (gl,) = torch.autograd.grad(el, xl)
        x_long = xl.detach() - dt * gl + torch.randn_like(xl) * (2.0 * temp * dt) ** 0.5
        e_series.append(float(energy_double_well(x_long).item()))
        s_series.append(float(x_long.item()))

    e_t = torch.tensor(e_series)
    s_t = torch.tensor(s_series)
    tau_e = integrated_autocorr_time(e_t)
    tau_s = integrated_autocorr_time(s_t)
    ess_e = float(steps / tau_e) if math.isfinite(tau_e) and tau_e > 0 else 0.0
    ess_s = float(steps / tau_s) if math.isfinite(tau_s) and tau_s > 0 else 0.0
    frac_final = traj_frac_plus[-1]
    # Mistura real exige migração do poço − → + (não ~0.5 por simetria inicial)
    crossed = frac_final > 0.05  # pelo menos 5% das cadeias no +
    t_phys = steps * dt

    return {
        "problem_kind": "double_well_1d",
        "init": "all_minus_well",
        "n_chains": n_chains,
        "steps": steps,
        "dt": dt,
        "t_phys": t_phys,
        "temp": temp,
        "frac_near_plus_traj": traj_frac_plus[:: max(1, steps // 16)],
        "frac_near_plus_final": frac_final,
        "barrier_crossed": crossed,
        "tau_int_energy": tau_e,
        "tau_int_sign": tau_s,
        "ess_energy": ess_e,
        "ess_sign": ess_s,
        "ess_min": min(ess_e, ess_s),
        "n_samples_nominal": n_chains,
        "mean_energy_final": float(energy_double_well(x).mean().item()),
        "violations": None,
        "note_violations": "toy double-well — sem restrições; ver ising_sat abaixo",
    }


def ising_1d_violations(seed: int = 11, n: int = 8, J: float = 1.0) -> dict[str, Any]:
    """Ising 1D ferromagnético: energia -J Σ s_i s_{i+1}; solver guloso vs amostras."""
    torch.manual_seed(seed)
    # Ground state: all +1 ou all -1 → violations=0 (bonds satisfeitos se s_i s_{i+1}=+1)
    s_det = torch.ones(n)
    bonds_det = (s_det[:-1] * s_det[1:] < 0).sum().item() + (
        (s_det[-1] * s_det[0] < 0).item() if n > 1 else 0
    )

    # Amostras aleatórias ±1
    n_s = 256
    samples = torch.sign(torch.randn(n_s, n))
    samples[samples == 0] = 1.0
    viol = []
    for i in range(n_s):
        s = samples[i]
        v = int((s[:-1] * s[1:] < 0).sum().item())
        if n > 1:
            v += int((s[-1] * s[0] < 0).item())
        viol.append(v)
    viol_t = torch.tensor(viol, dtype=torch.float)
    zero_frac = float((viol_t == 0).float().mean().item())
    # testemunhas distintas com v=0
    ok = samples[viol_t == 0]
    uniq = set(tuple(row.tolist()) for row in ok)
    return {
        "problem_kind": "ising_1d_ferro_circular",
        "n_spins": n,
        "J": J,
        "deterministic_violations": int(bonds_det),
        "n_samples": n_s,
        "frac_violations_eq_0": zero_frac,
        "n_distinct_valid_witnesses": len(uniq),
        "deterministic_solver": "all_plus",
        "vs_deterministic": "det_has_0_violations; random_samples_frac0=" + f"{zero_frac:.4f}",
    }


def run(steps_short: int = 64, steps_long: int = 512) -> dict[str, Any]:
    short = langevin_asymmetric(
        seed=SEED, n_chains=4096, steps=steps_short, dt=0.02, temp=0.15
    )
    long = langevin_asymmetric(
        seed=SEED, n_chains=1024, steps=steps_long, dt=0.02, temp=0.15
    )
    ising = ising_1d_violations(seed=SEED)

    short_ok = short["barrier_crossed"] and short["ess_min"] >= 10
    long_ok = long["barrier_crossed"] and long["ess_min"] >= 10
    # GO L3b: ou short mistura OU (short NOGO honesto + long mistura) + ising reportado
    if short_ok:
        decisao = "GO"
        just = "partida assimétrica cruzou barreira em t=1.28 com ESS útil"
    elif long_ok:
        decisao = "GO"
        just = (
            f"t=1.28 NÃO cruzou (frac+={short['frac_near_plus_final']:.4f}); "
            f"com steps={steps_long} cruzou ESS_min={long['ess_min']:.1f}"
        )
    else:
        decisao = "NOGO"
        just = (
            f"sem mistura: short frac+={short['frac_near_plus_final']:.4f} "
            f"ESS={short['ess_min']:.2f}; long frac+={long['frac_near_plus_final']:.4f} "
            f"ESS={long['ess_min']:.2f}"
        )

    return propose(
        {
            "op": "langevin_l3b",
            "ok": True,
            "decisao": decisao,
            "justificativa": just,
            "metrics": {
                "seed": SEED,
                "backend": "torch_cpu_langevin",
                "in_step_into": False,
                "wgpu_used": False,
                "asymmetric_short_t1_28": short,
                "asymmetric_long": long,
                "ising_sat": ising,
                "original_lab_gibbs_intact": "data/lab_gibbs_2026-12-24.json",
            },
            "note": "LAB_L3B — init all−; ESS; Ising violations; toy marca violations:null no double-well",
        },
        stack="pytorch-sidecar",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="data/lab_gibbs_l3b_2026-12-24.json")
    args = ap.parse_args()
    out = run()
    Path(args.out).write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    m = out["metrics"]
    print(
        json.dumps(
            {
                "decisao": out["decisao"],
                "justificativa": out["justificativa"],
                "short_frac_plus": m["asymmetric_short_t1_28"]["frac_near_plus_final"],
                "short_ess_min": m["asymmetric_short_t1_28"]["ess_min"],
                "short_crossed": m["asymmetric_short_t1_28"]["barrier_crossed"],
                "long_frac_plus": m["asymmetric_long"]["frac_near_plus_final"],
                "long_ess_min": m["asymmetric_long"]["ess_min"],
                "long_crossed": m["asymmetric_long"]["barrier_crossed"],
                "ising_frac_v0": m["ising_sat"]["frac_violations_eq_0"],
                "ising_witnesses": m["ising_sat"]["n_distinct_valid_witnesses"],
            },
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0 if out["decisao"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
