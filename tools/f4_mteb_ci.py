#!/usr/bin/env python3
"""IC por consulta (bootstrap) das tarefas de retrieval do MTEB-BR.

O `mteb` agrega o main_score a partir do `pytrec_eval.RelevanceEvaluator`,
que devolve ndcg_cut_10 POR CONSULTA. Este script intercepta essa chamada,
guarda os valores por consulta, reamostra consultas com reposição e reporta
média + IC 95% (percentil). Também registra estatísticas do corpus/qrels
visíveis no run.

Uso: python tools/f4_mteb_ci.py --task BRTaxQAR --model bm25s
Acumula em data/reports/f4_mteb_ci.json (uma entrada por tarefa × modelo).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "data" / "reports" / "f4_mteb_ci.json"
METRIC = "ndcg_cut_10"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--task", required=True)
    ap.add_argument("--model", required=True)
    ap.add_argument("--draws", type=int, default=10_000)
    ap.add_argument("--seed", type=int, default=0xF403)
    ap.add_argument(
        "--batch",
        type=int,
        default=0,
        help="batch do encode (0 = default do mteb; use 4-8 para caber em 6 GB)",
    )
    args = ap.parse_args()

    import pytrec_eval

    captures: list[dict] = []
    Orig = pytrec_eval.RelevanceEvaluator

    class Capture:
        def __init__(self, qrels, measures):
            self._qrels = qrels
            self._inner = Orig(qrels, measures)

        def evaluate(self, run):
            res = self._inner.evaluate(run)
            captures.append({"per_query": res, "qrels": self._qrels, "run": run})
            return res

    pytrec_eval.RelevanceEvaluator = Capture

    sys.path.insert(0, str(ROOT / "tools"))
    import mteb_pt.register  # noqa: F401
    import mteb

    task = mteb.get_task(args.task)
    model = mteb.get_model(args.model)
    # "always": sem isso o cache do mteb devolve o agregado e o pytrec_eval
    # (onde os scores por consulta existem) nem é chamado.
    encode_kwargs = {"batch_size": args.batch} if args.batch > 0 else None
    mteb.evaluate(
        model, tasks=[task], overwrite_strategy="always", encode_kwargs=encode_kwargs
    )

    cap = next((c for c in captures if c["per_query"] and METRIC in next(iter(c["per_query"].values()), {})), None)
    if cap is None:
        raise SystemExit(f"sem captura de {METRIC} para {args.task}/{args.model}")

    pq = cap["per_query"]
    vals = np.array([v[METRIC] for v in pq.values() if METRIC in v])
    n = len(vals)
    rng = np.random.default_rng(args.seed)
    boot = np.empty(args.draws)
    for i in range(args.draws):
        boot[i] = vals[rng.integers(0, n, n)].mean()
    lo, hi = np.percentile(boot, [2.5, 97.5])
    rel = [sum(1 for v in d.values() if v > 0) for d in cap["qrels"].values()] or [0]
    docs = max((len(d) for d in cap["run"].values()), default=0)

    res = {
        "task": args.task,
        "model": args.model,
        "n_queries": n,
        "mean_ndcg_at_10": round(float(vals.mean()), 5),
        "ci95": [round(float(lo), 5), round(float(hi), 5)],
        "relevant_per_query": {
            "min": int(min(rel)),
            "max": int(max(rel)),
            "mean": round(float(np.mean(rel)), 2),
        },
        "docs_scored_max_per_query": docs,
        "draws": args.draws,
        "seed": args.seed,
    }
    data = (
        json.loads(OUT.read_text(encoding="utf-8"))
        if OUT.exists()
        else {"schema": "aether.f4_mteb_ci/1", "runs": []}
    )
    data["runs"].append(res)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(res, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
