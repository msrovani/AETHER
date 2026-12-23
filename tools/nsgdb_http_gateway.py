#!/usr/bin/env python3
"""Gateway HTTP MCP: único writer do DB de conhecimento do AETHER.

O mcp_server do neural-sgdb fala só stdio e trava o ficheiro (1 writer).
Este processo abre o DB dedicado uma vez e atende vários clientes em
POST /mcp (JSON-RPC). Não substitui o core; só multiplexa o transporte.

Uso:
  python -u tools/nsgdb_http_gateway.py
  python -u tools/nsgdb_http_gateway.py --port 8090
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

AETHER_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_DB = AETHER_ROOT / ".nsgdb" / "memory.db"
DEFAULT_HOST = "127.0.0.1"
DEFAULT_PORT = 8090
HEALTH_PATH = "/health"
MCP_PATH = "/mcp"
MAX_BODY = 1 << 20
SESSION_ID = "aether-nsgdb-knowledge"
LOG_PATH = AETHER_ROOT / "target" / "nsgdb_http_gateway.log"
RESTART_COOLDOWN_S = 2.0


def nsgdb_root() -> Path:
    env = os.environ.get("NEURAL_SGDB_ROOT")
    if env:
        return Path(env)
    return AETHER_ROOT.parent / "neural-sgdb"


def find_mcp_server() -> Path:
    root = nsgdb_root()
    candidates = [
        root / ".nsgdb" / "bin" / "mcp_server.exe",
        root / "target" / "mcp-release" / "release" / "examples" / "mcp_server.exe",
        root / "target" / "release" / "examples" / "mcp_server.exe",
        root / ".nsgdb" / "bin" / "mcp_server",
        root / "target" / "release" / "examples" / "mcp_server",
    ]
    for path in candidates:
        if path.is_file():
            return path
    raise FileNotFoundError(
        "mcp_server ausente. Rode: powershell -File "
        f"{root / 'scripts' / 'mcp-install.ps1'}"
    )


_LOG_LOCK = threading.Lock()


def log_line(msg: str) -> None:
    stamp = time.strftime("%Y-%m-%d %H:%M:%S")
    with _LOG_LOCK:
        LOG_PATH.parent.mkdir(parents=True, exist_ok=True)
        with LOG_PATH.open("a", encoding="utf-8") as fh:
            fh.write(f"[{stamp}] {msg}\n")


class StdioBackend:
    """Um processo mcp_server; pedidos serializados (o core não é concurrente)."""

    def __init__(self, db_path: Path) -> None:
        self.db_path = db_path
        self._lock = threading.Lock()
        self._proc: subprocess.Popen[str] | None = None
        self._stderr_thread: threading.Thread | None = None
        self._last_restart_ts: float = 0.0

    def start(self) -> None:
        self.db_path.parent.mkdir(parents=True, exist_ok=True)
        exe = find_mcp_server()
        env = os.environ.copy()
        env["NEURAL_SGDB_DB"] = str(self.db_path)
        env.setdefault("NEURAL_SGDB_DEFAULT_SCOPE", "aether/project")
        self._proc = subprocess.Popen(
            [str(exe)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
            text=True,
            encoding="utf-8",
            bufsize=1,
        )
        self._stderr_thread = threading.Thread(target=self._drain_stderr, daemon=True)
        self._stderr_thread.start()
        time.sleep(0.15)
        if self._proc.poll() is not None:
            raise RuntimeError(
                f"mcp_server saiu no boot (code={self._proc.returncode}); veja {LOG_PATH}"
            )
        log_line(f"backend pid={self._proc.pid} db={self.db_path} exe={exe}")

    def _drain_stderr(self) -> None:
        proc = self._proc
        if proc is None or proc.stderr is None:
            return
        for line in proc.stderr:
            log_line("mcp_server: " + line.rstrip())

    def alive(self) -> bool:
        return self._proc is not None and self._proc.poll() is None

    def pid(self) -> int | None:
        return None if self._proc is None else self._proc.pid

    def ensure_alive(self) -> bool:
        if self.alive():
            return True
        with self._lock:
            if self.alive():
                return True
            now = time.monotonic()
            if now - self._last_restart_ts < RESTART_COOLDOWN_S:
                return False
            self._last_restart_ts = now
            log_line("backend offline; reiniciando mcp_server")
            self.stop()
            try:
                self.start()
            except Exception as exc:  # noqa: BLE001 — falha no boot não derruba o HTTP
                log_line(f"restart backend falhou: {exc}")
                return False
            return self.alive()

    def roundtrip(self, payload: dict[str, Any]) -> dict[str, Any] | None:
        if not self.ensure_alive() or self._proc is None:
            raise RuntimeError("mcp_server offline")
        stdin = self._proc.stdin
        stdout = self._proc.stdout
        if stdin is None or stdout is None:
            raise RuntimeError("stdio do mcp_server indisponível")
        line = json.dumps(payload, ensure_ascii=False, separators=(",", ":"))
        with self._lock:
            stdin.write(line + "\n")
            stdin.flush()
            if "id" not in payload:
                return None
            raw = stdout.readline()
        if not raw:
            raise RuntimeError("mcp_server fechou stdout")
        return json.loads(raw)

    def stop(self) -> None:
        proc = self._proc
        if proc is None:
            return
        try:
            if proc.stdin:
                proc.stdin.close()
        except OSError:
            pass
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
        log_line("backend encerrado")


BACKEND: StdioBackend | None = None


class McpHandler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt: str, *args: Any) -> None:
        log_line("http: " + (fmt % args))

    def _send(self, code: int, body: bytes, content_type: str, extra: dict[str, str] | None = None) -> None:
        self.send_response(code)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Mcp-Session-Id", SESSION_ID)
        self.send_header("Connection", "close")
        if extra:
            for key, value in extra.items():
                self.send_header(key, value)
        self.end_headers()
        if body:
            self.wfile.write(body)

    def do_GET(self) -> None:  # noqa: N802
        if self.path.split("?", 1)[0] == HEALTH_PATH:
            backend = BACKEND
            ok = bool(backend and backend.ensure_alive())
            payload = {
                "ok": ok,
                "db": str(backend.db_path) if backend else None,
                "backend_pid": backend.pid() if backend else None,
                "mcp": MCP_PATH,
            }
            raw = json.dumps(payload, ensure_ascii=False).encode("utf-8")
            self._send(200 if payload["ok"] else 503, raw, "application/json")
            return
        if self.path.split("?", 1)[0] == MCP_PATH:
            self._send(405, b"", "text/plain", {"Allow": "POST"})
            return
        self._send(404, b"not found", "text/plain")

    def do_POST(self) -> None:  # noqa: N802
        if self.path.split("?", 1)[0] != MCP_PATH:
            self._send(404, b"not found", "text/plain")
            return
        try:
            length = int(self.headers.get("Content-Length") or "0")
        except ValueError:
            self._send(400, b"invalid content-length", "text/plain")
            return
        if length <= 0 or length > MAX_BODY:
            self._send(400, b"invalid content-length", "text/plain")
            return
        raw = self.rfile.read(length)
        try:
            msg = json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError):
            err = {"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "Parse error"}}
            body = json.dumps(err).encode("utf-8")
            self._send(200, body, "application/json")
            return
        if not isinstance(msg, dict):
            err = {"jsonrpc": "2.0", "id": None, "error": {"code": -32600, "message": "Invalid Request"}}
            body = json.dumps(err).encode("utf-8")
            self._send(200, body, "application/json")
            return
        backend = BACKEND
        if backend is None:
            self._send(503, b"backend missing", "text/plain")
            return
        try:
            result = backend.roundtrip(msg)
        except Exception as exc:  # noqa: BLE001 — borda HTTP: devolve erro JSON-RPC
            log_line(f"roundtrip fail: {exc}")
            err = {
                "jsonrpc": "2.0",
                "id": msg.get("id"),
                "error": {"code": -32000, "message": str(exc)},
            }
            self._send(200, json.dumps(err).encode("utf-8"), "application/json")
            return
        if result is None:
            self._send(202, b"", "application/json")
            return
        self._send(200, json.dumps(result, ensure_ascii=False).encode("utf-8"), "application/json")


def health_ok(host: str, port: int) -> bool:
    url = f"http://{host}:{port}{HEALTH_PATH}"
    try:
        with urllib.request.urlopen(url, timeout=1.0) as resp:
            data = json.loads(resp.read().decode("utf-8"))
            return bool(data.get("ok"))
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError):
        return False


def serve(host: str, port: int, db_path: Path) -> None:
    global BACKEND
    if health_ok(host, port):
        log_line("gateway já saudável; saindo")
        return
    backend = StdioBackend(db_path)
    backend.start()
    BACKEND = backend
    httpd = ThreadingHTTPServer((host, port), McpHandler)
    log_line(f"listen http://{host}:{port}{MCP_PATH}")
    print(f"nsgdb-http-gateway http://{host}:{port}{MCP_PATH} db={db_path}", flush=True)
    try:
        httpd.serve_forever()
    finally:
        httpd.server_close()
        backend.stop()


def main() -> int:
    parser = argparse.ArgumentParser(description="Gateway HTTP MCP do nsgdb (AETHER)")
    parser.add_argument("--host", default=DEFAULT_HOST)
    parser.add_argument("--port", type=int, default=DEFAULT_PORT)
    parser.add_argument("--db", default=str(DEFAULT_DB))
    args = parser.parse_args()
    if args.host not in ("127.0.0.1", "localhost"):
        print("recusado: bind só em loopback", file=sys.stderr)
        return 2
    try:
        serve(args.host, args.port, Path(args.db))
    except OSError as exc:
        if health_ok(args.host, args.port):
            return 0
        print(f"falha ao subir gateway: {exc}", file=sys.stderr)
        return 1
    except Exception as exc:  # noqa: BLE001
        print(f"falha ao subir gateway: {exc}", file=sys.stderr)
        log_line(f"boot fail: {exc}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
