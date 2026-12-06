#!/usr/bin/env python3
"""Servidor MCP falso (JSON-RPC 2.0 sobre stdio) para o gate F2.

Só o que o gate precisa: `initialize`, `tools/list`, `tools/call` com três
tools — `echo` (devolve o argumento), `boom` (erro de tool) e `slow` (dorme,
para provar o timeout). Nada de rede, nada de estado.

Uso: `python -u tools/fake_mcp_server.py`.
"""

from __future__ import annotations

import json
import sys
import time

TOOLS = [
    {
        "name": "echo",
        "description": "devolve o texto recebido",
        "inputSchema": {"type": "object", "required": ["query"]},
    },
    {
        "name": "boom",
        "description": "sempre falha",
        "inputSchema": {"type": "object", "required": ["query"]},
    },
    {
        "name": "slow",
        "description": "demora 2s (teste de timeout)",
        "inputSchema": {"type": "object", "required": ["query"]},
    },
]


def reply(msg_id, result=None, error=None) -> dict:
    out = {"jsonrpc": "2.0", "id": msg_id}
    if error is not None:
        out["error"] = error
    else:
        out["result"] = result
    return out


def handle(msg: dict) -> dict | None:
    method = msg.get("method")
    msg_id = msg.get("id")
    if method == "initialize":
        return reply(
            msg_id,
            {
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "fake-mcp", "version": "0"},
            },
        )
    if method == "tools/list":
        return reply(msg_id, {"tools": TOOLS})
    if method == "tools/call":
        params = msg.get("params") or {}
        name = params.get("name")
        args = params.get("arguments") or {}
        text = args.get("query") or args.get("q") or ""
        if name == "echo":
            return reply(
                msg_id,
                {"content": [{"type": "text", "text": f"echo:{text}"}], "isError": False},
            )
        if name == "boom":
            return reply(
                msg_id,
                {"content": [{"type": "text", "text": "falha proposital"}], "isError": True},
            )
        if name == "slow":
            time.sleep(2.0)
            return reply(msg_id, {"content": [{"type": "text", "text": "lento"}], "isError": False})
        return reply(msg_id, error={"code": -32601, "message": f"tool desconhecida: {name}"})
    if method and method.startswith("notifications/"):
        return None  # notificação não tem resposta
    return reply(msg_id, error={"code": -32601, "message": f"método desconhecido: {method}"})


def main() -> int:
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if not isinstance(msg, dict):
            continue
        out = handle(msg)
        if out is not None:
            sys.stdout.write(json.dumps(out) + "\n")
            sys.stdout.flush()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
