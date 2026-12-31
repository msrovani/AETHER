#!/usr/bin/env python3
"""SPIKE-05 harness (lab): interop toy HDC binário ↔ binding de fase estilo FHRR.

Propose-only. Zero Effect. Sem deps AGPL / Symthaea. Sem numpy/torch.
Não promove gate. Autoridade <= 120.

Uso:
  python lab/sim/hdc_fhrr_interop.py
  python lab/sim/hdc_fhrr_interop.py --out data/lab_hdc_fhrr_interop.json
"""
from __future__ import annotations

import argparse
import json
import math
import random
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "lab"))

from contracts.envelope import propose  # noqa: E402

DIM_HDC = 256
DIM_FHRR = 64
TWOPI = 2.0 * math.pi

# Corpus toy: subject ⊗ relation → value (mesma semântica nos dois substratos).
FACTS = [
    ("brasil", "capital", "brasilia"),
    ("aether", "proibe", "backpropagation"),
    ("agente", "usa", "exp3"),
    ("sgdb", "e", "evidencia"),
    ("t0", "proibe", "io"),
    ("hitl", "authority", "255"),
]


def _seeded(rng: random.Random, key: str, dim: int) -> list[int]:
    """Binary HV em {0,1}."""
    state = rng.getstate()
    rng.seed(hash(key) & 0xFFFFFFFF)
    v = [rng.randint(0, 1) for _ in range(dim)]
    rng.setstate(state)
    return v


def hdc_bind(a: list[int], b: list[int]) -> list[int]:
    return [x ^ y for x, y in zip(a, b)]


def hdc_bundle(vecs: list[list[int]]) -> list[int]:
    n = len(vecs[0])
    out = []
    for i in range(n):
        s = sum(v[i] for v in vecs)
        out.append(1 if s * 2 >= len(vecs) else 0)
    return out


def hdc_sim(a: list[int], b: list[int]) -> float:
    ham = sum(x != y for x, y in zip(a, b))
    return 1.0 - (ham / len(a))


def fhrr_atom(rng: random.Random, key: str, dim: int) -> list[float]:
    state = rng.getstate()
    rng.seed((hash(key) ^ 0xA37E) & 0xFFFFFFFF)
    phases = [rng.random() * TWOPI for _ in range(dim)]
    rng.setstate(state)
    return phases


def fhrr_bind(a: list[float], b: list[float]) -> list[float]:
    return [(x + y) % TWOPI for x, y in zip(a, b)]


def fhrr_sim(a: list[float], b: list[float]) -> float:
    # Similaridade média cos(Δθ)
    s = 0.0
    for x, y in zip(a, b):
        s += math.cos(x - y)
    return s / len(a)


def build_stores(rng: random.Random):
    hdc_atoms: dict[str, list[int]] = {}
    fhrr_atoms: dict[str, list[float]] = {}

    def hdc(k: str) -> list[int]:
        if k not in hdc_atoms:
            hdc_atoms[k] = _seeded(rng, "hdc:" + k, DIM_HDC)
        return hdc_atoms[k]

    def fhrr(k: str) -> list[float]:
        if k not in fhrr_atoms:
            fhrr_atoms[k] = fhrr_atom(rng, "fhrr:" + k, DIM_FHRR)
        return fhrr_atoms[k]

    hdc_mem: list[tuple[str, str, str, list[int]]] = []
    fhrr_mem: list[tuple[str, str, str, list[float]]] = []
    for s, r, v in FACTS:
        role_h = hdc_bind(hdc(s), hdc(r))
        bound_h = hdc_bind(role_h, hdc(v))
        hdc_mem.append((s, r, v, bound_h))
        role_f = fhrr_bind(fhrr(s), fhrr(r))
        bound_f = fhrr_bind(role_f, fhrr(v))
        fhrr_mem.append((s, r, v, bound_f))
    return hdc, fhrr, hdc_mem, fhrr_mem


def recall_hdc(hdc, hdc_mem, s: str, r: str) -> str:
    q = hdc_bind(hdc(s), hdc(r))
    bound = next((b for fs, fr, _fv, b in hdc_mem if fs == s and fr == r), None)
    if bound is None:
        return ""
    best_v, best = None, -1.0
    for v in sorted({fv for _, _, fv, _ in hdc_mem}):
        # bound ⊕ value ≈ role quando value correto (XOR involutivo)
        role_est = hdc_bind(bound, hdc(v))
        sim = hdc_sim(q, role_est)
        if sim > best:
            best, best_v = sim, v
    return best_v or ""


def recall_fhrr(fhrr, fhrr_mem, s: str, r: str) -> str:
    q = fhrr_bind(fhrr(s), fhrr(r))
    bound = next((b for fs, fr, _fv, b in fhrr_mem if fs == s and fr == r), None)
    if bound is None:
        return ""
    best_v, best = None, -2.0
    for v in sorted({fv for _, _, fv, _ in fhrr_mem}):
        # bound = role ⊗ value ⇒ role ≈ bound − value (mod 2π)
        role_est = [(b - p) % TWOPI for b, p in zip(bound, fhrr(v))]
        sim = fhrr_sim(q, role_est)
        if sim > best:
            best, best_v = sim, v
    return best_v or ""


def main() -> int:
    ap = argparse.ArgumentParser(description="HDC↔FHRR interop probe (lab)")
    ap.add_argument("--out", type=str, default="", help="JSON de saída propose-only")
    ap.add_argument("--seed", type=int, default=42)
    args = ap.parse_args()

    rng = random.Random(args.seed)
    hdc, fhrr, hdc_mem, fhrr_mem = build_stores(rng)

    rows = []
    agree = 0
    for s, r, v_true in FACTS:
        pred_h = recall_hdc(hdc, hdc_mem, s, r)
        pred_f = recall_fhrr(fhrr, fhrr_mem, s, r)
        ok_h = pred_h == v_true
        ok_f = pred_f == v_true
        both = ok_h and ok_f and pred_h == pred_f
        if both:
            agree += 1
        rows.append(
            {
                "subject": s,
                "relation": r,
                "value_true": v_true,
                "hdc_pred": pred_h,
                "fhrr_pred": pred_f,
                "hdc_ok": ok_h,
                "fhrr_ok": ok_f,
                "top1_agree": both,
            }
        )

    n = len(FACTS)
    rate = agree / n if n else 0.0
    # Piso de sonda (pré-registrado frouxo para toy determinístico): ≥ 0.8
    go_probe = rate >= 0.8

    payload = {
        "ok": True,
        "probe": "SPIKE_05_hdc_fhrr_interop",
        "dim_hdc": DIM_HDC,
        "dim_fhrr": DIM_FHRR,
        "n_facts": n,
        "top1_agree_count": agree,
        "top1_agree_rate": round(rate, 4),
        "go_probe": go_probe,
        "promotes_gate": False,
        "rows": rows,
        "limitations": [
            "toy dims; not Symthaea BinaryHV 16384",
            "no AGPL path-dep",
            "does not touch T0 / CapGate",
        ],
    }
    out = propose(payload, stack="lab-sim-hdc-fhrr")

    text = json.dumps(out, ensure_ascii=False, indent=2)
    if args.out:
        path = Path(args.out)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text + "\n", encoding="utf-8")
        print(f"wrote {path}")
    else:
        print(text)

    return 0 if go_probe and out.get("action") == "propose" else 1


if __name__ == "__main__":
    raise SystemExit(main())
