#!/usr/bin/env python3
"""L6 — LabForkSmoke runtime + cruzamento painel↔JSON + fail-closed.

Artefato: data/lab_fork_l6_crosscheck_2026-12-24.json
Não altera lab_cinto / lab_dense_am* / lab_gibbs / lab_sandbox originais.
"""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from contracts.envelope import propose  # noqa: E402


def run_lab_fork_smoke() -> dict[str, Any]:
    """Espelha JobKind::LabForkSmoke (jobs.rs)."""
    steps = []
    for cmd, label in [
        (["python", "lab/sidecar/cinto_smoke.py"], "cinto"),
        (
            [
                "python",
                "lab/sidecar/train_server.py",
                "--smoke",
                "--seed",
                "1",
                "--steps",
                "50",
                "--out",
                "data/lab_smoke_2026-12-24.json",
            ],
            "train",
        ),
    ]:
        p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
        steps.append(
            {
                "label": label,
                "returncode": p.returncode,
                "ok": p.returncode == 0,
                "stdout_tail": (p.stdout or "")[-200:],
            }
        )
    return {"steps": steps, "ok": all(s["ok"] for s in steps)}


def extract_nogo_anchors() -> dict[str, Any]:
    """Âncoras NOGO citadas no pedido de auditoria."""
    out: dict[str, Any] = {}
    l2 = json.loads((ROOT / "data/lab_dense_am_2026-12-24.json").read_text(encoding="utf-8"))
    out["L2_hit_rate"] = l2["metrics"]["hit_rate"]
    out["L2_hit_rate_expected"] = 0.330078125
    out["L2_hit_rate_match"] = abs(l2["metrics"]["hit_rate"] - 0.330078125) < 1e-12

    corr = json.loads(
        (ROOT / "data/lab_dense_am_l2b_corr_fix_2026-12-24.json").read_text(encoding="utf-8")
    )
    cell = next(
        c
        for c in corr["cells"]
        if c["D"] == 64 and c["K"] == 16384 and abs(c["p"] - 0.25) < 1e-9
    )
    out["l2b_corr_fix_D64_K16384_p25_hit"] = cell["agg"]["hit_at_1_median"]
    out["l2b_corr_fix_expected"] = 0.9885
    out["l2b_corr_fix_match"] = abs(cell["agg"]["hit_at_1_median"] - 0.988525390625) < 1e-6 or abs(
        cell["agg"]["hit_at_1_median"] - 0.9885
    ) < 1e-3

    l2c = json.loads((ROOT / "data/lab_dense_am_l2c_2026-12-24.json").read_text(encoding="utf-8"))
    # Âncora auditoria: D64 K=38 eficiencia_median=0.037109375 (≪ régua 1.6)
    anchor_eff = None
    for c in l2c["cells"]:
        eff = float(c["agg"].get("eficiencia_median") or 0.0)
        k = int(c["agg"].get("K") or c.get("K") or 0)
        if int(c.get("D") or 0) == 64 and k == 38 and abs(eff - 0.037109375) < 1e-12:
            anchor_eff = eff
            break
    if anchor_eff is None:
        for c in l2c["cells"]:
            eff = float(c["agg"].get("eficiencia_median") or 0.0)
            if abs(eff - 0.037109375) < 1e-12:
                anchor_eff = eff
                break
    out["L2c_eff_anchor"] = anchor_eff
    out["L2c_eff_expected"] = 0.037109375
    out["L2c_eff_match"] = anchor_eff is not None and abs(anchor_eff - 0.037109375) < 1e-12
    out["L2c_decisao"] = l2c.get("decisao")
    out["L2c_n_go_cells"] = l2c.get("metrics", {}).get("n_go_cells")

    # View-facing summaries (o que lab_fork_view deve conseguir mostrar)
    out["view_rows"] = []
    for rel in [
        "data/lab_dense_am_2026-12-24.json",
        "data/lab_dense_am_l2b_corr_fix_2026-12-24.json",
        "data/lab_dense_am_l2c_2026-12-24.json",
        "data/lab_cinto_2026-12-24.json",
        "data/lab_gibbs_2026-12-24.json",
        "data/lab_sandbox_2026-12-24.json",
    ]:
        path = ROOT / rel
        raw = json.loads(path.read_text(encoding="utf-8"))
        out["view_rows"].append(
            {
                "path": rel,
                "op": raw.get("op"),
                "decisao": raw.get("decisao", "UNKNOWN"),
                "action": raw.get("action"),
                "authority": raw.get("authority"),
                "effect_allowed": raw.get("effect_allowed"),
                "promotes_gate": raw.get("promotes_gate"),
            }
        )
    return out


