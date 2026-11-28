"""Gate de claims (G-CLAIM) — a prosa dos docs não pode divergir do código.

Falha (exit 1) em três classes de erro:

  (a) número/constante que contradiz o código — ex.: `auth = 60` quando o piso
      real é `AUTHORITY_QUARANTINE = 96`;
  (b) número histórico sem artefato de origem — `804.664`, `810.100`, `796 µs`,
      `423,7 µs`, `320 a 512 bytes` (esses valores nunca existiram em `data/`);
  (c) recurso declarado inexistente que já está em `src/` — ex.:
      `--multicast-port` (presente em `src/bin/aether_daemon.rs`).

Números que só têm origem em `docs/` são listados como **achados** (não fatais):
o gate não inventa um artefato para justificar a prosa.

Uso:
  python tools/claims_gate.py            # exit 1 se houver violação fatal
  python tools/claims_gate.py --report   # lista tudo, sempre exit 0
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

# Registros históricos descrevem decisões de um momento: não são prosa normativa.
# O gate não reescreve história — mas auditá-la fora do gate é decisão humana.
HISTORICAL = {"CHANGELOG.md", "docs/ADR_AGENT.md"}
HISTORICAL_PREFIX = ("docs/CYCLE_CLOSE",)

ROOT = Path(__file__).resolve().parents[1]
DOCS = [
    p
    for p in sorted(ROOT.glob("*.md")) + sorted((ROOT / "docs").glob("**/*.md"))
    if p.relative_to(ROOT).as_posix() not in HISTORICAL
    and not p.relative_to(ROOT).as_posix().startswith(HISTORICAL_PREFIX)
]
TOOL_RS = ROOT / "src" / "agent" / "tool.rs"
DAEMON_RS = ROOT / "src" / "bin" / "aether_daemon.rs"

# Constantes que a prosa pode citar. A fonte da verdade é o Rust.
LADDER = [
    "AUTHORITY_QUARANTINE",
    "LEARN_AUTH_CAP",
    "AUTHORITY_CORROBORATED",
    "AUTHORITY_VERIFIED",
    "AUTHORITY_HITL",
]

# (a2) Números que nunca tiveram artefato: se aparecerem, a prosa está inventando.
FORBIDDEN = [
    (r"804[.,]664", "804.664 eq-t/s (publicado é 804.7k)"),
    (r"810[.,]100", "810.100 eq-t/s (valor retirado)"),
    (r"\b796\s*(?:µs|us|microssegundos)", "796 us (quatro sleeps inexistentes)"),
    (r"423[.,]7\s*(?:µs|us)", "423,7 us p99.9 (medido: 512,9 us no solver)"),
    (r"320\s*a\s*512\s*bytes", "320 a 512 bytes (PHASE_DIMS=160 complexo = 1280 B)"),
    (r"verificado\s*≤\s*120", "verificado <= 120 (verificado é 200)"),
]

# (c) Recurso citado na prosa ↔ âncora no código.
FEATURES = [
    ("--multicast-port", DAEMON_RS, r"--multicast-port"),
    ("crc32_ieee", ROOT / "src" / "platform" / "state_bridge.rs", r"pub fn crc32_ieee"),
]

fatal: list[str] = []
findings: list[str] = []
backed: list[str] = []


def read(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def rust_u8(path: Path, name: str) -> int | None:
    m = re.search(rf"pub const {name}\s*:\s*u8\s*=\s*(\d+)\s*;", read(path))
    return int(m.group(1)) if m else None


def docs_with(pattern: str) -> list[tuple[Path, int, str]]:
    rx = re.compile(pattern)
    hits = []
    for doc in DOCS:
        for i, line in enumerate(read(doc).splitlines(), 1):
            if rx.search(line):
                hits.append((doc, i, line.strip()))
    return hits


def check_ladder() -> dict[str, int]:
    vals: dict[str, int] = {}
    for name in LADDER:
        if name == "LEARN_AUTH_CAP":
            v = None
            for src in (ROOT / "src" / "agent" / "bus.rs", ROOT / "src" / "agent" / "predict.rs"):
                m = re.search(rf"pub const {name}\s*:\s*u8\s*=\s*(\d+)\s*;", read(src))
                if m:
                    v = int(m.group(1))
                    break
        else:
            v = rust_u8(TOOL_RS, name)
        if v is None:
            fatal.append(f"escada: constante {name} não encontrada em src/")
        else:
            vals[name] = v
    seq = [vals[k] for k in LADDER if k in vals]
    if seq != sorted(seq) or len(set(seq)) != len(seq):
        fatal.append(f"escada de autoridade fora de ordem: {vals}")
    if vals.get("AUTHORITY_QUARANTINE", 96) < 96:
        fatal.append(f"piso de quarentena {vals.get('AUTHORITY_QUARANTINE')} < 96")
    if vals.get("AUTHORITY_CORROBORATED", 128) <= vals.get("LEARN_AUTH_CAP", 120):
        fatal.append("corroborado precisa ser > teto de auto-atribuição")
    return vals


def check_prose_constants(vals: dict[str, int]) -> None:
    # `auth = 60` / `autoridade 60` / `authority: 60` — piso real é 96.
    for doc, i, line in docs_with(
        r"\b(?:auth|authority|autoridade)\b\s*(?:=|:|\bde\b|≤|<=)?\s*60\b"
    ):
        fatal.append(f"{doc.relative_to(ROOT)}:{i}: auth 60 (piso real 96) — {line}")
    # faixa 60–120 como quarentena.
    for doc, i, line in docs_with(r"\b60\s*[–\-—]\s*120\b"):
        fatal.append(f"{doc.relative_to(ROOT)}:{i}: faixa 60-120 (real: 96-120) — {line}")
    # `AUTHORITY_X = N` na prosa tem que bater com o Rust.
    for name, real in vals.items():
        for doc, i, line in docs_with(rf"{name}\s*=\s*(\d+)"):
            declared = int(re.search(rf"{name}\s*=\s*(\d+)", line).group(1))
            if declared != real:
                fatal.append(
                    f"{doc.relative_to(ROOT)}:{i}: {name} = {declared}, código = {real}"
                )


def check_forbidden() -> None:
    for pattern, why in FORBIDDEN:
        for doc, i, line in docs_with(pattern):
            fatal.append(f"{doc.relative_to(ROOT)}:{i}: {why} — {line}")


def check_features() -> None:
    src_texts = {str(p): p.exists() and re.search(rx, read(p)) is not None for _, p, rx in FEATURES}
    for flag, path, rx in FEATURES:
        present = src_texts[str(path)]
        if not present:
            fatal.append(f"recurso {flag}: âncora {rx} ausente de {path.relative_to(ROOT)}")
            continue
        # A prosa nega o recurso que o código tem?
        for doc, i, line in docs_with(rf"(?:não|nao|ausente|inexistente)[^.\n]{{0,60}}{re.escape(flag)}"):
            fatal.append(
                f"{doc.relative_to(ROOT)}:{i}: prosa nega {flag}, que existe em "
                f"{path.relative_to(ROOT)} — {line}"
            )
        cited = docs_with(re.escape(flag))
        if cited:
            backed.append(f"{flag}: {len(cited)} linha(s) em docs, implementado")


def _backed_by_reference(literal: str, variants: set[str]) -> bool:
    """O literal está num artefato canônico **e** a linha de origem o contém?

    Não basta existir um JSON: a referência tem que citar um documento real,
    uma linha existente daquele documento e o valor tem que estar nessa linha.
    """
    ref = ROOT / "data" / "published_claims.json"
    if not ref.exists():
        return False
    try:
        entries = json.loads(read(ref)).get("entries", [])
    except json.JSONDecodeError:
        return False
    for entry in entries:
        if str(entry.get("literal", "")) not in variants:
            continue
        doc_rel = str(entry.get("source_doc", ""))
        line_no = int(entry.get("source_line", 0))
        doc = ROOT / doc_rel
        if not doc.exists() or line_no <= 0:
            continue
        lines = read(doc).splitlines()
        if line_no > len(lines):
            continue
        if any(v in lines[line_no - 1] for v in variants):
            return True
    return False


def check_unsourced_numbers() -> None:
    """Números publicados que não têm JSON de origem: achado, não fatal."""
    artifacts = [read(p) for p in sorted((ROOT / "data").glob("*.json"))]
    seen: set[str] = set()
    for literal, name in (("804.7", "804.7k eq-t/s"), ("81,3", "81,3 us"), ("13,5", "13,5 us")):
        if literal in seen:
            continue
        seen.add(literal)
        variants = {literal, literal.replace(",", ".")}
        cited = any(any(v in read(doc) for v in variants) for doc in DOCS)
        if not cited:
            continue
        in_json = any(any(v in a for v in variants) for a in artifacts)
        if in_json and _backed_by_reference(literal, variants):
            backed.append(f"{name}: doc + data/published_claims.json (linha verificada)")
        else:
            findings.append(
                f"{name}: citado em docs sem referência verificável em data/published_claims.json"
            )


def main() -> int:
    report_only = "--report" in sys.argv[1:]
    vals = check_ladder()
    check_prose_constants(vals)
    check_forbidden()
    check_features()
    check_unsourced_numbers()

    out = {
        "gate": "G-CLAIM",
        "ladder": vals,
        "fatal": fatal,
        "findings": findings,
        "backed": backed,
        "ok": not fatal and not findings,
    }
    print(json.dumps(out, ensure_ascii=False, indent=2))
    for b in backed:
        print(f"[ok] {b}", file=sys.stderr)
    for f in findings:
        print(f"[achado] {f}", file=sys.stderr)
    for f in fatal:
        print(f"[FALHA] {f}", file=sys.stderr)
    if report_only:
        return 0
    return 0 if not fatal and not findings else 1


if __name__ == "__main__":
    sys.exit(main())
