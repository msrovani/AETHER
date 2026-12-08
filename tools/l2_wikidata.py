#!/usr/bin/env python3
"""L2 externo real: cadeias de 2 saltos do Wikidata (CC0).

Consulta SPARQL `?s P27 ?m . ?m P30 ?o` (país de cidadania → continente),
grava a fixture com procedência e avalia a recuperação por binding VSA.

Uso:
  python tools/l2_wikidata.py --build
  python tools/l2_wikidata.py --eval --donor C:/caminho/qwen3-embedding-0.6b --zca
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import urllib.parse
import urllib.request
from pathlib import Path

import numpy as np

_here = Path(__file__).resolve().parent
if str(_here) not in sys.path:
    sys.path.insert(0, str(_here))

from bg0_binding_probe import _fnv, build_P, phase_encode, read_f32  # noqa: E402

ENDPOINT = "https://query.wikidata.org/sparql"
QUERY = """SELECT ?s ?sLabel ?m ?mLabel ?o ?oLabel WHERE {
  ?s wdt:P27 ?m .
  ?m wdt:P30 ?o .
  SERVICE wikibase:label { bd:serviceParam wikibase:language "pt,en". }
}
LIMIT 400"""

D_BITS = 10_240
D_IN = 768
SEED = 0xDEADBEEF
R1 = "pais_de_cidadania"
R2 = "continente"


def fetch() -> list[dict]:
    uri = ENDPOINT + "?format=json&query=" + urllib.parse.quote(QUERY)
    req = urllib.request.Request(
        uri,
        headers={
            "User-Agent": "AETHER-local-research/0.6 (fixture build; offline eval)",
            "Accept": "application/sparql-results+json",
        },
    )
    with urllib.request.urlopen(req, timeout=120) as resp:  # noqa: S310
        return json.loads(resp.read().decode("utf-8"))["results"]["bindings"]


def build(path: Path) -> dict:
    rows = fetch()
    facts: set[tuple[str, str, str]] = set()
    questions: set[tuple[str, str]] = set()
    for row in rows:
        s = row["sLabel"]["value"].strip()
        m = row["mLabel"]["value"].strip()
        o = row["oLabel"]["value"].strip()
        if not s or not m or not o or s == m or m == o:
            continue
        if any(v.startswith("Q") and v[1:].isdigit() for v in (s, m, o)):
            continue
        facts.add((s, R1, m))
        facts.add((m, R2, o))
        questions.add((s, o))
    sha = hashlib.sha256(QUERY.encode()).hexdigest()
    lines = [
        json.dumps(
            {
                "kind": "l2_wikidata",
                "license": "CC0",
                "endpoint": ENDPOINT,
                "query_sha256": sha,
                "fetched": "2026-12-08",
                "relations": [R1, R2],
            },
            ensure_ascii=False,
        )
    ]
    for s, r, o in sorted(facts):
        lines.append(
            json.dumps({"kind": "fact", "subject": s, "relation": r, "object": o}, ensure_ascii=False)
        )
    for s, o in sorted(questions):
        lines.append(
            json.dumps(
                {
                    "kind": "question",
                    "subject": s,
                    "relation1": R1,
                    "relation2": R2,
                    "answer": o,
                },
                ensure_ascii=False,
            )
        )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return {"facts": len(facts), "questions": len(questions), "path": str(path)}


def load(path: Path):
    facts, questions, header = [], [], None
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        if not line.strip():
            continue
        row = json.loads(line)
        if row["kind"] == "fact":
            facts.append((row["subject"], row["relation"], row["object"]))
        elif row["kind"] == "question":
            questions.append((row["subject"], row["answer"]))
        else:
            header = row
    return header, facts, questions


def eval_fixture(path: Path, donor: str, zca: bool, shard_size: int, noise: float) -> dict:
    from sentence_transformers import SentenceTransformer

    _, facts, questions = load(path)
    terms = sorted({t for f in facts for t in f} | {q[0] for q in questions} | {q[1] for q in questions})
    model = SentenceTransformer(donor, truncate_dim=D_IN)
    emb = model.encode(terms, normalize_embeddings=True, batch_size=32)
    if zca:
        ref = read_f32(Path("target/b2_100k/emb/bank.f32")).astype(np.float64)
        mu = ref.mean(axis=0)
        cov = np.cov((ref - mu).T) + 1e-3 * np.eye(ref.shape[1])
        ev, evec = np.linalg.eigh(cov)
        W = evec @ np.diag(1.0 / np.sqrt(np.maximum(ev, 1e-12))) @ evec.T
        emb = (emb.astype(np.float64) - mu) @ W.T
        emb /= np.linalg.norm(emb, axis=1, keepdims=True)
    P1 = build_P(D_IN, D_BITS, SEED)
    P2 = build_P(D_IN, D_BITS, SEED ^ 0x9E37_79B9)
    phases = {t: phase_encode(P1, P2, e) for t, e in zip(terms, emb)}
    term_index = {t: i for i, t in enumerate(terms)}

    # Um bundle por shard de chave (S,R).
    keys = sorted({(s, r) for s, r, _ in facts})
    n_shards = max(1, (len(facts) + shard_size - 1) // shard_size)
    shards = [np.zeros(D_BITS, dtype=np.complex128) for _ in range(n_shards)]
    for s, r, o in facts:
        f = np.exp(
            1j
            * (
                np.roll(phases[s], 0)
                + np.roll(phases[r], 1)
                + np.roll(phases[o], 2)
            )
        )
        shards[_fnv(f"{s}|{r}") % n_shards] += f
    # Codebook restrito ao tipo da relação: o cleanup de `continente` compara
    # só continentes (sem confundir Egito com África).
    by_rel: dict[str, list[str]] = {}
    for _, r, o in facts:
        by_rel.setdefault(r, [])
        if o not in by_rel[r]:
            by_rel[r].append(o)
    conj_by_rel = {
        r: np.conj(np.stack([np.exp(1j * np.roll(phases[t], 2)) for t in vals]))
        for r, vals in by_rel.items()
    }

    rng = np.random.default_rng(7)

    def noisy(phase):
        if noise > 0:
            idx = rng.choice(D_BITS, size=int(noise * D_BITS), replace=False)
            phase = phase.copy()
            phase[idx] += rng.uniform(-np.pi, np.pi, size=idx.size)
        return np.exp(1j * phase)

    def recall(s, r):
        rec = shards[_fnv(f"{s}|{r}") % n_shards] * np.conj(
            noisy(np.roll(phases[s], 0) + np.roll(phases[r], 1))
        )
        cands = by_rel[r]
        return cands[int(np.argmax((conj_by_rel[r] @ rec).real / D_BITS))]

    ok1 = ok2 = 0
    for s, answer in questions:
        m = recall(s, R1)
        ok1 += int(m in {f[2] for f in facts if f[0] == s and f[1] == R1})
        ok2 += int(recall(m, R2) == answer)
    n = len(questions)
    return {
        "questions": n,
        "hop1": ok1 / n,
        "hop2": ok2 / n,
        "terms": len(terms),
        "facts": len(facts),
        "shards": n_shards,
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fixture", type=Path, default=Path("data/l2_wikidata.jsonl"))
    ap.add_argument("--build", action="store_true")
    ap.add_argument("--eval", action="store_true")
    ap.add_argument("--donor", default=os.environ.get("AETHER_DONOR", "Qwen/Qwen3-Embedding-0.6B"))
    ap.add_argument("--zca", action="store_true")
    ap.add_argument("--shard", type=int, default=16)
    ap.add_argument("--noise", type=float, default=0.0)
    args = ap.parse_args()
    if args.build:
        print(json.dumps(build(args.fixture), ensure_ascii=False))
    if args.eval:
        if not args.fixture.exists():
            print(f"falta {args.fixture}; rode --build", file=sys.stderr)
            return 2
        out = eval_fixture(args.fixture, args.donor, args.zca, args.shard, args.noise)
        print(json.dumps(out, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
