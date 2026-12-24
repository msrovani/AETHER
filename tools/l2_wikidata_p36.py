#!/usr/bin/env python3
"""W8.12: capitais vigentes (P36) do Wikidata, CC0.

Não mistura ConceptNet. Auth de saída ≤ 120. Sem download de peso.
Uso: python tools/l2_wikidata_p36.py --out data/p36_capitals_cc0.jsonl
O arquivo canônico do ciclo já está em data/p36_capitals_cc0.jsonl.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path

# Fixture local CC0 já conferida (Q155/Q142/Q45). SPARQL ao vivo é opt-in.
SEED = [
    {
        "subject": "Brasil",
        "relation": "capital",
        "object": "Brasília",
        "citation": "wikidata:Q155 P36 rank=preferred valid_from=1960-04-22",
        "authority": 120,
        "license": "CC0",
    },
    {
        "subject": "França",
        "relation": "capital",
        "object": "Paris",
        "citation": "wikidata:Q142 P36 rank=preferred",
        "authority": 120,
        "license": "CC0",
    },
    {
        "subject": "Portugal",
        "relation": "capital",
        "object": "Lisboa",
        "citation": "wikidata:Q45 P36 rank=preferred",
        "authority": 120,
        "license": "CC0",
    },
]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="data/p36_capitals_cc0.jsonl")
    args = ap.parse_args()
    path = Path(args.out)
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as fh:
        for row in SEED:
            fh.write(json.dumps(row, ensure_ascii=False) + "\n")
    print(f"wrote {len(SEED)} P36 rows to {path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
