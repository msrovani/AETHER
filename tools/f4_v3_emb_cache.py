#!/usr/bin/env python3
"""Materializa o cache de embeddings do F4 v3 (`target/f4_v3_emb.npz`).

Formato consumido por `f4_v3_rerank.py`: `doc` (n_docs × dim), `qi`
(n_queries × dim, consulta com a instrução do reranker) e `sha` (SHA-256 do
dataset, para o runner recusar cache de outro conjunto). O `q` sem instrução
não é gravado porque nenhum consumidor atual o usa.

O embedder é a ponte HTTP (`tools/embed_http.py`), nunca um modelo embutido.

Uso: python tools/f4_v3_emb_cache.py [--set data/f4_v3_gate.jsonl] [--url ...]
"""

from __future__ import annotations

import argparse
import json
import sys
import urllib.request
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import embed_eval as ev  # noqa: E402

CACHE = ROOT / "target" / "f4_v3_emb.npz"
INSTRUCT = "Given a web search query, retrieve relevant passages that answer the query"


def embed(url: str, texts: list[str]) -> np.ndarray:
    out: list[list[float]] = []
    for i in range(0, len(texts), 32):
        body = json.dumps({"texts": texts[i : i + 32]}).encode("utf-8")
        req = urllib.request.Request(
            f"{url.rstrip('/')}/embed_batch",
            data=body,
            headers={"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(req, timeout=900) as resp:
            out.extend(json.loads(resp.read())["embeddings"])
    return np.asarray(out, dtype=np.float32)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="data/f4_v3_gate.jsonl")
    ap.add_argument("--url", default="http://127.0.0.1:8788")
    args = ap.parse_args()

    set_path = ROOT / args.set
    ev.SET_PATH = set_path
    _meta, docs, queries = ev.load_set(None)
    digest = ev.sha256_file(set_path)
    doc = embed(args.url, [d["text"] for d in docs])
    qi = embed(
        args.url,
        [f"Instruct: {INSTRUCT}\nQuery: {q['q']}" for q in queries],
    )
    CACHE.parent.mkdir(parents=True, exist_ok=True)
    np.savez(CACHE, doc=doc, qi=qi, sha=np.array([digest]))
    print(
        f"cache: doc={doc.shape} qi={qi.shape} sha={digest[:12]}… "
        f"-> {CACHE.relative_to(ROOT)}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
