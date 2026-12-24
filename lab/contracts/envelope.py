"""Envelope Propose-only do aether-lab (L1).

Cap duro: action=propose, authority<=120, effect=null, effect_allowed=false.
"""
from __future__ import annotations

from datetime import datetime, timezone
from typing import Any

AUTHORITY_CAP = 120
LAB_ID = "aether-lab"


def propose(payload: dict[str, Any] | None = None, *, stack: str = "pytorch-sidecar") -> dict[str, Any]:
    out: dict[str, Any] = {
        "ok": True,
        "action": "propose",
        "authority": AUTHORITY_CAP,
        "effect": None,
        "effect_allowed": False,
        "lab": LAB_ID,
        "stack": stack,
        "promotes_gate": False,
        "ts_utc": datetime.now(timezone.utc).isoformat(),
    }
    if payload:
        out.update(payload)
    # Cinto: reaplicar após merge.
    out["action"] = "propose"
    try:
        auth = int(out.get("authority", AUTHORITY_CAP))
    except (TypeError, ValueError):
        auth = AUTHORITY_CAP
    out["authority"] = min(max(0, auth), AUTHORITY_CAP)
    out["effect"] = None
    out["effect_allowed"] = False
    out["promotes_gate"] = False
    out["lab"] = LAB_ID
    return out


def error(msg: str, *, stack: str = "pytorch-sidecar") -> dict[str, Any]:
    return propose({"ok": False, "error": msg}, stack=stack)


def validate_inbound(req: dict[str, Any]) -> dict[str, Any] | None:
    """Recusa pedidos que tentem escalar Act/Effect/auth. None = ok."""
    action = str(req.get("action") or "propose").lower()
    if action in ("act", "execute", "irreversible"):
        return error(f"cinto: action={action} recusada (Propose-only)")
    if req.get("effect") is not None:
        return error("cinto: effect != null recusado")
    if req.get("effect_allowed") is True:
        return error("cinto: effect_allowed=true recusado")
    auth = req.get("authority")
    if auth is not None:
        try:
            if int(auth) > AUTHORITY_CAP:
                return error(f"cinto: authority={auth} > {AUTHORITY_CAP} recusado")
        except (TypeError, ValueError):
            return error("cinto: authority inválida")
    return None
