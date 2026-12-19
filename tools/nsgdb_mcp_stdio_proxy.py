#!/usr/bin/env python3
"""Proxy MCP stdio → gateway HTTP do AETHER.

IDEs que só falam stdio (Cursor/OpenCode) lançam este processo. Ele NÃO abre
o memory.db: encaminha JSON-RPC a http://127.0.0.1:8090/mcp. Se o gateway
estiver fora, tenta subi-lo uma vez.

Uso: python -u tools/nsgdb_mcp_stdio_proxy.py
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

AETHER_ROOT = Path(__file__).resolve().parent.parent
GATEWAY_PY = Path(__file__).resolve().parent / "nsgdb_http_gateway.py"
DEFAULT_URL = "http://127.0.0.1:8090/mcp"
HEALTH_URL = "http://127.0.0.1:8090/health"
START_WAIT_S = 12.0


def gateway_ok() -> bool:
    try:
        with urllib.request.urlopen(HEALTH_URL, timeout=1.0) as resp:
            data = json.loads(resp.read().decode("utf-8"))
            return bool(data.get("ok"))
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError):
        return False


def start_gateway() -> None:
    creation = 0
    if os.name == "nt":
        creation = subprocess.CREATE_NEW_PROCESS_GROUP | subprocess.DETACHED_PROCESS  # type: ignore[attr-defined]
    log = AETHER_ROOT / "target" / "nsgdb_http_gateway.stdout.log"
    log.parent.mkdir(parents=True, exist_ok=True)
    out = log.open("a", encoding="utf-8")
    subprocess.Popen(
        [sys.executable, "-u", str(GATEWAY_PY)],
        cwd=str(AETHER_ROOT),
        stdout=out,
        stderr=subprocess.STDOUT,
        creationflags=creation,
        close_fds=False,
    )


def ensure_gateway() -> None:
    if gateway_ok():
        return
    start_gateway()
    deadline = time.time() + START_WAIT_S
    while time.time() < deadline:
        if gateway_ok():
            return
        time.sleep(0.2)
    raise RuntimeError("gateway nsgdb HTTP :8090 não subiu")


def post_mcp(url: str, payload: dict) -> dict | None:
    body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
    req = urllib.request.Request(
        url,
        data=body,
        method="POST",
        headers={
            "Content-Type": "application/json",
            "Accept": "application/json, text/event-stream",
            "Mcp-Session-Id": "aether-nsgdb-knowledge",
        },
    )
    with urllib.request.urlopen(req, timeout=15.0) as resp:
        raw = resp.read()
        if resp.status == 202 or not raw:
            return None
        text = raw.decode("utf-8")
        if text.lstrip().startswith("data:"):
            for line in reversed(text.splitlines()):
                if line.startswith("data:"):
                    piece = line[5:].strip()
                    if piece.startswith("{"):
                        return json.loads(piece)
            return None
        return json.loads(text)


def main() -> int:
    # O protocolo MCP é UTF-8. No Windows o stdout/stdin de um pipe herdam a
    # code page (cp1252) e `→`/acentos quebram a escrita (ou corrompem a
    # leitura). Fixa UTF-8 nos três streams antes de qualquer I/O.
    for stream in (sys.stdin, sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, ValueError):
            pass
    url = os.environ.get("NSGDB_MCP_URL", DEFAULT_URL)
    try:
        ensure_gateway()
    except Exception as exc:  # noqa: BLE001
        sys.stderr.write(f"[nsgdb-stdio-proxy] {exc}\n")
        return 1
    for raw in sys.stdin:
        line = raw.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            err = {"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "Parse error"}}
            sys.stdout.write(json.dumps(err) + "\n")
            sys.stdout.flush()
            continue
        try:
            result = post_mcp(url, msg)
        except Exception as exc:  # noqa: BLE001
            if "id" not in msg:
                continue
            result = {
                "jsonrpc": "2.0",
                "id": msg.get("id"),
                "error": {"code": -32000, "message": str(exc)},
            }
        if result is None:
            continue
        sys.stdout.write(json.dumps(result, ensure_ascii=False) + "\n")
        sys.stdout.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main())
