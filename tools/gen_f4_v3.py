#!/usr/bin/env python3
"""Gera o F4 v3 (A19): consultas NOVAS sobre o corpus do v2.

Contrato: `docs/F4_V3_DATASET_SPEC.md`. Este script NÃO roda modelo: monta,
valida o gold contra o corpus, divide dev/gate por DOCUMENTO de origem e grava o
manifest com os hashes. O hash de cada arquivo é o que se publica antes de
qualquer corrida.

Regras:
- corpus = o mesmo de `embed_eval.py` (docs/*.md#secao, facts, dump nsgdb);
  o dump é reconstruído do dataset v2 congelado quando `target/` não o tem;
- nenhuma consulta é cópia normalizada de uma consulta do v2;
- gold sempre existe no corpus (o `embed_eval.py` revalida no `--run`);
- split determinístico por documento de origem: 30% dev, 70% gate.

Uso: python tools/gen_f4_v3.py [--seed N] [--dev-frac 0.30]
Saída: data/f4_v3_dev.jsonl, data/f4_v3_gate.jsonl,
       data/reports/f4_v3_manifest.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import random
import re
from pathlib import Path

import embed_eval as ev

ROOT = ev.ROOT
V2 = ROOT / "data" / "embed_eval_set_v2.jsonl"
DUMP = ROOT / "target" / "f4_nsgdb_dump.jsonl"
DEV = ROOT / "data" / "f4_v3_dev.jsonl"
GATE = ROOT / "data" / "f4_v3_gate.jsonl"
MANIFEST = ROOT / "data" / "reports" / "f4_v3_manifest.json"
GATE_CFG = {"hit5": ev.GATE_HIT5, "k": ev.TOP_K, "k_rrf": ev.K_RRF}
TITLE = re.compile(r"(?m)^##\s+(.+)$")
WORD = re.compile(r"[\wÀ-ÿ][\wÀ-ÿ_-]{4,}")


def norm(s: str) -> str:
    return " ".join(s.lower().split())


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def restore_dump() -> int:
    """Reconstrói `target/f4_nsgdb_dump.jsonl` do corpus congelado do v2."""
    if DUMP.exists():
        return 0
    DUMP.parent.mkdir(parents=True, exist_ok=True)
    n = 0
    with DUMP.open("w", encoding="utf-8", newline="\n") as f:
        for line in V2.read_text(encoding="utf-8").splitlines():
            o = json.loads(line)
            if o.get("type") == "doc" and o["id"].startswith("nsgdb:"):
                f.write(
                    json.dumps(
                        {"key": o["id"][len("nsgdb:"):], "text": o["text"]},
                        ensure_ascii=False,
                    )
                    + "\n"
                )
                n += 1
    return n


def v2_queries() -> set[str]:
    out: set[str] = set()
    for line in V2.read_text(encoding="utf-8").splitlines():
        o = json.loads(line)
        if o.get("type") == "query":
            out.add(norm(o["q"]))
    return out


def gen(docs: list[dict], banned: set[str]) -> list[dict]:
    cases: list[dict] = []
    seen = set(banned)

    def add(q: str, gold: list[str], kind: str, ref: str) -> None:
        q = " ".join(q.split())
        if len(q) < 8 or norm(q) in seen:
            return
        seen.add(norm(q))
        cases.append({"q": q, "gold": gold, "kind": kind, "ref": ref})

    for d in docs:
        if not d["id"].startswith("doc:"):
            continue
        m = TITLE.search(d["text"])
        if not m:
            continue
        title = m.group(1).strip().rstrip("?")
        if 4 <= len(title) <= 90:
            add(f"O que o projeto documenta sobre {title}?", [d["id"]], "semantic", f"titulo:{d['id']}")
            add(f"Explique {title}.", [d["id"]], "semantic", f"titulo-explain:{d['id']}")
        body = d["text"][m.end():]
        sents = [s.strip() for s in re.split(r"(?<=[.!?])\s+", body) if len(s.strip()) >= 60]
        if sents:
            toks = WORD.findall(max(sents, key=len))
            if len(toks) >= 6:
                frag = " ".join(toks[:8]).lower()
                add(f"Em qual seção está escrito que {frag}?", [d["id"]], "hard", f"conteudo:{d['id']}")

    for d in docs:
        if not d["id"].startswith("fact:"):
            continue
        parts = d["text"].split()
        if len(parts) >= 3:
            subj, rel, obj = parts[0], parts[1], " ".join(parts[2:])
            add(f"Qual é a {rel} de {subj}?", [d["id"]], "semantic", f"fato-rel:{d['id']}")
            add(f"O que o projeto registra sobre {subj} e {obj}?", [d["id"]], "hard", f"fato-par:{d['id']}")

    df: dict[str, list[str]] = {}
    for d in docs:
        for t in set(ev.tokenize(d["text"])):
            df.setdefault(t, []).append(d["id"])
    for t, ids in sorted(df.items()):
        if len(ids) == 1 and len(t) >= 8 and not t.isdigit():
            # Token puro: qualquer moldura em português soma termos comuns que
            # competem com o raro no BM25 e o gold sai do top-5.
            add(t, ids, "lexical", f"token:{t}")

    by_subj: dict[str, list[str]] = {}
    for d in docs:
        if d["id"].startswith("fact:"):
            by_subj.setdefault(d["text"].split()[0], []).append(d["id"])
    for subj, ids in sorted(by_subj.items()):
        if len(ids) >= 2:
            add(f"O que se sabe sobre {subj}?", ids[:5], "hard", f"multihop:{subj}")

    return cases


def write_set(path: Path, docs: list[dict], queries: list[dict], prefix: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    meta = {
        "type": "meta",
        "protocol": "F4 v3 (A19; docs/F4_V3_DATASET_SPEC.md) — gerado por tools/gen_f4_v3.py",
        "sources": [
            "docs/*.md#secao",
            "data/agent_facts.jsonl",
            "data/facts.jsonl",
            "target/f4_nsgdb_dump.jsonl (reconstruído do corpus congelado do v2)",
        ],
        "n_docs": len(docs),
        "n_queries": len(queries),
        "gate": GATE_CFG,
    }
    with path.open("w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(meta, ensure_ascii=False) + "\n")
        for d in docs:
            f.write(json.dumps({"type": "doc", **d}, ensure_ascii=False) + "\n")
        for i, q in enumerate(queries):
            qid = f"{prefix}-{i:04d}"
            f.write(json.dumps({"type": "query", "id": qid, **q}, ensure_ascii=False) + "\n")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=lambda s: int(s, 0), default=0xF403)
    ap.add_argument("--dev-frac", type=float, default=0.30)
    args = ap.parse_args(argv)

    restored = restore_dump()
    docs = ev.build_corpus()
    ids = {d["id"] for d in docs}
    if len(ids) != len(docs):
        raise SystemExit("ids de documento duplicados no corpus")

    cases = gen(docs, v2_queries())
    for c in cases:
        for g in c["gold"]:
            if g not in ids:
                raise SystemExit(f"gold inexistente: {c['ref']} -> {g}")

    groups: dict[str, list[dict]] = {}
    for c in cases:
        src = c["ref"].split(":", 1)[1] if ":" in c["ref"] else c["ref"]
        groups.setdefault(src, []).append(c)
    keys = sorted(groups)
    random.Random(args.seed).shuffle(keys)
    n_dev = max(1, round(len(keys) * args.dev_frac))
    dev_keys = set(keys[:n_dev])
    dev = [c for k in keys if k in dev_keys for c in groups[k]]
    gate = [c for k in keys if k not in dev_keys for c in groups[k]]

    write_set(DEV, docs, dev, "v3d")
    write_set(GATE, docs, gate, "v3g")

    def strata(qs: list[dict]) -> dict:
        out: dict[str, int] = {}
        for q in qs:
            out[q["kind"]] = out.get(q["kind"], 0) + 1
        return dict(sorted(out.items()))

    manifest = {
        "schema": "aether.f4_v3_manifest/1",
        "date": "2026-12-20",
        "seed": args.seed,
        "dev_frac": args.dev_frac,
        "groups": len(groups),
        "n_docs": len(docs),
        "dump_restored": restored,
        "dev": {"n": len(dev), "strata": strata(dev), "sha256": sha256(DEV)},
        "gate": {"n": len(gate), "strata": strata(gate), "sha256": sha256(GATE)},
        "gate_cfg": GATE_CFG,
        "notes": [
            "consultas novas: nenhuma é cópia normalizada de uma consulta do v2",
            "split por documento de origem (sem documentos compartilhados entre dev e gate)",
            "todas as consultas são em português por construção (template); a lingua do documento de origem não entra no template",
        ],
    }
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)
    MANIFEST.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(manifest, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
