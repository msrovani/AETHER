#!/usr/bin/env python3
"""Transfusão W8.12: Wikidata P36 (capitais) CC0 → JSONL do agente.

Modo V do inventário: conhecimento estruturado, não pesos.
Auth de saída ≤ 120. Sem doador NC. Sem reabrir F4.

Uso:
  python tools/transfuse_wikidata_p36.py --live
  python tools/transfuse_wikidata_p36.py --live --limit 200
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
OUT_DEFAULT = "data/p36_capitals_transfuse_2026-12-24.jsonl"

# Estados soberanos (Q3624078) com capital vigente P36; rótulos pt.
QUERY = """
PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX wd: <http://www.wikidata.org/entity/>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
SELECT ?c ?cPt ?cap ?capPt WHERE {{
  ?c wdt:P31/wdt:P279* wd:Q3624078 .
  ?c wdt:P36 ?cap .
  ?c rdfs:label ?cPt . FILTER(lang(?cPt) = "pt")
  ?cap rdfs:label ?capPt . FILTER(lang(?capPt) = "pt")
}}
LIMIT {limit}
"""

# Fallback offline se a rede falhar (já conferido no ciclo).
# SEED pt conferido (Wikidata P36). Live QLever funde por cima; SEED vence conflito.
# Lista ampliada: QLever 429 não pode apagar o piso do ciclo.
SEED = [
    ("Brasil", "Brasília", "wikidata:Q155 P36"),
    ("França", "Paris", "wikidata:Q142 P36"),
    ("Portugal", "Lisboa", "wikidata:Q45 P36"),
    ("Alemanha", "Berlim", "wikidata:Q183 P36"),
    ("Itália", "Roma", "wikidata:Q38 P36"),
    ("Espanha", "Madri", "wikidata:Q29 P36"),
    ("Argentina", "Buenos Aires", "wikidata:Q414 P36"),
    ("Japão", "Tóquio", "wikidata:Q17 P36"),
    ("Canadá", "Ottawa", "wikidata:Q16 P36"),
    ("México", "Cidade do México", "wikidata:Q96 P36"),
    ("Chile", "Santiago", "wikidata:Q298 P36"),
    ("Colômbia", "Bogotá", "wikidata:Q739 P36"),
    ("Peru", "Lima", "wikidata:Q419 P36"),
    ("Uruguai", "Montevidéu", "wikidata:Q77 P36"),
    ("Paraguai", "Assunção", "wikidata:Q733 P36"),
    ("Bolívia", "Sucre", "wikidata:Q750 P36"),
    ("Equador", "Quito", "wikidata:Q736 P36"),
    ("Venezuela", "Caracas", "wikidata:Q717 P36"),
    ("Reino Unido", "Londres", "wikidata:Q145 P36"),
    ("Estados Unidos", "Washington, D.C.", "wikidata:Q30 P36"),
    ("China", "Pequim", "wikidata:Q148 P36"),
    ("Índia", "Nova Déli", "wikidata:Q668 P36"),
    ("Rússia", "Moscou", "wikidata:Q159 P36"),
    ("África do Sul", "Pretória", "wikidata:Q258 P36"),
    ("Egito", "Cairo", "wikidata:Q79 P36"),
    ("Nigéria", "Abuja", "wikidata:Q1033 P36"),
    ("Austrália", "Camberra", "wikidata:Q408 P36"),
    ("Nova Zelândia", "Wellington", "wikidata:Q664 P36"),
    ("Coreia do Sul", "Seul", "wikidata:Q884 P36"),
    ("Indonésia", "Jacarta", "wikidata:Q252 P36"),
    ("Turquia", "Ancara", "wikidata:Q43 P36"),
    ("Grécia", "Atenas", "wikidata:Q41 P36"),
    ("Suécia", "Estocolmo", "wikidata:Q34 P36"),
    ("Noruega", "Oslo", "wikidata:Q20 P36"),
    ("Polônia", "Varsóvia", "wikidata:Q36 P36"),
    ("Bélgica", "Bruxelas", "wikidata:Q31 P36"),
    ("Países Baixos", "Amsterdã", "wikidata:Q55 P36"),
    ("Suíça", "Berna", "wikidata:Q39 P36"),
    ("Áustria", "Viena", "wikidata:Q40 P36"),
    ("Irlanda", "Dublin", "wikidata:Q27 P36"),
]


def fetch_live(limit: int) -> list[tuple[str, str, str]]:
    query = QUERY.format(limit=limit)
    uri = ENDPOINT + "?format=json&query=" + urllib.parse.quote(query)
    req = urllib.request.Request(
        uri,
        headers={
            "User-Agent": "AETHER-transfuse/0.9 (CC0 P36 harvest; auth<=120)",
            "Accept": "application/sparql-results+json",
        },
    )
    with urllib.request.urlopen(req, timeout=120) as resp:  # noqa: S310
        doc = json.loads(resp.read().decode("utf-8"))
    rows: list[tuple[str, str, str]] = []
    seen: set[tuple[str, str]] = set()
    for b in doc.get("results", {}).get("bindings", []):
        country = b["cPt"]["value"].strip()
        capital = b["capPt"]["value"].strip()
        qid = b["c"]["value"].rsplit("/", 1)[-1]
        if not country or not capital:
            continue
        key = (country.casefold(), "capital")
        if key in seen:
            continue
        seen.add(key)
        rows.append((country, capital, f"wikidata:{qid} P36"))
    return rows


def write_jsonl(path: Path, rows: list[tuple[str, str, str]], source: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    with path.open("w", encoding="utf-8") as fh:
        meta = {
            "kind": "transfuse_meta",
            "license": "CC0",
            "relation": "capital",
            "authority_cap": AUTH,
            "endpoint": ENDPOINT if source == "live" else "seed",
            "source": source,
            "fetched": stamp,
            "count": len(rows),
        }
        fh.write(json.dumps(meta, ensure_ascii=False) + "\n")
        for subject, obj, citation in rows:
            fh.write(
                json.dumps(
                    {
                        "subject": subject,
                        "relation": "capital",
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


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--live", action="store_true", help="SPARQL ao vivo (QLever)")
    ap.add_argument("--limit", type=int, default=250)
    ap.add_argument("--out", default=OUT_DEFAULT)
    ap.add_argument(
        "--also-canonical",
        action="store_true",
        help="também grava data/p36_capitals_cc0.jsonl (sem meta)",
    )
    args = ap.parse_args()
    source = "seed"
    rows: list[tuple[str, str, str]]
    if args.live:
        try:
            live = fetch_live(args.limit)
            source = "live+seed"
        except Exception as e:  # noqa: BLE001 — falha fechada → seed
            print(f"live falhou ({e}); usando SEED")
            live = []
            source = "seed"
    else:
        live = []
        source = "seed"

    # SEED sempre vence em conflito (rótulos pt conferidos do ciclo).
    by_key: dict[str, tuple[str, str, str]] = {}
    for subject, capital, citation in live:
        by_key[subject.casefold()] = (subject, capital, citation)
    for subject, capital, citation in SEED:
        by_key[subject.casefold()] = (subject, capital, citation)
    rows = sorted(by_key.values(), key=lambda t: t[0].casefold())

    out = Path(args.out)
    write_jsonl(out, rows, source)
    print(f"wrote {len(rows)} P36 rows ({source}) → {out}")

    if args.also_canonical:
        canon = Path("data/p36_capitals_cc0.jsonl")
        with canon.open("w", encoding="utf-8") as fh:
            for subject, obj, citation in rows:
                fh.write(
                    json.dumps(
                        {
                            "subject": subject,
                            "relation": "capital",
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
        print(f"also wrote canonical {canon} ({len(rows)} rows)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
