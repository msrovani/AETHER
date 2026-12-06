#!/usr/bin/env python3
"""Sidecar do T-LLM: LLM local como **borda** de linguagem do AETHER.

O AETHER escreve um JSON em stdin e espera **texto puro** em stdout:

    {"system": "...", "messages": [{"role": "user", "content": "..."}],
     "max_tokens": 256, "style": "factual"}

Este script conversa com o Ollama local e devolve a prosa. Ele **não** decide
nada: a resposta volta para o juíz P2 (`certify_utterance`), que rejeita prosa
sem slots (`sujeito`, `relação`, `valor`) e sem `fonte=`. Se o Ollama não
responder, sai com código != 0 e stdout vazio — o AETHER trata como `Err` e cai
no template extrativo (abstenção honesta, nunca invenção).

Configuração (ambas opcionais):

* `AETHER_LLM_OLLAMA` — base do Ollama (default `http://127.0.0.1:11434`).
* `AETHER_LLM_MODEL`  — modelo (default `gemma3:1b`).

Sem dependência externa (urllib da stdlib). Nada do prompt é logado: o texto
pode conter PII do usuário.
"""

from __future__ import annotations

import json
import os
import sys
import urllib.error
import urllib.request

DEFAULT_BASE = "http://127.0.0.1:11434"
DEFAULT_MODEL = "gemma3:1b"
HTTP_TIMEOUT_S = float(os.environ.get("AETHER_LLM_HTTP_TIMEOUT_S", "8"))


def read_payload() -> dict:
    raw = sys.stdin.read()
    if not raw.strip():
        raise SystemExit("llm_sidecar: stdin vazio (esperado JSON do AETHER)")
    doc = json.loads(raw)
    if not isinstance(doc, dict):
        raise SystemExit("llm_sidecar: payload não é objeto JSON")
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
    return messages


def ask_ollama(base: str, model: str, messages: list[dict], max_tokens: int) -> str:
    body = json.dumps(
        {
            "model": model,
            "messages": messages,
            "stream": False,
            "options": {"num_predict": max_tokens, "temperature": 0.0},
        }
    ).encode("utf-8")
    req = urllib.request.Request(
        f"{base.rstrip('/')}/api/chat",
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=HTTP_TIMEOUT_S) as resp:
        doc = json.loads(resp.read().decode("utf-8", "replace"))
    msg = doc.get("message") or {}
    text = msg.get("content") if isinstance(msg, dict) else None
    if not isinstance(text, str):
        return ""
    return text.strip()


def main() -> int:
    try:
        doc = read_payload()
    except SystemExit as e:  # payload inválido é erro do chamador
        print(str(e), file=sys.stderr)
        return 2
    except json.JSONDecodeError as e:
        print(f"llm_sidecar: JSON inválido: {e}", file=sys.stderr)
        return 2

    messages = build_messages(doc)
    if not messages:
        print("llm_sidecar: nenhuma mensagem válida", file=sys.stderr)
        return 2

    base = os.environ.get("AETHER_LLM_OLLAMA", DEFAULT_BASE)
    model = os.environ.get("AETHER_LLM_MODEL", DEFAULT_MODEL)
    try:
        max_tokens = int(doc.get("max_tokens") or 256)
    except (TypeError, ValueError):
        max_tokens = 256

    try:
        text = ask_ollama(base, model, messages, max(16, max_tokens))
    except (urllib.error.URLError, OSError, json.JSONDecodeError) as e:
        # stdout vazio: o AETHER cai no template e registra `llm_rejected`.
        print(f"llm_sidecar: backend indisponível: {e}", file=sys.stderr)
        return 1

    if not text:
        print("llm_sidecar: resposta vazia", file=sys.stderr)
        return 1
    sys.stdout.write(text + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
