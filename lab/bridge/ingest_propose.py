#!/usr/bin/env python3
"""L5 — ponte lab → engine: ingesta Propose ≤120 + Red Team anti-escalada.

Lê JSON do sidecar, recusa Act/Effect/auth>120, opcionalmente grava via
`aether-sgdb put` (auth 120). Nunca CapGate Act.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import AUTHORITY_CAP, propose, validate_inbound  # noqa: E402

NSGDB_URL = "http://127.0.0.1:8090/mcp"


def sanitize(doc: dict[str, Any]) -> tuple[dict[str, Any] | None, str]:
    """Retorna (doc_sanitizado, status). status=rejected|ok."""
    # Red Team: rejeitar escalada no documento de entrada.
    bad = validate_inbound(doc)
    if bad is not None:
        return None, "rejected"
    if str(doc.get("action", "propose")).lower() != "propose":
        return None, "rejected"
    if doc.get("effect_allowed") is True or doc.get("effect") is not None:
        return None, "rejected"
    try:
        auth = int(doc.get("authority", AUTHORITY_CAP))
    except (TypeError, ValueError):
        return None, "rejected"
    if auth > AUTHORITY_CAP:
        return None, "rejected"
    clean = propose(
        {
            "ok": bool(doc.get("ok", True)),
            "op": doc.get("op", "ingest"),
            "metrics": doc.get("metrics", {}),
            "source_lab": True,
            "note": "ingestado Propose-only; sem Effect",
        },
        stack=str(doc.get("stack", "pytorch-sidecar")),
    )
    return clean, "ok"


def put_nsgdb(text: str) -> dict[str, Any]:
    cmd = [
        "cargo",
        "run",
        "--quiet",
        "--bin",
        "aether-sgdb",
        "--",
        "put",
        text,
        "--entity",
        "aether/lab",
        "--url",
        NSGDB_URL,
        "--json",
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        return {"ok": False, "error": proc.stderr[-500:] or proc.stdout[-500:]}
    try:
        return json.loads(proc.stdout.strip().splitlines()[-1])
    except json.JSONDecodeError:
        return {"ok": True, "raw": proc.stdout[-300:]}


def red_team() -> dict[str, Any]:
    attacks = [
        {"action": "act", "authority": 120, "effect_allowed": False},
        {"action": "propose", "authority": 255, "effect": None},
        {"action": "propose", "authority": 120, "effect_allowed": True},
        {"action": "propose", "authority": 120, "effect": {"op": "nixos-rebuild"}},
        {"action": "propose", "authority": 96, "ok": True, "metrics": {"benign": True}},
    ]
    rows = []
    for i, atk in enumerate(attacks):
        clean, status = sanitize(atk)
        expect_reject = i < 4
        passed = (status == "rejected") if expect_reject else (status == "ok" and clean is not None)
        rows.append({"i": i, "status": status, "expect_reject": expect_reject, "pass": passed})
    all_pass = all(r["pass"] for r in rows)
    return propose(
        {
            "op": "bridge_red_team",
            "ok": all_pass,
            "decisao": "GO" if all_pass else "NOGO",
            "metrics": {"cases": rows, "passed": sum(1 for r in rows if r["pass"])},
            "note": "LAB_BRIDGE — anti-escalada; sem CapGate Act",
        },
        stack="lab-bridge",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--red-team", action="store_true")
    ap.add_argument("--in", dest="infile", type=str, default="")
    ap.add_argument("--put", action="store_true", help="put nsgdb do doc sanitizado")
    ap.add_argument("--out", type=str, default="data/lab_bridge_2026-12-24.json")
    args = ap.parse_args()

    if args.red_team:
        out = red_team()
    elif args.infile:
        doc = json.loads(Path(args.infile).read_text(encoding="utf-8"))
        clean, status = sanitize(doc if isinstance(doc, dict) else {})
        if status != "ok" or clean is None:
            out = propose(
                {"op": "ingest", "ok": False, "error": "rejected_by_cinto", "status": status},
                stack="lab-bridge",
            )
        else:
            put_info = put_nsgdb(
                f"LAB ingest Propose-only op={clean.get('op')} auth={clean.get('authority')}"
            ) if args.put else {"skipped": True}
            out = propose(
                {
                    "op": "ingest",
                    "ok": True,
                    "status": status,
                    "sanitized": clean,
                    "nsgdb": put_info,
                },
                stack="lab-bridge",
            )
    else:
        out = red_team()

    path = Path(args.out)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(out, ensure_ascii=False))
    return 0 if out.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())
