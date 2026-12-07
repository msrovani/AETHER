#!/usr/bin/env python3
"""Monta o corpus de 100k do B-G2 a partir de texto real do repositório.

O gate B2 exige `n >= 100_000` átomos reais (`tests/b2_100k_gate.rs`). Sem uma
rodada doadora de 100k, o corpus é construído por chunking determinístico de
texto já versionado (docs, src, tests, examples, tools, data textual), sem
sobreposição entre chunks e com manifest de proveniência.

Uso:
  python tools/build_b2_corpus.py --out target/b2_100k --count 100000
  python tools/donor_map_embed.py --out target/b2_100k --facts target/b2_100k/facts.jsonl --device cuda
  python tools/harvest_transplant.py --jl-only --no-whiten --out target/b2_100k
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

TEXT_EXTS = {".md", ".rs", ".py", ".ps1", ".txt", ".jsonl", ".toml", ".json"}
ROOTS = ("docs", "src", "examples", "tests", "tools")


def files(repo: Path):
    for r in ROOTS:
        for p in sorted((repo / r).rglob("*")):
            if p.is_file() and p.suffix in TEXT_EXTS and p.stat().st_size < 4_000_000:
                yield p
    for p in sorted(repo.glob("*.md")):
        if p.is_file():
            yield p
    for p in sorted((repo / "data").glob("*")):
        if p.is_file() and p.suffix in TEXT_EXTS and p.stat().st_size < 4_000_000:
            yield p
    for p in sorted((repo / "data" / "rounds").rglob("facts.jsonl")):
        yield p


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=Path("target/b2_100k"))
    ap.add_argument("--count", type=int, default=100_000)
    ap.add_argument("--chunk", type=int, default=160, help="caracteres alvo por chunk")
    args = ap.parse_args()
    repo = Path(__file__).resolve().parent.parent
    args.out.mkdir(parents=True, exist_ok=True)

    chunks: list[str] = []
    seen: set[str] = set()
    per_file: dict[str, int] = {}
    for path in files(repo):
        try:
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        before = len(chunks)
        buf: list[str] = []
        buf_len = 0
        for word in text.split():
            if buf_len + len(word) + 1 > args.chunk and buf:
                c = " ".join(buf)
                if c not in seen:
                    seen.add(c)
                    chunks.append(c)
                buf, buf_len = [], 0
            buf.append(word)
            buf_len += len(word) + 1
        if buf:
            c = " ".join(buf)
            if c not in seen:
                seen.add(c)
                chunks.append(c)
        took = len(chunks) - before
        if took:
            per_file[str(path.relative_to(repo))] = took
        if len(chunks) >= args.count:
            break
    if len(chunks) < args.count:
        raise SystemExit(
            f"corpus insuficiente: {len(chunks)} < {args.count} (reduza --chunk)"
        )
    chunks = chunks[: args.count]

    facts = args.out / "facts.jsonl"
    with facts.open("w", encoding="utf-8", newline="\n") as fh:
        for c in chunks:
            fh.write(
                json.dumps(
                    {"subject": c, "relation": "corpus", "object": "b2"},
                    ensure_ascii=False,
                )
                + "\n"
            )
    sha = hashlib.sha256(facts.read_bytes()).hexdigest()
    manifest = {
        "kind": "b2_corpus_chunks",
        "count": len(chunks),
        "chunk_chars": args.chunk,
        "overlap": 0,
        "sources": per_file,
        "sha256_facts": sha,
        "note": "texto real do repo; não é rodada doadora semântica",
    }
    (args.out / "corpus_manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps({"count": len(chunks), "chunk": args.chunk, "sha256": sha}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
