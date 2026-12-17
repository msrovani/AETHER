#!/usr/bin/env python3
"""E3 v2: recalibração pré-registrada da confiança de recuperação.

Corrige as fraquezas do v1 sem olhar o teste para escolher:
- grid de temperatura largo (0,01–10);
- três calibradores: temperatura, beta e isotônico (PAVA);
- o calibrador é escolhido por **log-loss de treino**; só ele entra no veredito;
- limiar da política também escolhido no treino.

GO: ECE do escolhido ≤0,10 **e** arrependimento guiado < fixo.
Recompensa: +1 acerto, −1 erro, 0 abstenção.

Uso:
  python tools/f4_v3_selfmodel_v2.py --protocol-sha <sha256-do-script>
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


# Custos de erro declarados ANTES da corrida (plano QUASI-QI 2026-12-16, N4).
LAMBDAS = [0.0, 0.25, 0.5, 1.0, 2.0, 4.0]


def utility(p: np.ndarray, correct: np.ndarray, thr: float, lam: float) -> tuple[float, float]:
    """(utilidade média, cobertura) de responder acima do limiar."""
    answer = p >= thr
    hits = float(np.sum(answer & (correct > 0.5)))
    wrong = float(np.sum(answer & (correct < 0.5)))
    return (hits - lam * wrong) / len(p), float(answer.mean())


def aurc(p: np.ndarray, correct: np.ndarray) -> float:
    """Área sob a curva risco–cobertura (menor é melhor)."""
    order = np.argsort(-p)
    c = correct[order] > 0.5
    hits = np.cumsum(c)
    k = np.arange(1, len(c) + 1)
    return float(np.mean(1.0 - hits / k))


def beta_fit(p: np.ndarray, y: np.ndarray, steps: int = 4000, lr: float = 0.2) -> np.ndarray:
    x = np.stack(
        [np.log(np.clip(p, 1e-6, 1)), -np.log(np.clip(1 - p, 1e-6, 1)), np.ones_like(p)],
        axis=1,
    )
    w = np.zeros(3)
    for _ in range(steps):
        q = sigmoid(x @ w)
        w -= lr * (x.T @ (q - y) / len(y))
    return w


def beta_predict(w: np.ndarray, p: np.ndarray) -> np.ndarray:
    x = np.stack(
        [np.log(np.clip(p, 1e-6, 1)), -np.log(np.clip(1 - p, 1e-6, 1)), np.ones_like(p)],
        axis=1,
    )
    return sigmoid(x @ w)


def isotonic_fit(p: np.ndarray, y: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    order = np.argsort(p)
    ps, ys = p[order], y[order]
    blocks: list[list[float]] = []  # [soma, peso, quantidade]
    for v in ys:
        blocks.append([float(v), 1.0, 1.0])
        while len(blocks) > 1 and blocks[-2][0] / blocks[-2][1] > blocks[-1][0] / blocks[-1][1]:
            b = blocks.pop()
            a = blocks.pop()
            blocks.append([a[0] + b[0], a[1] + b[1], a[2] + b[2]])
    fitted = []
    for s, w, c in blocks:
        fitted.extend([s / w] * int(c))
    return ps, np.asarray(fitted)


def isotonic_predict(ps: np.ndarray, fitted: np.ndarray, p: np.ndarray) -> np.ndarray:
    return np.interp(p, ps, fitted, left=fitted[0], right=fitted[-1])


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="data/embed_eval_set_v2.jsonl")
    ap.add_argument("--protocol-sha", default="")
    ap.add_argument("--out", default="data/aether_e3_external_v2.json")
    ap.add_argument(
        "--selective-out",
        default="",
        help="se dado, grava a curva risco-cobertura com os lambdas declarados",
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
    ytr, yte = correct[train], correct[test]
    ptr, pte = p_base[train], p_base[test]

    # Temperatura no grid largo.
    temps = np.linspace(0.01, 10.0, 400)
    lls = [log_loss(sigmoid(logit(ptr) / t), ytr) for t in temps]
    best_t = float(temps[int(np.argmin(lls))])
    cand = {
        "temperature": (sigmoid(logit(ptr) / best_t), sigmoid(logit(pte) / best_t), best_t),
    }
    w = beta_fit(ptr, ytr)
    cand["beta"] = (beta_predict(w, ptr), beta_predict(w, pte), w.tolist())
    ps, fitted = isotonic_fit(ptr, ytr)
    cand["isotonic"] = (
        isotonic_predict(ps, fitted, ptr),
        isotonic_predict(ps, fitted, pte),
        [float(ps[0]), float(ps[-1])],
    )

    models = {}
    for name, (ptr_c, pte_c, param) in cand.items():
        ll = log_loss(ptr_c, ytr)
        thr_grid = np.linspace(0.0, 1.0, 101)
        thr = max(thr_grid, key=lambda t: reward(ptr_c, ytr, t))
        guided = reward(pte_c, yte, thr)
        models[name] = {
            "param": param,
            "train_log_loss": round(ll, 4),
            "test_ece": round(ece(pte_c, yte), 4),
            "threshold": round(float(thr), 3),
            "test_reward": guided,
            "regret": float(yte.sum()) - guided,
        }
    selected = min(models, key=lambda k: models[k]["train_log_loss"])
    fixed = reward(pte, yte, 0.0)
    oracle = float(yte.sum())
    sel = models[selected]
    verdict = "GO" if (sel["test_ece"] <= ECE_MAX and sel["regret"] < oracle - fixed) else "NO-GO"

    # N4: curva seletiva do calibrador escolhido (θ e λ escolhidos no TREINO).
    if args.selective_out:
        ptr_c, pte_c, _ = cand[selected]
        thr_grid = np.linspace(0.0, 1.0, 101)
        rows = []
        for lam in LAMBDAS:
            thr = max(thr_grid, key=lambda t: utility(ptr_c, ytr, t, lam)[0])
            u_tr, cov_tr = utility(ptr_c, ytr, thr, lam)
            u_te, cov_te = utility(pte_c, yte, thr, lam)
            rows.append(
                {
                    "lambda": lam,
                    "threshold": round(float(thr), 3),
                    "train_utility": round(u_tr, 4),
                    "train_coverage": round(cov_tr, 4),
                    "test_utility": round(u_te, 4),
                    "test_coverage": round(cov_te, 4),
                }
            )
        sel_doc = {
            "schema": "aether.e3_selective/1",
            "dataset_sha256": dataset_sha,
            "protocol_sha256": args.protocol_sha,
            "calibrator": selected,
            "lambdas_declared": LAMBDAS,
            "test_aurc": round(aurc(pte_c, yte), 6),
            "test_aurc_oracle": round(aurc(yte.astype(float), yte), 6),
            "rows": rows,
        }
        sel_out = ROOT / args.selective_out
        sel_out.parent.mkdir(parents=True, exist_ok=True)
        sel_out.write_text(
            json.dumps(sel_doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )
        print(json.dumps(sel_doc, indent=2, ensure_ascii=False))

    doc = {
        "schema": "aether.e3_external/2",
        "dataset": args.set,
        "dataset_sha256": dataset_sha,
        "protocol_sha256": args.protocol_sha,
        "split": {"train": int(len(train)), "test": int(len(test))},
        "top1_accuracy": float(correct.mean()),
        "models": models,
        "selected_by_train_logloss": selected,
        "fixed_reward": fixed,
        "oracle_reward": oracle,
        "fixed_regret": oracle - fixed,
        "gate": {"ece_max": ECE_MAX},
        "verdict": verdict,
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(doc, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
