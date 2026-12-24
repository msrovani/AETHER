#!/usr/bin/env python3
"""D3: SPLADE (learned sparse) no gate do F4 v3.

Codifica documentos e consultas com um modelo SPLADE (masked LM),
`log1p(max_t relu(logits))`, mantém os top-k termos por texto, monta um índice
invertido esparso e ranqueia por produto esparso. Mede hit@5 por estrato no set
congelado (não ajusta nada).

Uso: python tools/f4_v3_splade.py --model <checkpoint-Apache>
Default NC recusado. Sem doador SPLADE Apache certificado neste repo: o script
exige --model explícito de licença verde. F4 permanece NO-GO.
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
from donor_license_guard import refuse_if_blocked  # noqa: E402


def encode(
    tok, model, texts: list[str], batch: int, max_len: int, topk: int
) -> list[dict[int, float]]:
    import torch

    out: list[dict[int, float]] = []
    with torch.no_grad():
        for i in range(0, len(texts), batch):
            enc = tok(
                texts[i : i + batch],
                padding=True,
                truncation=True,
                max_length=max_len,
                return_tensors="pt",
            )
            logits = model(**enc).logits
            acts = torch.relu(logits) * enc["attention_mask"].unsqueeze(-1)
            vec = torch.log1p(torch.max(acts, dim=1).values)
            for row in vec:
                vals, idx = torch.topk(row, k=min(topk, row.numel()))
                nz = vals > 0
                out.append(
                    dict(zip(idx[nz].tolist(), (v.item() for v in vals[nz])))
                )
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--model",
        default="",
        help="checkpoint Apache/MIT; vazio ou NC aborta",
    )
    ap.add_argument("--set", default="data/f4_v3_gate.jsonl")
    ap.add_argument("--out", default="data/reports/f4_v3_splade.json")
    ap.add_argument("--batch", type=int, default=16)
    ap.add_argument("--max-len", type=int, default=256)
    ap.add_argument("--topk", type=int, default=128)
    args = ap.parse_args()
    if not args.model.strip():
        raise SystemExit(
            "splade: informe --model Apache/MIT. Default naver/splade-v3 (NC-SA) foi removido."
        )
    refuse_if_blocked(args.model)

    set_path = ROOT / args.set
    ev.SET_PATH = set_path
    _meta, docs, queries = ev.load_set(None)

    from transformers import AutoModelForMaskedLM, AutoTokenizer

    tok = AutoTokenizer.from_pretrained(args.model)
    model = AutoModelForMaskedLM.from_pretrained(args.model).eval()

    t = time.time()
    dv = encode(tok, model, [d["text"] for d in docs], args.batch, args.max_len, args.topk)
    t_doc = time.time() - t
    t = time.time()
    qv = encode(tok, model, [q["q"] for q in queries], args.batch, args.max_len, args.topk)
    t_q = time.time() - t

    inv: dict[int, list[tuple[int, float]]] = {}
    for di, ds in enumerate(dv):
        for term, w in ds.items():
            inv.setdefault(term, []).append((di, w))

    hits = 0
    per_kind: dict[str, list[bool]] = {}
    misses: list[str] = []
    for qi, q in enumerate(queries):
        scores = np.zeros(len(docs))
        for term, qw in qv[qi].items():
            for di, dw in inv.get(term, ()):
                scores[di] += qw * dw
        order = np.argsort(-scores, kind="stable")[:5]
        top = {docs[i]["id"] for i in order}
        ok = bool(set(q["gold"]) & top)
        hits += ok
        per_kind.setdefault(q.get("kind", "outro"), []).append(ok)
        if not ok:
            misses.append(q["id"])

    n = len(queries)
    res = {
        "schema": "aether.f4_v3_splade/1",
        "model": args.model,
        "set": args.set,
        "set_sha256": ev.sha256_file(set_path),
        "n_docs": len(docs),
        "n_queries": n,
        "topk_terms": args.topk,
        "hit5": round(hits / n, 4),
        "per_kind": {
            k: {"n": len(v), "hit5": round(sum(v) / len(v), 4)}
            for k, v in sorted(per_kind.items())
        },
        "misses_count": len(misses),
        "latency_s": {"docs": round(t_doc, 1), "queries": round(t_q, 1)},
    }
    out = ROOT / args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(res, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(res, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
