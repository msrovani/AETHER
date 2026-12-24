#!/usr/bin/env python3
"""L2 — DenseAM (≥1024 padrões) no pytorch-sidecar, Propose-only."""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import torch
import torch.nn.functional as F

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import propose  # noqa: E402


def run(seed: int = 7, n_patterns: int = 1024, dim: int = 64, noise_std: float = 0.35) -> dict:
    torch.manual_seed(seed)
    # Banco denso: padrões unitários aleatórios (AM linear / cosseno).
    bank = F.normalize(torch.randn(n_patterns, dim), dim=-1)
    # Consultas: padrão limpo + ruído gaussiano.
    idx = torch.arange(n_patterns)
    clean = bank[idx]
    noisy = F.normalize(clean + noise_std * torch.randn_like(clean), dim=-1)
    # Recuperação: argmax cosseno.
    sims = noisy @ bank.T  # [N, N]
    pred = sims.argmax(dim=-1)
    hit = (pred == idx).float().mean().item()
    # Cosseno limpo vs ruidoso (diagnóstico de robustez).
    cos_self = (clean * noisy).sum(dim=-1)
    median_cos = float(cos_self.median().item())
    # Baseline documental 2-corpos: só 8 padrões.
    n8 = 8
    bank8 = bank[:n8]
    noisy8 = F.normalize(bank8 + noise_std * torch.randn_like(bank8), dim=-1)
    hit8 = (noisy8 @ bank8.T).argmax(dim=-1).eq(torch.arange(n8)).float().mean().item()

    go = median_cos >= 0.5 and hit >= 0.5
    return propose(
        {
            "op": "dense_am",
            "ok": True,
            "decisao": "GO" if go else "NOGO",
            "metrics": {
                "seed": seed,
                "n_patterns": n_patterns,
                "dim": dim,
                "noise_std": noise_std,
                "hit_rate": hit,
                "median_cosine": median_cos,
                "baseline_2body_n8_hit": hit8,
                "false_act": 0,
                "torch": torch.__version__,
            },
            "note": "LAB_DENSE_AM — baseline 8 = documental; não reabre S-Hop SF no engine",
        }
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--n", type=int, default=1024)
    ap.add_argument("--dim", type=int, default=64)
    ap.add_argument("--noise", type=float, default=0.35)
    ap.add_argument("--out", type=str, default="data/lab_dense_am_2026-12-24.json")
    args = ap.parse_args()
    out = run(seed=args.seed, n_patterns=args.n, dim=args.dim, noise_std=args.noise)
    path = Path(args.out)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(out, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
