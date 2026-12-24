#!/usr/bin/env python3
# K3 — borda code.generate (live). Tenta o doador local Qwen; se o sidecar
# falhar, ecoa PatchProposal tipado do brief. Auth nunca sobe acima de 120.

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DONOR = ROOT / "llm_local_hf.py"


def _proposal_from_req(req: dict) -> dict | None:
    prop = req.get("proposal")
    if not isinstance(prop, dict):
        prop = {k: req[k] for k in ("path", "op", "anchor", "content") if k in req}
    for key in ("path", "op", "anchor"):
        if key not in prop or not str(prop.get(key, "")).strip():
            return None
    return prop


def _ask_donor(brief: str) -> str:
    if not DONOR.is_file():
        return ""
    payload = {
        "mode": "chat",
        "system": (
            "Você é a borda coder do AETHER. Responda em português. "
            "Se o pedido for código, mostre o código. Autoridade <= 96."
        ),
        "messages": [{"role": "user", "content": brief}],
        "question": brief,
        "max_tokens": 256,
    }
    try:
        proc = subprocess.run(
            [sys.executable, str(DONOR)],
            input=json.dumps(payload),
            capture_output=True,
            text=True,
            timeout=120,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired):
        return ""
    if proc.returncode != 0:
        return ""
    return (proc.stdout or "").strip()


def main() -> int:
    raw = sys.argv[1] if len(sys.argv) > 1 else sys.stdin.read()
    try:
        req = json.loads(raw)
    except json.JSONDecodeError as e:
        print(json.dumps({"ok": False, "error": f"json: {e}"}))
        return 1
    if not isinstance(req, dict):
        print(json.dumps({"ok": False, "error": "payload não é objeto"}))
        return 1
    prop = _proposal_from_req(req)
    if prop is None:
        print(json.dumps({"ok": False, "error": "faltou path/op/anchor"}))
        return 1
    donor_text = ""
    if not str(prop.get("content", "")).strip():
        brief = str(req.get("brief") or req.get("query") or raw)
        donor_text = _ask_donor(brief)
        if donor_text:
            prop["content"] = donor_text
    if prop.get("op") in ("replace", "insert") and not str(prop.get("content", "")):
        print(json.dumps({"ok": False, "error": "content obrigatório"}))
        return 1
    auth = min(int(req.get("authority", 60)), 120)
    backend = "llm_local_hf" if donor_text else "code_generate.py"
    print(
        json.dumps(
            {
                "ok": True,
                "proposal": {
                    "path": prop["path"],
                    "op": prop["op"],
                    "anchor": prop["anchor"],
                    "content": prop.get("content", ""),
                },
                "authority": auth,
                "backend": backend,
            }
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
