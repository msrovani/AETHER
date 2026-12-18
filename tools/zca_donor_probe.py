#!/usr/bin/env python3
"""I5.0: Qwen3-Embedding-0.6B + ZCA no corpus externo; AUC em pares PAWS.

O ZCA é ajustado no corpus de fatos (Wikidata, 860 fatos ≥ 768 dims) e avaliado
em pares rotulados do B-G0 (paráfrase = 1). Compara com o doador de linha de
base 0,6909. Não grava em target/: o artefato vai para data/.

Uso:
  python tools/zca_donor_probe.py --limit 1000
"""

from __future__ import annotations

import argparse
import json
import time
from pathlib import Path

import numpy as np


def load_corpus(path: str) -> list[str]:
    texts: list[str] = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        o = json.loads(line)
        if o.get("kind") != "fact":
            continue
        texts.append(f'{o["subject"]} | {o["relation"]} | {o["object"]}')
    return texts


def load_pairs(path: str, limit: int) -> list[tuple[str, str, int]]:
    pairs: list[tuple[str, str, int]] = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        o = json.loads(line)
        if "paws_label" not in o:
            continue
        pairs.append((o["subject"], o["object"], int(o["paws_label"])))
        if limit and len(pairs) >= limit:
            break
    return pairs


def last_token_pool(h, mask):
    import torch

    left = mask[:, -1].sum() == mask.shape[0]
    if left:
        return h[:, -1]
    idx = mask.sum(dim=1) - 1
    return h[torch.arange(h.shape[0]), idx]


def embed(texts, tok, model, batch=16, max_len=128, trunc=768):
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
            h = model(**enc).last_hidden_state
        e = last_token_pool(h, enc["attention_mask"])[:, :trunc].float()
        e = torch.nn.functional.normalize(e, dim=1)
        out.append(e.cpu().numpy())
    return np.concatenate(out, axis=0).astype(np.float64)


def auc(scores, labels) -> float:
    s = np.asarray(scores, dtype=np.float64)
    y = np.asarray(labels, dtype=np.int64)
    n1 = int((y == 1).sum())
    n0 = int((y == 0).sum())
    if n0 == 0 or n1 == 0:
        return float("nan")
    order = np.argsort(s, kind="mergesort")
    ranks = np.empty(len(s), dtype=np.float64)
    ranks[order] = np.arange(1, len(s) + 1, dtype=np.float64)
    # ranks médios para empates
    ss = s[order]
    i = 0
    while i < len(ss):
        j = i
        while j + 1 < len(ss) and ss[j + 1] == ss[i]:
            j += 1
        if j > i:
            mean = (i + j + 2) / 2.0
            ranks[order[i : j + 1]] = mean
        i = j + 1
    return float((ranks[y == 1].sum() - n1 * (n1 + 1) / 2.0) / (n1 * n0))


def bootstrap_ci(scores, labels, rounds=500, seed=0):
    s = np.asarray(scores, dtype=np.float64)
    y = np.asarray(labels, dtype=np.int64)
    rng = np.random.default_rng(seed)
    vals = []
    n = len(s)
    for _ in range(rounds):
        idx = rng.integers(0, n, n)
        yy = y[idx]
        if yy.min() == yy.max():
            continue
        vals.append(auc(s[idx], yy))
    vals = np.asarray(vals)
    return float(np.percentile(vals, 2.5)), float(np.percentile(vals, 97.5))


def fit_zca(x, eps=1e-3):
    mu = x.mean(0)
    cov = np.cov((x - mu).T) + eps * np.eye(x.shape[1])
    evals, evecs = np.linalg.eigh(cov)
    w = evecs @ np.diag(1.0 / np.sqrt(np.maximum(evals, 1e-12))) @ evecs.T
    return mu, w


