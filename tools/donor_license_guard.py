#!/usr/bin/env python3
"""Guarda de licença dos doadores F4/borda.

Recusa modelo NC, GPL, AGPL ou pesquisa. Não baixa peso. F4 permanece NO-GO:
trocar o default não reabre o gate.
"""
from __future__ import annotations

# Ids Hugging Face / nomes curtos bloqueados (LICENSE reaberto em 2026-12-23).
BLOCKED = {
    "jinaai/jina-colbert-v2": "CC-BY-NC-4.0",
    "jinaai/jina-embeddings-v5-text-small": "CC-BY-NC-4.0",
    "jinaai/jina-reranker-v3": "CC-BY-NC-4.0",
    "naver/splade-v3": "CC-BY-NC-SA-4.0",
    "naver/splade-cocondenser-ensembledistil": "CC-BY-NC-SA-4.0",
    "babelscape/mrebel-large": "CC-BY-NC-SA-4.0",
    "jackboyla/glirel-large-v0": "CC-BY-NC-SA-4.0",
    "firstpixel/f5-tts-pt-br": "CC-BY-NC-4.0",
    "coqui/xtts-v2": "CPML-NC",
    "salesforce/xlam-2-1b-fc-r": "CC-BY-NC-4.0",
    "qwen/qwen2.5-coder-3b-instruct": "Qwen-Research-NC",
    "ibm-granite/granite-speech-5.0-470m-turboctc-nc": "CC-BY-NC-SA-4.0",
}


def refuse_if_blocked(model: str) -> None:
    key = model.strip().lower().replace("\\", "/")
    reason = BLOCKED.get(key)
    if reason is None:
        # Path de cache HF que termina com org/name completo.
        for blocked, lic in BLOCKED.items():
            if key.endswith(blocked):
                reason = lic
                break
    if reason is not None:
        raise SystemExit(
            f"doador bloqueado: {model} ({reason}). "
            "Use um checkpoint Apache/MIT/BSD da allowlist. F4 continua NO-GO."
        )
