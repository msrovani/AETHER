#!/usr/bin/env python3
"""D4: ColBERT (late interaction) como rerank no gate do F4 v3.

Codifica o corpus e uma AMOSTRA declarada de consultas com um modelo ColBERT
(pylate), pontua por MaxSim apenas sobre o pool top-P do BM25 e compara com o
próprio BM25 na mesma amostra. Não ajusta o set.

Uso: python tools/f4_v3_colbert.py --model lightonai/mLateOn --queries 300
Default Apache; jina-colbert-v2 (NC) é recusado. F4 permanece NO-GO.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import embed_eval as ev  # noqa: E402
from donor_license_guard import refuse_if_blocked  # noqa: E402


def maxsim(q: np.ndarray, d: np.ndarray) -> float:
    sim = q @ d.T
    return float(sim.max(axis=1).sum())


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default="lightonai/mLateOn")
    ap.add_argument("--set", default="data/f4_v3_gate.jsonl")
    ap.add_argument("--out", default="data/reports/f4_v3_colbert.json")
    ap.add_argument("--queries", type=int, default=300, help="amostra uniforme declarada")
    ap.add_argument("--pool", type=int, default=20, help="candidatos top-P do BM25")
    ap.add_argument("--batch", type=int, default=8)
    ap.add_argument("--device", default="cpu", help="cpu | cuda")
    ap.add_argument("--trust-remote-code", action="store_true")
    args = ap.parse_args()
    refuse_if_blocked(args.model)

    set_path = ROOT / args.set
    ev.SET_PATH = set_path
    _meta, docs, queries = ev.load_set(None)
    n_all = len(queries)
    stride = max(1, n_all // args.queries)
    sample = queries[::stride][: args.queries]

    from pylate import models

    t = time.time()
    model = models.ColBERT(
        model_name_or_path=args.model,
        device=args.device,
        trust_remote_code=args.trust_remote_code,
    )
    doc_emb = model.encode(
        [d["text"] for d in docs],
        is_query=False,
        batch_size=args.batch,
        show_progress_bar=False,
        device=args.device,
    )
    t_doc = time.time() - t
    t = time.time()
    q_emb = model.encode(
        [q["q"] for q in sample],
        is_query=True,
        batch_size=args.batch,
        show_progress_bar=False,
        device=args.device,
    )
    t_q = time.time() - t

    bm25 = ev.BM25(docs)
    id_of = [d["id"] for d in docs]
    rr_hits = 0
    bm25_hits = 0
    for qi, q in enumerate(sample):
        gold = set(q["gold"])
        pool = bm25.rank(q["q"])[: args.pool]
        if gold & {id_of[i] for i in pool[:5]}:
            bm25_hits += 1
        scored = [(maxsim(q_emb[qi], doc_emb[i]), i) for i in pool]
        scored.sort(key=lambda x: (-x[0], x[1]))
        if gold & {id_of[i] for _, i in scored[:5]}:
            rr_hits += 1

    n = len(sample)
    res = {
        "schema": "aether.f4_v3_colbert/1",
        "model": args.model,
        "set": args.set,
        "set_sha256": ev.sha256_file(set_path),
        "n_docs": len(docs),
        "n_queries_sample": n,
        "sample_stride": stride,
        "pool": args.pool,
        "bm25_hit5_sample": round(bm25_hits / n, 4),
        "colbert_rerank_hit5": round(rr_hits / n, 4),
        "latency_s": {"docs": round(t_doc, 1), "queries": round(t_q, 1)},
        "note": "amostra uniforme determinística; pool top-P do BM25; MaxSim token-a-token",
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(res, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(res, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
