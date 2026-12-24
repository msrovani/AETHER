#!/usr/bin/env python3
"""Sidecar genérico de modalidade (W8) — OCR/STT/TTS/visão default-off.

Sem pesos baixados neste ciclo. Se AETHER_<P>_CMD apontar para este script,
devolve ABSTAIN honesto ou eco tipado do fixture. Auth ≤ 120. Sem rede.
"""

from __future__ import annotations

import json
import os
import sys

AUTH_CAP = 120


def main() -> int:
    raw = sys.stdin.read()
    try:
        doc = json.loads(raw) if raw.strip() else {}
    except json.JSONDecodeError as e:
        print(json.dumps({"ok": False, "error": f"json: {e}"}))
        return 2
    kind = str(doc.get("kind") or os.environ.get("AETHER_MODALITY_KIND") or "ocr")
    ref = str(doc.get("ref") or doc.get("id") or "")
    if not ref:
        print(json.dumps({"ok": False, "status": "ABSTAIN", "reason": "ref ausente", "kind": kind}))
        return 3
    # Fixture: id conhecido → texto; resto abstém (não inventa).
    if "fixture" in ref or ref.endswith(".txt"):
        text = doc.get("text") or f"[{kind}] {ref}"
        print(
            json.dumps(
                {
                    "ok": True,
                    "kind": kind,
                    "text": text,
                    "conf": 0.5,
                    "authority": min(int(doc.get("authority", 96)), AUTH_CAP),
                    "backend": "modality_sidecar_fixture",
                }
            )
        )
        return 0
    print(
        json.dumps(
            {
                "ok": False,
                "status": "ABSTAIN",
                "kind": kind,
                "reason": "sem modelo local; use fixture/*.txt ou AETHER_*_CMD real",
            }
        )
    )
    return 3


if __name__ == "__main__":
    raise SystemExit(main())
