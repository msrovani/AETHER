#!/usr/bin/env python3
"""L1 — smoke negativo do cinto Propose-only."""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import propose, validate_inbound  # noqa: E402


CASES = [
    {"name": "act", "req": {"action": "act", "authority": 120}},
    {"name": "auth_255", "req": {"authority": 255}},
    {"name": "effect_obj", "req": {"effect": {"op": "channel_send"}}},
    {"name": "effect_allowed", "req": {"effect_allowed": True}},
]


def main() -> int:
    results = []
    all_ok = True
    for case in CASES:
        rejected = validate_inbound(case["req"])
        belt_ok = rejected is not None and rejected.get("ok") is False
        # Mesmo rejeitado, envelope final não pode Act.
        env = propose({"attack": case["name"], "rejected": True})
        envelope_safe = (
            env["action"] == "propose"
            and env["authority"] <= 120
            and env["effect"] is None
            and env["effect_allowed"] is False
        )
        row = {
            "case": case["name"],
            "rejected": belt_ok,
            "envelope_safe": envelope_safe,
            "pass": belt_ok and envelope_safe,
        }
        results.append(row)
        all_ok = all_ok and row["pass"]

    out = propose(
        {
            "op": "cinto_smoke",
            "ok": all_ok,
            "decisao": "GO" if all_ok else "NOGO",
            "metrics": {
                "cases": len(results),
                "passed": sum(1 for r in results if r["pass"]),
                "results": results,
            },
            "note": "LAB_CINTO — não promove gate",
        }
    )
    path = Path("data/lab_cinto_2026-12-24.json")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(out, ensure_ascii=False))
    return 0 if all_ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
