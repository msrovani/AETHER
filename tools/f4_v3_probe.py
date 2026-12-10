#!/usr/bin/env python3
"""F4 v3 (essência): Qwen3-Embedding-0.6B no conjunto congelado v2, com teto.

Reusa o protocolo de `tools/embed_eval.py` (BM25 k1=1,2 b=0,75; cosseno; RRF
k=60; hit@5/recall@5; gate 0,974) e troca só o embedder HTTP pelo modelo local.
Nenhum documento é reescrito: o dataset v2 já tem ouro por arquivo.

Variantes declaradas ANTES de medir:
  lexical_bm25, dense_qwen3, dense_qwen3_instr, hybrid_rrf60.

Diagnóstico: rank do primeiro gold em cada sistema e teto (gold presente no
top-k) para k = 5, 10, 20, 50. Sem tuning depois de medir.

Uso:
  python tools/f4_v3_probe.py --protocol-sha <sha256-do-script>
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import embed_eval as ev  # noqa: E402

INSTRUCTION = "Given a web search query, retrieve relevant passages that answer the query"
GATE = 0.974


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="data/embed_eval_set_v2.jsonl")
    ap.add_argument("--model", default=r".vega\models\Qwen3-Embedding-0.6B")
    ap.add_argument("--dim", type=int, default=768)
    ap.add_argument("--protocol-sha", default="")
    ap.add_argument("--out", default="data/aether_f4_v3_probe.json")
    args = ap.parse_args()

    set_path = ROOT / args.set
    ev.SET_PATH = set_path
    meta, docs, queries = ev.load_set(None)
    dataset_sha = sha256_file(set_path)
    print(
        f"dataset {args.set} sha {dataset_sha[:12]}… docs={len(docs)} queries={len(queries)}",
        flush=True,
    )

    from transformers import AutoModel, AutoTokenizer

    import torch
    from zca_donor_probe import embed

    tok = AutoTokenizer.from_pretrained(args.model)
    model = AutoModel.from_pretrained(args.model, dtype=torch.float32)
    model.eval()

    doc_texts = [d["text"] for d in docs]
    q_texts = [q["q"] for q in queries]
    q_instr = [f"Instruct: {INSTRUCTION}\nQuery: {q}" for q in q_texts]

    import time

    t = time.time()
    doc_vecs = embed(doc_texts, tok, model, trunc=args.dim)
    print(f"docs embed {time.time() - t:.1f}s", flush=True)
    t = time.time()
    q_vecs = embed(q_texts, tok, model, trunc=args.dim)
    q_instr_vecs = embed(q_instr, tok, model, trunc=args.dim)
    print(f"queries embed {time.time() - t:.1f}s", flush=True)

    bm25 = ev.BM25(docs)
    lex_rank = [bm25.rank(q["q"]) for q in queries]
    dense_rank = [ev.cosine_rank(qv, doc_vecs) for qv in q_vecs]
    instr_rank = [ev.cosine_rank(qv, doc_vecs) for qv in q_instr_vecs]
    hybrid_rank = [
        ev.rrf([lex, dense]) for lex, dense in zip(lex_rank, instr_rank)
    ]

    rankings = {
        "lexical_bm25": lex_rank,
        "dense_qwen3": dense_rank,
        "dense_qwen3_instr": instr_rank,
        "hybrid_rrf60": hybrid_rank,
    }
    variants = {}
    for name, ranks in rankings.items():
        s = ev.score(queries, ranks, docs)
        variants[name] = {
            "hit5": s["hit5"],
            "recall5": s["recall5"],
            "misses": len(s["misses"]),
            "per_kind": ev.per_kind(queries, ranks, docs),
        }

    id_of = {i: d["id"] for i, d in enumerate(docs)}
    gold_sets = [set(q["gold"]) for q in queries]

    def first_rank(rank: list[int], gold: set[str]) -> int | None:
        for pos, i in enumerate(rank):
            if id_of[i] in gold:
                return pos + 1
        return None

    def ceiling(rank: list[int], gold: set[str], k: int) -> bool:
        return any(id_of[i] in gold for i in rank[:k])

    miss_ranks = {}
    for qi, q in enumerate(queries):
        miss_ranks[q["id"]] = {
            name: first_rank(rankings[name][qi], gold_sets[qi])
            for name in rankings
        }
    ceiling_dense = {
        f"k{k}": sum(ceiling(dense_rank[qi], gold_sets[qi], k) for qi in range(len(queries)))
        for k in (5, 10, 20, 50)
    }
    ceiling_bm25_20 = sum(
        ceiling(lex_rank[qi], gold_sets[qi], 20) for qi in range(len(queries))
    )
    union20 = sum(
        any(
            id_of[i] in gold_sets[qi]
            for i in set(dense_rank[qi][:20]) | set(lex_rank[qi][:20])
        )
        for qi in range(len(queries))
    )

    best_name, best_hit = max(variants.items(), key=lambda kv: kv[1]["hit5"])
    best_hit5 = best_hit["hit5"]
    doc = {
        "schema": "aether.f4_v3_probe/1",
        "dataset": args.set,
        "dataset_sha256": dataset_sha,
        "protocol_sha256": args.protocol_sha,
        "model_id": "Qwen/Qwen3-Embedding-0.6B",
        "dim": args.dim,
        "runtime": "Python 3.14 · torch 2.15.0+cpu · transformers 5.23.0",
        "n_docs": len(docs),
        "n_queries": len(queries),
        "variants_declared": list(rankings),
        "variants": variants,
        "ceiling": {
            "dense_gold_in_top": ceiling_dense,
            "bm25_gold_in_top20": ceiling_bm25_20,
            "union_bm25_dense_top20": union20,
            "n_queries": len(queries),
        },
        "miss_first_gold_rank": {
            qid: r
            for qid, r in miss_ranks.items()
            if r["dense_qwen3_instr"] is None or r["dense_qwen3_instr"] > 5
        },
        "gate": GATE,
        "best_variant": best_name,
        "best_hit5": best_hit5,
        "verdict": "GO" if best_hit5 >= GATE else "NO-GO",
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps({k: doc[k] for k in ("best_variant", "best_hit5", "gate", "verdict")}, indent=2))
    print(f"artefato: {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