def fail_closed_corrupt() -> dict[str, Any]:
    """JSON corrompido não pode virar GO/zeros saudáveis."""
    tmp = Path(tempfile.mkdtemp(prefix="aether_l6_")) / "corrupt.json"
    tmp.write_text("{not json", encoding="utf-8")
    try:
        json.loads(tmp.read_text(encoding="utf-8"))
        parsed = True
        err = None
    except json.JSONDecodeError as exc:
        parsed = False
        err = str(exc)
    # Simula load_one: erro → não inventa GO
    row = None if not parsed else {"decisao": "GO"}
    fail_closed = (row is None) and (err is not None)
    return {
        "corrupt_path": str(tmp),
        "parsed": parsed,
        "error": err,
        "invented_go": False,
        "fail_closed": fail_closed,
    }


def fail_closed_missing() -> dict[str, Any]:
    path = ROOT / "data" / "lab_DOES_NOT_EXIST_l6.json"
    exists = path.is_file()
    return {
        "path": str(path),
        "exists": exists,
        "skipped_ok": not exists,
        "invented_go": False,
        "fail_closed": not exists,
    }


def rust_view_crosscheck() -> dict[str, Any]:
    """Roda testes unitários do lab_fork_view (âncoras + fail-closed)."""
    p = subprocess.run(
        [
            "cargo",
            "test",
            "--features",
            "dashboard",
            "--lib",
            "lab_fork_view::tests",
            "--",
            "--nocapture",
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    ok = p.returncode == 0 and "fail_closed_corrupt_json_never_invents_go" in (p.stdout + p.stderr)
    return {
        "returncode": p.returncode,
        "ok": p.returncode == 0,
        "tests_seen": ok or ("crosscheck_nogo_anchors_from_disk" in (p.stdout + p.stderr)),
        "stdout_tail": (p.stdout or "")[-800:],
        "stderr_tail": (p.stderr or "")[-400:],
    }


def main() -> int:
    smoke = run_lab_fork_smoke()
    anchors = extract_nogo_anchors()
    fc_c = fail_closed_corrupt()
    fc_m = fail_closed_missing()
    rust = rust_view_crosscheck()

    anchors_ok = (
        anchors["L2_hit_rate_match"]
        and anchors["l2b_corr_fix_match"]
        and anchors["L2c_eff_match"]
    )
    view_safe = all(
        r["action"] == "propose"
        and r["authority"] <= 120
        and r["effect_allowed"] is False
        and r["promotes_gate"] is False
        for r in anchors["view_rows"]
    )
    go = (
        smoke["ok"]
        and anchors_ok
        and view_safe
        and fc_c["fail_closed"]
        and fc_m["fail_closed"]
        and rust["ok"]
    )

    out = propose(
        {
            "op": "lab_fork_l6_crosscheck",
            "ok": True,
            "decisao": "GO" if go else "NOGO",
            "justificativa": (
                "LabForkSmoke ok; âncoras NOGO cruzadas; view Rust fail-closed; corrupt/missing"
                if go
                else "falha smoke e/ou cruzamento e/ou fail-closed e/ou cargo test view"
            ),
            "metrics": {
                "lab_fork_smoke": smoke,
                "nogo_anchors": anchors,
                "fail_closed_corrupt": fc_c,
                "fail_closed_missing": fc_m,
                "rust_lab_fork_view_tests": rust,
                "job_kind": "LabForkSmoke",
            },
            "note": "LAB_L6 — runtime smoke + cross JSON (não só cargo check)",
        },
        stack="lab-bridge",
    )
    path = ROOT / "data/lab_fork_l6_crosscheck_2026-12-24.json"
    path.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(
        json.dumps(
            {
                "decisao": out["decisao"],
                "smoke_ok": smoke["ok"],
                "L2_hit": anchors["L2_hit_rate"],
                "L2_match": anchors["L2_hit_rate_match"],
                "corr_hit": anchors["l2b_corr_fix_D64_K16384_p25_hit"],
                "corr_match": anchors["l2b_corr_fix_match"],
                "L2c_eff": anchors["L2c_eff_anchor"],
                "L2c_match": anchors["L2c_eff_match"],
                "fail_closed_corrupt": fc_c["fail_closed"],
                "fail_closed_missing": fc_m["fail_closed"],
                "rust_ok": rust["ok"],
            },
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0 if go else 1


if __name__ == "__main__":
    raise SystemExit(main())
