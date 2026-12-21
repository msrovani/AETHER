#!/usr/bin/env python3
"""F4 v3: reranker cross-encoder Qwen3 sobre candidatos do ensemble.

Receita oficial do snapshot: prefixo de sistema + `<Instruct>/<Query>/<Document>`
+ sufixo de assistente; score = P(yes) sobre `log_softmax([no, yes])` no último
logit. O conjunto de candidatos é escolhido por **teto declarado antes de medir**:
o menor K ∈ {5,10,15,20} cujo top-K do ensemble contém o gold para pelo menos
139/142 consultas (o número do gate). Se nenhum, K=20.

Nenhum documento é reescrito; gate 0,974 fixo.

Uso:
  python tools/f4_v3_rerank.py --protocol-sha <sha256-do-script> [--queries N]
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import embed_eval as ev  # noqa: E402

GATE = 0.974
EMB_CACHE = ROOT / "target" / "f4_v3_emb.npz"
PREFIX = (
    '<|im_start|>system\nJudge whether the Document meets the requirements based on the '
    'Query and the Instruct provided. Note that the answer can only be "yes" or "no".'
    "<|im_end|>\n<|im_start|>user\n"
)
SUFFIX = "<|im_end|>\n<|im_start|>assistant\n thinking\n\n</think>\n\n"
INSTRUCT = "Given a web search query, retrieve relevant passages that answer the query"
MAX_LEN = 512
WEIGHTS = {"dense_instr": 0.8, "bm25": 0.2}


def bm25_scores(bm25: ev.BM25, query: str) -> np.ndarray:
    qt = ev.Counter(ev.tokenize(query))
    out = np.zeros(bm25.n, dtype=np.float64)
    for i, tf in enumerate(bm25.toks):
        dl = sum(tf.values()) or 1
        s = 0.0
        for t in qt:
            if t not in tf:
                continue
            idf = bm25.idf.get(t, 0.0)
            f = tf[t]
            s += idf * f * (ev.K_BM25 + 1) / (
                f + ev.K_BM25 * (1 - ev.B_BM25 + ev.B_BM25 * dl / bm25.avgdl)
            )
        out[i] = s
    return out


def minmax(x: np.ndarray) -> np.ndarray:
    lo, hi = x.min(), x.max()
    return (x - lo) / (hi - lo if hi > lo else 1.0)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="data/embed_eval_set_v2.jsonl")
    ap.add_argument("--model", default=r".vega\models\Qwen3-Reranker-0.6B")
    ap.add_argument("--queries", type=int, default=0, help="0 = todas (para medir custo)")
    ap.add_argument("--protocol-sha", default="")
    ap.add_argument("--out", default="data/aether_f4_v3_rerank.json")
    ap.add_argument("--device", default="cpu", help="cpu | cuda")
    ap.add_argument(
        "--pool-source",
        choices=["ensemble", "bm25"],
        default="ensemble",
        help="ranking que define o pool de candidatos",
    )
    args = ap.parse_args()

    set_path = ROOT / args.set
    ev.SET_PATH = set_path
    _meta, docs, queries = ev.load_set(None)
    dataset_sha = ev.sha256_file(set_path)
    id_of = {i: d["id"] for i, d in enumerate(docs)}
    gold = [set(q["gold"]) for q in queries]

    z = np.load(EMB_CACHE)
    if str(z["sha"][0]) != dataset_sha:
        raise SystemExit("cache pooled de outro dataset")
    doc_vecs, q_instr = z["doc"], z["qi"]
    bm25 = ev.BM25(docs)
    if args.pool_source == "bm25":
        S = np.vstack([bm25_scores(bm25, q["q"]) for q in queries])
    else:
        S = np.vstack(
            [
                WEIGHTS["dense_instr"] * minmax(q_instr[qi] @ doc_vecs.T)
                + WEIGHTS["bm25"] * minmax(bm25_scores(bm25, q["q"]))
                for qi, q in enumerate(queries)
            ]
        )
    order = np.argsort(-S, axis=1)
    ceiling = {k: sum(1 for qi in range(len(queries)) if gold[qi] & {id_of[i] for i in order[qi][:k]}) for k in (5, 10, 15, 20)}
    need = int(np.ceil(GATE * len(queries)))
    k = next((kk for kk in (5, 10, 15, 20) if ceiling[kk] >= need), 20)

    from transformers import AutoModelForCausalLM, AutoTokenizer

    import torch

    torch.set_num_threads(int(os.environ.get("AETHER_RERANK_THREADS", "8")))
    tok = AutoTokenizer.from_pretrained(args.model, padding_side="left")
    model = AutoModelForCausalLM.from_pretrained(args.model, dtype=torch.float32)
    model = model.eval().to(args.device)
    prefix_tokens = tok.encode(PREFIX, add_special_tokens=False)
    suffix_tokens = tok.encode(SUFFIX, add_special_tokens=False)
    true_id = tok.convert_tokens_to_ids("yes")
    false_id = tok.convert_tokens_to_ids("no")

    nq = args.queries if args.queries > 0 else len(queries)
    pairs = []
    owner = []
    for qi in range(nq):
        for i in order[qi][:k]:
            pairs.append(
                f"<Instruct>: {INSTRUCT}\n<Query>: {queries[qi]['q']}\n<Document>: {docs[i]['text']}"
            )
            owner.append((qi, int(i)))
    print(f"pares={len(pairs)} k={k} ceiling={ceiling} protocol={args.protocol_sha[:12]}…", flush=True)

    t = time.time()
    scores = np.zeros(len(pairs), dtype=np.float64)
    # Agrupa por comprimento: padding deixa de ser ditado pelo documento mais
    # longo do lote. A ordem é restaurada pelo índice original.
    lens = [len(tok(p, add_special_tokens=False)["input_ids"]) for p in pairs]
    order_idx = sorted(range(len(pairs)), key=lambda i: lens[i])
    for start in range(0, len(order_idx), 8):
        idxs = order_idx[start : start + 8]
        enc = tok(
            [pairs[i] for i in idxs],
            padding=True,
            truncation="longest_first",
            return_attention_mask=True,
            max_length=MAX_LEN - len(prefix_tokens) - len(suffix_tokens),
        )
        ids = [prefix_tokens + e + suffix_tokens for e in enc["input_ids"]]
        enc = tok.pad({"input_ids": ids}, padding=True, return_tensors="pt", max_length=MAX_LEN)
        enc = {k: v.to(args.device) for k, v in enc.items()}
        with torch.no_grad():
            logits = model(**enc).logits[:, -1, :]
        two = torch.stack([logits[:, false_id], logits[:, true_id]], dim=1)
        two = torch.nn.functional.log_softmax(two, dim=1)
        vals = two[:, 1].exp().cpu().numpy()
        for pos, i in enumerate(idxs):
            scores[i] = vals[pos]
        if start % 160 == 0:
            done = start
            eta = (time.time() - t) / max(done, 1) * (len(pairs) - done)
            print(f"  {done}/{len(pairs)} ({time.time() - t:.0f}s, ETA {eta:.0f}s)", flush=True)
    elapsed = time.time() - t

    by_query: dict[int, list[tuple[float, int]]] = {}
    for s, (qi, i) in zip(scores, owner):
        by_query.setdefault(qi, []).append((float(s), i))
    hits = 0
    misses = []
    for qi in range(nq):
        ranked = sorted(by_query.get(qi, []), key=lambda x: (-x[0], x[1]))
        top5 = {id_of[i] for _, i in ranked[:5]}
        if gold[qi] & top5:
            hits += 1
        else:
            misses.append(queries[qi]["id"])
    ens_hits = sum(1 for qi in range(nq) if gold[qi] & {id_of[i] for i in order[qi][:5]})

    doc = {
        "schema": "aether.f4_v3_rerank/1",
        "dataset": args.set,
        "dataset_sha256": dataset_sha,
        "protocol_sha256": args.protocol_sha,
        "model_id": "Qwen/Qwen3-Reranker-0.6B",
        "instruction": INSTRUCT,
        "max_len": MAX_LEN,
        "ensemble_weights": WEIGHTS,
        "pool_source": args.pool_source,
        "candidates": {"k": k, "ceiling": ceiling, "need": need, "pairs": len(pairs)},
        "n_queries": nq,
        "ensemble_hit5": round(ens_hits / nq, 4),
        "rerank_hit5": round(hits / nq, 4),
        "misses": len(misses),
        "miss_ids": misses,
        "gate": GATE,
        "verdict": "GO" if hits / nq >= GATE else "NO-GO",
        "elapsed_s": round(elapsed, 1),
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps({k2: doc[k2] for k2 in ("ensemble_hit5", "rerank_hit5", "misses", "verdict", "elapsed_s")}, indent=2))
    print(f"artefato: {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
