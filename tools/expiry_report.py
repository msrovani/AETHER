#!/usr/bin/env python3
"""Scorecard de expiração da borda (E1 ∧ E2 ∧ E3) do plano QUASI-QI.

Lê os artefatos DURÁVEIS em `data/` (nunca `target/`, que não é aceite) e
aplica os critérios de `docs/LLM_EDGE_ABLATION.md` §3, registrados em
`docs/QUASI_QI_PLANO_2026-12-16.md` (N3). Ausência = PENDENTE (nunca
"expirou").

O critério de quasi-QI exige E1 ∧ E2 ∧ E3 em **tarefas reais**, não em
proxies: sem `--real-tasks` o relatório marca `expired=false` e diz por quê.
`--real-tasks` é uma declaração do host, não uma medida.

Uso:
  python tools/expiry_report.py
  python tools/expiry_report.py --json
  python tools/expiry_report.py --out data/aether_expiry_scorecard.json
  python tools/expiry_report.py --dir target        # exploratório
"""

from __future__ import annotations

import argparse
import hashlib
import json
import platform
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

# O console do Windows pode ser cp1252: não deixe um "−" derrubar o relatório.
try:
    sys.stdout.reconfigure(encoding="utf-8")
except (AttributeError, OSError):
    pass

MIN_GAIN = 0.30  # queda mínima de candidatos
MAX_ECE = 0.10
SCHEMA = "aether.expiry_scorecard/2"


def load(path: Path) -> tuple[dict | None, str | None]:
    """Devolve (documento, sha256). Documento None = ausente ou inválido."""
    if not path.exists():
        return None, None
    raw = path.read_bytes()
    sha = hashlib.sha256(raw).hexdigest()
    try:
        return json.loads(raw.decode("utf-8-sig")), sha
    except (json.JSONDecodeError, UnicodeDecodeError):
        return None, sha


def detail_missing(sha: str | None) -> str:
    return "sem artefato" if sha is None else "artefato invalido"


def e1(d: dict | None, sha: str | None) -> dict:
    if not d:
        return {"state": "PENDENTE", "detail": detail_missing(sha)}
    try:
        gain = 1.0 - d["candidates_after"] / max(d["candidates_before"], 1e-12)
        ok = gain >= MIN_GAIN and d["accuracy_after"] >= d["accuracy_before"]
        detail = (
            f"candidatos -{gain:.0%}, acerto "
            f"{d['accuracy_before']:.3f}->{d['accuracy_after']:.3f}"
        )
    except (KeyError, TypeError):
        return {"state": "PENDENTE", "detail": "artefato sem campos"}
    return {"state": "EXPIRA" if ok else "NAO EXPIRA", "detail": detail}


def e2(d: dict | None, sha: str | None) -> dict:
    if not d:
        return {"state": "PENDENTE", "detail": detail_missing(sha)}
    try:
        gain = 1.0 - d["candidates_after"] / max(d["candidates_before"], 1e-12)
        ok = gain >= MIN_GAIN and d["false_act"] == 0
        detail = f"candidatos -{gain:.0%}, falso-act {d['false_act']}"
    except (KeyError, TypeError):
        return {"state": "PENDENTE", "detail": "artefato sem campos"}
    return {"state": "EXPIRA" if ok else "NAO EXPIRA", "detail": detail}


def e3(d: dict | None, sha: str | None) -> dict:
    if not d:
        return {"state": "PENDENTE", "detail": detail_missing(sha)}
    try:
        ok = d["ece"] <= MAX_ECE and d["regret"] < d["regret_fixed"]
        detail = f"ECE {d['ece']:.3f}, arrependimento {d['regret']:.2f} < {d['regret_fixed']:.2f}?"
    except (KeyError, TypeError):
        return {"state": "PENDENTE", "detail": "artefato sem campos"}
    return {"state": "EXPIRA" if ok else "NAO EXPIRA", "detail": detail}


