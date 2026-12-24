#!/usr/bin/env python3
"""Sidecar T-LLM local: Qwen2.5-1.5B-Instruct (Apache-2.0) como doador de borda.

O AETHER escreve JSON em stdin e espera texto puro em stdout. Sem rede:
`local_files_only`. O modelo fica num servidor 127.0.0.1 para a conversa
não recarregar 1.5B a cada turno.

Pesos: `AETHER_LLM_MODEL_PATH` ou `~/.cache/aether-donor/qwen2.5-1.5b-instruct`.
Autoridade da prosa continua ≤ 96 no Rust. Este script não decide.
"""

from __future__ import annotations

import json
import os
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HOST = "127.0.0.1"
PORT = int(os.environ.get("AETHER_LLM_LOCAL_PORT", "18765"))
DEFAULT_MODEL = Path.home() / ".cache" / "aether-donor" / "qwen2.5-1.5b-instruct"
LOAD_WAIT_S = float(os.environ.get("AETHER_LLM_LOAD_WAIT_S", "120"))

_TOKENIZER = None
_MODEL = None
_MODEL_PATH = ""


def model_dir() -> Path:
    raw = os.environ.get("AETHER_LLM_MODEL_PATH", "").strip()
    path = Path(raw) if raw else DEFAULT_MODEL
    return path


def model_ready(path: Path) -> bool:
    return (path / "config.json").is_file() and (
        (path / "model.safetensors").is_file()
        or any(path.glob("*.safetensors"))
    )


def read_payload() -> dict:
    raw = sys.stdin.read()
    if not raw.strip():
        raise SystemExit("llm_local_hf: stdin vazio")
    doc = json.loads(raw)
    if not isinstance(doc, dict):
        raise SystemExit("llm_local_hf: payload não é objeto JSON")
    return doc


def build_messages(doc: dict) -> list[dict]:
    messages: list[dict] = []
    system = doc.get("system")
    if isinstance(system, str) and system.strip():
        messages.append({"role": "system", "content": system})
    for msg in doc.get("messages") or []:
        if not isinstance(msg, dict):
            continue
        role = msg.get("role")
        content = msg.get("content")
        if isinstance(role, str) and isinstance(content, str) and content.strip():
            messages.append({"role": role, "content": content})
    if not any(m["role"] == "user" for m in messages):
        question = doc.get("question")
        if isinstance(question, str) and question.strip():
            messages.append({"role": "user", "content": question})
    return messages


def load_model() -> None:
    global _TOKENIZER, _MODEL, _MODEL_PATH
    if _MODEL is not None:
        return
    path = model_dir()
    if not model_ready(path):
        raise SystemExit(f"llm_local_hf: pesos ausentes em {path}")
    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer

    _TOKENIZER = AutoTokenizer.from_pretrained(
        str(path), local_files_only=True, trust_remote_code=False
    )
    _MODEL = AutoModelForCausalLM.from_pretrained(
        str(path),
        local_files_only=True,
        trust_remote_code=False,
        torch_dtype=torch.float32,
    )
    _MODEL.eval()
    _MODEL_PATH = str(path)


