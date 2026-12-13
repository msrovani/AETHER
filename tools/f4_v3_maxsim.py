#!/usr/bin/env python3
"""F4 v3: MaxSim (late interaction) como seletor sobre a união top20.

Para consulta Q = [q_1..q_m] e documento D = [d_1..d_n] (vetores contínuos):
    MaxSim(Q, D) = Σ_i max_j cos(q_i, d_j)

Reusa o Qwen3-Embedding-0.6B local e a união BM25+dense top20 (teto medido:
140/142). Nenhum documento é reescrito; o gate 0,974 fica fixo.
Cache de embeddings por token em target/ (não versionado).

Uso:
  python tools/f4_v3_maxsim.py --protocol-sha <sha256-do-script>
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
CACHE = ROOT / "target" / "f4_v3_tokens.npz"
EMB_CACHE = ROOT / "target" / "f4_v3_emb.npz"
DOC_MAX = 192
QUERY_MAX = 64
TOPK = 20


def embed_tokens(texts, tok, model, batch=16, max_len=128, trunc=768):
    import torch

    out = []
    for i in range(0, len(texts), batch):
        enc = tok(
            texts[i : i + batch],
            padding=True,
            truncation=True,
            max_length=max_len,
            return_tensors="pt",
        )
        with torch.no_grad():
            h = model(**enc).last_hidden_state.float()[:, :, :trunc]
        mask = enc["attention_mask"]
        h = torch.nn.functional.normalize(h, dim=2)
        for b in range(h.shape[0]):
            n = int(mask[b].sum())
            out.append(h[b, :n].cpu().numpy())
    return out


def pack(mats: list[np.ndarray]) -> tuple[np.ndarray, np.ndarray]:
    return np.concatenate(mats, axis=0), np.array([m.shape[0] for m in mats], dtype=np.int64)


def unpack(flat: np.ndarray, lens: np.ndarray) -> list[np.ndarray]:
    out = []
    off = 0
    for n in lens:
        n = int(n)
        out.append(flat[off : off + n])
        off += n
    return out


def maxsim(q: np.ndarray, d: np.ndarray) -> float:
    # q: m×D, d: n×D  ->  Σ_i max_j q_i·d_j
    return float((q @ d.T).max(axis=1).sum())


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="data/embed_eval_set_v2.jsonl")
    ap.add_argument("--model", default=r".vega\models\Qwen3-Embedding-0.6B")
    ap.add_argument("--dim", type=int, default=768)
    ap.add_argument("--protocol-sha", default="")
    ap.add_argument("--out", default="data/aether_f4_v3_maxsim.json")
    args = ap.parse_args()

    set_path = ROOT / args.set
    ev.SET_PATH = set_path
    _meta, docs, queries = ev.load_set(None)
    dataset_sha = ev.sha256_file(set_path)
    id_of = {i: d["id"] for i, d in enumerate(docs)}
    gold = [set(q["gold"]) for q in queries]

    from transformers import AutoModel, AutoTokenizer

    import torch

    if CACHE.exists():
        z = np.load(CACHE)
        doc_tok = unpack(z["doc_flat"], z["doc_lens"])
        q_tok = unpack(z["q_flat"], z["q_lens"])
        print("cache de tokens reutilizado", flush=True)
    else:
        tok = AutoTokenizer.from_pretrained(args.model)
        model = AutoModel.from_pretrained(args.model, dtype=torch.float32)
        model.eval()
        t = time.time()
        doc_tok = embed_tokens(
            [d["text"] for d in docs], tok, model, max_len=DOC_MAX, trunc=args.dim
        )
        q_tok = embed_tokens(
            [q["q"] for q in queries], tok, model, max_len=QUERY_MAX, trunc=args.dim
        )
        df, dl = pack(doc_tok)
        qf, ql = pack(q_tok)
        CACHE.parent.mkdir(parents=True, exist_ok=True)
        np.savez(CACHE, doc_flat=df, doc_lens=dl, q_flat=qf, q_lens=ql, sha=np.array([dataset_sha]))
        print(f"tokens {time.time() - t:.1f}s (cache em {CACHE})", flush=True)

    # Visões pooled para montar a união top20.
    z = np.load(EMB_CACHE)
    if str(z["sha"][0]) != dataset_sha:
        raise SystemExit("cache pooled de outro dataset; rode f4_v3_ensemble.py de novo")
    doc_vecs, q_instr = z["doc"], z["qi"]
    bm25 = ev.BM25(docs)
    lex_rank = [bm25.rank(q["q"]) for q in queries]
    dense_rank = [list(np.argsort(-(q_instr[qi] @ doc_vecs.T))) for qi in range(len(queries))]

    t = time.time()
    hits = 0
    misses = []
    cand_total = 0
    for qi, q in enumerate(queries):
        cand = sorted(set(dense_rank[qi][:TOPK]) | set(lex_rank[qi][:TOPK]))
        cand_total += len(cand)
        scored = [(maxsim(q_tok[qi], doc_tok[i]), i) for i in cand]
        scored.sort(key=lambda x: (-x[0], x[1]))
        top5 = {id_of[i] for _, i in scored[:5]}
        if gold[qi] & top5:
            hits += 1
        else:
            misses.append(q["id"])
    elapsed = time.time() - t
    n = len(queries)
    doc = {
        "schema": "aether.f4_v3_maxsim/1",
        "dataset": args.set,
        "dataset_sha256": dataset_sha,
        "protocol_sha256": args.protocol_sha,
        "model_id": "Qwen/Qwen3-Embedding-0.6B",
        "dim": args.dim,
        "doc_max_len": DOC_MAX,
        "query_max_len": QUERY_MAX,
        "candidates": {"union_top": TOPK, "mean": round(cand_total / n, 2)},
        "hit5": round(hits / n, 4),
        "misses": len(misses),
        "miss_ids": misses,
        "baselines": {
            "dense_instr": 0.9366,
            "ensemble_test_half": 0.9718,
            "ceiling_union20": "140/142",
        },
        "gate": GATE,
        "verdict": "GO" if hits / n >= GATE else "NO-GO",
        "elapsed_s": round(elapsed, 2),
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps({k: doc[k] for k in ("hit5", "misses", "gate", "verdict", "elapsed_s")}, indent=2))
    print(f"artefato: {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
