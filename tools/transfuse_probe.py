#!/usr/bin/env python3
"""Sonda Antes→Depois da transfusão CC0 (não é gate). UNKNOWN ≠ GO."""
from __future__ import annotations

import json
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CASES = [
    ("Japão", "capital", "tóquio"),
    ("Alemanha", "capital", "berlim"),
    ("Argentina", "capital", "buenos"),
    ("México", "capital", "méxico"),
    ("Itália", "capital", "roma"),
    ("Brasil", "idioma", "portugu"),
    ("França", "moeda", "euro"),
    ("Portugal", "continente", "europa"),
    ("Atlântida", "capital", None),  # deve abstain
]


def ask(subject: str, relation: str) -> dict:
    cmd = [
        "cargo",
        "run",
        "--quiet",
        "--features",
        "agent",
        "--bin",
        "aether-agent",
        "--",
        "ask",
        "--subject",
        subject,
        "--relation",
        relation,
        "--json",
    ]
    env = {**dict(**{k: v for k, v in __import__("os").environ.items()}), "AETHER_LLM": "0"}
    env["PYTHONIOENCODING"] = "utf-8"
    env["RUST_LOG"] = env.get("RUST_LOG", "off")
    p = subprocess.run(cmd, cwd=ROOT, capture_output=True, env=env, timeout=180)
    stdout = (p.stdout or b"").decode("utf-8", errors="replace")
    stderr = (p.stderr or b"").decode("utf-8", errors="replace")
    out = stdout.strip().splitlines()
    for line in reversed(out):
        line = line.strip()
        if line.startswith("{"):
            try:
                return json.loads(line)
            except json.JSONDecodeError:
                continue
    return {"raw": stdout, "err": stderr, "code": p.returncode}


def main() -> int:
    results = []
    hits = 0
    for subject, relation, expect in CASES:
        doc = ask(subject, relation)
        action = doc.get("action") or doc.get("verdict") or "?"
        answer = ""
        if isinstance(doc.get("answer"), str):
            answer = doc["answer"]
        elif isinstance(doc.get("answer"), dict):
            answer = str(doc["answer"].get("value") or "")
        # CLI JSON shape varies; also try claims
        if not answer and isinstance(doc.get("claims"), list) and doc["claims"]:
            answer = str(doc["claims"][0].get("value") or "")
        ok = False
        if expect is None:
            ok = action in ("abstain", "Abstain") or "abstain" in str(action).lower()
        else:
            ok = expect.casefold() in answer.casefold()
        hits += int(ok)
        results.append(
            {
                "subject": subject,
                "relation": relation,
                "expect": expect,
                "action": action,
                "answer": answer[:120],
                "ok": ok,
            }
        )
        print(f"{'OK' if ok else 'MISS'} {subject}|{relation} → {action} {answer[:60]!r}")

    artifact = {
        "pergunta": "transfusão Wikidata CC0 P36/P37/P38/P30 cobre capitais e fatos de país?",
        "hipotese": "após harvest live, ask responde novos países sem Act inventado; Atlântida abstém",
        "medida": f"{hits}/{len(CASES)} casos ok",
        "artefato": "target/transfuse_probe_2026-12-24.json",
        "host": "local",
        "seed": 0,
        "versao": "0.9.x",
        "decisao": "GO" if hits == len(CASES) else ("UNKNOWN" if hits > 0 else "NOGO"),
        "justificativa": "modo V: fatos CC0 no FHRR/léxico; pesos Qwen ficam sidecar",
        "autoridade": 120,
        "fetched": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "p36_rows": sum(1 for _ in Path("data/p36_capitals_cc0.jsonl").open(encoding="utf-8")),
        "country_rows": sum(1 for _ in Path("data/country_facts_cc0.jsonl").open(encoding="utf-8")),
        "results": results,
    }
    Path("target").mkdir(exist_ok=True)
    path = Path("target/transfuse_probe_2026-12-24.json")
    path.write_text(json.dumps(artifact, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"decisao={artifact['decisao']} {artifact['medida']} → {path}")
    return 0 if artifact["decisao"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
