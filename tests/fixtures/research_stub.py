import json
import sys

query = sys.argv[1] if len(sys.argv) > 1 else "?"
print(
    json.dumps(
        {
            "ok": True,
            "verdict": "open",
            "reason": "fixture",
            "authority": 80,
            "n_independent": 2,
            "providers": ["fixture"],
            "evidence": [],
            "question": query,
        }
    )
)
