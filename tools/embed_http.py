#!/usr/bin/env python3
"""Ponte HTTP mínima para o embedder local usado pelo `embed_eval.py`.

O eval fala `POST /embed_batch {"texts": [...]}` → `{"embeddings": [[...]]}`
(e `GET /health`). Os runners antigos do repo esperavam outra API do
`embed_server.py`; esta ponte usa sentence-transformers direto, num processo
só, sem órfãos.

Uso:
  python tools/embed_http.py --model BAAI/bge-m3 --port 8788
  python tools/embed_http.py --model Qwen/Qwen3-Embedding-0.6B --dim 768
"""

from __future__ import annotations

import argparse
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default="BAAI/bge-m3")
    ap.add_argument("--dim", type=int, default=0, help="0 = dimensão nativa")
    ap.add_argument("--port", type=int, default=8788)
    ap.add_argument("--device", default="cpu")
    ap.add_argument("--max-len", type=int, default=512)
    args = ap.parse_args()

    from sentence_transformers import SentenceTransformer

    model = SentenceTransformer(args.model, device=args.device)
    model.max_seq_length = args.max_len
    native = model.get_sentence_embedding_dimension()
    dim = args.dim or native
    lock = threading.Lock()

    def encode(texts: list[str]) -> list[list[float]]:
        with lock:
            v = model.encode(
                texts,
                batch_size=16,
                convert_to_numpy=True,
                normalize_embeddings=True,
            )
        if 0 < dim < native:
            import numpy as np

            v = v[:, :dim]
            v = v / np.linalg.norm(v, axis=1, keepdims=True)
        return v.tolist()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *a):  # noqa: D401 - silencioso por desenho
            pass

        def _send(self, obj: dict, code: int = 200) -> None:
            body = json.dumps(obj).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self) -> None:  # noqa: N802
            if self.path == "/health":
                self._send({"ok": True, "model": args.model, "dim": dim})
            else:
                self._send({"ok": False}, 404)

        def do_POST(self) -> None:  # noqa: N802
            if self.path != "/embed_batch":
                self._send({"ok": False}, 404)
                return
            n = int(self.headers.get("Content-Length", "0"))
            try:
                req = json.loads(self.rfile.read(n) or b"{}")
            except json.JSONDecodeError as err:
                self._send({"ok": False, "error": f"json: {err}"}, 400)
                return
            texts = [str(t) for t in (req.get("texts") or [])]
            if not texts:
                self._send({"ok": False, "error": "texts vazio"}, 400)
                return
            try:
                self._send({"embeddings": encode(texts), "dim": dim, "model": args.model})
            except Exception as err:  # noqa: BLE001 - erro do modelo vira 500 legível
                self._send({"ok": False, "error": str(err)}, 500)

    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    print(
        f"embed http em http://127.0.0.1:{args.port} | {args.model} dim={dim}",
        flush=True,
    )
    server.serve_forever()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