def e1_external(d: dict | None, sha: str | None) -> dict:
    """E1 externo (SATLIB): queda de custo (nós por instância resolvida)
    >= 30% com acerto igual (instâncias resolvidas) e 0 flips de resposta."""
    if not d:
        return {"state": "PENDENTE", "detail": detail_missing(sha)}
    try:
        tail_with = float(d["tail_means"]["with"])
        tail_without = float(d["tail_means"]["without"])
        solved_with = int(d["solved"]["with"])
        solved_without = int(d["solved"]["without"])
        flips = int(d.get("answer_flips", 0))
    except (KeyError, TypeError):
        return {"state": "PENDENTE", "detail": "artefato sem campos"}
    gain = 1.0 - tail_with / max(tail_without, 1e-12)
    ok = gain >= MIN_GAIN and solved_with >= solved_without and flips == 0
    detail = (
        f"custo -{gain:.0%} ({tail_without:.2f}->{tail_with:.2f} nós), "
        f"resolvidas {solved_with}/{solved_without}, flips {flips}"
    )
    return {"state": "EXPIRA" if ok else "NAO EXPIRA", "detail": detail}


def e2_external(d: dict | None, sha: str | None) -> dict:
    """E2 externo: melhor piso de suporte com redução e 0 falso-act."""
    if not d:
        return {"state": "PENDENTE", "detail": detail_missing(sha), "lines": []}
    lines = []
    best = None
    for row in d.get("support_sweep", []):
        try:
            reduction = float(row.get("reduction", 0.0))
            false_act = int(row.get("false_act", 0))
            support = float(row.get("support", 0.0))
        except (TypeError, ValueError):
            continue
        ok = reduction >= MIN_GAIN and false_act == 0
        lines.append(
            {
                "support": support,
                "reduction": round(reduction, 6),
                "false_act": false_act,
                "state": "EXPIRA" if ok else "NAO EXPIRA",
            }
        )
        if ok and (best is None or support > best["support"]):
            best = {"support": support, "reduction": reduction}
    if best:
        state = "EXPIRA"
        detail = f"suporte {best['support']:g}: -{best['reduction']:.1%}, falso-act 0"
    else:
        state = "NAO EXPIRA"
        detail = "nenhum piso com -30% e 0 falso-act"
    return {"state": state, "detail": detail, "lines": lines}


def e3_external(d: dict | None, sha: str | None) -> dict:
    """E3 externo: calibrador escolhido no treino, arrependimento contra o fixo."""
    if not d:
        return {"state": "PENDENTE", "detail": detail_missing(sha)}
    selected = d.get("selected_by_train_logloss")
    model = (d.get("models") or {}).get(selected) or {}
    ece = model.get("test_ece")
    regret = model.get("regret")
    fixed = d.get("fixed_regret")
    if ece is None or regret is None or fixed is None:
        return {"state": "PENDENTE", "detail": "artefato sem campos"}
    ok = ece <= MAX_ECE and regret < fixed
    detail = f"{selected}: ECE {ece:.3f}, arrependimento {regret:.1f} < {fixed:.1f}?"
    return {"state": "EXPIRA" if ok else "NAO EXPIRA", "detail": detail}


def head() -> str:
    try:
        out = subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            capture_output=True,
            text=True,
            timeout=10,
            check=False,
        )
        return out.stdout.strip() or "unknown"
    except (OSError, subprocess.SubprocessError):
        return "unknown"


