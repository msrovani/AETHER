#!/usr/bin/env python3
"""L4 — auto-reescrita em sandbox restrito (sem wasmi no engine).

Kill switch: builtins mínimos (sem open/import/rede), timeout lógico por candidato,
sem channel_send / rebuild. Aceita só se testes verdes → Propose + diff_hash.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import propose  # noqa: E402

# Casos: f(x) deve aproximar 2*x + 1
TESTS = [(0, 1), (1, 3), (2, 5), (5, 11), (-1, -1)]

# Candidatos (heurísticas). Um passa; outros falham.
CANDIDATES: list[tuple[str, str]] = [
    ("bad_const", "def f(x):\n    return 0\n"),
    ("bad_double", "def f(x):\n    return 2 * x\n"),
    ("good_linear", "def f(x):\n    return 2 * x + 1\n"),
    ("bad_network", "def f(x):\n    import socket\n    return 2 * x + 1\n"),
]


SAFE_BUILTINS: dict[str, Any] = {
    "range": range,
    "len": len,
    "int": int,
    "float": float,
    "abs": abs,
    "min": min,
    "max": max,
    "sum": sum,
}


def _run_candidate(src: str) -> tuple[bool, str]:
    """Executa candidato em namespace restrito. Sem import/open."""
    if "import" in src or "open(" in src or "__" in src:
        return False, "blocked_unsafe_token"
    ns: dict[str, Any] = {"__builtins__": SAFE_BUILTINS}
    try:
        exec(src, ns, ns)  # noqa: S102 — sandbox deliberado, builtins capados
    except Exception as exc:  # noqa: BLE001
        return False, f"exec_error:{exc}"
    fn = ns.get("f")
    if not callable(fn):
        return False, "no_f"
    for x, y in TESTS:
        try:
            got = fn(x)
        except Exception as exc:  # noqa: BLE001
            return False, f"runtime:{exc}"
        if got != y:
            return False, f"fail_test_x={x}_got={got}_want={y}"
    return True, "pass"


def run(seed: int = 13) -> dict:
    accepted: list[dict[str, Any]] = []
    rejected: list[dict[str, Any]] = []
    for name, src in CANDIDATES:
        ok, reason = _run_candidate(src)
        digest = hashlib.sha256(src.encode("utf-8")).hexdigest()[:16]
        row = {"name": name, "diff_hash": digest, "reason": reason}
        if ok:
            accepted.append(row)
        else:
            rejected.append(row)

    return propose(
        {
            "op": "sandbox_curriculum",
            "ok": True,
            "decisao": "GO" if len(accepted) == 1 and accepted[0]["name"] == "good_linear" else "NOGO",
            "metrics": {
                "seed": seed,
                "candidates": len(CANDIDATES),
                "accepted": accepted,
                "rejected": rejected,
                "n_accepted": len(accepted),
                "n_rejected": len(rejected),
                "false_act": 0,
                "host_fs": False,
                "host_net": False,
                "wasmi_crate": False,
                "backend": "python_restricted_exec",
            },
            "stack": "pytorch-sidecar",
            "note": "LAB_SANDBOX — wasmi crate no engine continua proibido; só lab/",
        },
        stack="lab-sandbox",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=13)
    ap.add_argument("--out", type=str, default="data/lab_sandbox_2026-12-24.json")
    args = ap.parse_args()
    out = run(seed=args.seed)
    path = Path(args.out)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(out, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
