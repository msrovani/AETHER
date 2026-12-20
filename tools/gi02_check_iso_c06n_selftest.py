#!/usr/bin/env python3
"""C-06n: selftest do checker C-06m - prova que ele FALHA FECHADO.

Copias de c06j/c06k/c06l vao para um temp FORA de data/; cada caso muta UMA
linha e exige verdict NOGO / exit != 0 do checker. Baseline sem mutacao
deve ser GO. Nenhuma fixture original e editada. Zero cargo, zero modelo.

Uso: python tools/gi02_check_iso_c06n_selftest.py [--out target/gi02_check_iso_c06n_selftest_2026-12-19.json]
Saida padrao: target/gi02_check_iso_c06n_selftest_2026-12-19.json
"""
from __future__ import annotations

import argparse
import contextlib
import io
import json
import shutil
import sys
import tempfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import gi02_check_iso_c06m as chk  # noqa: E402

SRC = {
    "c06j": Path("data/gi02_formalize_c06j_2026-12-19.jsonl"),
    "c06k": Path("data/gi02_formalize_c06k_2026-12-19.jsonl"),
    "c06l": Path("data/gi02_formalize_c06l_2026-12-19.jsonl"),
}
DEFAULT_OUT = Path("target/gi02_check_iso_c06n_selftest_2026-12-19.json")
SCHEMA = "aether.gi02_check_iso_selftest/1"


def load_rows() -> dict[str, list[dict]]:
    return {name: [json.loads(l) for l in p.read_text(encoding="utf-8").splitlines() if l.strip()]
            for name, p in SRC.items()}


def dump(rows: dict[str, list[dict]], root: Path) -> dict[str, Path]:
    paths = {}
    for name, rs in rows.items():
        p = root / f"{name}.jsonl"
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text("\n".join(json.dumps(r, ensure_ascii=False) for r in rs) + "\n", encoding="utf-8")
        paths[name] = p
    return paths


def sanitize_paths(value, base: Path):
    base_str = str(base)
    base_posix = base.as_posix()
    base_resolved = str(base.resolve())
    if isinstance(value, str):
        for prefix in (base_resolved, base_str, base_posix):
            if prefix:
                value = value.replace(prefix, "<tmp>")
        return value
    if isinstance(value, list):
        return [sanitize_paths(item, base) for item in value]
    if isinstance(value, dict):
        return {k: sanitize_paths(v, base) for k, v in value.items()}
    return value


def run_checker(paths: dict[str, Path], out: Path) -> tuple[int, dict]:
    old_fixtures = chk.FIXTURES
    old_argv = sys.argv
    chk.FIXTURES = paths
    sys.argv = ["gi02_check_iso_c06m.py", "--out", str(out)]
    buf = io.StringIO()
    code = 0
    try:
        with contextlib.redirect_stdout(buf):
            code = chk.main()
    except SystemExit as e:  # argparse nao deve disparar, mas fail-closed
        code = e.code if isinstance(e.code, int) else 1
    finally:
        chk.FIXTURES = old_fixtures
        sys.argv = old_argv
    text = buf.getvalue()
    try:
        report = json.loads(text[text.index("{"):]) if "{" in text else {}
    except json.JSONDecodeError:
        report = {}
    return code, report


def mutation_expected_solutions(rows: dict[str, list[dict]]) -> None:
    rows["c06k"][0]["expected"]["solutions"] += 1


def mutation_text_equal_c06j(rows: dict[str, list[dict]]) -> None:
    rows["c06l"][0]["text"] = rows["c06j"][0]["text"]


def mutation_authority_cap(rows: dict[str, list[dict]]) -> None:
    rows["c06l"][2]["graph"]["authority_cap"] = 128


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=DEFAULT_OUT)
    args = ap.parse_args()

    base = Path(tempfile.mkdtemp(prefix="gi02_c06n_"))
    report: dict = {"schema": SCHEMA, "verdict": "NOGO", "baseline": None, "cases": []}
    try:
        # baseline: sem mutacao => GO
        rows = load_rows()
        paths = dump(rows, base / "baseline")
        code, rep = run_checker(paths, base / "baseline" / "out.json")
        report["baseline"] = {"exit": code, "verdict": rep.get("verdict")}
        if not (code == 0 and rep.get("verdict") == "GO"):
            raise SystemExit("baseline nao e GO: harness invalido")

        cases = [
            ("expected_solutions", mutation_expected_solutions, "enum="),
            ("text_equal_c06j", mutation_text_equal_c06j, "texto de c06l"),
            ("authority_cap_128", mutation_authority_cap, "authority_cap"),
        ]
        for name, mutate, expected_reason in cases:
            rows = load_rows()
            mutate(rows)
            paths = dump(rows, base / name)
            code, rep = run_checker(paths, base / name / "out.json")
            err = sanitize_paths(rep.get("error"), base)
            ok = (
                code != 0
                and rep.get("verdict") == "NOGO"
                and isinstance(err, str)
                and expected_reason in err
            )
            report["cases"].append({
                "name": name,
                "exit": code,
                "verdict": rep.get("verdict"),
                "error": err,
                "pass": ok,
            })
        report["verdict"] = "GO" if all(c["pass"] for c in report["cases"]) else "NOGO"
    finally:
        shutil.rmtree(base, ignore_errors=True)

    report = sanitize_paths(report, base)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0 if report["verdict"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