def build(base: Path, real_tasks: bool) -> dict:
    specs = {
        "E1_abd": ("aether_e1_abd.json", e1),
        "E2_binding": ("aether_e2_binding.json", e2),
        "E3_selfmodel": ("aether_e3_selfmodel.json", e3),
    }
    rows: dict[str, dict] = {}
    for name, (file, judge) in specs.items():
        data, sha = load(base / file)
        verdict = judge(data, sha)
        verdict.update({"source": str(base / file), "sha256": sha})
        rows[name] = verdict

    ext_specs = {
        "E1_external": ("aether_e1_external.json", e1_external),
        "E2_external": ("aether_e2_external.json", e2_external),
        "E3_external": ("aether_e3_external_v2.json", e3_external),
    }
    external: dict[str, dict] = {}
    for name, (file, judge) in ext_specs.items():
        data, sha = load(base / file)
        verdict = judge(data, sha)
        verdict.update({"source": str(base / file), "sha256": sha})
        external[name] = verdict

    # Linha de tarefa REAL (medida, não proxy). E1 real existe
    # (tools/expiry_e1_real.py, protocolo congelado 2026-12-21); E2/E3 reais
    # ainda não têm instrumento — PENDENTE explícito, nunca "expirou".
    real_specs = {
        "E1_real": ("real/aether_e1_abd.json", e1),
        "E2_real": (None, None),
        "E3_real": (None, None),
    }
    real: dict[str, dict] = {}
    for name, (file, judge) in real_specs.items():
        if file is None:
            real[name] = {
                "state": "PENDENTE",
                "detail": "instrumento ausente (sem medidor de tarefa real)",
            }
            continue
        data, sha = load(base / file)
        verdict = judge(data, sha)
        verdict.update({"source": str(base / file), "sha256": sha})
        real[name] = verdict

    core_ok = all(v["state"] == "EXPIRA" for v in rows.values())
    ext_ok = all(v["state"] == "EXPIRA" for v in external.values())
    real_ok = all(v["state"] == "EXPIRA" for v in real.values())
    reasons = []
    if not core_ok:
        reasons.append("nucleo: nem todas as linhas E1/E2/E3 expiram")
    if not ext_ok:
        reasons.append("externo: nem todas as linhas externas expiram")
    if not real_ok:
        reasons.append(
            "real: a linha de tarefa real (E1/E2/E3) nao expira ou esta "
            "pendente (exigencia do criterio)"
        )
    if not real_tasks:
        reasons.append(
            "escopo proxy: o criterio exige tarefas reais (use --real-tasks "
            "depois que o host declarar)"
        )
    return {
        "schema": SCHEMA,
        "criteria": {
            "min_gain": MIN_GAIN,
            "max_ece": MAX_ECE,
            "real_tasks": real_tasks,
        },
        "rows": rows,
        "external": external,
        "real": real,
        "expired": core_ok and ext_ok and real_ok and real_tasks,
        "reasons": reasons,
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dir", type=Path, default=Path("data"))
    ap.add_argument("--json", action="store_true")
    ap.add_argument(
        "--real-tasks",
        action="store_true",
        help="o host declara que as linhas medem tarefas reais, nao proxies",
    )
    ap.add_argument("--out", type=Path, default=None)
    args = ap.parse_args()

    card = build(args.dir, args.real_tasks)

    if args.json:
        print(json.dumps(card, ensure_ascii=False, sort_keys=True))
    else:
        for name, row in card["rows"].items():
            print(f"  {name:<14} {row['state']:<10} {row['detail']}")
        for name, row in card["external"].items():
            print(f"  {name:<14} {row['state']:<10} {row['detail']}")
        for name, row in card["real"].items():
            print(f"  {name:<14} {row['state']:<10} {row['detail']}")
        print(
            "  dependencia do gerador: "
            + ("EXPIRA" if card["expired"] else "NAO EXPIRA (ainda)")
        )
        for reason in card["reasons"]:
            print(f"    - {reason}")

    if args.out:
        text = json.dumps(card, ensure_ascii=False, indent=2, sort_keys=True) + "\n"
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text, encoding="utf-8")
        meta = {
            "schema": "aether.artifact.meta/1",
            "artifact": args.out.name,
            "sha256": hashlib.sha256(text.encode("utf-8")).hexdigest(),
            "date": datetime.now(timezone.utc).strftime("%Y-%m-%d"),
            "host": platform.node() or "unknown",
            "head": head(),
            "authority": 120,
            "note": (
                "scorecard de expiracao; linha real medida quando os "
                "instrumentos de tarefa real existirem (E1 real: "
                "tools/expiry_e1_real.py)"
            ),
        }
        meta_path = args.out.with_suffix(".meta.json")
        meta_path.write_text(
            json.dumps(meta, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        print(f"  artefato: {args.out} (+ {meta_path.name})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
