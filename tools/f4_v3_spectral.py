#!/usr/bin/env python3
"""I5.0: temperamento espectral (SpecTemp) + métricas alternativas no PAWS.

Em vez do ZCA fixo (`Λ^{-1/2}`), varre `Λ^{-α}` com α ∈ {0; 0,25; 0,5; 0,75; 1}
— α é escolhido no **treino**, junto com a métrica (cosseno, L1, Canberra), e o
teste é reportado uma vez. Split held-out, sem tuning no teste.

Referência do branqueamento: corpus de fatos + metade de treino dos pares,
sem rótulos. Gate: AUC ≥0,73 com IC95 excluindo 0,6909.

Uso:
  python tools/f4_v3_spectral.py --protocol-sha <sha256-do-script> [--limit 1000]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import zca_donor_probe as zd  # noqa: E402

CACHE = ROOT / "target" / "paws_emb.npz"
BASELINE = 0.6909
GATE = 0.73


def spectral(ref: np.ndarray, alpha: float, eps: float = 1e-3) -> tuple[np.ndarray, np.ndarray]:
    mu = ref.mean(0)
    cov = np.cov((ref - mu).T) + eps * np.eye(ref.shape[1])
    evals, evecs = np.linalg.eigh(cov)
    w = evecs @ np.diag(1.0 / np.maximum(evals, 1e-12) ** alpha) @ evecs.T
    return mu, w


def apply(x: np.ndarray, mu: np.ndarray, w: np.ndarray) -> np.ndarray:
    y = (x - mu) @ w.T
    n = np.linalg.norm(y, axis=1, keepdims=True)
    n[n == 0] = 1
    return y / n


def sim(a: np.ndarray, b: np.ndarray, metric: str) -> np.ndarray:
    if metric == "cos":
        return np.sum(a * b, axis=1)
    diff = np.abs(a - b)
    if metric == "l1":
        return -diff.sum(axis=1)
    return -(diff / (np.abs(a) + np.abs(b) + 1e-9)).sum(axis=1)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--pairs", default="data/rounds/bg0_paws/facts.jsonl")
    ap.add_argument("--corpus", default="data/l2_wikidata.jsonl")
    ap.add_argument("--model", default=r".vega\models\Qwen3-Embedding-0.6B")
    ap.add_argument("--limit", type=int, default=1000)
    ap.add_argument("--dim", type=int, default=768)
    ap.add_argument("--protocol-sha", default="")
    ap.add_argument("--out", default="data/aether_f4_v3_spectral.json")
    args = ap.parse_args()

    corpus = zd.load_corpus(args.corpus)
    pairs = zd.load_pairs(args.pairs, args.limit)
    labels = [lab for _, _, lab in pairs]

    if CACHE.exists():
        z = np.load(CACHE)
        if int(z["limit"]) == args.limit and int(z["dim"]) == args.dim:
            p = z["pairs"]
            c = z["corpus"]
            print("cache de embeddings reutilizado", flush=True)
        else:
            p = None
    else:
        p = None
    if p is None:
        from transformers import AutoModel, AutoTokenizer

        import torch

        tok = AutoTokenizer.from_pretrained(args.model)
        model = AutoModel.from_pretrained(args.model, dtype=torch.float32)
        model.eval()
        texts = [x for s, o, _ in pairs for x in (s, o)]
        p = zd.embed(texts, tok, model, trunc=args.dim)
        c = zd.embed(corpus, tok, model, trunc=args.dim)
        CACHE.parent.mkdir(parents=True, exist_ok=True)
        np.savez(CACHE, pairs=p, corpus=c, limit=args.limit, dim=args.dim)
    a = p[0::2]
    b = p[1::2]
    half = len(pairs) // 2
    ref = np.concatenate([c, a[:half], b[:half]], axis=0)

    points = []
    for alpha in (0.0, 0.25, 0.5, 0.75, 1.0):
        mu, w = spectral(ref, alpha)
        az = apply(a, mu, w)
        bz = apply(b, mu, w)
        for metric in ("cos", "l1", "canberra"):
            s = sim(az, bz, metric)
            train = zd.auc(s[:half], labels[:half])
            test = zd.auc(s[half:], labels[half:])
            lo, hi = zd.bootstrap_ci(s[half:], labels[half:], rounds=300)
            points.append(
                {
                    "alpha": alpha,
                    "metric": metric,
                    "train_auc": round(float(train), 4),
                    "test_auc": round(float(test), 4),
                    "ci95": [round(float(lo), 4), round(float(hi), 4)],
                    "baseline_inside_ci": bool(lo <= BASELINE <= hi),
                }
            )
    best = max(points, key=lambda q: q["train_auc"])
    go = best["test_auc"] >= GATE and not best["baseline_inside_ci"]
    doc = {
        "schema": "aether.f4_v3_spectral/1",
        "protocol_sha256": args.protocol_sha,
        "model_id": "Qwen/Qwen3-Embedding-0.6B",
        "dim": args.dim,
        "pairs": {"n": len(pairs), "train": half, "eval": len(pairs) - half},
        "reference_texts": int(ref.shape[0]),
        "selection": "melhor AUC de TREINO entre 15 pontos; teste reportado uma vez",
        "best": best,
        "points": points,
        "baseline": BASELINE,
        "gate": GATE,
        "verdict": "GO" if go else "NO-GO",
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps({"best": best, "verdict": doc["verdict"]}, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
