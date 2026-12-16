#!/usr/bin/env python3
"""Sonda semantica real com Qwen3-Embedding-0.6B (era candidata, autoridade <=120).

Mede vizinho mais proximo no espaco de embedding de 768d (MRL) sobre o corpus
L2, sem instrucao (sonda neutra):
  * pessoa -> pais citado;
  * pessoa -> continente (o alvo de 2 saltos);
  * pais -> continente (1 salto).

Nao e gate e nao declara GO: e a sonda B6 (docs/BACKLOG_2026-12-15.md).

Uso: python tools/embed_probe.py --limit 100
"""
from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from embed_server import DEFAULT_DIM, MODEL_PATH, NATIVE_DIM, embed, load  # noqa: E402


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--facts", type=Path, default=Path("data/l2_wikidata.jsonl"))
    ap.add_argument("--limit", type=int, default=100)
    ap.add_argument("--dim", type=int, default=DEFAULT_DIM)
    args = ap.parse_args()

    people: dict[str, set[str]] = {}
    continent_of: dict[str, set[str]] = {}
    for line in args.facts.read_text(encoding="utf-8").splitlines():
        try:
            fact = json.loads(line)
        except json.JSONDecodeError:
            continue
        if fact.get("kind") != "fact":
            continue
        if fact["relation"] == "pais_de_cidadania":
            people.setdefault(fact["subject"], set()).add(fact["object"])
        elif fact["relation"] == "continente":
            continent_of.setdefault(fact["subject"], set()).add(fact["object"])

    rows: list[tuple[str, str, str]] = []
    for person, countries in sorted(people.items()):
        conts = {c for country in countries for c in continent_of.get(country, ())}
        if len(conts) == 1:
            rows.append((person, sorted(countries)[0], next(iter(conts))))
        if len(rows) >= args.limit:
            break
    if not rows:
        print(json.dumps({"ok": False, "error": "sem linhas resolviveis"}))
        return 1

    tokenizer, model = load()
    labels = sorted({row[2] for row in rows})
    t0 = time.perf_counter()
    person_v = embed(tokenizer, model, [row[0] for row in rows], args.dim)
    country_v = embed(tokenizer, model, [row[1] for row in rows], args.dim)
    continent_v = embed(tokenizer, model, labels, args.dim)
    elapsed = time.perf_counter() - t0

    country_pick = (person_v @ country_v.T).argmax(dim=1)
    continent_pick = (person_v @ continent_v.T).argmax(dim=1)
    country_continent_pick = (country_v @ continent_v.T).argmax(dim=1)
    n = len(rows)
    country_hits = sum(1 for i, row in enumerate(rows) if rows[int(country_pick[i])][1] == row[1])
    continent_hits = sum(1 for i, row in enumerate(rows) if labels[int(continent_pick[i])] == row[2])
    cc_hits = sum(1 for i, row in enumerate(rows) if labels[int(country_continent_pick[i])] == row[2])
    unique_countries = len({row[1] for row in rows})
    texts = 2 * n + len(labels)

    print(
        json.dumps(
            {
                "ok": True,
                "model": str(MODEL_PATH),
                "era": "candidate",
                "authority_cap": 120,
                "native_dim": NATIVE_DIM,
                "dim": args.dim,
                "n_people": n,
                "countries": unique_countries,
                "continents": labels,
                "person_to_country_acc": round(country_hits / n, 4),
                "person_to_continent_acc": round(continent_hits / n, 4),
                "country_to_continent_acc": round(cc_hits / n, 4),
                "chance_country": round(1.0 / unique_countries, 4),
                "chance_continent": round(1.0 / len(labels), 4),
                "ms_per_text": round(elapsed * 1000.0 / max(texts, 1), 3),
            },
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
