#!/usr/bin/env python3
"""Sidecar de embedding do AETHER (JSON por linha em stdin/stdout).

Modelo: Qwen3-Embedding-0.6B (era **candidata**, 768d), CPU, pesos do cache HF.
Autoridade do que sai daqui: <= 120 (quarentena). Nunca e BGE-M3.

Contrato:
  entrada  {"texts": ["..."], "instruction": "opcional"}
  saida    {"ok": true, "model": "...", "dim": 768, "vectors": [[...]]}
           {"ok": false, "error": "..."}

Uso: python tools/embed_server.py < pedidos.jsonl > respostas.jsonl
"""
from __future__ import annotations

import json
import os
import sys

import torch
from transformers import AutoModel, AutoTokenizer

MODEL_ID = "Qwen/Qwen3-Embedding-0.6B"
# O cache HF pode estar incompleto; o donor local tem os pesos.
MODEL_PATH = os.environ.get("AETHER_EMBED_MODEL") or os.path.expanduser(
    "~/.cache/aether-donor/qwen3-embedding-0.6b"
)
NATIVE_DIM = 1024
# A era declarada no AETHER é 768 (MRL): trunca e renormaliza.
DEFAULT_DIM = 768
MAX_LEN = 512
# `cls` (BGE-M3) ou `last` (Qwen3-Embedding).
POOLING = os.environ.get("AETHER_EMBED_POOLING", "last").lower()


def load():
    tokenizer = AutoTokenizer.from_pretrained(
        MODEL_PATH,
        # last-token exige padding à esquerda; CLS exige à direita.
        padding_side="left" if POOLING == "last" else "right",
        local_files_only=True,
    )
    model = AutoModel.from_pretrained(MODEL_PATH, local_files_only=True)
    model.eval()
    return tokenizer, model


def embed(tokenizer, model, texts: list[str], dim: int = DEFAULT_DIM) -> torch.Tensor:
    batch = tokenizer(
        texts,
        padding=True,
        truncation=True,
        max_length=MAX_LEN,
        return_tensors="pt",
    )
    with torch.no_grad():
        out = model(**batch)
    # Pooling: `last` (Qwen3-Embedding) ou `cls` (BGE-M3), + normalizacao L2.
    hidden = out.last_hidden_state
    last = hidden[:, -1] if POOLING == "last" else hidden[:, 0]
    vec = torch.nn.functional.normalize(last, p=2, dim=-1)
    if 0 < dim < vec.shape[1]:
        # MRL: truncar e renormalizar.
        vec = torch.nn.functional.normalize(vec[:, :dim], p=2, dim=-1)
    return vec


def main() -> int:
    tokenizer, model = load()
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            request = json.loads(line)
        except json.JSONDecodeError as err:
            print(json.dumps({"ok": False, "error": f"json: {err}"}), flush=True)
            continue
        texts = [str(t) for t in (request.get("texts") or [])]
        if not texts:
            print(json.dumps({"ok": False, "error": "texts vazio"}), flush=True)
            continue
        instruction = request.get("instruction")
        if instruction:
            texts = [f"Instruct: {instruction}\nQuery: {t}" for t in texts]
        dim = int(request.get("dim") or DEFAULT_DIM)
        vectors = embed(tokenizer, model, texts, dim)
        print(
            json.dumps(
                {
                    "ok": True,
                    "model": MODEL_ID,
                    "native_dim": NATIVE_DIM,
                    "dim": int(vectors.shape[1]),
                    "vectors": vectors.tolist(),
                }
            ),
            flush=True,
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
