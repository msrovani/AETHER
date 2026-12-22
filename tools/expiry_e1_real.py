#!/usr/bin/env python3
"""E1 em tarefa real: L2 Wikidata + gerador externo (Qwen) ou mock.

Protocolo congelado em 2026-12-21 (antes da corrida):

- mesmos fatos/perguntas e split 70/30 de `tools/hybrid_ablation.py`;
- K candidatos por pergunta, revelados em ordem;
- baseline `vote`: consome K candidatos e responde a pluralidade (empate: o
  primeiro visto). É o custo de quem não tem verificador;
- AETHER `verify`: consome 1..K até um candidato ser verificado pela memória
  (algum país de cidadania do sujeito presente na memória está no continente);
  sem verificação, abstém;
- acerto GLOBAL: abstenção conta como erro (não infla precisão);
- E1 GO: `candidatos(AETHER) <= 0,7 * K` E `acerto(AETHER) >= acerto(vote)`.

Isto NÃO declara `--real-tasks`: a declaração é do host.

Uso:
  python tools/expiry_e1_real.py --generator mock
  python tools/expiry_e1_real.py --generator qwen \
      --model C:/Users/msrov/.cache/aether-donor/qwen2.5-1.5b-instruct \
      --limit 20 --out data/real/aether_e1_abd.json
"""
from __future__ import annotations

import argparse
import hashlib
import json
import platform
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hybrid_ablation import MockGen, QwenGen, parse_continent, split_facts  # noqa: E402
from l2_wikidata import R1, R2, load  # noqa: E402


def head() -> str:
    try:
        return subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            capture_output=True, text=True, timeout=10, check=False,
        ).stdout.strip() or "unknown"
    except (OSError, subprocess.SubprocessError):
        return "unknown"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fixture", type=Path, default=Path("data/l2_wikidata.jsonl"))
    ap.add_argument("--generator", choices=("mock", "qwen"), default="mock")
    ap.add_argument("--mock-acc", type=float, default=0.6)
    ap.add_argument("--model", default="")
    ap.add_argument("--k", type=int, default=10)
    ap.add_argument("--seeds", type=int, default=1)
    ap.add_argument("--limit", type=int, default=200)
    ap.add_argument("--out", type=Path, default=Path("target/aether_e1_real.json"))
    args = ap.parse_args()

    _, facts, questions = load(args.fixture)
    mem, held = split_facts(facts, 0.70)
    held_set = set(held)
    mem_set = set(mem)
    continents = sorted({o for _, r, o in facts if r == R2})
    answers = dict(questions)

    country: dict[str, list[str]] = {}
    for s, r, o in facts:
        if r == R1:
            country.setdefault(s, []).append(o)

    open_q = []
    for s, ans in questions:
        ms = country.get(s, [])
        if not ms:
            continue
        if (s, R1, ms[0]) in held_set or (ms[0], R2, ans) in held_set:
            open_q.append((s, ans))
    open_q = open_q[: args.limit]

    if args.generator == "qwen" and not args.model:
        print("--generator qwen exige --model", file=sys.stderr)
        return 2
    shared_gen = QwenGen(args.model) if args.generator == "qwen" else None

    tot = {"base_c": 0, "base_ok": 0, "ae_c": 0, "ae_res": 0, "ae_ok": 0, "ae_false": 0, "n": 0}
    for seed in range(args.seeds):
        rng = np.random.default_rng(seed)
        gen = (
            MockGen(answers, continents, args.mock_acc, rng)
            if args.generator == "mock"
            else shared_gen
        )
        for s, ans in open_q:
            raw = gen.candidates(s, args.k)
            cands = [parse_continent(c, continents) for c in raw]

            counts: dict[str, int] = {}
            for c in cands:
                if c:
                    counts[c] = counts.get(c, 0) + 1
            base_ans = max(counts.items(), key=lambda kv: kv[1])[0] if counts else None

            mem_countries = [m for m in country.get(s, []) if (s, R1, m) in mem_set]
            ae_ans, ae_pos = None, args.k
            for pos, c in enumerate(cands, start=1):
                if c is None:
                    continue
                if any((mm, R2, c) in mem_set for mm in mem_countries):
                    ae_ans, ae_pos = c, pos
                    break

            tot["base_c"] += args.k
            tot["base_ok"] += int(base_ans == ans)
            tot["ae_c"] += ae_pos
            if ae_ans is not None:
                tot["ae_res"] += 1
                tot["ae_ok"] += int(ae_ans == ans)
                tot["ae_false"] += int(ae_ans != ans)
            tot["n"] += 1

    n = max(tot["n"], 1)
    before = tot["base_c"] / n
    after = tot["ae_c"] / n
    doc = {
        "candidates_before": round(before, 6),
        "candidates_after": round(after, 6),
        "accuracy_before": round(tot["base_ok"] / n, 6),
        "accuracy_after": round(tot["ae_ok"] / n, 6),
        "generator": args.generator,
        "k": args.k,
        "seeds": args.seeds,
        "n": tot["n"],
        "aether_resolved": tot["ae_res"],
        "aether_false_act": tot["ae_false"],
        "aether_precision_resolved": round(tot["ae_ok"] / max(tot["ae_res"], 1), 6),
        "gain_candidates": round(1.0 - after / max(before, 1e-12), 6),
        "e1_go": bool(
            1.0 - after / max(before, 1e-12) >= 0.30
            and tot["ae_ok"] / n >= tot["base_ok"] / n
        ),
        "note": (
            "E1 real: baseline consome K; AETHER consome ate verificar; "
            "acerto global (abstencao = erro). Nao declara --real-tasks."
        ),
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    raw = (json.dumps(doc, indent=2, ensure_ascii=False) + "\n").encode("utf-8")
    args.out.write_bytes(raw)
    meta = {
        "sha256": hashlib.sha256(raw).hexdigest(),
        "host": platform.node(),
        "head": head(),
        "authority": 120,
        "generator": args.generator,
        "kind": "sonda E1 real (nao gate)",
    }
    args.out.with_suffix(".meta.json").write_text(
        json.dumps(meta, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(json.dumps(doc, indent=2, ensure_ascii=False))
    print(f"artefato: {args.out} (+ .meta.json)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
