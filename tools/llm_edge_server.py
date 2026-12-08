#!/usr/bin/env python3
"""Sidecar T-LLM: JSON do `LlmPort` em stdin -> texto em stdout.

Contrato (`src/agent/llm.rs`): stdin `{system, messages, max_tokens, style}`;
stdout texto puro. A borda **não decide**: só escreve. Autoridade fica em
quarentena no chamador.

Modelo: Qwen2.5-1.5B-Instruct (Apache-2.0), caminho em `AETHER_LLM_MODEL`.
`AETHER_LLM_MOCK=1` responde sem carregar pesos (teste do contrato).

Uso:
  $env:AETHER_LLM=1
  $env:AETHER_LLM_CMD="python tools/llm_edge_server.py"
  $env:AETHER_LLM_MODEL="C:/Users/msrov/.cache/aether-donor/qwen2.5-1.5b-instruct"
"""
from __future__ import annotations

import json
import os
import sys


def main() -> int:
    try:
        payload = json.load(sys.stdin)
    except json.JSONDecodeError as e:
        print(f"payload inválido: {e}", file=sys.stderr)
        return 2
    messages = payload.get("messages", [])
    system = payload.get("system", "")
    max_new = int(payload.get("max_tokens", 128))

    if os.environ.get("AETHER_LLM_MOCK") == "1":
        user = next(
            (m.get("content", "") for m in reversed(messages) if m.get("role") == "user"),
            "",
        )
        print(f"[mock] {user[:120]}")
        return 0

    model_path = os.environ.get("AETHER_LLM_MODEL", "")
    if not model_path:
        print("AETHER_LLM_MODEL não definido", file=sys.stderr)
        return 2

    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer

    tok = AutoTokenizer.from_pretrained(model_path)
    device = "cuda" if torch.cuda.is_available() else "cpu"
    model = AutoModelForCausalLM.from_pretrained(
        model_path, torch_dtype=torch.float16
    ).to(device)
    chat = ([{"role": "system", "content": system}] if system else []) + messages
    text = tok.apply_chat_template(chat, tokenize=False, add_generation_prompt=True)
    ids = tok(text, return_tensors="pt").to(model.device)
    with torch.no_grad():
        out = model.generate(**ids, max_new_tokens=max_new, do_sample=False)
    print(tok.decode(out[0, ids["input_ids"].shape[1] :], skip_special_tokens=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
