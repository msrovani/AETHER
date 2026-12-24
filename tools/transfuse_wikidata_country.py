#!/usr/bin/env python3
"""Transfusão: Wikidata P37/P38/P30 (idioma/moeda/continente) CC0 → JSONL.

Modo V. Auth ≤ 120. Sem pesos. Complementa P36.
"""
from __future__ import annotations

import argparse
import json
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

ENDPOINT = "https://qlever.cs.uni-freiburg.de/api/wikidata"
AUTH = 120
OUT_DEFAULT = "data/country_facts_transfuse_2026-12-24.jsonl"

# Um predicado por consulta (evita explosão cartesiana).
QUERIES = {
    "idioma": """
PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX wd: <http://www.wikidata.org/entity/>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
SELECT ?c ?cPt ?v ?vPt WHERE {{
  ?c wdt:P31/wdt:P279* wd:Q3624078 .
  ?c wdt:P37 ?v .
  ?c rdfs:label ?cPt . FILTER(lang(?cPt) = "pt")
  ?v rdfs:label ?vPt . FILTER(lang(?vPt) = "pt")
}}
LIMIT {limit}
""",
    "moeda": """
PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX wd: <http://www.wikidata.org/entity/>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
SELECT ?c ?cPt ?v ?vPt WHERE {{
  ?c wdt:P31/wdt:P279* wd:Q3624078 .
  ?c wdt:P38 ?v .
  ?c rdfs:label ?cPt . FILTER(lang(?cPt) = "pt")
  ?v rdfs:label ?vPt . FILTER(lang(?vPt) = "pt")
}}
LIMIT {limit}
""",
    "continente": """
PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX wd: <http://www.wikidata.org/entity/>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
SELECT ?c ?cPt ?v ?vPt WHERE {{
  ?c wdt:P31/wdt:P279* wd:Q3624078 .
  ?c wdt:P30 ?v .
  ?c rdfs:label ?cPt . FILTER(lang(?cPt) = "pt")
  ?v rdfs:label ?vPt . FILTER(lang(?vPt) = "pt")
}}
LIMIT {limit}
""",
}

PROP = {"idioma": "P37", "moeda": "P38", "continente": "P30"}

# Fatos pt conferidos — SEED vence live (evita FHRR/léxico com buraco → colisão).
SEED = [
    ("Brasil", "idioma", "português", "wikidata:Q155 P37"),
    ("Brasil", "moeda", "real", "wikidata:Q155 P38"),
    ("Brasil", "continente", "América do Sul", "wikidata:Q155 P30"),
    ("França", "idioma", "francês", "wikidata:Q142 P37"),
    ("França", "moeda", "euro", "wikidata:Q142 P38"),
    ("França", "continente", "Europa", "wikidata:Q142 P30"),
    ("Portugal", "idioma", "português", "wikidata:Q45 P37"),
    ("Portugal", "moeda", "euro", "wikidata:Q45 P38"),
    ("Portugal", "continente", "Europa", "wikidata:Q45 P30"),
]


def fetch(relation: str, limit: int) -> list[tuple[str, str, str, str]]:
    query = QUERIES[relation].format(limit=limit)
    uri = ENDPOINT + "?format=json&query=" + urllib.parse.quote(query)
    req = urllib.request.Request(
        uri,
        headers={
            "User-Agent": "AETHER-transfuse/0.9 (CC0 country facts; auth<=120)",
            "Accept": "application/sparql-results+json",
        },
    )
    with urllib.request.urlopen(req, timeout=120) as resp:  # noqa: S310
        doc = json.loads(resp.read().decode("utf-8"))
    rows: list[tuple[str, str, str, str]] = []
    seen: set[tuple[str, str]] = set()
    for b in doc.get("results", {}).get("bindings", []):
        country = b["cPt"]["value"].strip()
        value = b["vPt"]["value"].strip()
        qid = b["c"]["value"].rsplit("/", 1)[-1]
        if not country or not value:
            continue
        key = (country.casefold(), relation)
        if key in seen:
            continue
        seen.add(key)
        rows.append((country, relation, value, f"wikidata:{qid} {PROP[relation]}"))
    return rows


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--limit", type=int, default=200)
    ap.add_argument("--out", default=OUT_DEFAULT)
    ap.add_argument("--also-canonical", action="store_true")
    args = ap.parse_args()
    live_rows: list[tuple[str, str, str, str]] = []
    for rel in ("idioma", "moeda", "continente"):
        try:
            part = fetch(rel, args.limit)
            print(f"{rel}: {len(part)} rows")
            live_rows.extend(part)
        except Exception as e:  # noqa: BLE001
            print(f"{rel}: falhou ({e})")

    by_key: dict[tuple[str, str], tuple[str, str, str, str]] = {}
    for row in live_rows:
        by_key[(row[0].casefold(), row[1].casefold())] = row
    for row in SEED:
        by_key[(row[0].casefold(), row[1].casefold())] = row
    all_rows = sorted(by_key.values(), key=lambda t: (t[0].casefold(), t[1]))

    stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", encoding="utf-8") as fh:
        fh.write(
            json.dumps(
                {
                    "kind": "transfuse_meta",
                    "license": "CC0",
                    "authority_cap": AUTH,
                    "endpoint": ENDPOINT,
                    "source": "live+seed",
                    "fetched": stamp,
                    "count": len(all_rows),
                },
                ensure_ascii=False,
            )
            + "\n"
        )
        for subject, relation, obj, citation in all_rows:
            fh.write(
                json.dumps(
                    {
                        "subject": subject,
                        "relation": relation,
                        "object": obj,
                        "confidence": 0.95,
                        "citation": citation,
                        "authority": AUTH,
                        "lang": "pt",
                        "kind": 1,
                        "license": "CC0",
                        "source": "wikidata",
                    },
                    ensure_ascii=False,
                )
                + "\n"
            )
    print(f"wrote {len(all_rows)} → {out}")

    if args.also_canonical and all_rows:
        canon = Path("data/country_facts_cc0.jsonl")
        with canon.open("w", encoding="utf-8") as fh:
            for subject, relation, obj, citation in all_rows:
                fh.write(
                    json.dumps(
                        {
                            "subject": subject,
                            "relation": relation,
                            "object": obj,
                            "confidence": 0.95,
                            "citation": citation,
                            "authority": AUTH,
                            "lang": "pt",
                            "kind": 1,
                            "license": "CC0",
                            "source": "wikidata",
                        },
                        ensure_ascii=False,
                    )
                    + "\n"
                )
        print(f"also wrote {canon}")
    return 0 if all_rows else 1


if __name__ == "__main__":
    raise SystemExit(main())
