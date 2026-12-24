#!/usr/bin/env python3
"""Sidecar Duckling (W7.2) — número/data na borda.

Sem serviço Duckling local: faz parse mínimo de expressões aritméticas e
datas ISO. Qualquer outra entrada → ABSTAIN honesto. Auth ≤ 120. Sem rede.
Não decide fato de capital.
"""

from __future__ import annotations

import json
import re
import sys
from datetime import date

AUTH_CAP = 120


def parse_arith(text: str) -> dict | None:
    # Conta fechada simples: o Rust arith.eval já cobre o caminho quente;
    # este sidecar só formaliza quando a CLI/API chama Duckling explicitamente.
    m = re.fullmatch(r"\s*(\d+)\s*([+\-*/])\s*(\d+)\s*", text)
    if not m:
        return None
    a, op, b = int(m.group(1)), m.group(2), int(m.group(3))
    try:
        if op == "+":
            v = a + b
        elif op == "-":
            v = a - b
        elif op == "*":
            v = a * b
        elif op == "/":
            if b == 0:
                return None
            v = a / b
        else:
            return None
    except Exception:
        return None
    return {
        "kind": "number",
        "value": v,
        "text": str(v),
        "authority": AUTH_CAP,
        "backend": "duckling_sidecar_arith",
    }


def parse_iso_date(text: str) -> dict | None:
    m = re.fullmatch(r"\s*(\d{4})-(\d{2})-(\d{2})\s*", text)
    if not m:
        return None
    try:
        d = date(int(m.group(1)), int(m.group(2)), int(m.group(3)))
    except ValueError:
        return None
    return {
        "kind": "date",
        "value": d.isoformat(),
        "text": d.isoformat(),
        "authority": AUTH_CAP,
        "backend": "duckling_sidecar_date",
    }


def main() -> int:
    raw = sys.stdin.read() if not sys.argv[1:] else " ".join(sys.argv[1:])
    try:
        doc = json.loads(raw) if raw.strip().startswith("{") else {"text": raw}
    except json.JSONDecodeError:
        doc = {"text": raw}
    text = str(doc.get("text") or doc.get("query") or "").strip()
    if not text:
        print(json.dumps({"ok": False, "status": "ABSTAIN", "reason": "texto vazio"}))
        return 3
    hit = parse_arith(text) or parse_iso_date(text)
    if hit is None:
        print(
            json.dumps(
                {
                    "ok": False,
                    "status": "ABSTAIN",
                    "reason": "sem número/data reconhecível; capital/fato ficam no léxico",
                }
            )
        )
        return 3
    print(json.dumps({"ok": True, "status": "OK", **hit}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
