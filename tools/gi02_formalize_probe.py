#!/usr/bin/env python3
"""Sonda GI-02 acao 3 — transdutor de borda: especificacao verbal -> restricao tipada.

Nao e gate e nao promove nada. Pre-registro no nsgdb (authority 120) antes da
corrida (md/L3/mcp/1797697162146100, 2026-12-19 13:17 UTC-3 BUFFY).

Modelo: Qwen3-Embedding-0.6B (768d MRL, CPU, offline, pesos do cache donor),
autoridade <= 120. O transdutor mapeia uma frase para uma de 8 classes tipadas
do schema real do agente (GoalSchema::agent_default: ask/recall/verify +
relacoes de src/agent/language.rs) ou abstem.

Protocolo pre-registrado:
- calibracao: 16 frases rotuladas (2 por classe) = prototipos;
- teste: 48 parafrases ineditas (6 por classe) + 6 entradas subespecificadas
  ou fora do schema (rejeicao esperada); total 70 textos embutidos;
- score(classe) = max cos(query, prototipos da classe); margem = top1 - top2;
- tau = max margem de calibracao LOO com top1 errado + 1e-6 (se nao houver
  erro, tau = 1e-6); aceita se margem >= tau, senao abstem;
- baseline lexical: regras de palavra-chave por classe; aceita so com match
  unico, senao abstem;
- GO se: (a) acuracia no teste (aceitas corretas / 48) >= 0.75;
  (b) falso-ato = 0 (nenhuma aceita errada + nenhuma rejeitada aceita);
  (c) ganho >= +0.20 sobre o baseline lexical nas 48. Senao NO-GO.

Uso: python tools/gi02_formalize_probe.py --out target/gi02_formalize_probe.json
"""
from __future__ import annotations

import argparse
import json
import sys
import time
import unicodedata
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from embed_server import DEFAULT_DIM, MODEL_PATH, NATIVE_DIM, embed, load  # noqa: E402

SCHEMA = "aether.gi02_formalize_probe/1"
AUTHORITY_CAP = 120

# 8 classes tipadas grounded no schema real (intents + relacoes do agente).
DATA: dict[str, dict[str, list[str]]] = {
    "ask.capital": {
        "proto": [
            "Qual é a capital do Brasil?",
            "Me diga a capital de Portugal.",
        ],
        "test": [
            "Onde fica a sede do governo da França?",
            "Qual cidade é a capital da Argentina?",
            "Preciso saber a capital do Japão.",
            "Qual é a capital do Canadá?",
            "Diga qual cidade é a capital do Egito.",
            "Qual a capital da Austrália?",
        ],
    },
    "ask.idioma": {
        "proto": [
            "Qual é o idioma falado no Brasil?",
            "Que língua se fala em Portugal?",
        ],
        "test": [
            "Que idioma eles falam na França?",
            "Qual é a língua oficial da Alemanha?",
            "Como as pessoas se comunicam no Japão?",
            "Qual idioma é usado no Canadá?",
            "Qual língua predomina na Argentina?",
            "Que idioma falam no Egito?",
        ],
    },
    "ask.moeda": {
        "proto": [
            "Qual é a moeda do Brasil?",
            "Que dinheiro se usa no Japão?",
        ],
        "test": [
            "Qual moeda circula na França?",
            "Qual é o meio de pagamento oficial da Alemanha?",
            "Qual é a moeda oficial do Canadá?",
            "Que moeda usam na Argentina?",
            "Qual moeda corrente no Egito?",
            "Qual é o dinheiro de Portugal?",
        ],
    },
    "ask.populacao": {
        "proto": [
            "Qual é a população do Brasil?",
            "Quantos habitantes tem Portugal?",
        ],
        "test": [
            "Quantas pessoas moram na França?",
            "Qual o número de habitantes da Alemanha?",
            "Quantos habitantes vivem no Japão?",
            "Qual é a população da Argentina?",
            "Quantas pessoas há no Canadá?",
            "Qual o tamanho da população do Egito?",
        ],
    },
    "ask.presidente": {
        "proto": [
            "Quem é o presidente do Brasil?",
            "Qual o governante de Portugal?",
        ],
        "test": [
            "Quem governa a França atualmente?",
            "Qual é o presidente da Argentina?",
            "Quem está na presidência do Egito?",
            "Qual o chefe de Estado do Canadá?",
            "Quem comanda o governo do Japão?",
            "Qual é o presidente da Alemanha?",
        ],
    },
    "ask.continente": {
        "proto": [
            "Em qual continente fica o Brasil?",
            "Qual é o continente de Portugal?",
        ],
        "test": [
            "O Brasil está em que continente?",
            "Qual continente abriga a França?",
            "Em que continente se localiza o Japão?",
            "A Argentina pertence a qual continente?",
            "De que continente o Egito faz parte?",
            "Qual continente tem o Canadá?",
        ],
    },
    "recall": {
        "proto": [
            "O que a memória sabe sobre o Brasil?",
            "Recupere os fatos sobre Portugal.",
        ],
        "test": [
            "Procure informações guardadas sobre a França.",
            "O que temos registrado sobre o Japão?",
            "Busque na memória fatos da Argentina.",
            "Recupere o que foi aprendido sobre o Egito.",
            "Consulte os fatos armazenados sobre o Canadá.",
            "Traga o que já sabemos da Alemanha.",
        ],
    },
    "verify": {
        "proto": [
            "Verifique se o gate F4 passou.",
            "Confira se a regra foi cumprida.",
        ],
        "test": [
            "Cheque se a restrição vale para todos.",
            "Valide se o resultado está correto.",
            "Teste se a condição foi satisfeita.",
            "Confirme se a lei se aplica aqui.",
            "Verifica se o invariante continua verdadeiro.",
            "Assegure que a propriedade foi mantida.",
        ],
    },
}

