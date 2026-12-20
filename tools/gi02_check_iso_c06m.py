#!/usr/bin/env python3
"""C-06m: verificador reproduzivel do held-out isomorfico GI-02 (c06j/c06k/c06l).

Fail-closed. Zero cargo, zero modelo, zero T0. Nao edita as fixtures.
Uso: python tools/gi02_check_iso_c06m.py [--out data/gi02_check_iso_c06m_2026-12-19.json]

Saida: JSON com verdict GO/NOGO, sha256 de cada fixture, solucoes enumeradas
vs expected em 8/8 nas TRES fixtures, tautologicos e singletons.
"""
from __future__ import annotations

import argparse
import hashlib
import itertools
import json
import sys
from pathlib import Path

SCHEMA = "aether.gi02_graph/3"
N_ROWS = 8
AUTHORITY_CAP = 120
FIXTURES = {
    "c06j": Path("data/gi02_formalize_c06j_2026-12-19.jsonl"),
    "c06k": Path("data/gi02_formalize_c06k_2026-12-19.jsonl"),
    "c06l": Path("data/gi02_formalize_c06l_2026-12-19.jsonl"),
}
OUT_SCHEMA = "aether.gi02_check_iso/1"


class Fail(Exception):
    pass


def load(path: Path, split: str) -> list[dict]:
    if not path.exists():
        raise Fail(f"ausente: {path}")
    rows = []
    for ln, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        try:
            row = json.loads(line)
        except json.JSONDecodeError as e:
            raise Fail(f"{path}:{ln}: JSON invalido: {e}") from e
        if row.get("schema") != SCHEMA:
            raise Fail(f"{path}:{ln}: schema {row.get('schema')!r} != {SCHEMA}")
        if row.get("split") != split:
            raise Fail(f"{path}:{ln}: split {row.get('split')!r} != {split}")
        graph = row.get("graph") or {}
        if graph.get("authority_cap") != AUTHORITY_CAP:
            raise Fail(f"{path}:{ln}: authority_cap != {AUTHORITY_CAP}")
        rows.append(row)
    if len(rows) != N_ROWS:
        raise Fail(f"{path}: {len(rows)} linhas != {N_ROWS}")
    return rows


def var_domains(row: dict) -> dict[str, list]:
    return {n["id"]: n["domain"] for n in row["graph"]["nodes"] if n["type"] == "var"}


def factors(row: dict) -> list[dict]:
    return [n for n in row["graph"]["nodes"] if n["type"] == "factor"]


def _domain_idx(dom: list, val) -> tuple:
    try:
        return ("idx", dom.index(val))
    except ValueError:
        return ("raw", repr(val))


def _canonical_params(f: dict, var: dict[str, list]) -> tuple:
    k = f["value"]
    args = f["args"]
    params = f.get("params") or {}
    if not isinstance(params, dict):
        raise Fail(f"params invalido no fator {f.get('id')!r}")
    out: list[tuple] = []
    if k == "eq":
        out.append(("value", _domain_idx(var[args[0]], params["value"])))
        known = {"value"}
    elif k == "in":
        vals = params["value"]
        if not isinstance(vals, list):
            raise Fail(f"params.value de fator in deve ser lista: {f.get('id')!r}")
        out.append(("value", tuple(sorted(_domain_idx(var[args[0]], v) for v in vals))))
        known = {"value"}
    elif k == "implies":
        out.append(("if", _domain_idx(var[args[0]], params["if"])))
        out.append(("then", _domain_idx(var[args[1]], params["then"])))
        known = {"if", "then"}
    elif k == "xor":
        out.append(("left", _domain_idx(var[args[0]], params["left"])))
        out.append(("right", _domain_idx(var[args[1]], params["right"])))
        known = {"left", "right"}
    elif k in ("neq", "same"):
        known = set()
    else:
        raise Fail(f"fator desconhecido: {k}")
    for key in sorted(set(params) - known):
        out.append(("extra", key, json.dumps(params[key], sort_keys=True, ensure_ascii=False)))
    return tuple(out)


def shape(row: dict) -> tuple:
    var = var_domains(row)
    ids = list(var)
    pos = {vid: j for j, vid in enumerate(ids)}
    facs = factors(row)
    return (
        len(ids),
        tuple(len(var[v]) for v in ids),
        tuple(f["value"] for f in facs),
        tuple(tuple(pos[a] for a in f["args"]) for f in facs),
        tuple(_canonical_params(f, var) for f in facs),
    )


