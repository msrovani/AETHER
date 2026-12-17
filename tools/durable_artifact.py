#!/usr/bin/env python3
"""Promove um artefato de `target/` para `data/` com sidecar `.meta.json`.

O invariante do projeto é evidência durável: `data/` + `.meta.json` + hash.
`target/` não é aceite (`docs/QUASI_QI_PLANO_2026-12-16.md` §3, item 7).

Uso:
  python tools/durable_artifact.py target/e1_threshold_probe.json \
      --name aether_e1_threshold_probe.json --note "sonda N6 (nao promove)"
"""
from __future__ import annotations

import argparse
import hashlib
import json
import platform
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

try:
    sys.stdout.reconfigure(encoding="utf-8")
except (AttributeError, OSError):
    pass


def head() -> str:
    try:
        out = subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            capture_output=True,
            text=True,
            timeout=10,
            check=False,
        )
        return out.stdout.strip() or "unknown"
    except (OSError, subprocess.SubprocessError):
        return "unknown"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("src", type=Path)
    ap.add_argument("--name", default=None, help="nome no destino (default: o do src)")
    ap.add_argument("--dir", type=Path, default=Path("data"))
    ap.add_argument("--note", default="")
    ap.add_argument("--authority", type=int, default=120)
    args = ap.parse_args()

    if not args.src.exists():
        print(f"erro: {args.src} nao existe", file=sys.stderr)
        return 1
    raw = args.src.read_bytes()
    dst = args.dir / (args.name or args.src.name)
    args.dir.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(raw)
    meta = {
        "schema": "aether.artifact.meta/1",
        "artifact": dst.name,
        "sha256": hashlib.sha256(raw).hexdigest(),
        "source": str(args.src).replace("\\", "/"),
        "date": datetime.now(timezone.utc).strftime("%Y-%m-%d"),
        "host": platform.node() or "unknown",
        "head": head(),
        "authority": args.authority,
        "note": args.note,
    }
    meta_path = dst.with_suffix(".meta.json")
    meta_path.write_text(json.dumps(meta, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{dst} ({len(raw)} B) + {meta_path.name} sha256={meta['sha256'][:12]}…")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
