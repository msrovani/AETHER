#!/usr/bin/env python3
"""F2 lab: atestação de transição de estado (commitment) — T2 only.

HITL do dono autorizou a fase F2 (2026-12-30) como **lab propose-only**, sem
crate nova no aether_engine e sem path AGPL/Symthaea.

Isto NÃO é uma prova ZK (Binius/Winterfell/RISC0). É o envelope + commitment
SHA-256 do que um circuito ZK provaria depois (F2b = crate allowlist + HITL
separado). Porta 1 / T0 intocados.

Uso:
  python lab/sim/zkp_transition_attest.py
  python lab/sim/zkp_transition_attest.py --out data/lab_zkp_transition_attest.json
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "lab"))

from contracts.envelope import propose  # noqa: E402


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def canonical_json(obj: object) -> bytes:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode(
        "utf-8"
    )


def attest_transition(
    *,
    before: dict,
    after: dict,
    claim: str,
    scope: str = "org:1/run:0/app:1",
) -> dict:
    """Commitment C = H(before || after || claim || scope). Verifier checa igualdade."""
    preimage = {
        "before": before,
        "after": after,
        "claim": claim,
        "scope": scope,
        "scheme": "aether.lab.transition_commit/v1",
        "note": "NOT a ZK proof; commitment stub for future prover (F2b)",
    }
    digest = sha256_hex(canonical_json(preimage))
    # "Proof" lab = recompute; real ZK would hide preimage and prove predicate.
    return {
        "scheme": preimage["scheme"],
        "commitment": digest,
        "claim": claim,
        "scope": scope,
        "before_digest": sha256_hex(canonical_json(before)),
        "after_digest": sha256_hex(canonical_json(after)),
        "verified_locally": True,  # open commitment: recompute matches
        "zk_proof": None,
        "zk_backend": None,
        "limitations": [
            "not zero-knowledge",
            "not Binius/Winterfell/RISC0",
            "no AGPL dependency",
            "does not run in T0",
            "F2b real prover requires separate HITL + dependency allowlist",
        ],
    }


def verify_commitment(attestation: dict, *, before: dict, after: dict, claim: str, scope: str) -> bool:
    again = attest_transition(before=before, after=after, claim=claim, scope=scope)
    return again["commitment"] == attestation.get("commitment")


def main() -> int:
    ap = argparse.ArgumentParser(description="F2 transition commitment attest (lab)")
    ap.add_argument("--out", type=str, default="")
    args = ap.parse_args()

    # Toy transition: act→abstain sob contradição (espelha disciplina AETHER).
    before = {
        "verdict": "propose",
        "false_act": 0,
        "phase_energy": 0.42,
        "facts": ["aether|proibe|backpropagation"],
    }
    after = {
        "verdict": "abstain",
        "false_act": 0,
        "phase_energy": 0.41,
        "reason": "typed_contradiction",
        "facts": ["aether|proibe|backpropagation", "aether|permite|backpropagation"],
    }
    claim = "transition:propose->abstain under typed contradiction; false_act=0"
    scope = "org:1/run:0/app:AETHER"

    att = attest_transition(before=before, after=after, claim=claim, scope=scope)
    ok = verify_commitment(att, before=before, after=after, claim=claim, scope=scope)

    # Tamper check: altered after must fail
    tampered = dict(after)
    tampered["verdict"] = "act"
    tamper_ok = not verify_commitment(att, before=before, after=tampered, claim=claim, scope=scope)

    payload = {
        "ok": ok and tamper_ok,
        "probe": "F2_zkp_transition_attest_lab",
        "hitl_authorized_phase": "F2-lab-stub-2026-12-30",
        "promotes_gate": False,
        "attestation": att,
        "verify_ok": ok,
        "tamper_detect_ok": tamper_ok,
        "f2b_blocked": {
            "reason": "real ZK prover crate not on allowlist; AGPL Symthaea path forbidden in engine",
            "next": "HITL propose MIT/Apache prover or external sidecar; update DEPENDENCY_POLICY",
        },
    }
    out = propose(payload, stack="lab-sim-zkp-attest")

    text = json.dumps(out, ensure_ascii=False, indent=2)
    if args.out:
        path = Path(args.out)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text + "\n", encoding="utf-8")
        print(f"wrote {path}")
    else:
        print(text)

    return 0 if out.get("ok") and out.get("action") == "propose" else 1


if __name__ == "__main__":
    raise SystemExit(main())