def eval_factor(f: dict, assign: dict) -> bool:
    k, g, p = f["value"], f["args"], f.get("params", {})
    if k == "eq":
        return assign[g[0]] == p["value"]
    if k == "in":
        return assign[g[0]] in p["value"]
    if k == "neq":
        return assign[g[0]] != assign[g[1]]
    if k == "same":
        return assign[g[0]] == assign[g[1]]
    if k == "implies":
        return assign[g[0]] != p["if"] or assign[g[1]] == p["then"]
    if k == "xor":
        return (assign[g[0]] == p["left"]) != (assign[g[1]] == p["right"])
    raise Fail(f"fator desconhecido: {k}")


def enumerate_solutions(row: dict) -> int:
    var = var_domains(row)
    names = list(var)
    facs = factors(row)
    n = 0
    for combo in itertools.product(*(var[v] for v in names)):
        if all(eval_factor(f, dict(zip(names, combo))) for f in facs):
            n += 1
    return n


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=Path("data/gi02_check_iso_c06m_2026-12-19.json"))
    args = ap.parse_args()

    report: dict = {"schema": OUT_SCHEMA, "verdict": "NOGO", "checks": {}, "sha256": {}, "solutions": {}}
    try:
        fixture_resolved = {p.resolve() for p in FIXTURES.values()}
        if args.out.resolve() in fixture_resolved:
            raise Fail(f"--out nao pode sobrescrever fixture de entrada: {args.out}")

        data = {name: load(path, name) for name, path in FIXTURES.items()}
        for name, path in FIXTURES.items():
            report["sha256"][name] = sha256(path)

        cj, ck, cl = data["c06j"], data["c06k"], data["c06l"]

        # isomorfismo de shape + expected (c06l vs c06j)
        shape_ok = all(shape(cl[i]) == shape(cj[i]) for i in range(N_ROWS))
        expected_ok = all(cl[i]["expected"] == cj[i]["expected"] for i in range(N_ROWS))
        report["checks"]["shape_c06l_eq_c06j"] = shape_ok
        report["checks"]["expected_c06l_eq_c06j"] = expected_ok
        if not shape_ok:
            raise Fail("shape(c06l) != shape(c06j)")
        if not expected_ok:
            raise Fail("expected(c06l) != expected(c06j)")

        # textos diferentes
        texts_ok = all(cl[i]["text"] != cj[i]["text"] and cl[i]["text"] != ck[i]["text"] for i in range(N_ROWS))
        report["checks"]["texts_c06l_differ_from_c06j_and_c06k"] = texts_ok
        if not texts_ok:
            raise Fail("texto de c06l repete c06j/c06k")

        # tautologicos e singletons (nas 3)
        taut, sing = [], []
        for name, rows in data.items():
            for i, row in enumerate(rows, 1):
                var = var_domains(row)
                for f in factors(row):
                    if f["value"] == "in" and set(f["params"]["value"]) == set(var[f["args"][0]]):
                        taut.append(f"{name}[{i}]:{f['id']}")
                for vid, dom in var.items():
                    if len(dom) == 1:
                        sing.append(f"{name}[{i}]:{vid}")
        report["checks"]["tautological_in"] = taut
        report["checks"]["singleton_domains"] = sing
        if taut:
            raise Fail(f"fator in tautologico: {taut}")
        if sing:
            raise Fail(f"dominio singleton: {sing}")

        # enumeracao SAT/UNSAT vs expected nas 3 fixtures
        for name, rows in data.items():
            sols = []
            for i, row in enumerate(rows, 1):
                n = enumerate_solutions(row)
                exp = row["expected"]
                if (n > 0) != exp["satisfiable"] or n != exp["solutions"]:
                    report["solutions"][name] = sols + [n]
                    raise Fail(f"{name}[{i}]: enum={n} expected={exp}")
                sols.append(n)
            report["solutions"][name] = sols
        report["checks"]["enum_matches_expected"] = "8/8 em c06j/c06k/c06l"
        report["verdict"] = "GO"
    except Fail as e:
        report["error"] = str(e)
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 1
    except (KeyError, IndexError, TypeError, ValueError) as e:
        report["error"] = f"schema invalido ({type(e).__name__}): {e}"
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 1

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
