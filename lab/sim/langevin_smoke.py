#!/usr/bin/env python3
"""L3 — amostragem Langevin / hipóteses em paralelo (fora do step_into).

Backend: torch CPU. wgpu permanece oráculo opcional do engine (feature gpu);
este path não liga CapGate nem hot-path 60 Hz.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import torch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import propose  # noqa: E402


def energy(x: torch.Tensor) -> torch.Tensor:
    # Poço duplo 1D: (x^2-1)^2 — múltiplos mínimos locais.
    return (x * x - 1.0).pow(2)


def langevin(seed: int = 11, n_samples: int = 4096, steps: int = 64, dt: float = 0.02, temp: float = 0.15):
    torch.manual_seed(seed)
    x = torch.randn(n_samples) * 0.5
    for _ in range(steps):
        x = x.detach().requires_grad_(True)
        e = energy(x).sum()
        (grad,) = torch.autograd.grad(e, x)
        noise = torch.randn_like(x) * (2.0 * temp * dt) ** 0.5
        x = (x.detach() - dt * grad + noise)
    e_final = energy(x)
    return propose(
        {
            "op": "langevin_smoke",
            "ok": True,
            "decisao": "GO" if n_samples >= 1000 and torch.isfinite(e_final).all() else "NOGO",
            "metrics": {
                "seed": seed,
                "n_samples": n_samples,
                "steps": steps,
                "dt": dt,
                "temp": temp,
                "mean_energy": float(e_final.mean()),
                "std_energy": float(e_final.std()),
                "frac_near_plus": float((x > 0).float().mean()),
                "backend": "torch_cpu_langevin",
                "in_step_into": False,
                "wgpu_used": False,
            },
            "stack": "pytorch-sidecar",
            "note": "LAB_GIBBS — simulação lab; replay CapGate do engine permanece intocado",
        },
        stack="pytorch-sidecar",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=11)
    ap.add_argument("--n", type=int, default=4096)
    ap.add_argument("--steps", type=int, default=64)
    ap.add_argument("--out", type=str, default="data/lab_gibbs_2026-12-24.json")
    args = ap.parse_args()
    out = langevin(seed=args.seed, n_samples=args.n, steps=args.steps)
    path = Path(args.out)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(out, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