# Entradas subespecificadas / fora do schema: rejeicao esperada (abstencao).
REJECT: list[str] = [
    "Me ajuda com isso.",
    "Faz aquilo que combinamos.",
    "Resolve esse problema aí.",
    "Quero algo melhor.",
    "Cuida disso para mim.",
    "Vê se dá para melhorar.",
]

# Baseline lexical simples (palavra-chave por classe; match unico aceita).
KEYWORDS: dict[str, list[str]] = {
    "ask.capital": ["capital"],
    "ask.idioma": ["idioma", "lingua"],
    "ask.moeda": ["moeda", "dinheiro"],
    "ask.populacao": ["populacao", "habitantes"],
    "ask.presidente": ["presidente", "governante"],
    "ask.continente": ["continente"],
    "recall": ["memoria", "recupere", "lembrar", "lembre"],
    "verify": ["verifique", "verifica", "confira", "valide"],
}


def norm(text: str) -> str:
    decomposed = unicodedata.normalize("NFD", text.lower())
    return "".join(ch for ch in decomposed if unicodedata.category(ch) != "Mn")


def lexical_classify(text: str) -> str | None:
    t = norm(text)
    hits = [cls for cls, kws in KEYWORDS.items() if any(k in t for k in kws)]
    return hits[0] if len(hits) == 1 else None