def whiten(x, mu, w):
    y = (x - mu) @ w.T
    n = np.linalg.norm(y, axis=1, keepdims=True)
    n[n == 0] = 1
    return y / n


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default=r".vega\models\Qwen3-Embedding-0.6B")
    ap.add_argument("--corpus", default="data/l2_wikidata.jsonl")
    ap.add_argument("--pairs", default="data/rounds/bg0_paws/facts.jsonl")
    ap.add_argument("--limit", type=int, default=1000)
    ap.add_argument("--dim", type=int, default=768)
    ap.add_argument("--out", default="data/aether_zca_donor.json")
    args = ap.parse_args()

    from transformers import AutoModel, AutoTokenizer

    import torch

    tok = AutoTokenizer.from_pretrained(args.model)
    model = AutoModel.from_pretrained(args.model, dtype=torch.float32)
    model.eval()

    corpus = load_corpus(args.corpus)
    pairs = load_pairs(args.pairs, args.limit)
    labels = [lab for _, _, lab in pairs]
    print(f"corpus={len(corpus)} pares={len(pairs)} dim={args.dim}", flush=True)

    t = time.time()
    c = embed(corpus, tok, model, trunc=args.dim)
    print(f"corpus embed {time.time() - t:.1f}s", flush=True)

    texts = [x for s, o, _ in pairs for x in (s, o)]
    t = time.time()
    p = embed(texts, tok, model, trunc=args.dim)
    print(f"pares embed {time.time() - t:.1f}s", flush=True)
    a = p[0::2]
    b = p[1::2]
    # Split held-out: ZCA ajustado SÓ na metade de treino (sem rótulos); AUC na
    # metade de teste. O corpus de fatos entra como referência adicional.
    half = len(pairs) // 2
    ref = np.concatenate([c, a[:half], b[:half]], axis=0)
    mu, w = fit_zca(ref)
    az = whiten(a, mu, w)
    bz = whiten(b, mu, w)

    eval_labels = labels[half:]
    raw = [float(np.dot(x, y)) for x, y in zip(a[half:], b[half:])]
    raw_auc = auc(raw, eval_labels)
    raw_lo, raw_hi = bootstrap_ci(raw, eval_labels)

    zs = [float(np.dot(x, y)) for x, y in zip(az[half:], bz[half:])]
    z_auc = auc(zs, eval_labels)
    z_lo, z_hi = bootstrap_ci(zs, eval_labels)

    # Braço supervisionado (RCA): métrica aprendida SÓ no treino a partir dos
    # pares "mesmo". Se o problema fosse só o branqueamento cego, isto sobe.
    d_train = a[:half] - b[:half]
    same = np.array(labels[:half]) == 1
    ds = d_train[same]
    if len(ds) > 10:
        cov = ds.T @ ds / len(ds) + 1e-2 * np.eye(ds.shape[1])
        m = np.linalg.inv(cov)
        rca = [-float(d @ m @ d) for d in (a[half:] - b[half:])]
        rca_auc = auc(rca, eval_labels)
        rca_lo, rca_hi = bootstrap_ci(rca, eval_labels)
    else:
        rca_auc, rca_lo, rca_hi = float("nan"), float("nan"), float("nan")

    baseline = 0.6909
    baseline_inside = z_lo <= baseline <= z_hi
    verdict = (
        "GO"
        if z_auc >= 0.73 and not baseline_inside
        else ("NO-GO" if z_auc < baseline else "INCONCLUSIVO")
    )
    doc = {
        "schema": "aether.zca_donor/1",
        "model_id": "Qwen/Qwen3-Embedding-0.6B",
        "dim": args.dim,
        "corpus": {"path": args.corpus, "facts": len(corpus)},
        "pairs": {
            "path": args.pairs,
            "n": len(pairs),
            "train": half,
            "eval": len(pairs) - half,
            "eval_positive": int(sum(eval_labels)),
            "eval_negative": int(len(eval_labels) - sum(eval_labels)),
        },
        "reference_texts": int(len(ref)),
        "auc": {
            "raw": raw_auc,
            "raw_ci95": [raw_lo, raw_hi],
            "zca": z_auc,
            "zca_ci95": [z_lo, z_hi],
            "donor_baseline": baseline,
            "baseline_inside_zca_ci": baseline_inside,
        },
        "verdict": verdict,
    }
    doc["auc"]["rca"] = rca_auc
    doc["auc"]["rca_ci95"] = [rca_lo, rca_hi]
    doc["auc"]["rca_n_train_same"] = int(same.sum())
    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    Path(args.out).write_text(
        json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(json.dumps(doc, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
