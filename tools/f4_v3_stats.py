#!/usr/bin/env python3
"""Bootstrap pareado das diferenças entre sistemas do F4 v3 (D2).

Reconstrói o indicador de hit@5 por consulta a partir dos `misses` de um
artefato do `embed_eval.py --run`, reamostra consultas com reposição (pareado,
mesmo índice para os dois sistemas) e reporta Δhit@5 com IC 95% e p bicaudal.

Uso: python tools/f4_v3_stats.py [--eval data/reports/f4_v3_bge_m3_eval.json]
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
PAIRS = [
    ("hybrid_rrf60", "lexical_bm25"),
    ("hybrid_rrf60", "embed_minilm"),
    ("embed_minilm", "lexical_bm25"),
]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--eval", default="data/reports/f4_v3_bge_m3_eval.json")
    ap.add_argument("--set", default="data/f4_v3_gate.jsonl")
    ap.add_argument("--draws", type=int, default=10_000)
    ap.add_argument("--seed", type=int, default=0xF403)
    args = ap.parse_args()

    ev = json.loads((ROOT / args.eval).read_text(encoding="utf-8"))
    ids = [
        o["id"]
        for o in map(json.loads, (ROOT / args.set).read_text(encoding="utf-8").splitlines())
        if o.get("type") == "query"
    ]
    n = len(ids)
    hits = {}
    for name, s in ev["systems"].items():
        miss = set(s.get("misses") or [])
        hits[name] = np.array([0.0 if q in miss else 1.0 for q in ids])

    rng = np.random.default_rng(args.seed)
    pairs = {}
    for a, b in PAIRS:
        d = hits[a] - hits[b]
        boot = np.empty(args.draws)
        for i in range(args.draws):
            sample = rng.integers(0, n, n)
            boot[i] = d[sample].mean()
        lo, hi = np.percentile(boot, [2.5, 97.5])
        p = min(1.0, 2.0 * min(float((boot <= 0).mean()), float((boot >= 0).mean())))
        pairs[f"{a} - {b}"] = {
            "delta_hit5": round(float(d.mean()), 4),
            "ci95": [round(float(lo), 4), round(float(hi), 4)],
            "p_bilateral": round(p, 4),
        }

    res = {
        "schema": "aether.f4_v3_stats/1",
        "eval": args.eval,
        "set": args.set,
        "n_queries": n,
        "draws": args.draws,
        "seed": args.seed,
        "hit5": {k: round(float(v.mean()), 4) for k, v in hits.items()},
        "pairs": pairs,
        "note": "bootstrap pareado por consulta; IC 95% percentil; p bicaudal = 2*min(P(Δ≤0), P(Δ≥0))",
    }
    out = ROOT / "data" / "reports" / "f4_v3_stats.json"
    out.write_text(json.dumps(res, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(res, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
