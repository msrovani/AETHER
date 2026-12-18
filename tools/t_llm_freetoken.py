#!/usr/bin/env python3
"""
Tema 5 (Item 5.1 / 5.2) — Adaptador externo T-LLM para FreeToken / OpenAI-compat
com Ancoras Semanticas de Prefixo (FreeToken §3.1, arXiv:2608.16157).

Contrato AETHER (`src/agent/llm.rs`):
- Le payload JSON do stdin (`system`, `messages`, `facts`, `question`, `style`, `max_tokens`);
- Aplica ancoras semanticas de prefixo imutaveis para maximizar cache hit de KV/estado;
- Envia ao endpoint HTTP local configurado em `AETHER_FREETOKEN_URL` (default loopback);
- Escreve texto puro no stdout (autoridade permanece travada em <= 120 + juiz P2 no Rust).
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
from typing import Any

ANCHOR_CONTRACT = "[AETHER_ANCHOR:CONTRACT_V1]"
ANCHOR_HISTORY = "[AETHER_ANCHOR:HISTORY_BOUNDARY]"
ANCHOR_CLAIMS = "[AETHER_ANCHOR:CURRENT_CLAIMS]"


def build_anchored_messages(payload: dict[str, Any]) -> list[dict[str, str]]:
    """Separa prefixo imutavel (contrato), historico ancorado e sufixo mutavel (claims)."""
    system_text = str(payload.get("system", "")).strip()
    anchored_system = f"{ANCHOR_CONTRACT}\n{system_text}"

    messages: list[dict[str, str]] = [{"role": "system", "content": anchored_system}]

    raw_history = payload.get("messages") or []
    for idx, msg in enumerate(raw_history):
        if not isinstance(msg, dict):
            continue
        role = str(msg.get("role", "user"))
        if role not in ("user", "assistant"):
            continue
        content = str(msg.get("content", "")).strip()
        if not content:
            continue
        messages.append(
            {
                "role": role,
                "content": f"{ANCHOR_HISTORY}:{idx}\n{content}",
            }
        )

    facts = payload.get("facts") or []
    facts_block = "\n".join(str(f) for f in facts) if isinstance(facts, list) else str(facts)
    question = str(payload.get("question", "")).strip()
    style = str(payload.get("style", "factual")).strip()

    user_suffix = (
        f"{ANCHOR_CLAIMS}\n"
        f"estilo={style}\n"
        f"fatos:\n{facts_block}\n"
        f"pergunta: {question}"
    )
    messages.append({"role": "user", "content": user_suffix})
    return messages


def serialize_flat_prompt(messages: list[dict[str, str]]) -> str:
    """Serializa mensagens de forma canonica para medicao exata de prefixo comum."""
    return "\n<|turn|>\n".join(f"{m['role']}:\n{m['content']}" for m in messages)


def validate_endpoint_url(url: str) -> str:
    """Restringe o endpoint a http/https com host explicito (anti-SSRF basico)."""
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme not in ("http", "https") or not parsed.netloc:
        raise ValueError(f"URL invalida para AETHER_FREETOKEN_URL: {url!r}")
    return url


def call_openai_compat(
    url: str,
    model: str,
    messages: list[dict[str, str]],
    max_tokens: int,
    timeout_s: float,
) -> str:
    body = json.dumps(
        {
            "model": model,
            "messages": messages,
            "max_tokens": max_tokens,
            "temperature": 0.0,
        }
    ).encode("utf-8")
    req = urllib.request.Request(
        url,
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=timeout_s) as resp:
        data = json.loads(resp.read().decode("utf-8"))
    choices = data.get("choices") or []
    if not choices:
        raise RuntimeError("Resposta sem choices do backend")
    msg = choices[0].get("message") or {}
    return str(msg.get("content", "")).strip()


def main() -> int:
    parser = argparse.ArgumentParser(description="Adaptador T-LLM externo para FreeToken")
    parser.add_argument(
        "--dry-run-anchors",
        action="store_true",
        help="Imprime o JSON de mensagens ancoradas sem chamar rede",
    )
    args = parser.parse_args()

    raw = sys.stdin.read()
    if not raw.strip():
        sys.stderr.write("erro: stdin vazio\n")
        return 2
    try:
        payload = json.loads(raw)
    except json.JSONDecodeError as exc:
        sys.stderr.write(f"erro: JSON invalido no stdin: {exc}\n")
        return 2

    messages = build_anchored_messages(payload)
    if args.dry_run_anchors:
        sys.stdout.write(json.dumps({"messages": messages}, ensure_ascii=False))
        return 0

    url = validate_endpoint_url(
        os.environ.get("AETHER_FREETOKEN_URL", "http://127.0.0.1:8000/v1/chat/completions")
    )
    model = os.environ.get("AETHER_FREETOKEN_MODEL", "Qwen3.6-35B-A3B")
    timeout_s = float(os.environ.get("AETHER_FREETOKEN_TIMEOUT_S", "10.0"))
    max_tokens = int(payload.get("max_tokens", 256))

    try:
        text = call_openai_compat(url, model, messages, max_tokens, timeout_s)
    except (urllib.error.URLError, TimeoutError, RuntimeError, OSError) as exc:
        sys.stderr.write(f"backend_unavailable: {exc}\n")
        return 3

    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