def generate_text(messages: list[dict], max_tokens: int) -> str:
    load_model()
    assert _TOKENIZER is not None and _MODEL is not None
    import torch

    prompt = _TOKENIZER.apply_chat_template(
        messages, tokenize=False, add_generation_prompt=True
    )
    inputs = _TOKENIZER(prompt, return_tensors="pt")
    max_new = max(16, min(int(max_tokens), 512))
    with torch.no_grad():
        out = _MODEL.generate(
            **inputs,
            max_new_tokens=max_new,
            do_sample=False,
            pad_token_id=_TOKENIZER.eos_token_id,
        )
    gen = out[0][inputs["input_ids"].shape[-1] :]
    text = _TOKENIZER.decode(gen, skip_special_tokens=True)
    return text.strip()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt: str, *args) -> None:
        return

    def _send(self, code: int, body: bytes, ctype: str = "application/json") -> None:
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:
        if self.path.rstrip("/") != "/health":
            self._send(404, b'{"ok":false}')
            return
        ready = _MODEL is not None
        payload = json.dumps(
            {"ok": ready, "model": _MODEL_PATH, "port": PORT}
        ).encode("utf-8")
        self._send(200 if ready else 503, payload)

    def do_POST(self) -> None:
        if self.path.rstrip("/") != "/generate":
            self._send(404, b'{"ok":false}')
            return
        n = int(self.headers.get("Content-Length") or "0")
        raw = self.rfile.read(n) if n > 0 else b"{}"
        try:
            doc = json.loads(raw.decode("utf-8"))
            messages = build_messages(doc if isinstance(doc, dict) else {})
            if not messages:
                raise ValueError("sem mensagens")
            max_tokens = int((doc or {}).get("max_tokens") or 256)
            text = generate_text(messages, max_tokens)
        except Exception as exc:  # noqa: BLE001 — sidecar devolve erro honesto
            err = json.dumps({"ok": False, "error": str(exc)}).encode("utf-8")
            self._send(500, err)
            return
        body = json.dumps({"ok": True, "text": text}).encode("utf-8")
        self._send(200, body)


def serve() -> int:
    load_model()
    httpd = ThreadingHTTPServer((HOST, PORT), Handler)
    httpd.serve_forever()
    return 0


def health_ok() -> bool:
    try:
        with urllib.request.urlopen(
            f"http://{HOST}:{PORT}/health", timeout=1.5
        ) as resp:
            doc = json.loads(resp.read().decode("utf-8", "replace"))
        return bool(doc.get("ok"))
    except (urllib.error.URLError, OSError, json.JSONDecodeError, TimeoutError):
        return False


def port_open() -> bool:
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    sock.settimeout(0.4)
    try:
        return sock.connect_ex((HOST, PORT)) == 0
    finally:
        sock.close()


def ensure_server() -> None:
    if health_ok():
        return
    if not port_open():
        flags = 0
        if os.name == "nt":
            flags = (
                getattr(subprocess, "DETACHED_PROCESS", 0x00000008)
                | getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0x00000200)
                | getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000)
            )
        subprocess.Popen(
            [sys.executable, str(Path(__file__).resolve()), "--serve"],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            close_fds=True,
            creationflags=flags if os.name == "nt" else 0,
            start_new_session=(os.name != "nt"),
        )
    deadline = time.time() + LOAD_WAIT_S
    while time.time() < deadline:
        if health_ok():
            return
        time.sleep(0.4)
    raise SystemExit("llm_local_hf: servidor local não ficou pronto")


def ask_server(doc: dict) -> str:
    ensure_server()
    body = json.dumps(doc).encode("utf-8")
    req = urllib.request.Request(
        f"http://{HOST}:{PORT}/generate",
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=LOAD_WAIT_S) as resp:
        out = json.loads(resp.read().decode("utf-8", "replace"))
    text = out.get("text") if isinstance(out, dict) else None
    if not isinstance(text, str):
        return ""
    return text.strip()


def main() -> int:
    if "--serve" in sys.argv:
        return serve()
    if "--check" in sys.argv:
        path = model_dir()
        print(json.dumps({"ready": model_ready(path), "path": str(path)}))
        return 0 if model_ready(path) else 1
    try:
        doc = read_payload()
        text = ask_server(doc)
    except SystemExit as exc:
        print(str(exc), file=sys.stderr)
        return 2
    except (json.JSONDecodeError, urllib.error.URLError, OSError, TimeoutError) as exc:
        print(f"llm_local_hf: {exc}", file=sys.stderr)
        return 1
    if not text:
        print("llm_local_hf: resposta vazia", file=sys.stderr)
        return 1
    sys.stdout.write(text + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
