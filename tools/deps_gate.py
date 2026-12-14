#!/usr/bin/env python3
"""Gate da allowlist de dependências (docs/DEPENDENCY_POLICY.md).

Falha se `Cargo.toml [dependencies]` tiver uma crate direta fora de
`data/dependency_allowlist.json`. Buckets de feature vazios significam
"nenhuma crate aprovada" para aquela capacidade.

Uso: python tools/deps_gate.py
"""
from __future__ import annotations

import json
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    cargo = tomllib.loads(
        (ROOT / "Cargo.toml").read_text(encoding="utf-8-sig")
    )
    allow = json.loads(
        (ROOT / "data" / "dependency_allowlist.json").read_text(encoding="utf-8")
    )
    allowed = {
        name
        for bucket in allow.values()
        if isinstance(bucket, list)
        for name in bucket
    }
    deps = set(cargo.get("dependencies", {}).keys())
    unknown = sorted(deps - allowed)
    stale = sorted(allowed - deps)
    features = sorted(cargo.get("features", {}).keys())
    report = {
        "ok": not unknown,
        "direct_dependencies": len(deps),
        "unknown": unknown,
        "stale_allowlist": stale,
        "features": features,
    }
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0 if not unknown else 1


if __name__ == "__main__":
    sys.exit(main())
