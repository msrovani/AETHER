#!/usr/bin/env python3
"""B-G0: HV por binding de termos (S⊗R⊗O) × embedding da tripla serializada.

Nos 205 fatos de `data/facts.jsonl`, a consulta é (sujeito, relação) e a
resposta é o objeto:

* **binding**: `hv(termo)` por JL+sign de embeddings de termos; fato =
  ρ⁰(S) ⊕ ρ¹(R) ⊕ ρ²(O); consulta = ρ⁰(S) ⊕ ρ¹(R); a resposta é o cleanup por
  Hamming sobre o codebook de objetos.
* **serializado**: embeda a string completa `S|R|O` (bank existente) e a
  consulta `S|R`; cleanup por Hamming sobre os átomos.

Mede recall@1/@10 com 0/10/20/30% dos bits da consulta corrompidos.

Uso:
  python tools/bg0_binding_probe.py --donor C:/caminho/qwen3-embedding-0.6b
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path

import numpy as np

_here = Path(__file__).resolve().parent
import sys

if str(_here) not in sys.path:
    sys.path.insert(0, str(_here))

from harvest_transplant import build_P  # noqa: E402

D_BITS = 10_240
D_IN = 768
SEED = 0xDEADBEEF
ROLE_SHIFT = [0, D_BITS // 3, 2 * D_BITS // 3]


def read_f32(path: Path) -> np.ndarray:
    raw = path.read_bytes()
    n, d = np.frombuffer(raw, dtype="<u4", count=2)
    return np.frombuffer(raw, dtype="<f4", offset=8).reshape(int(n), int(d)).copy()


def to_bits(P: np.ndarray, x: np.ndarray) -> np.ndarray:
    return (P @ x) >= 0.0


def flip(bits: np.ndarray, frac: float, rng: np.random.Generator) -> np.ndarray:
    if frac <= 0:
        return bits
    out = bits.copy()
    idx = rng.choice(D_BITS, size=int(frac * D_BITS), replace=False)
    out[idx] = ~out[idx]
    return out


def cleanup(recovered: np.ndarray, codebook: list[np.ndarray], k: int) -> list[int]:
    """Índices do codebook ordenados por Hamming crescente."""
    d = np.array([np.count_nonzero(recovered != c) for c in codebook])
    return list(np.argsort(d)[:k])


def eval_binding(
    facts, term_bits, rng, noise: float
) -> tuple[float, float]:
    subjects = sorted({f["subject"] for f in facts})
    relations = sorted({f["relation"] for f in facts})
    objects = sorted({f["object"] for f in facts})
    obj_idx = {o: i for i, o in enumerate(objects)}

    # Um fato por (S,R); empates por maioria quando há mais de um objeto.
    groups: dict[tuple[str, str], list[str]] = {}
    for f in facts:
        groups.setdefault((f["subject"], f["relation"]), []).append(f["object"])
    bound = {}
    for (s, r), objs in groups.items():
        vecs = [
            np.logical_xor(
                np.logical_xor(
                    np.roll(term_bits[s], ROLE_SHIFT[0]),
                    np.roll(term_bits[r], ROLE_SHIFT[1]),
                ),
                np.roll(term_bits[o], ROLE_SHIFT[2]),
            )
            for o in objs
        ]
        stacked = np.stack(vecs).astype(np.int8)
        bound[(s, r)] = (stacked.sum(axis=0) > len(vecs) / 2).astype(bool)
    _ = subjects, relations

    obj_code = [np.roll(term_bits[o], ROLE_SHIFT[2]) for o in objects]
    hit1 = hit10 = 0
    for (s, r), objs in groups.items():
        cue = np.logical_xor(
            np.roll(term_bits[s], ROLE_SHIFT[0]), np.roll(term_bits[r], ROLE_SHIFT[1])
        )
        cue = flip(cue, noise, rng)
        recovered = np.logical_xor(bound[(s, r)], cue)
        ranked = cleanup(recovered, obj_code, 10)
        truth = obj_idx[objs[0]]
        hit1 += ranked[0] == truth
        hit10 += truth in ranked
    n = len(groups)
    return hit1 / n, hit10 / n


def capacity_sweep(term_bits, objects, rng, noise=0.2, trials=40):
    """Recall quando B objetos são empacotados por chave (S,R).

    B ímpar evita empate na maioria binária. Mede a capacidade do bundle, que
    é a escala real do binding (o número de chaves não gera interferência).
    """
    terms = list(term_bits)
    rows = []
    for b_size in [1, 3, 5, 9, 17, 33]:
        if b_size > len(objects):
            break
        hit1 = hit10 = hitb = 0
        for _ in range(trials):
            s = terms[rng.integers(len(terms))]
            r = terms[rng.integers(len(terms))]
            objs = [objects[i] for i in rng.choice(len(objects), size=b_size, replace=False)]
            target = objs[0]
            vecs = [
                np.logical_xor(
                    np.logical_xor(
                        np.roll(term_bits[s], ROLE_SHIFT[0]),
                        np.roll(term_bits[r], ROLE_SHIFT[1]),
                    ),
                    np.roll(term_bits[o], ROLE_SHIFT[2]),
                )
                for o in objs
            ]
            stacked = np.stack(vecs).astype(np.int8)
            bundle = stacked.sum(axis=0) > len(vecs) / 2
            cue = np.logical_xor(
                np.roll(term_bits[s], ROLE_SHIFT[0]), np.roll(term_bits[r], ROLE_SHIFT[1])
            )
            cue = flip(cue, noise, rng)
            ranked = cleanup(
                np.logical_xor(bundle, cue),
                [np.roll(term_bits[o], ROLE_SHIFT[2]) for o in objects],
                10,
            )
            truth = objects.index(target)
            hit1 += ranked[0] == truth
            hitb += truth in ranked[:b_size]
            hit10 += truth in ranked
        rows.append((b_size, hit1 / trials, hitb / trials, hit10 / trials))
    return rows


def multi_hop(term_bits, rng, noise: float, n_chain: int = 100):
    """1-hop e 2-hop sobre 2*n_chain fatos superpostos num único bundle.

    2-hop usa cleanup entre os saltos (O1 recuperado vira sujeito do 2º).
    Devolve (recall1_hop, recall2_hop).
    """
    terms = list(term_bits)
    facts = []
    chains = []
    for _ in range(n_chain):
        s, o1, o2 = rng.choice(len(terms), size=3, replace=False)
        r1, r2 = rng.choice(len(terms), size=2, replace=False)
        S, O1, O2, R1, R2 = terms[s], terms[o1], terms[o2], terms[r1], terms[r2]
        f1 = np.logical_xor(
            np.logical_xor(np.roll(term_bits[S], 0), np.roll(term_bits[R1], 1)),
            np.roll(term_bits[O1], 2),
        )
        f2 = np.logical_xor(
            np.logical_xor(np.roll(term_bits[O1], 0), np.roll(term_bits[R2], 1)),
            np.roll(term_bits[O2], 2),
        )
        facts.extend([f1, f2])
        chains.append((S, R1, R2, O1, O2))
    stacked = np.stack(facts).astype(np.int8)
    bundle = stacked.sum(axis=0) > len(facts) / 2
    obj_code = [np.roll(term_bits[t], 2) for t in terms]

    ok1 = ok2 = 0
    for S, R1, R2, O1, O2 in chains:
        cue1 = flip(
            np.logical_xor(np.roll(term_bits[S], 0), np.roll(term_bits[R1], 1)),
            noise,
            rng,
        )
        o1h = terms[cleanup(np.logical_xor(bundle, cue1), obj_code, 1)[0]]
        ok1 += o1h == O1
        cue2 = flip(
            np.logical_xor(np.roll(term_bits[o1h], 0), np.roll(term_bits[R2], 1)),
            noise,
            rng,
        )
        o2h = terms[cleanup(np.logical_xor(bundle, cue2), obj_code, 1)[0]]
        ok2 += o2h == O2
    return ok1 / n_chain, ok2 / n_chain


def phase_encode(P1: np.ndarray, P2: np.ndarray, x: np.ndarray) -> np.ndarray:
    """Fase de uma projeção complexa aleatória: atan2(P2·x, P1·x).

    Preserva similaridade (dois embeddings próximos geram fases próximas) e é
    determinística. É a versão contínua do HV binário.
    """
    return np.arctan2(P2 @ x, P1 @ x).astype(np.float32)


def multi_hop_fhrr(term_phases, rng, noise: float, n_chain: int = 100):
    """1-hop e 2-hop em FHRR contínuo (bundle = soma de fasores).

    Mesma tarefa do multi-hop binário; a única diferença é o domínio de fase
    contínuo, que não sofre a saturação da maioria binária.
    """
    terms = list(term_phases)
    facts = []
    chains = []
    for _ in range(n_chain):
        s, o1, o2 = rng.choice(len(terms), size=3, replace=False)
        r1, r2 = rng.choice(len(terms), size=2, replace=False)
        S, O1, O2, R1, R2 = terms[s], terms[o1], terms[o2], terms[r1], terms[r2]
        f1 = np.roll(term_phases[S], 0) + np.roll(term_phases[R1], 1) + np.roll(term_phases[O1], 2)
        f2 = np.roll(term_phases[O1], 0) + np.roll(term_phases[R2], 1) + np.roll(term_phases[O2], 2)
        facts.append(np.exp(1j * f1))
        facts.append(np.exp(1j * f2))
        chains.append((S, R1, R2, O1, O2))
    bundle = np.sum(facts, axis=0)
    obj_code = np.stack([np.exp(1j * np.roll(term_phases[t], 2)) for t in terms])

    def cleanup(rec):
        sims = (rec[None, :] * np.conj(obj_code)).real.sum(axis=1) / D_BITS
        return int(np.argmax(sims))

    def noisy(phase):
        p = phase.copy()
        if noise > 0:
            idx = rng.choice(D_BITS, size=int(noise * D_BITS), replace=False)
            p[idx] += rng.uniform(-np.pi, np.pi, size=idx.size)
        return np.exp(1j * p)

    ok1 = ok2 = 0
    for S, R1, R2, O1, O2 in chains:
        cue1 = noisy(np.roll(term_phases[S], 0) + np.roll(term_phases[R1], 1))
        o1h = terms[cleanup(bundle * np.conj(cue1))]
        ok1 += o1h == O1
        cue2 = noisy(np.roll(term_phases[o1h], 0) + np.roll(term_phases[R2], 1))
        o2h = terms[cleanup(bundle * np.conj(cue2))]
        ok2 += o2h == O2
    return ok1 / n_chain, ok2 / n_chain


def _fnv(s: str) -> int:
    """Hash determinístico (o `hash()` do Python é salgado por processo)."""
    h = 0xCBF29CE484222325
    for b in s.encode("utf-8"):
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def multi_hop_fhrr_sharded(
    term_phases, rng, noise: float, n_chain: int, shard_size: int | None
):
    """2-hop FHRR com um bundle por shard de chave `(S,R)`.

    `shard_size=None` = um único bundle (baseline plano). Consulta continua
    ruidosa; o shard é escolhido pela chave verdadeira no 1º salto e pela
    chave recuperada no 2º.
    """
    terms = list(term_phases)
    facts = []
    chains = []
    for _ in range(n_chain):
        s, o1, o2 = rng.choice(len(terms), size=3, replace=False)
        r1, r2 = rng.choice(len(terms), size=2, replace=False)
        S, O1, O2, R1, R2 = terms[s], terms[o1], terms[o2], terms[r1], terms[r2]
        f1 = np.exp(
            1j
            * (
                np.roll(term_phases[S], 0)
                + np.roll(term_phases[R1], 1)
                + np.roll(term_phases[O1], 2)
            )
        )
        f2 = np.exp(
            1j
            * (
                np.roll(term_phases[O1], 0)
                + np.roll(term_phases[R2], 1)
                + np.roll(term_phases[O2], 2)
            )
        )
        facts.append(((S, R1), f1))
        facts.append(((O1, R2), f2))
        chains.append((S, R1, R2, O1, O2))
    n_shards = (
        1
        if shard_size is None
        else max(1, (len(facts) + shard_size - 1) // shard_size)
    )
    shards = [np.zeros(D_BITS, dtype=np.complex128) for _ in range(n_shards)]
    for (s, r), f in facts:
        shards[_fnv(f"{s}|{r}") % n_shards] += f
    obj_code = np.stack([np.exp(1j * np.roll(term_phases[t], 2)) for t in terms])
    conj_obj = np.conj(obj_code)

    def cleanup(rec):
        return terms[int(np.argmax((conj_obj @ rec).real / D_BITS))]

    def noisy(phase):
        if noise > 0:
            idx = rng.choice(D_BITS, size=int(noise * D_BITS), replace=False)
            phase = phase.copy()
            phase[idx] += rng.uniform(-np.pi, np.pi, size=idx.size)
        return np.exp(1j * phase)

    ok1 = ok2 = 0
    for S, R1, R2, O1, O2 in chains:
        shard = shards[_fnv(f"{S}|{R1}") % n_shards]
        o1h = cleanup(shard * np.conj(noisy(np.roll(term_phases[S], 0) + np.roll(term_phases[R1], 1))))
        ok1 += o1h == O1
        shard = shards[_fnv(f"{o1h}|{R2}") % n_shards]
        o2h = cleanup(shard * np.conj(noisy(np.roll(term_phases[o1h], 0) + np.roll(term_phases[R2], 1))))
        ok2 += o2h == O2
    return ok1 / n_chain, ok2 / n_chain


def eval_serialized(
    facts, query_bits, bank_bits, rng, noise: float
) -> tuple[float, float]:
    objects = [f["object"] for f in facts]
    hit1 = hit10 = 0
    for i, _f in enumerate(facts):
        q = flip(query_bits[i], noise, rng)
        d = np.array([np.count_nonzero(q != b) for b in bank_bits])
        ranked = list(np.argsort(d)[:10])
        hit1 += objects[ranked[0]] == objects[i]
        hit10 += objects[i] in [objects[j] for j in ranked]
    n = len(facts)
    return hit1 / n, hit10 / n


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--facts", type=Path, default=Path("data/facts.jsonl"))
    ap.add_argument("--emb", type=Path, default=Path("data/emb/bank.f32"))
    ap.add_argument("--donor", default=os.environ.get("AETHER_DONOR", "Qwen/Qwen3-Embedding-0.6B"))
    ap.add_argument("--out", type=Path, default=Path("target/aether_bg0_binding.json"))
    ap.add_argument(
        "--zca",
        action="store_true",
        help="ZCA no embedding antes do FHRR (ajustado em --ref-emb)",
    )
    ap.add_argument(
        "--ref-emb",
        type=Path,
        default=Path("target/b2_100k/emb/bank.f32"),
        help="corpus de referência para o ZCA",
    )
    args = ap.parse_args()

    facts = [
        json.loads(line)
        for line in args.facts.read_text(encoding="utf-8-sig").splitlines()
        if line.strip()
    ]
    labels = [f"{f['subject']}|{f['relation']}|{f['object']}" for f in facts]

    from sentence_transformers import SentenceTransformer

    model = SentenceTransformer(args.donor, truncate_dim=D_IN)
    terms = sorted(
        {f["subject"] for f in facts}
        | {f["relation"] for f in facts}
        | {f["object"] for f in facts}
    )
    texts = terms + [f"{f['subject']}|{f['relation']}" for f in facts]
    vec = model.encode(texts, normalize_embeddings=True, batch_size=32)
    term_emb = {t: vec[i] for i, t in enumerate(terms)}
    query_emb = vec[len(terms) :]

    P = build_P(D_IN, D_BITS, SEED)
    term_bits = {t: to_bits(P, e) for t, e in term_emb.items()}
    query_bits = [to_bits(P, e) for e in query_emb]
    bank_bits = [to_bits(P, row) for row in read_f32(args.emb)]

    rng = np.random.default_rng(1234)
    rows = []
    print(
        f"fatos={len(facts)} termos={len(terms)} | binding vs serializado "
        f"(recall@1 / @10)"
    )
    for noise in [0.0, 0.10, 0.20, 0.30]:
        b1, b10 = eval_binding(facts, term_bits, rng, noise)
        s1, s10 = eval_serialized(facts, query_bits, bank_bits, rng, noise)
        rows.append(
            {
                "noise": noise,
                "binding_recall1": b1,
                "binding_recall10": b10,
                "serial_recall1": s1,
                "serial_recall10": s10,
            }
        )
        print(
            f"  ruído {noise:.0%}: binding {b1:.3f}/{b10:.3f}  "
            f"serializado {s1:.3f}/{s10:.3f}"
        )

    objects = sorted({f["object"] for f in facts})
    print()
    print("capacidade do bundle por chave (S,R), ruído 20%:")
    cap_rows = capacity_sweep(term_bits, objects, rng)
    for b, h1, hb, h10 in cap_rows:
        print(f"  B={b:<3} recall@1={h1:.3f} recall@B={hb:.3f} recall@10={h10:.3f}")

    print()
    print("multi-hop FHRR contínuo (fase por projeção complexa):")
    P1 = build_P(D_IN, D_BITS, SEED)
    P2 = build_P(D_IN, D_BITS, SEED ^ 0x9E37_79B9)
    emb_for_phase = term_emb
    if args.zca:
        ref = read_f32(args.ref_emb).astype(np.float64)
        mu = ref.mean(axis=0)
        cov = np.cov((ref - mu).T) + 1e-3 * np.eye(ref.shape[1])
        ev, evec = np.linalg.eigh(cov)
        W = evec @ np.diag(1.0 / np.sqrt(np.maximum(ev, 1e-12))) @ evec.T
        emb_for_phase = {}
        for t, e in term_emb.items():
            z = (np.asarray(e, dtype=np.float64) - mu) @ W.T
            emb_for_phase[t] = z / (np.linalg.norm(z) or 1.0)
        print(f"ZCA no embedding: ref={args.ref_emb} n={ref.shape[0]} d={ref.shape[1]}")
    term_phases = {t: phase_encode(P1, P2, e) for t, e in emb_for_phase.items()}
    fhrr_rows = []
    for total in [20, 50, 200]:
        h1, h2 = multi_hop_fhrr(term_phases, rng, 0.0, total // 2)
        fhrr_rows.append({"facts": total, "hop1": h1, "hop2": h2})
        print(f"  {total:>3} fatos: 1-hop {h1:.3}  2-hop {h2:.3}")
    for noise in [0.10, 0.20]:
        h1, h2 = multi_hop_fhrr(term_phases, rng, noise)
        fhrr_rows.append({"facts": 200, "noise": noise, "hop1": h1, "hop2": h2})
        print(f"  ruído {noise:.0%}: 1-hop {h1:.3}  2-hop {h2:.3}")

    print()
    print("sharding FHRR (ruído 0%, 2-hop):")
    for n_chain in [100, 300]:
        line = f"  {2 * n_chain:>4} fatos:"
        for shard_size in [None, 16]:
            h1, h2 = multi_hop_fhrr_sharded(term_phases, rng, 0.0, n_chain, shard_size)
            tag = "plano" if shard_size is None else f"shard{shard_size}"
            line += f"  {tag}={h2:.3f}"
            fhrr_rows.append(
                {
                    "facts": 2 * n_chain,
                    "shard": shard_size or 0,
                    "hop1": h1,
                    "hop2": h2,
                }
            )
        print(line)

    print()
    print("multi-hop binário (referência, cleanup entre saltos, ruído 0%):")
    hop_rows = []
    for total in [20, 50, 200]:
        h1, h2 = multi_hop(term_bits, rng, 0.0, total // 2)
        hop_rows.append({"facts": total, "hop1": h1, "hop2": h2})
        print(f"  {total:>3} fatos: 1-hop {h1:.3f}  2-hop {h2:.3f}")
    print("multi-hop com 200 fatos e ruído:")
    for noise in [0.10, 0.20]:
        h1, h2 = multi_hop(term_bits, rng, noise)
        hop_rows.append({"facts": 200, "noise": noise, "hop1": h1, "hop2": h2})
        print(f"  ruído {noise:.0%}: 1-hop {h1:.3f}  2-hop {h2:.3f}")

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(
        json.dumps(
            {
                "rows": rows,
                "capacity": [
                    {"bundle": b, "recall1": h1, "recallB": hb, "recall10": h10}
                    for b, h1, hb, h10 in cap_rows
                ],
                "multi_hop_binary": hop_rows,
                "multi_hop_fhrr": fhrr_rows,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    print(f"artefato: {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
