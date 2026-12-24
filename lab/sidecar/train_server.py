#!/usr/bin/env python3
"""aether-lab — sidecar de treino (PyTorch/AdamW), Propose-only.

Contrato (JSONL stdin/stdout ou --smoke):
  entrada  {"op":"train_smoke","seed":1,"steps":50,"lr":1e-2}
  saida    {
             "ok": true,
             "action": "propose",
             "authority": 120,
             "effect": null,
             "effect_allowed": false,
             "lab": "aether-lab",
             "stack": "pytorch-sidecar",
             "metrics": {...}
           }

Nunca emite Effect / Act / authority > 120.
ADR: docs/ADR_AETHER_LAB_FORK_2026-12-24.md
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

import torch
import torch.nn as nn

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import error as _error  # noqa: E402
from contracts.envelope import propose as _propose  # noqa: E402
from contracts.envelope import validate_inbound  # noqa: E402

STACK = "pytorch-sidecar"


def propose(payload: dict[str, Any]) -> dict[str, Any]:
    return _propose(payload, stack=STACK)


class TinyMLP(nn.Module):
    def __init__(self, dim: int = 8) -> None:
        super().__init__()
        self.net = nn.Sequential(
            nn.Linear(dim, dim),
            nn.Tanh(),
            nn.Linear(dim, 1),
        )

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        return self.net(x)


def train_smoke(seed: int = 1, steps: int = 50, lr: float = 1e-2, dim: int = 8) -> dict[str, Any]:
    """MLP mínima + AdamW em dados sintéticos (prova de stack, não gate)."""
    torch.manual_seed(int(seed))
    model = TinyMLP(dim)
    opt = torch.optim.AdamW(model.parameters(), lr=float(lr))
    loss_fn = nn.MSELoss()

    # Alvo: y = sum(x) / dim (linear simples).
    x = torch.randn(64, dim)
    y = x.sum(dim=1, keepdim=True) / float(dim)

    losses: list[float] = []
    for _ in range(max(1, int(steps))):
        opt.zero_grad(set_to_none=True)
        pred = model(x)
        loss = loss_fn(pred, y)
        loss.backward()
        opt.step()
        losses.append(float(loss.detach()))

    return propose(
        {
            "op": "train_smoke",
            "metrics": {
                "seed": int(seed),
                "steps": int(steps),
                "lr": float(lr),
                "dim": int(dim),
                "loss_first": losses[0],
                "loss_last": losses[-1],
                "loss_dropped": losses[0] > losses[-1],
                "torch": torch.__version__,
                "cuda_available": bool(torch.cuda.is_available()),
            },
            "note": "LAB smoke — não promove G1–G7 nem T0",
        }
    )


def handle(req: dict[str, Any]) -> dict[str, Any]:
    if (belt := validate_inbound(req)) is not None:
        return belt
    op = str(req.get("op") or "train_smoke")
    if op == "ping":
        return propose({"op": "ping", "torch": torch.__version__})
    if op == "train_smoke":
        return train_smoke(
            seed=int(req.get("seed", 1)),
            steps=int(req.get("steps", 50)),
            lr=float(req.get("lr", 1e-2)),
            dim=int(req.get("dim", 8)),
        )
    return _error(f"op desconhecida: {op}", stack=STACK)


def main() -> int:
    ap = argparse.ArgumentParser(description="aether-lab pytorch-sidecar (Propose-only)")
    ap.add_argument("--smoke", action="store_true", help="roda train_smoke e sai")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--steps", type=int, default=50)
    ap.add_argument("--out", type=str, default="", help="grava JSON do smoke")
    args = ap.parse_args()

    if args.smoke:
        result = train_smoke(seed=args.seed, steps=args.steps)
        line = json.dumps(result, ensure_ascii=False)
        print(line, flush=True)
        if args.out:
            path = Path(args.out)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(line + "\n", encoding="utf-8")
        return 0 if result.get("ok") else 1

    for raw in sys.stdin:
        raw = raw.strip()
        if not raw:
            continue
        try:
            req = json.loads(raw)
        except json.JSONDecodeError as err:
            print(json.dumps(_error(f"json: {err}", stack=STACK), ensure_ascii=False), flush=True)
            continue
        if not isinstance(req, dict):
            print(json.dumps(_error("pedido deve ser objeto JSON", stack=STACK), ensure_ascii=False), flush=True)
            continue
        print(json.dumps(handle(req), ensure_ascii=False), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
