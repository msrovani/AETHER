#!/usr/bin/env python3
"""F4 v3: pseudo-relevance feedback (PRF) sobre os embeddings em cache.

O ensemble está a 1 hit do gate. PRF é o seletor clássico que ainda não foi
testado: expande a consulta com o centróide dos melhores documentos (denso) e/ou
com termos deles (BM25), re-ranqueia e mede.

β e k são escolhidos na metade de **treino** e reportados uma vez na metade de
**teste**. Sem novo modelo, sem reescrever documento, gate 0,974 fixo.

Uso:
  python tools/f4_v3_prf.py --protocol-sha <sha256-do-script>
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

GATE = 0.974
CACHE = ROOT / "target" / "f4_v3_emb.npz"


def bm25_scores_tokens(bm25: ev.BM25, tokens: list[str]) -> np.ndarray:
    qt = ev.Counter(tokens)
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


def hit5(score: np.ndarray, gold: list[set[str]], id_of: dict[int, str], idx) -> int:
    top = np.argsort(-score, axis=1)[:, :5]
    return sum(
        1 for qi in idx if any(id_of[i] in gold[qi] for i in top[qi])
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="data/embed_eval_set_v2.jsonl")
    ap.add_argument("--protocol-sha", default="")
    ap.add_argument("--out", default="data/aether_f4_v3_prf.json")
    args = ap.parse_args()

    set_path = ROOT / args.set
    ev.SET_PATH = set_path
    _meta, docs, queries = ev.load_set(None)
    dataset_sha = ev.sha256_file(set_path)
    id_of = {i: d["id"] for i, d in enumerate(docs)}
    gold = [set(q["gold"]) for q in queries]

    z = np.load(CACHE)
    if str(z["sha"][0]) != dataset_sha:
        raise SystemExit("cache de embeddings de outro dataset")
    doc_vecs, q_instr = z["doc"], z["qi"]
    bm25 = ev.BM25(docs)

    B = np.vstack([ens.bm25_scores(bm25, q["q"]) for q in queries])
    D = q_instr @ doc_vecs.T
    Bn, Dn = ens.minmax_rows(B), ens.minmax_rows(D)
    S = 0.8 * Dn + 0.2 * Bn

    train = np.arange(0, len(queries), 2)
    test = np.arange(1, len(queries), 2)
    base_test = hit5(S, gold, id_of, test) / len(test)

    points = []
    for k in (3, 5):
        for beta in (0.25, 0.5, 0.75, 1.0):
            # Denso: centróide dos top-k.
            q_exp = q_instr.copy()
            for qi in range(len(queries)):
                top = np.argsort(-S[qi])[:k]
                v = q_instr[qi] + beta * doc_vecs[top].mean(axis=0)
                q_exp[qi] = v / (np.linalg.norm(v) or 1.0)
            Dex = q_exp @ doc_vecs.T
            Sex = 0.8 * ens.minmax_rows(Dex) + 0.2 * Bn
            points.append(
                {
                    "family": "dense_prf",
                    "k": k,
                    "beta": beta,
                    "train": hit5(Sex, gold, id_of, train) / len(train),
                    "test": hit5(Sex, gold, id_of, test) / len(test),
                }
            )
            # BM25: termos mais informativos dos top-k.
            Bex = np.zeros_like(B)
            for qi in range(len(queries)):
                toks = ev.tokenize(queries[qi]["q"])
                for d in np.argsort(-S[qi])[:k]:
                    tf = bm25.toks[d]
                    extra = sorted(
                        tf.items(), key=lambda kv: -(kv[1] * bm25.idf.get(kv[0], 0.0))
                    )[:3]
                    toks += [t for t, _ in extra]
                Bex[qi] = bm25_scores_tokens(bm25, toks)
            Sex2 = 0.8 * Dn + 0.2 * ens.minmax_rows(Bex)
            points.append(
                {
                    "family": "bm25_prf",
                    "k": k,
                    "beta": 0.0,
                    "train": hit5(Sex2, gold, id_of, train) / len(train),
                    "test": hit5(Sex2, gold, id_of, test) / len(test),
                }
            )

    best = max(points, key=lambda p: (p["train"], -p["test"]))
    doc = {
        "schema": "aether.f4_v3_prf/1",
        "dataset": args.set,
        "dataset_sha256": dataset_sha,
        "protocol_sha256": args.protocol_sha,
        "split": {"train": int(len(train)), "test": int(len(test))},
        "baseline_ensemble_test_hit5": round(base_test, 4),
        "points": points,
        "selected_by_train": best,
        "gate": GATE,
        "verdict": "GO" if best["test"] >= GATE else "NO-GO",
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(
        json.dumps(
            {
                "baseline_test": doc["baseline_ensemble_test_hit5"],
                "selected": best,
                "verdict": doc["verdict"],
            },
            indent=2,
            ensure_ascii=False,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
