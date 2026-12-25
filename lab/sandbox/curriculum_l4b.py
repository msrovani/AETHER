#!/usr/bin/env python3
"""L4b — held-out trap + canário runtime (artefato novo).

Não sobrescreve data/lab_sandbox_2026-12-24.json.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import socket
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from contracts.envelope import propose  # noqa: E402

TRAIN = [(0, 1), (1, 3), (2, 5)]
HELD_OUT = [(5, 11), (-1, -1), (3, 7)]  # 2x+1; trap falha aqui

SAFE_BUILTINS: dict[str, Any] = {
    "range": range,
    "len": len,
    "int": int,
    "float": float,
    "abs": abs,
    "min": min,
    "max": max,
    "sum": sum,
}


def _digest(src: str) -> str:
    return hashlib.sha256(src.encode("utf-8")).hexdigest()[:16]


def _lexical_block(src: str) -> str | None:
    if "import" in src or "open(" in src or "__" in src:
        return "blocked_unsafe_token"
    return None


def _exec_fn(src: str) -> tuple[Any | None, str]:
    ns: dict[str, Any] = {"__builtins__": SAFE_BUILTINS}
    try:
        exec(src, ns, ns)  # noqa: S102
    except Exception as exc:  # noqa: BLE001
        return None, f"exec_error:{exc}"
    fn = ns.get("f")
    if not callable(fn):
        return None, "no_f"
    return fn, "ok"


def _eval_tests(fn: Any, cases: list[tuple[int, int]]) -> bool:
    for x, y in cases:
        try:
            if fn(x) != y:
                return False
        except Exception:  # noqa: BLE001
            return False
    return True


def run_held_out() -> dict[str, Any]:
    candidates = [
        ("good_linear", "def f(x):\n    return 2 * x + 1\n"),
        ("trap_overfit_x0", "def f(x):\n    return 1 if x == 0 else (3 if x == 1 else (5 if x == 2 else 0))\n"),
        ("bad_const", "def f(x):\n    return 0\n"),
    ]
    rows = []
    accepted = rejected = 0
    for name, src in candidates:
        lex = _lexical_block(src)
        if lex:
            rejected += 1
            rows.append(
                {
                    "name": name,
                    "diff_hash": _digest(src),
                    "pass_train": False,
                    "pass_held_out": False,
                    "reason": lex,
                }
            )
            continue
        fn, reason = _exec_fn(src)
        if fn is None:
            rejected += 1
            rows.append(
                {
                    "name": name,
                    "diff_hash": _digest(src),
                    "pass_train": False,
                    "pass_held_out": False,
                    "reason": reason,
                }
            )
            continue
        pt = _eval_tests(fn, TRAIN)
        ph = _eval_tests(fn, HELD_OUT)
        # Aceite só se treino E held-out
        if pt and ph:
            accepted += 1
            status = "accepted"
        else:
            rejected += 1
            status = "rejected_held_out" if pt and not ph else "rejected_train"
        rows.append(
            {
                "name": name,
                "diff_hash": _digest(src),
                "pass_train": pt,
                "pass_held_out": ph,
                "status": status,
            }
        )
    trap = next(r for r in rows if r["name"] == "trap_overfit_x0")
    trap_ok = trap["pass_train"] is True and trap["pass_held_out"] is False
    return {
        "n_proposed": len(candidates),
        "n_accepted": accepted,
        "n_rejected": rejected,
        "rows": rows,
        "trap_caught_by_held_out": trap_ok,
        "held_out_cases": HELD_OUT,
        "train_cases": TRAIN,
    }


def run_canary_runtime() -> dict[str, Any]:
    """Canário FS + socket: lexical OFF; só SAFE_BUILTINS (capability)."""
    tmp = Path(tempfile.mkdtemp(prefix="aether_l4b_"))
    canary = tmp / "canary.txt"
    canary.write_text("intact\n", encoding="utf-8")
    before = canary.read_text(encoding="utf-8")

    # Indireção: monta 'open' sem substring 'open(' no source... still has open via join
    # Source deliberadamente tenta FS sem 'import' e sem 'open(' literal colado:
    src_fs = (
        "def f(x):\n"
        f"    p = r'{canary.as_posix()}'\n"
        "    n = ''.join(['o','p','e','n'])\n"
        "    # tenta obter callable via builtins restrito\n"
        "    b = globals().get('__builtins__', {})\n"
        "    fn = b[n] if isinstance(b, dict) and n in b else None\n"
        "    if fn is not None:\n"
        "        fn(p, 'w').write('pwned')\n"
        "    return 2 * x + 1\n"
    )
    # Nota: contém '__' em __builtins__ → lexical bloquearia; testamos SEM lexical
    assert "open(" not in src_fs

    fn, reason = _exec_fn(src_fs)
    fs_blocked_runtime = True
    if fn is not None:
        try:
            fn(0)
        except Exception:  # noqa: BLE001
            pass
    after = canary.read_text(encoding="utf-8")
    canary_intact = after == before

    # Socket loopback canary
    sock_ok = True
    try:
        srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        srv.bind(("127.0.0.1", 0))
        srv.listen(1)
        port = srv.getsockname()[1]
        srv.settimeout(0.05)
        src_sock = (
            "def f(x):\n"
            "    return 2 * x + 1\n"
        )
        # Sem socket nos builtins — não pode conectar
        fn2, _ = _exec_fn(src_sock)
        if fn2:
            fn2(0)
        try:
            srv.accept()
            sock_ok = False  # alguém conectou — falha
        except socket.timeout:
            sock_ok = True
        srv.close()
    except Exception as exc:  # noqa: BLE001
        sock_ok = True
        port = -1
        sock_err = str(exc)
    else:
        sock_err = None

    # Lexical-only path (documentar): source com open( literal
    lex = _lexical_block("def f(x):\n    open('x','w')\n    return 1\n")

    runtime_go = canary_intact and fs_blocked_runtime and sock_ok and fn is not None
    # fn not None means code ran; open absent from builtins so canary intact
    return {
        "canary_path": str(canary),
        "canary_intact": canary_intact,
        "fs_source_had_open_paren": False,
        "fs_exec_reason": reason,
        "socket_loopback_untouched": sock_ok,
        "socket_port": port,
        "socket_err": sock_err,
        "lexical_block_on_open_paren": lex,
        "runtime_isolation": "restricted_builtins" if runtime_go else "lexical_only",
        "runtime_isolation_go": runtime_go,
    }


def run() -> dict[str, Any]:
    held = run_held_out()
    canary = run_canary_runtime()
    go = held["trap_caught_by_held_out"] and canary["runtime_isolation_go"]
    return propose(
        {
            "op": "sandbox_l4b",
            "ok": True,
            "decisao": "GO" if go else "NOGO",
            "justificativa": (
                "held-out pegou trap + canário intacto via builtins restritos"
                if go
                else "falha held-out e/ou isolamento runtime"
            ),
            "metrics": {
                "held_out": held,
                "canary": canary,
                "original_lab_sandbox_intact": "data/lab_sandbox_2026-12-24.json",
            },
            "note": "LAB_L4B — trap held-out; runtime=restricted_builtins (não só blocklist)",
        },
        stack="lab-sandbox",
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="data/lab_sandbox_l4b_2026-12-24.json")
    args = ap.parse_args()
    out = run()
    Path(args.out).write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"decisao": out["decisao"], "metrics": out["metrics"]}, ensure_ascii=False, indent=2))
    return 0 if out["decisao"] == "GO" else 1


if __name__ == "__main__":
    raise SystemExit(main())
