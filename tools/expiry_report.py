#!/usr/bin/env python3
"""Avalia se a dependência de um gerador externo "expirou".

Lê três artefatos JSON (um por linha de pesquisa) e aplica os critérios de
`docs/LLM_EDGE_ABLATION.md` §3. Ausência = PENDENTE (nunca "expirou").

  target/aether_e1_abd.json        {"candidates_before", "candidates_after",
                                     "accuracy_before", "accuracy_after"}
  target/aether_e2_binding.json    {"candidates_before", "candidates_after",
                                     "false_act"}
  target/aether_e3_selfmodel.json  {"ece", "regret", "regret_fixed"}

Uso: python tools/expiry_report.py [--dir target] [--json]
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

# O console do Windows pode ser cp1252: não deixe um "−" derrubar o relatório.
try:
    sys.stdout.reconfigure(encoding="utf-8")
except (AttributeError, OSError):
    pass

MIN_GAIN = 0.30  # queda mínima de candidatos
MAX_ECE = 0.10


def load(path: Path) -> dict | None:
    if not path.exists():
        return None
    try:
        return json.loads(path.read_text(encoding="utf-8-sig"))
    except json.JSONDecodeError:
        return None


def e1(d: dict | None) -> tuple[str, str]:
    if not d:
        return "PENDENTE", "sem artefato"
    gain = 1.0 - d["candidates_after"] / max(d["candidates_before"], 1e-12)
    ok = gain >= MIN_GAIN and d["accuracy_after"] >= d["accuracy_before"]
    return ("EXPIRA" if ok else "NÃO EXPIRA", f"candidatos −{gain:.0%}, acerto {d['accuracy_before']:.3f}→{d['accuracy_after']:.3f}")


def e2(d: dict | None) -> tuple[str, str]:
    if not d:
        return "PENDENTE", "sem artefato"
    gain = 1.0 - d["candidates_after"] / max(d["candidates_before"], 1e-12)
    ok = gain >= MIN_GAIN and d["false_act"] == 0
    return ("EXPIRA" if ok else "NÃO EXPIRA", f"candidatos −{gain:.0%}, falso-act {d['false_act']}")


def e3(d: dict | None) -> tuple[str, str]:
    if not d:
        return "PENDENTE", "sem artefato"
    ok = d["ece"] <= MAX_ECE and d["regret"] < d["regret_fixed"]
    return ("EXPIRA" if ok else "NÃO EXPIRA", f"ECE {d['ece']:.3f}, arrependimento {d['regret']:.3f} < {d['regret_fixed']:.3f}?")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dir", type=Path, default=Path("target"))
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()
    rows = {
        "E1_abd": e1(load(args.dir / "aether_e1_abd.json")),
        "E2_binding": e2(load(args.dir / "aether_e2_binding.json")),
        "E3_selfmodel": e3(load(args.dir / "aether_e3_selfmodel.json")),
    }
    expired = all(v[0] == "EXPIRA" for v in rows.values())
    if args.json:
        print(json.dumps({"rows": rows, "expired": expired}, ensure_ascii=False))
    else:
        for k, (state, detail) in rows.items():
            print(f"  {k:<14} {state:<10} {detail}")
        print(f"  dependência do gerador: {'EXPIRA' if expired else 'NÃO EXPIRA (ainda)'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
