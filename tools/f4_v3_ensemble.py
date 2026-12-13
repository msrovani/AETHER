#!/usr/bin/env python3
"""F4 v3: ensemble barato de scores (dense_instr + BM25 + dense_raw).

Passo quase grátis antes de MaxSim/reranker: com as três visões já medidas,
procura pesos no **treino** (metade par das consultas) e reporta só uma vez no
**teste** (metade ímpar). Nenhum documento é reescrito; o gate 0,974 fica fixo.

Cache de embeddings em target/ (não versionado), indexado pelo SHA do dataset.

Uso:
  python tools/f4_v3_ensemble.py --protocol-sha <sha256-do-script>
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

GATE = 0.974
CACHE = ROOT / "target" / "f4_v3_emb.npz"
GRID_STEP = 0.1


def bm25_scores(bm25: ev.BM25, query: str) -> np.ndarray:
    qt = ev.Counter(ev.tokenize(query))
    out = np.zeros(bm25.n, dtype=np.float64)
    for i, tf in enumerate(bm25.toks):
        dl = sum(tf.values()) or 1
        s = 0.0
        for t, _qn in qt.items():
            if t not in tf:
                continue
            idf = bm25.idf.get(t, 0.0)
            f = tf[t]
            s += idf * f * (ev.K_BM25 + 1) / (
                f + ev.K_BM25 * (1 - ev.B_BM25 + ev.B_BM25 * dl / bm25.avgdl)
            )
        out[i] = s
    return out


def minmax_rows(x: np.ndarray) -> np.ndarray:
    lo = x.min(axis=1, keepdims=True)
    hi = x.max(axis=1, keepdims=True)
    span = np.where(hi - lo == 0, 1.0, hi - lo)
    return (x - lo) / span


def hit5(score: np.ndarray, gold: list[set[str]], id_of: dict[int, str]) -> int:
    top = np.argsort(-score, axis=1)[:, :5]
    return sum(
        1
        for qi in range(score.shape[0])
        if any(id_of[i] in gold[qi] for i in top[qi])
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="data/embed_eval_set_v2.jsonl")
    ap.add_argument("--model", default=r".vega\models\Qwen3-Embedding-0.6B")
    ap.add_argument("--dim", type=int, default=768)
    ap.add_argument("--protocol-sha", default="")
    ap.add_argument("--out", default="data/aether_f4_v3_ensemble.json")
    args = ap.parse_args()

    set_path = ROOT / args.set
    ev.SET_PATH = set_path
    _meta, docs, queries = ev.load_set(None)
    dataset_sha = ev.sha256_file(set_path)
    id_of = {i: d["id"] for i, d in enumerate(docs)}
    gold = [set(q["gold"]) for q in queries]

    from zca_donor_probe import embed  # noqa: E402

    if CACHE.exists():
        z = np.load(CACHE)
        cached_sha = str(z["sha"][0]) if "sha" in z else ""
        if cached_sha == dataset_sha:
            doc_vecs, q_raw, q_instr = z["doc"], z["q"], z["qi"]
            print("cache de embeddings reutilizado", flush=True)
        else:
            doc_vecs = None
    else:
        doc_vecs = None

    if doc_vecs is None:
        from transformers import AutoModel, AutoTokenizer

        import torch

        tok = AutoTokenizer.from_pretrained(args.model)
        model = AutoModel.from_pretrained(args.model, dtype=torch.float32)
        model.eval()
        t = time.time()
        doc_vecs = embed([d["text"] for d in docs], tok, model, trunc=args.dim)
        q_raw = embed([q["q"] for q in queries], tok, model, trunc=args.dim)
        q_instr = embed(
            [
                f"Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery: {q['q']}"
                for q in queries
            ],
            tok,
            model,
            trunc=args.dim,
        )
        CACHE.parent.mkdir(parents=True, exist_ok=True)
        np.savez(
            CACHE, doc=doc_vecs, q=q_raw, qi=q_instr, sha=np.array([dataset_sha])
        )
        print(f"embeddings {time.time() - t:.1f}s (cache em {CACHE})", flush=True)

    bm25 = ev.BM25(docs)
    S_b = np.vstack([bm25_scores(bm25, q["q"]) for q in queries])
    S_d = q_instr @ doc_vecs.T
    S_r = q_raw @ doc_vecs.T
    S_b, S_d, S_r = minmax_rows(S_b), minmax_rows(S_d), minmax_rows(S_r)

    train = np.arange(0, len(queries), 2)
    test = np.arange(1, len(queries), 2)

    best = None
    steps = int(round(1.0 / GRID_STEP))
    for i in range(steps + 1):
        for j in range(steps + 1 - i):
            k = steps - i - j
            w = (i / steps, j / steps, k / steps)
            s = w[0] * S_d + w[1] * S_b + w[2] * S_r
            tr = hit5(s[train], [gold[i2] for i2 in train], id_of)
            if best is None or tr > best[0]:
                best = (tr, w)
    tr_hits, w = best
    s = w[0] * S_d + w[1] * S_b + w[2] * S_r
    te_hits = hit5(s[test], [gold[i2] for i2 in test], id_of)

    def hits_on_test(score):
        return hit5(score[test], [gold[i2] for i2 in test], id_of)

    bm = hits_on_test(S_b)
    de = hits_on_test(S_d)
    rr = sum(
        1
        for qi in test
        if gold[qi]
        & {
            id_of[i]
            for i in ev.rrf(
                [list(np.argsort(-S_b[qi])), list(np.argsort(-S_d[qi]))]
            )[:5]
        }
    )
    n_train, n_test = len(train), len(test)
    doc = {
        "schema": "aether.f4_v3_ensemble/1",
        "dataset": args.set,
        "dataset_sha256": dataset_sha,
        "protocol_sha256": args.protocol_sha,
        "split": {"train": n_train, "test": n_test, "rule": "indice par = treino, impar = teste"},
        "views": ["dense_instr", "bm25", "dense_raw"],
        "grid_step": GRID_STEP,
        "chosen_weights": {"dense_instr": w[0], "bm25": w[1], "dense_raw": w[2]},
        "train_hit5": tr_hits / n_train,
        "test_hit5": te_hits / n_test,
        "test_baselines": {
            "dense_instr": de / n_test,
            "bm25": bm / n_test,
            "hybrid_rrf60": rr / n_test,
        },
        "gate": GATE,
        "verdict": "GO" if te_hits / n_test >= GATE else "NO-GO",
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(doc, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
