#!/usr/bin/env python3
"""E3 externo: calibração do self-model + arrependimento de política.

Usa as decisões de recuperação do ensemble (já em cache) sobre os pares PAWS
rotulados: para cada consulta, o top-1 está correto? A confiança bruta é o
softmax dos dois melhores scores; a calibração é temperature scaling ajustada
SÓ no treino e avaliada no teste. A política guiada escolhe o limiar no treino e
é comparada à política fixa (responde sempre) e ao oráculo.

Recompensa: +1 acerto, −1 erro, 0 abstenção.
GO: ECE calibrado ≤0,10 e arrependimento guiado < fixo.

Uso:
  python tools/f4_v3_selfmodel.py --protocol-sha <sha256-do-script>
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import embed_eval as ev  # noqa: E402
import f4_v3_ensemble as ens  # noqa: E402

ECE_MAX = 0.10
EMB_CACHE = ROOT / "target" / "f4_v3_emb.npz"


def minmax_1d(x: np.ndarray) -> np.ndarray:
    lo, hi = x.min(), x.max()
    return (x - lo) / (hi - lo if hi > lo else 1.0)


def sigmoid(x: np.ndarray) -> np.ndarray:
    return 1.0 / (1.0 + np.exp(-x))


def logit(p: np.ndarray) -> np.ndarray:
    p = np.clip(p, 1e-9, 1 - 1e-9)
    return np.log(p / (1 - p))


def ece(p: np.ndarray, y: np.ndarray, bins: int = 10) -> float:
    edges = np.linspace(0.0, 1.0, bins + 1)
    total = 0.0
    for i in range(bins):
        lo, hi = edges[i], edges[i + 1]
        m = (p >= lo) & (p < hi) if i < bins - 1 else (p >= lo) & (p <= hi)
        if not m.any():
            continue
        total += m.mean() * abs(p[m].mean() - y[m].mean())
    return float(total)


def log_loss(p: np.ndarray, y: np.ndarray) -> float:
    p = np.clip(p, 1e-9, 1 - 1e-9)
    return float(-np.mean(y * np.log(p) + (1 - y) * np.log(1 - p)))


def reward(p: np.ndarray, correct: np.ndarray, thr: float) -> float:
    answer = p >= thr
    return float(np.sum(np.where(answer, np.where(correct, 1.0, -1.0), 0.0)))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="data/embed_eval_set_v2.jsonl")
    ap.add_argument("--protocol-sha", default="")
    ap.add_argument("--out", default="data/aether_e3_external.json")
    args = ap.parse_args()

    set_path = ROOT / args.set
    ev.SET_PATH = set_path
    _meta, docs, queries = ev.load_set(None)
    dataset_sha = ev.sha256_file(set_path)
    id_of = {i: d["id"] for i, d in enumerate(docs)}
    gold = [set(q["gold"]) for q in queries]

    z = np.load(EMB_CACHE)
    if str(z["sha"][0]) != dataset_sha:
        raise SystemExit("cache de embeddings de outro dataset")
    doc_vecs, q_instr = z["doc"], z["qi"]
    bm25 = ev.BM25(docs)
    S = np.vstack(
        [
            0.8 * minmax_1d(q_instr[qi] @ doc_vecs.T)
            + 0.2 * minmax_1d(ens.bm25_scores(bm25, q["q"]))
            for qi, q in enumerate(queries)
        ]
    )
    order = np.argsort(-S, axis=1)
    correct = np.array([id_of[order[qi][0]] in gold[qi] for qi in range(len(queries))], dtype=float)
    top2 = np.sort(S, axis=1)[:, -2:]
    p_base = np.exp(top2[:, 1]) / np.exp(top2).sum(axis=1)

    train = np.arange(0, len(queries), 2)
    test = np.arange(1, len(queries), 2)

    best_t, best_ll = 1.0, float("inf")
    for t in np.linspace(0.1, 5.0, 50):
        ll = log_loss(sigmoid(logit(p_base[train]) / t), correct[train])
        if ll < best_ll:
            best_ll, best_t = ll, float(t)
    p_cal = sigmoid(logit(p_base) / best_t)

    thr_grid = np.linspace(0.0, 1.0, 101)
    thr = max(thr_grid, key=lambda t: reward(p_cal[train], correct[train], t))

    fixed = reward(p_cal[test], correct[test], 0.0)
    guided = reward(p_cal[test], correct[test], thr)
    oracle = float(correct[test].sum())
    ece_raw = ece(p_base[test], correct[test])
    ece_cal = ece(p_cal[test], correct[test])
    regret_guided = oracle - guided
    regret_fixed = oracle - fixed

    doc = {
        "schema": "aether.e3_external/1",
        "dataset": args.set,
        "dataset_sha256": dataset_sha,
        "protocol_sha256": args.protocol_sha,
        "split": {"train": int(len(train)), "test": int(len(test))},
        "top1_accuracy": float(correct.mean()),
        "calibration": {
            "temperature": best_t,
            "ece_raw": round(ece_raw, 4),
            "ece_calibrated": round(ece_cal, 4),
            "log_loss_train": round(best_ll, 4),
        },
        "policy": {
            "threshold": round(float(thr), 3),
            "fixed_reward": fixed,
            "guided_reward": guided,
            "oracle_reward": oracle,
            "regret_guided": regret_guided,
            "regret_fixed": regret_fixed,
        },
        "gate": {"ece_max": ECE_MAX},
        "verdict": "GO"
        if (ece_cal <= ECE_MAX and regret_guided < regret_fixed)
        else "NO-GO",
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(doc, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
