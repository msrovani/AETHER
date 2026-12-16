import json
import sys

# Stub do sidecar de embedding: devolve um vetor fixo por texto recebido.
for line in sys.stdin:
    request = json.loads(line)
    texts = request.get("texts", [])
    print(
        json.dumps(
            {
                "ok": True,
                "dim": 4,
                "vectors": [[0.1, 0.2, 0.3, 0.4] for _ in texts],
            }
        ),
        flush=True,
    )
