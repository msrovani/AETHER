#!/usr/bin/env python3
"""P1: gera o codebook semântico do PLH a partir do doador de embedding.

Reproduz a ordem de atribuição de ids do `PlhIndex` (primeira aparição:
sujeito, relação, objeto; teto N_ENT=64 / N_VERB=16) e grava fases de D=160
dimensões para os rótulos que cabem. Fora do núcleo: é um artefato T2.

Uso:
  python tools/plh_codebook.py
"""
from __future__ import annotations

import json
from pathlib import Path

import numpy as np

N_ENT = 64
N_VERB = 16
D = 160

ROOT = Path(__file__).resolve().parents[1]
MODEL = ROOT / ".vega" / "models" / "Qwen3-Embedding-0.6B"
FACTS = ROOT / "data" / "l2_wikidata.jsonl"
OUT = ROOT / "data" / "aether_plh_codebook.json"


def load_facts(path: Path) -> list[tuple[str, str, str]]:
    facts = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        o = json.loads(line)
        if o.get("kind") == "fact":
            facts.append((o["subject"], o["relation"], o["object"]))
    return facts


def assigned_labels(facts, ent_cap, verb_cap):
    ent: dict[str, int] = {}
    verb: dict[str, int] = {}
    rev_ent: list[str] = []
    rev_verb: list[str] = []

    def take(label, ids, rev, cap):
        if label in ids:
            return
        if len(rev) >= cap:
            return
        ids[label] = len(rev)
        rev.append(label)

    for s, r, o in facts:
        take(s, ent, rev_ent, ent_cap)
        take(r, verb, rev_verb, verb_cap)
        take(o, ent, rev_ent, ent_cap)
    return rev_ent, rev_verb


def embed(texts, batch=16, max_len=128, trunc=768):
    import torch
    from transformers import AutoModel, AutoTokenizer

    tok = AutoTokenizer.from_pretrained(str(MODEL))
    model = AutoModel.from_pretrained(str(MODEL), dtype=torch.float32)
    model.eval()
    out = []
    for i in range(0, len(texts), batch):
        enc = tok(texts[i : i + batch], padding=True, truncation=True, max_length=max_len, return_tensors="pt")
        with torch.no_grad():
            h = model(**enc).last_hidden_state
        mask = enc["attention_mask"]
        idx = mask.sum(dim=1) - 1
        e = h[torch.arange(h.shape[0]), idx][:, :trunc].float()
        e = torch.nn.functional.normalize(e, dim=1)
        out.append(e.numpy())
    return np.concatenate(out, axis=0)


def to_phases(vec: np.ndarray) -> list[float]:
    """Projeção determinística par a par: fase = atan2(v[2j+1], v[2j])."""
    if vec.shape[0] < 2 * D:
        vec = np.pad(vec, (0, 2 * D - vec.shape[0]))
    return [float(np.arctan2(vec[2 * j + 1], vec[2 * j])) for j in range(D)]


def main() -> int:
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("--ent-cap", type=int, default=N_ENT)
    ap.add_argument("--verb-cap", type=int, default=N_VERB)
    ap.add_argument("--out", type=Path, default=OUT)
    args = ap.parse_args()
    facts = load_facts(FACTS)
    ents, verbs = assigned_labels(facts, args.ent_cap, args.verb_cap)
    print(f"fatos={len(facts)} entidades={len(ents)} verbos={len(verbs)}", flush=True)
    ev = embed(ents)
    vv = embed(verbs)
    doc = {
        "schema": "aether.plh_codebook/1",
        "era": "Qwen/Qwen3-Embedding-0.6B",
        "dim": D,
        "entities": [{"label": l, "phases": to_phases(ev[i])} for i, l in enumerate(ents)],
        "verbs": [{"label": l, "phases": to_phases(vv[i])} for i, l in enumerate(verbs)],
    }
    args.out.write_text(json.dumps(doc, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"codebook: {args.out} ({args.out.stat().st_size} B)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