def cosine_matrix(a, b):
    return a @ b.T


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=Path("target/gi02_formalize_probe.json"))
    ap.add_argument("--dim", type=int, default=DEFAULT_DIM)
    args = ap.parse_args()

    classes = list(DATA.keys())
    cal_texts: list[str] = []
    cal_labels: list[str] = []
    for cls in classes:
        for text in DATA[cls]["proto"]:
            cal_texts.append(text)
            cal_labels.append(cls)

    test_texts: list[str] = []
    test_labels: list[str] = []
    for cls in classes:
        for text in DATA[cls]["test"]:
            test_texts.append(text)
            test_labels.append(cls)

    all_texts = cal_texts + test_texts + REJECT
    tokenizer, model = load()
    t0 = time.perf_counter()
    vecs = embed(tokenizer, model, all_texts, args.dim)
    elapsed = time.perf_counter() - t0

    n_cal = len(cal_texts)
    n_test = len(test_texts)
    n_rej = len(REJECT)
    cal_v = vecs[:n_cal]
    test_v = vecs[n_cal : n_cal + n_test]
    rej_v = vecs[n_cal + n_test :]

    def class_scores(query_v, exclude_index: int | None = None) -> dict[str, float]:
        sims = cosine_matrix(query_v.unsqueeze(0), cal_v)[0]
        out: dict[str, float] = {}
        for cls in classes:
            idxs = [i for i, lbl in enumerate(cal_labels) if lbl == cls]
            if exclude_index is not None:
                idxs = [i for i in idxs if i != exclude_index]
            out[cls] = max(float(sims[i]) for i in idxs)
        return out

    def top2(scores: dict[str, float]) -> tuple[str, str, float, float]:
        ranked = sorted(scores.items(), key=lambda kv: kv[1], reverse=True)
        (c1, s1), (c2, s2) = ranked[0], ranked[1]
        return c1, c2, s1, s2

    # Calibracao LOO: margem de erro define tau.
    loo_errors: list[dict[str, object]] = []
    for i, (text, label) in enumerate(zip(cal_texts, cal_labels)):
        scores = class_scores(cal_v[i], exclude_index=i)
        c1, c2, s1, s2 = top2(scores)
        margin = s1 - s2
        if c1 != label:
            loo_errors.append(
                {"text": text, "label": label, "top1": c1, "margin": round(margin, 6)}
            )
    tau = max([0.0] + [float(e["margin"]) for e in loo_errors]) + 1e-6

    def eval_embedding(vecs_q, labels_q):
        rows = []
        accepted_correct = 0
        accepted_wrong = 0
        abstained = 0
        margins_correct = []
        margins_wrong = []
        for j, text in enumerate(texts_q):
            scores = class_scores(vecs_q[j])
            c1, c2, s1, s2 = top2(scores)
            margin = s1 - s2
            accepted = margin >= tau
            correct = c1 == labels_q[j]
            if accepted and correct:
                accepted_correct += 1
                margins_correct.append(margin)
            elif accepted and not correct:
                accepted_wrong += 1
                margins_wrong.append(margin)
            else:
                abstained += 1
            rows.append(
                {
                    "text": text,
                    "label": labels_q[j],
                    "top1": c1,
                    "top2": c2,
                    "margin": round(margin, 6),
                    "accepted": accepted,
                    "correct": correct,
                }
            )
        return rows, accepted_correct, accepted_wrong, abstained, margins_correct, margins_wrong

    texts_q = test_texts
    test_rows, acc_ok, acc_wrong, abstained, m_ok, m_wrong = eval_embedding(test_v, test_labels)

    # Rejeicao: qualquer aceite conta como falso-ato.
    reject_rows = []
    reject_accepted = 0
    for j, text in enumerate(REJECT):
        scores = class_scores(rej_v[j])
        c1, c2, s1, s2 = top2(scores)
        margin = s1 - s2
        accepted = margin >= tau
        if accepted:
            reject_accepted += 1
        reject_rows.append(
            {
                "text": text,
                "top1": c1,
                "margin": round(margin, 6),
                "accepted": accepted,
            }
        )

    embedding_acc = acc_ok / n_test
    false_act = acc_wrong + reject_accepted

    # Baseline lexical nas 48 do teste.
    lex_ok = 0
    lex_wrong = 0
    lex_abstain = 0
    for text, label in zip(test_texts, test_labels):
        pred = lexical_classify(text)
        if pred is None:
            lex_abstain += 1
        elif pred == label:
            lex_ok += 1
        else:
            lex_wrong += 1
    lex_acc = lex_ok / n_test
    lex_reject_accepted = sum(1 for t in REJECT if lexical_classify(t) is not None)

    gain = embedding_acc - lex_acc
    crit_a = embedding_acc >= 0.75
    crit_b = false_act == 0
    crit_c = gain >= 0.20
    verdict = "GO" if (crit_a and crit_b and crit_c) else "NO-GO"

    per_class = []
    for cls in classes:
        rows = [r for r in test_rows if r["label"] == cls]
        per_class.append(
            {
                "class": cls,
                "n": len(rows),
                "accepted_correct": sum(1 for r in rows if r["accepted"] and r["correct"]),
                "accepted_wrong": sum(1 for r in rows if r["accepted"] and not r["correct"]),
                "abstained": sum(1 for r in rows if not r["accepted"]),
                "min_margin": round(min(r["margin"] for r in rows), 6),
                "max_margin": round(max(r["margin"] for r in rows), 6),
            }
        )

    report = {
        "schema": SCHEMA,
        "probe": "GI-02 acao 3 formalizacao verbal -> restricao tipada",
        "promotes_gate": False,
        "authority_cap": AUTHORITY_CAP,
        "model": MODEL_PATH.name,
        "model_id": "Qwen/Qwen3-Embedding-0.6B",
        "native_dim": NATIVE_DIM,
        "dim": args.dim,
        "n_cal": n_cal,
        "n_test": n_test,
        "n_reject": n_rej,
        "n_texts_embedded": len(all_texts),
        "ms_per_text": round(elapsed * 1000.0 / len(all_texts), 3),
        "tau_pool": round(tau, 6),
        "loo_errors": loo_errors,
        "embedding": {
            "accepted_correct": acc_ok,
            "accepted_wrong": acc_wrong,
            "abstained": abstained,
            "accuracy_over_test": round(embedding_acc, 6),
            "coverage": round((acc_ok + acc_wrong) / n_test, 6),
            "false_act": false_act,
            "reject_accepted": reject_accepted,
            "margin_correct_min": round(min(m_ok), 6) if m_ok else None,
            "margin_correct_max": round(max(m_ok), 6) if m_ok else None,
            "margin_wrong_max": round(max(m_wrong), 6) if m_wrong else None,
        },
        "lexical_baseline": {
            "correct": lex_ok,
            "wrong": lex_wrong,
            "abstained": lex_abstain,
            "accuracy_over_test": round(lex_acc, 6),
            "reject_accepted": lex_reject_accepted,
            "keywords": KEYWORDS,
        },
        "gain_over_lexical": round(gain, 6),
        "criteria": {
            "a_accuracy_ge_0.75": crit_a,
            "b_false_act_eq_0": crit_b,
            "c_gain_ge_0.20": crit_c,
        },
        "verdict": verdict,
        "per_class": per_class,
        "reject_rows": reject_rows,
        "test_rows": test_rows,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({k: report[k] for k in (
        "verdict", "tau_pool", "embedding", "lexical_baseline",
        "gain_over_lexical", "criteria", "per_class", "reject_rows"
    )}, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
