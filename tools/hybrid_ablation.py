#!/usr/bin/env python3
"""Ablação LLM-only x AETHER-only x LLM+AETHER sobre o L2 Wikidata.

O núcleo guarda 70% dos fatos; as perguntas cuja cadeia usa fato held-out são
"abertas" (o núcleo não pode derivar a resposta). O gerador propõe k
candidatos; cada braço emite `act`, `propose` ou `abstain`.

  python tools/hybrid_ablation.py --generator mock --mock-acc 0.6
  python tools/hybrid_ablation.py --generator qwen \
      --model ~/.cache/aether-donor/qwen2.5-1.5b-instruct

Plano e critério de expiração: docs/LLM_EDGE_ABLATION.md.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from l2_wikidata import load, R1, R2  # noqa: E402


def split_facts(facts, keep: float):
    mem, held = [], []
    for f in facts:
        h = int(hashlib.sha256("|".join(f).encode()).hexdigest()[:8], 16) / 0xFFFFFFFF
        (mem if h < keep else held).append(f)
    return mem, held


class MockGen:
    """Oráculo ruidoso: acerta `acc` das amostras (testável sem LLM)."""

    def __init__(self, answers, continents, acc, rng):
        self.answers = answers
        self.continents = continents
        self.acc = acc
        self.rng = rng

    def candidates(self, subject: str, k: int) -> list[str]:
        true = self.answers.get(subject, self.continents[0])
        out = []
        for _ in range(k):
            if self.rng.random() < self.acc:
                out.append(true)
            else:
                out.append(self.continents[self.rng.integers(len(self.continents))])
        return out


class QwenGen:
    """Gerador Qwen2.5-Instruct. Carrega uma vez, amostra k.

    Usa CUDA quando o torch tem GPU; senão CPU em f32 (fp16 não é suportado
    em todas as operações de CPU).
    """

    def __init__(self, model_path: str):
        import torch
        from transformers import AutoModelForCausalLM, AutoTokenizer

        self.torch = torch
        self.device = "cuda" if torch.cuda.is_available() else "cpu"
        dtype = torch.float16 if self.device == "cuda" else torch.float32
        self.tok = AutoTokenizer.from_pretrained(model_path)
        self.model = AutoModelForCausalLM.from_pretrained(
            model_path, torch_dtype=dtype
        ).to(self.device)
        self.model.eval()

    def candidates(self, subject: str, k: int) -> list[str]:
        prompt = (
            f"Pergunta: em que continente fica o país de cidadania de {subject}? "
            "Responda apenas com o nome do continente.\nResposta:"
        )
        ids = self.tok(prompt, return_tensors="pt").to(self.device)
        with self.torch.no_grad():
            out = self.model.generate(
                **ids,
                max_new_tokens=8,
                do_sample=True,
                temperature=0.8,
                num_return_sequences=k,
            )
        return self.tok.batch_decode(
            out[:, ids["input_ids"].shape[1] :], skip_special_tokens=True
        )


def _fold(s: str) -> str:
    import unicodedata

    return "".join(
        c for c in unicodedata.normalize("NFD", s.lower()) if unicodedata.category(c) != "Mn"
    )


def parse_continent(text: str, continents: list[str]) -> str | None:
    t = _fold(text)
    for c in continents:
        if _fold(c) in t:
            return c
    return None


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fixture", type=Path, default=Path("data/l2_wikidata.jsonl"))
    ap.add_argument("--generator", choices=("mock", "qwen"), default="mock")
    ap.add_argument("--mock-acc", type=float, default=0.6)
    ap.add_argument("--model", default="")
    ap.add_argument("--k", type=int, default=5)
    ap.add_argument("--seeds", type=int, default=5)
    ap.add_argument("--limit", type=int, default=200)
    ap.add_argument("--out", type=Path, default=Path("target/aether_hybrid_ablation.json"))
    args = ap.parse_args()

    _, facts, questions = load(args.fixture)
    mem, held = split_facts(facts, 0.70)
    held_set = set(held)
    mem_set = set(mem)
    continents = sorted({o for _, r, o in facts if r == R2})
    answers = dict(questions)

    country = {}
    for s, r, o in facts:
        if r == R1:
            country.setdefault(s, []).append(o)
    first = {}
    for s, r, o in mem:
        if r == R1:
            first.setdefault(s, o)
    # O que a memória realmente afirma: país -> continente.
    continent = {}
    for s, r, o in mem:
        if r == R2:
            continent.setdefault(s, o)

    open_q = []
    for s, ans in questions:
        ms = country.get(s, [])
        if not ms:
            continue
        uses_held = (s, R1, ms[0]) in held_set or (ms[0], R2, ans) in held_set
        if uses_held:
            open_q.append((s, ans))
    open_q = open_q[: args.limit]

    if args.generator == "qwen" and not args.model:
        print("--generator qwen exige --model (ou baixe o Qwen2.5-1.5B)", file=sys.stderr)
        return 2
    gen = QwenGen(args.model) if args.generator == "qwen" else None

    arms = ("llm", "aether", "hybrid", "vote")
    agg = {a: {"act": 0, "act_ok": 0, "propose": 0, "answered_ok": 0, "answered": 0} for a in arms}

    for seed in range(args.seeds):
        rng = np.random.default_rng(seed)
        if args.generator == "mock":
            gen = MockGen(answers, continents, args.mock_acc, rng)
        for s, ans in open_q:
            cands = gen.candidates(s, args.k)
            cands = [parse_continent(c, continents) or cands[0] for c in cands]

            # LLM-only: top-1 vira act
            top = cands[0]
            agg["llm"]["act"] += 1
            agg["llm"]["act_ok"] += int(top == ans)
            agg["llm"]["answered"] += 1
            agg["llm"]["answered_ok"] += int(top == ans)

            # AETHER-only: a resposta é derivada SÓ da memória. `ans` não entra
            # no critério de agir — senão precisão é 1,000 por construção.
            m = first.get(s)
            derived = continent.get(m) if m is not None else None
            if m is not None and derived is not None and (s, R1, m) in mem_set:
                agg["aether"]["act"] += 1
                agg["aether"]["act_ok"] += int(derived == ans)
                agg["aether"]["answered"] += 1
                agg["aether"]["answered_ok"] += int(derived == ans)

            # LLM+AETHER: act se verificado; senão propose.
            # Verificação por vizinhança: o candidato vale se ALGUM país de
            # cidadania do sujeito presente na memória estiver no continente.
            mem_countries = [m for m in country.get(s, []) if (s, R1, m) in mem_set]
            verified = None
            for c in cands:
                if any((mm, R2, c) in mem_set for mm in mem_countries):
                    verified = c
                    break
            if verified is not None:
                agg["hybrid"]["act"] += 1
                agg["hybrid"]["act_ok"] += int(verified == ans)
                agg["hybrid"]["answered"] += 1
                agg["hybrid"]["answered_ok"] += int(verified == ans)
            else:
                agg["hybrid"]["propose"] += 1
                agg["hybrid"]["answered"] += 1
                agg["hybrid"]["answered_ok"] += int(top == ans)

            # Braço separado: voto de autoconsistência da borda (maioria
            # estrita). Serve para atribuir o ganho à borda, não ao núcleo.
            counts = {}
            for c in cands:
                counts[c] = counts.get(c, 0) + 1
            voted, votes = max(counts.items(), key=lambda kv: kv[1])
            if votes * 2 > len(cands):
                agg["vote"]["act"] += 1
                agg["vote"]["act_ok"] += int(voted == ans)
                agg["vote"]["answered"] += 1
                agg["vote"]["answered_ok"] += int(voted == ans)
            else:
                agg["vote"]["propose"] += 1
                agg["vote"]["answered"] += 1
                agg["vote"]["answered_ok"] += int(top == ans)

    n = len(open_q) * args.seeds
    rows = {}
    for a in arms:
        v = agg[a]
        act_cov = v["act"] / max(n, 1)
        act_prec = v["act_ok"] / max(v["act"], 1)
        ans_prec = v["answered_ok"] / max(v["answered"], 1)
        rows[a] = {
            "act_coverage": round(act_cov, 4),
            "act_precision": round(act_prec, 4),
            "answer_coverage": round(v["answered"] / max(n, 1), 4),
            "answer_precision": round(ans_prec, 4),
            "false_act": v["act"] - v["act_ok"],
        }
        print(
            f"{a:>7}: act_cov={act_cov:.3f} act_prec={act_prec:.3f} "
            f"ans_cov={v['answered'] / max(n, 1):.3f} ans_prec={ans_prec:.3f} "
            f"false_act={v['act'] - v['act_ok']}"
        )

    out = {
        "open_questions": len(open_q),
        "seeds": args.seeds,
        "k": args.k,
        "generator": args.generator,
        "mock_acc": args.mock_acc if args.generator == "mock" else None,
        "arms": rows,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(out, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"artefato: {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
