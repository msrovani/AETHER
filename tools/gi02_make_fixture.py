#!/usr/bin/env python3
"""Gera as fixtures GI-02 (C-06/C-06b, 2026-12-19) a partir da sonda v1.

Le tools/gi02_formalize_probe.py por AST (SEM executar/importar o modelo),
extrai DATA e REJECT e emite:

- --format graph (default): data/gi02_formalize_graph_fixture_2026-12-19.jsonl
  Grafo TIPADO: nos {intent, relation, subject, abstain} + arestas tipadas.
- --format flat: data/gi02_formalize_fixture_v2.jsonl (entrega C-06 original).

Zero cargo, zero embedding, zero T0.

Uso: python tools/gi02_make_fixture.py [--format graph|flat]
"""
from __future__ import annotations

import argparse
import ast
import itertools
import json
import unicodedata
from pathlib import Path

# classe -> (intent do GoalSchema, relation da borda semantica)
META: dict[str, tuple[str, str | None]] = {
    "ask.capital": ("ask", "capital"),
    "ask.idioma": ("ask", "idioma"),
    "ask.moeda": ("ask", "moeda"),
    "ask.populacao": ("ask", "populacao"),
    "ask.presidente": ("ask", "presidente"),
    "ask.continente": ("ask", "continente"),
    "recall": ("recall", None),
    "verify": ("verify", None),
}

# lexico declarado para o slot subject (extraido do texto, nao do modelo)
COUNTRIES = [
    "Brasil", "Portugal", "França", "Argentina", "Japão",
    "Canadá", "Egito", "Austrália", "Alemanha",
]

FLAT_SCHEMA = "aether.gi02_fixture/2"
GRAPH_SCHEMA = "aether.gi02_graph/1"
AUTHORITY_CAP = 120


def norm(text: str) -> str:
    decomposed = unicodedata.normalize("NFD", text.lower())
    return "".join(ch for ch in decomposed if unicodedata.category(ch) != "Mn")


def find_subject(text: str) -> str | None:
    t = norm(text)
    for country in COUNTRIES:
        if norm(country) in t:
            return country
    return None


def extract(source: Path) -> tuple[dict, list[str]]:
    tree = ast.parse(source.read_text(encoding="utf-8"))
    data = None
    reject = None
    for node in tree.body:
        if isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
            name = node.target.id
            if name == "DATA":
                data = ast.literal_eval(node.value)
            elif name == "REJECT":
                reject = ast.literal_eval(node.value)
    if data is None or reject is None:
        raise SystemExit("sonda v1 sem DATA/REJECT no formato esperado")
    return data, reject


def flat_rows(data: dict, reject: list[str]) -> list[dict]:
    rows: list[dict] = []
    for cls, d in data.items():
        intent, relation = META[cls]
        for split in ("proto", "test"):
            for text in d[split]:
                rows.append(
                    {
                        "schema": FLAT_SCHEMA,
                        "split": "cal" if split == "proto" else "test",
                        "text": text,
                        "expected": {
                            "decision": "restrict",
                            "class": cls,
                            "intent": intent,
                            "relation": relation,
                            "subject": None,
                        },
                    }
                )
    for text in reject:
        rows.append(
            {
                "schema": FLAT_SCHEMA,
                "split": "reject",
                "text": text,
                "expected": {"decision": "abstain", "reason": "subespecified"},
            }
        )
    return rows


def graph_of(cls: str | None, text: str, reason: str | None = None) -> dict:
    if cls is None:
        return {
            "authority_cap": AUTHORITY_CAP,
            "nodes": [{"id": "n0", "type": "abstain", "value": reason}],
            "edges": [],
        }
    intent, relation = META[cls]
    nodes = [{"id": "n0", "type": "intent", "value": intent}]
    edges: list[dict] = []
    next_id = 1
    if relation is not None:
        rid = f"n{next_id}"
        next_id += 1
        nodes.append({"id": rid, "type": "relation", "value": relation})
        edges.append({"from": "n0", "to": rid, "type": "selects"})
    subject = find_subject(text)
    if subject is not None:
        sid = f"n{next_id}"
        nodes.append({"id": sid, "type": "subject", "value": subject})
        edges.append({"from": "n0", "to": sid, "type": "about"})
    return {"authority_cap": AUTHORITY_CAP, "nodes": nodes, "edges": edges}


def graph_rows(data: dict, reject: list[str]) -> list[dict]:
    rows: list[dict] = []
    for cls, d in data.items():
        for split in ("proto", "test"):
            for text in d[split]:
                rows.append(
                    {
                        "schema": GRAPH_SCHEMA,
                        "split": "cal" if split == "proto" else "test",
                        "text": text,
                        "expected_decision": "restrict",
                        "graph": graph_of(cls, text),
                    }
                )
    for text in reject:
        rows.append(
            {
                "schema": GRAPH_SCHEMA,
                "split": "reject",
                "text": text,
                "expected_decision": "abstain",
                "graph": graph_of(None, text, reason="subespecified"),
            }
        )
    return rows


CSP_SCHEMA = "aether.gi02_graph/2"

# 8 instrucoes INEDITAS (nao reusam os textos da v2). Fatores unarios:
# ("eq", var, valor) fixa; ("in", var, lista) restringe o dominio.
CSP_INSTRUCTIONS: list[dict] = [
    {
        "text": "Qual é a capital e o idioma do Japão?",
        "vars": {"relation": ["capital", "idioma"], "subject": ["Japão"]},
        "factors": [("eq", "relation", "capital"), ("eq", "relation", "idioma")],
    },
    {
        "text": "Qual é a capital do Brasil ou do Japão?",
        "vars": {"relation": ["capital"], "subject": ["Brasil", "Japão"]},
        "factors": [("eq", "relation", "capital"), ("in", "subject", ["Brasil", "Japão"])],
    },
    {
        "text": "Qual é a moeda da França e a população da França?",
        "vars": {"relation": ["moeda", "populacao"], "subject": ["França"]},
        "factors": [("eq", "relation", "moeda"), ("eq", "relation", "populacao")],
    },
    {
        "text": "O que a memória sabe e qual é a capital do Canadá?",
        "vars": {"intent": ["recall", "ask"]},
        "factors": [("eq", "intent", "recall"), ("eq", "intent", "ask")],
    },
    {
        "text": "Qual é a capital da Atlântida?",
        "vars": {"relation": ["capital"], "subject": []},
        "factors": [("eq", "relation", "capital"), ("in", "subject", [])],
    },
    {
        "text": "Que relação se aplica ao Canadá: capital ou idioma?",
        "vars": {"relation": ["capital", "idioma"], "subject": ["Canadá"]},
        "factors": [("in", "relation", ["capital", "idioma"]), ("eq", "subject", "Canadá")],
    },
    {
        "text": "Verifique a população do Egito.",
        "vars": {"intent": ["verify"], "relation": ["populacao"], "subject": ["Egito"]},
        "factors": [
            ("eq", "intent", "verify"),
            ("eq", "relation", "populacao"),
            ("eq", "subject", "Egito"),
        ],
    },
    {
        "text": "Me diga a capital e a população do Egito e da Argentina.",
        "vars": {"relation": ["capital", "populacao"], "subject": ["Egito", "Argentina"]},
        "factors": [("eq", "relation", "capital"), ("eq", "relation", "populacao")],
    },
]


def solve_csp(vars_: dict, factors: list) -> tuple[bool, int, list[str]]:
    """Solver unario deterministico: intersecciona dominios; UNSAT se algum esvazia."""
    dom = {k: list(v) for k, v in vars_.items()}
    for kind, var, target in factors:
        if kind == "eq":
            dom[var] = [x for x in dom[var] if x == target]
        elif kind == "in":
            dom[var] = [x for x in dom[var] if x in target]
        else:
            raise SystemExit(f"fator desconhecido: {kind}")
    empty = [v for v, d in dom.items() if not d]
    if empty:
        first = empty[0]
        witness = [f"f{i}" for i, (_, var, _) in enumerate(factors) if var == first]
        return False, 0, witness
    solutions = 1
    for d in dom.values():
        solutions *= len(d)
    return True, solutions, []


def csp_rows() -> list[dict]:
    rows: list[dict] = []
    for item in CSP_INSTRUCTIONS:
        sat, solutions, witness = solve_csp(item["vars"], item["factors"])
        nodes: list[dict] = []
        edges: list[dict] = []
        var_ids: dict[str, str] = {}
        for j, (name, domain) in enumerate(item["vars"].items()):
            vid = f"v{j}"
            var_ids[name] = vid
            nodes.append({"id": vid, "type": "var", "value": name, "domain": domain})
        for j, (kind, var, target) in enumerate(item["factors"]):
            fid = f"f{j}"
            nodes.append({"id": fid, "type": "factor", "value": kind, "target": target})
            edges.append({"from": fid, "to": var_ids[var], "type": "arg"})
        rows.append(
            {
                "schema": CSP_SCHEMA,
                "split": "csp",
                "text": item["text"],
                "expected": {
                    "satisfiable": sat,
                    "solutions": solutions,
                    "unsat_witness": witness,
                },
                "graph": {"authority_cap": AUTHORITY_CAP, "nodes": nodes, "edges": edges},
            }
        )
    return rows


C06D_SCHEMA = "aether.gi02_graph/3"

# 8 instrucoes COMPOSICIONAIS ineditas (C-06d). Fatores:
#   ("eq", v, x) ("in", v, S)                       unarios
#   ("neq", a, b) ("same", a, b)                    binarios
#   ("implies", a, x, b, y) ("xor", a, x, b, y)     binarios com valores
C06D_INSTRUCTIONS: list[dict] = [
    {
        "text": "Faça duas consultas sobre o Japão: capital e idioma, sem repetir a mesma relação nas duas.",
        "vars": {"q0": ["capital", "idioma"], "q1": ["capital", "idioma"]},
        "factors": [("neq", "q0", "q1")],
    },
    {
        "text": "Se a consulta for de capital, use o sujeito Brasil; caso contrário, aceite Egito.",
        "vars": {"relation": ["capital", "populacao"], "subject": ["Brasil", "Egito"]},
        "factors": [("implies", "relation", "capital", "subject", "Brasil")],
    },
    {
        "text": "Aceite exatamente uma das duas: intenção de pergunta OU sujeito Brasil.",
        "vars": {"intent": ["ask", "recall"], "subject": ["Brasil", "Egito"]},
        "factors": [("xor", "intent", "ask", "subject", "Brasil")],
    },
    {
        "text": "Duas consultas devem apontar para o MESMO sujeito, escolhido entre Japão e Egito.",
        "vars": {"s0": ["Japão", "Egito"], "s1": ["Japão", "Egito"]},
        "factors": [("same", "s0", "s1")],
    },
    {
        "text": "Peça a capital; se for capital a intenção deve ser recall, mas a intenção só pode ser ask.",
        "vars": {"relation": ["capital"], "intent": ["ask"]},
        "factors": [("eq", "relation", "capital"), ("implies", "relation", "capital", "intent", "recall")],
    },
    {
        "text": "Verifique o Brasil e consulte o Egito, mas apenas uma das duas ações pode ser aceita.",
        "vars": {"intent": ["verify", "recall"], "subject": ["Brasil", "Egito"]},
        "factors": [
            ("xor", "intent", "verify", "subject", "Brasil"),
            ("implies", "intent", "verify", "subject", "Brasil"),
            ("implies", "intent", "recall", "subject", "Egito"),
        ],
    },
    {
        "text": "Consulte população ou moeda do Canadá; se consultar população, exija a intenção ask.",
        "vars": {"relation": ["populacao", "moeda"], "intent": ["ask", "recall"]},
        "factors": [("implies", "relation", "populacao", "intent", "ask")],
    },
    {
        "text": "Três consultas encadeadas: a primeira é capital, a segunda difere da primeira, a terceira difere da segunda.",
        "vars": {"q0": ["capital"], "q1": ["capital", "idioma", "moeda"], "q2": ["capital", "idioma", "moeda"]},
        "factors": [("neq", "q0", "q1"), ("neq", "q1", "q2")],
    },
]


# 8 instrucoes COMPOSICIONAIS ineditas (C-06f): SEM nomes de paises e SEM
# relacoes enciclopedicas. Dominios operacionais (intencao, ferramenta, escopo,
# autoridade, flag, metrica, prioridade). Fatores binarios e UNSAT real mantidos.
C06F_INSTRUCTIONS: list[dict] = [
    {
        "text": "Duas consultas com ferramentas distintas: memória e SAT, sem repetir a mesma ferramenta.",
        "vars": {"t0": ["memoria", "sat"], "t1": ["memoria", "sat"]},
        "factors": [("neq", "t0", "t1")],
    },
    {
        "text": "Se a intenção for verificar, use autoridade 128; caso contrário, aceite 120.",
        "vars": {"intent": ["verify", "ask"], "authority": ["120", "128"]},
        "factors": [("implies", "intent", "verify", "authority", "128")],
    },
    {
        "text": "Aceite exatamente uma das duas: flag ligada OU escopo de aplicação.",
        "vars": {"flag": ["on", "off"], "scope": ["app", "run"]},
        "factors": [("xor", "flag", "on", "scope", "app")],
    },
    {
        "text": "Duas leituras devem apontar para o MESMO escopo, escolhido entre run e agent.",
        "vars": {"s0": ["run", "agent"], "s1": ["run", "agent"]},
        "factors": [("same", "s0", "s1")],
    },
    {
        "text": "Peça memória; se for memória a autoridade deve ser 128, mas a autoridade só pode ser 120.",
        "vars": {"tool": ["memoria"], "authority": ["120"]},
        "factors": [("eq", "tool", "memoria"), ("implies", "tool", "memoria", "authority", "128")],
    },
    {
        "text": "Faça verificação e gravação, mas apenas uma das duas pode ser aceita; verificação exige autoridade 128 e gravação exige 120.",
        "vars": {"intent": ["verify", "write"], "authority": ["120", "128"]},
        "factors": [
            ("xor", "intent", "verify", "authority", "128"),
            ("implies", "intent", "verify", "authority", "128"),
            ("implies", "intent", "write", "authority", "120"),
        ],
    },
    {
        "text": "Consulte orçamento ou latência; se consultar orçamento, exija prioridade alta.",
        "vars": {"metric": ["orcamento", "latencia"], "priority": ["alta", "baixa"]},
        "factors": [("implies", "metric", "orcamento", "priority", "alta")],
    },
    {
        "text": "Três leituras encadeadas: a primeira é sat; a segunda difere da primeira; a terceira difere da segunda.",
        "vars": {"r0": ["sat"], "r1": ["sat", "verify", "ask"], "r2": ["sat", "verify", "ask"]},
        "factors": [("neq", "r0", "r1"), ("neq", "r1", "r2")],
    },
]


# 8 instrucoes (C-06h) corrigindo o Red Team C-06g: SEM dominios singleton
# (restricoes viram fatores `eq` explicitos que entram no unsat_core), >= 2 fatores
# por linha e zero nomes de paises / relacoes enciclopedicas.
C06H_INSTRUCTIONS: list[dict] = [
    {
        "text": "Duas consultas com ferramentas distintas, e a primeira deve ser de memória.",
        "vars": {"t0": ["memoria", "sat"], "t1": ["memoria", "sat"]},
        "factors": [("neq", "t0", "t1"), ("eq", "t0", "memoria")],
    },
    {
        "text": "Se a intenção for verificar, use autoridade 128; se for perguntar, use 120.",
        "vars": {"intent": ["verify", "ask"], "authority": ["120", "128"]},
        "factors": [("implies", "intent", "verify", "authority", "128"), ("implies", "intent", "ask", "authority", "120")],
    },
    {
        "text": "Aceite exatamente uma das duas: flag ligada OU escopo de aplicação; e a flag deve estar ligada.",
        "vars": {"flag": ["on", "off"], "scope": ["app", "run"]},
        "factors": [("xor", "flag", "on", "scope", "app"), ("eq", "flag", "on")],
    },
    {
        "text": "Duas leituras no MESMO escopo, e o escopo deve ser run.",
        "vars": {"s0": ["run", "agent"], "s1": ["run", "agent"]},
        "factors": [("same", "s0", "s1"), ("eq", "s0", "run")],
    },
    {
        "text": "Peça memória; se for memória a autoridade deve ser 128, mas a autoridade está fixada em 120.",
        "vars": {"tool": ["memoria", "sat"], "authority": ["120", "128"]},
        "factors": [("eq", "tool", "memoria"), ("eq", "authority", "120"), ("implies", "tool", "memoria", "authority", "128")],
    },
    {
        "text": "Faça verificação e gravação, mas apenas uma das duas pode ser aceita; verificação exige autoridade 128 e gravação exige 120.",
        "vars": {"intent": ["verify", "write"], "authority": ["120", "128"]},
        "factors": [
            ("xor", "intent", "verify", "authority", "128"),
            ("implies", "intent", "verify", "authority", "128"),
            ("implies", "intent", "write", "authority", "120"),
        ],
    },
    {
        "text": "Consulte orçamento ou latência; se consultar orçamento, exija prioridade alta; prioridade baixa é proibida.",
        "vars": {"metric": ["orcamento", "latencia"], "priority": ["alta", "baixa"]},
        "factors": [("implies", "metric", "orcamento", "priority", "alta"), ("eq", "priority", "alta")],
    },
    {
        "text": "Três leituras encadeadas: a primeira é sat; a segunda difere da primeira; a terceira difere da segunda.",
        "vars": {"r0": ["sat", "verify"], "r1": ["sat", "verify", "ask"], "r2": ["sat", "verify", "ask"]},
        "factors": [("eq", "r0", "sat"), ("neq", "r0", "r1"), ("neq", "r1", "r2")],
    },
]


# 8 instrucoes (C-06i) fixture v8: TODAS com >= 3 vars e >= 3 fatores, zero
# singleton, zero paises/trivia, >= 3 UNSAT com core minimo.
C06I_INSTRUCTIONS: list[dict] = [
    {
        "text": "Duas consultas com ferramentas distintas; a primeira é memória; a segunda não pode ser memória.",
        "vars": {"t0": ["memoria", "sat"], "t1": ["memoria", "sat"], "mode": ["leitura", "escrita"]},
        "factors": [("eq", "t0", "memoria"), ("neq", "t0", "t1"), ("in", "mode", ["leitura", "escrita"])],
    },
    {
        "text": "Se a intenção for verificar, use autoridade 128; se perguntar, 120; o escopo pode ser app ou run.",
        "vars": {"intent": ["verify", "ask"], "authority": ["120", "128"], "scope": ["app", "run"]},
        "factors": [
            ("implies", "intent", "verify", "authority", "128"),
            ("implies", "intent", "ask", "authority", "120"),
            ("in", "scope", ["app", "run"]),
        ],
    },
    {
        "text": "Exatamente uma: flag ligada ou escopo de aplicação; a flag está ligada; o escopo não pode ser run.",
        "vars": {"flag": ["on", "off"], "scope": ["app", "run"], "mode": ["x", "y"]},
        "factors": [("xor", "flag", "on", "scope", "app"), ("eq", "flag", "on"), ("in", "scope", ["app"])],
    },
    {
        "text": "Duas leituras no mesmo escopo, o escopo deve ser run; a terceira leitura difere da primeira.",
        "vars": {"s0": ["run", "agent"], "s1": ["run", "agent"], "s2": ["run", "agent"]},
        "factors": [("same", "s0", "s1"), ("eq", "s0", "run"), ("neq", "s2", "s0")],
    },
    {
        "text": "Peça memória; memória exige autoridade 128; a autoridade está fixada em 120; a ferramenta não pode ser sat.",
        "vars": {"tool": ["memoria", "sat"], "authority": ["120", "128"], "intent": ["ask", "verify"]},
        "factors": [
            ("eq", "tool", "memoria"),
            ("eq", "authority", "120"),
            ("implies", "tool", "memoria", "authority", "128"),
            ("in", "tool", ["memoria"]),
        ],
    },
    {
        "text": "Verificação e gravação, só uma aceita; verificação exige 128; gravação exige 120; a autoridade é 120.",
        "vars": {"intent": ["verify", "write"], "authority": ["120", "128"], "flag": ["on", "off"]},
        "factors": [
            ("xor", "intent", "verify", "authority", "128"),
            ("implies", "intent", "verify", "authority", "128"),
            ("implies", "intent", "write", "authority", "120"),
            ("eq", "authority", "120"),
            ("in", "flag", ["on", "off"]),
        ],
    },
    {
        "text": "Consulte orçamento ou latência; orçamento exige prioridade alta; prioridade baixa é proibida; o modo é leitura.",
        "vars": {"metric": ["orcamento", "latencia"], "priority": ["alta", "baixa"], "mode": ["leitura", "escrita"]},
        "factors": [
            ("in", "metric", ["orcamento", "latencia"]),
            ("implies", "metric", "orcamento", "priority", "alta"),
            ("eq", "priority", "alta"),
            ("eq", "mode", "leitura"),
        ],
    },
    {
        "text": "Três leituras encadeadas: r0=sat; r1 difere de r0; r2 difere de r1; e r2 deve ser sat.",
        "vars": {"r0": ["sat", "verify"], "r1": ["sat", "verify", "ask"], "r2": ["sat", "verify", "ask"]},
        "factors": [("eq", "r0", "sat"), ("neq", "r0", "r1"), ("neq", "r1", "r2"), ("eq", "r2", "sat")],
    },
]


# 8 instrucoes (C-06j) fixture v9: >= 3 vars, >= 3 fatores REAIS (nenhum `in`
# igual ao dominio inteiro), >= 3 UNSAT com core minimo, zero singleton, zero paises.
C06J_INSTRUCTIONS: list[dict] = [
    {
        "text": "Duas consultas com ferramentas distintas; a primeira é memória; o modo é leitura.",
        "vars": {"t0": ["memoria", "sat"], "t1": ["memoria", "sat"], "mode": ["leitura", "escrita"]},
        "factors": [("eq", "t0", "memoria"), ("neq", "t0", "t1"), ("in", "mode", ["leitura"])],
    },
    {
        "text": "Se a intenção for verificar, use autoridade 128; se perguntar, 120; o escopo é app.",
        "vars": {"intent": ["verify", "ask"], "authority": ["120", "128"], "scope": ["app", "run"]},
        "factors": [
            ("implies", "intent", "verify", "authority", "128"),
            ("implies", "intent", "ask", "authority", "120"),
            ("in", "scope", ["app"]),
        ],
    },
    {
        "text": "Exatamente uma: flag ligada ou escopo de aplicação; a flag está ligada; o escopo é app.",
        "vars": {"flag": ["on", "off"], "scope": ["app", "run"], "mode": ["x", "y"]},
        "factors": [("xor", "flag", "on", "scope", "app"), ("eq", "flag", "on"), ("in", "scope", ["app"])],
    },
    {
        "text": "Duas leituras no mesmo escopo, o escopo deve ser run; a terceira leitura difere da primeira.",
        "vars": {"s0": ["run", "agent"], "s1": ["run", "agent"], "s2": ["run", "agent"]},
        "factors": [("same", "s0", "s1"), ("eq", "s0", "run"), ("neq", "s2", "s0")],
    },
    {
        "text": "Peça memória; memória exige autoridade 128; a autoridade está fixada em 120; a intenção é ask.",
        "vars": {"tool": ["memoria", "sat"], "authority": ["120", "128"], "intent": ["ask", "verify"]},
        "factors": [
            ("eq", "tool", "memoria"),
            ("eq", "authority", "120"),
            ("implies", "tool", "memoria", "authority", "128"),
            ("in", "intent", ["ask"]),
        ],
    },
    {
        "text": "Verificação e gravação, só uma aceita; verificação exige 128; gravação exige 120; a autoridade é 120.",
        "vars": {"intent": ["verify", "write"], "authority": ["120", "128"], "flag": ["on", "off"]},
        "factors": [
            ("xor", "intent", "verify", "authority", "128"),
            ("implies", "intent", "verify", "authority", "128"),
            ("implies", "intent", "write", "authority", "120"),
            ("eq", "authority", "120"),
            ("in", "flag", ["on"]),
        ],
    },
    {
        "text": "Consulte orçamento ou latência; orçamento exige prioridade alta; a prioridade é alta; o modo é leitura.",
        "vars": {"metric": ["orcamento", "latencia"], "priority": ["alta", "baixa"], "mode": ["leitura", "escrita"]},
        "factors": [
            ("implies", "metric", "orcamento", "priority", "alta"),
            ("eq", "priority", "alta"),
            ("eq", "mode", "leitura"),
        ],
    },
    {
        "text": "Três leituras encadeadas: r0=sat; r1 difere de r0; r2 difere de r1; e r2 deve ser sat.",
        "vars": {"r0": ["sat", "verify"], "r1": ["sat", "verify", "ask"], "r2": ["sat", "verify", "ask"]},
        "factors": [("eq", "r0", "sat"), ("neq", "r0", "r1"), ("neq", "r1", "r2"), ("eq", "r2", "sat")],
    },
]


# 8 parafrases (C-06k) das linhas de C06J: MESMAS vars/fatores (grafo canonico
# identico), texto diferente. Sem in tautologico, sem singleton, sem paises.
_C06K_TEXTS: list[str] = [
    "Faça duas buscas usando ferramentas diferentes: a inicial deve ser memória, e o modo precisa ser leitura.",
    "Ao verificar, a autoridade é 128; ao perguntar, 120; e o escopo deve ser app.",
    "Só uma opção pode valer: flag ligada ou escopo de app; como a flag está ligada e o escopo é app, as duas condições se contradizem.",
    "As duas primeiras leituras compartilham o escopo run, e a terceira não repete a primeira.",
    "Solicite memória (o que exige autoridade 128), mas a autoridade disponível é 120, e a intenção é perguntar.",
    "Entre verificar e gravar, apenas uma ação é aceita: verificar pede 128 e gravar pede 120, porém a autoridade é 120.",
    "Pesquise orçamento ou latência; se for orçamento a prioridade precisa ser alta, e de fato a prioridade é alta no modo leitura.",
    "Em três leituras em sequência: a primeira é sat, cada seguinte difere da anterior, e a última volta a ser sat.",
]

C06K_INSTRUCTIONS: list[dict] = [
    {"text": text, "vars": base["vars"], "factors": base["factors"]}
    for text, base in zip(_C06K_TEXTS, C06J_INSTRUCTIONS)
]


# 8 linhas (C-06l) = isomorfismo de ROTULOS de C06J: mesma topologia/fator/tamanho
# de dominio, nomes de variaveis e valores trocados, textos novos.
C06L_INSTRUCTIONS: list[dict] = [
    {
        "text": "Duas buscas com fontes diferentes: a primeira é disco, e o tipo é rápido.",
        "vars": {"f_a": ["disco", "rede"], "f_b": ["disco", "rede"], "kind": ["rapido", "lento"]},
        "factors": [("eq", "f_a", "disco"), ("neq", "f_a", "f_b"), ("in", "kind", ["rapido"])],
    },
    {
        "text": "Ao inspecionar, o nível é alto; ao consultar, baixo; a área é local.",
        "vars": {"acao": ["inspecionar", "consultar"], "nivel": ["baixo", "alto"], "area": ["local", "remoto"]},
        "factors": [
            ("implies", "acao", "inspecionar", "nivel", "alto"),
            ("implies", "acao", "consultar", "nivel", "baixo"),
            ("in", "area", ["local"]),
        ],
    },
    {
        "text": "Exatamente uma: sinal ativo ou região interna; o sinal está ativo; a região é interna.",
        "vars": {"sinal": ["ativo", "inativo"], "regiao": ["interna", "externa"], "camada": ["a", "b"]},
        "factors": [("xor", "sinal", "ativo", "regiao", "interna"), ("eq", "sinal", "ativo"), ("in", "regiao", ["interna"])],
    },
    {
        "text": "Duas leituras no mesmo canal, e o canal é azul; a terceira leitura difere da primeira.",
        "vars": {"p0": ["azul", "verde"], "p1": ["azul", "verde"], "p2": ["azul", "verde"]},
        "factors": [("same", "p0", "p1"), ("eq", "p0", "azul"), ("neq", "p2", "p0")],
    },
    {
        "text": "Use cache; cache exige nível alto; o nível disponível é baixo; o pedido é consulta.",
        "vars": {"modo": ["cache", "rede"], "nivel": ["baixo", "alto"], "pedido": ["consulta", "inspecao"]},
        "factors": [
            ("eq", "modo", "cache"),
            ("eq", "nivel", "baixo"),
            ("implies", "modo", "cache", "nivel", "alto"),
            ("in", "pedido", ["consulta"]),
        ],
    },
    {
        "text": "Leitura e gravação, só uma aceita; leitura exige faixa dupla; gravação exige simples; a faixa é simples.",
        "vars": {"opcao": ["leitura", "gravacao"], "faixa": ["simples", "dupla"], "marca": ["ligada", "desligada"]},
        "factors": [
            ("xor", "opcao", "leitura", "faixa", "dupla"),
            ("implies", "opcao", "leitura", "faixa", "dupla"),
            ("implies", "opcao", "gravacao", "faixa", "simples"),
            ("eq", "faixa", "simples"),
            ("in", "marca", ["ligada"]),
        ],
    },
    {
        "text": "Meça custo ou atraso; custo exige urgência crítica; a urgência é crítica; o turno é aberto.",
        "vars": {"medida": ["custo", "atraso"], "urgencia": ["critica", "leve"], "turno": ["aberto", "fechado"]},
        "factors": [
            ("implies", "medida", "custo", "urgencia", "critica"),
            ("eq", "urgencia", "critica"),
            ("eq", "turno", "aberto"),
        ],
    },
    {
        "text": "Três etapas: a primeira é pronta; cada seguinte difere da anterior; e a última volta a ser pronta.",
        "vars": {"e0": ["pronto", "pendente"], "e1": ["pronto", "pendente", "duvida"], "e2": ["pronto", "pendente", "duvida"]},
        "factors": [("eq", "e0", "pronto"), ("neq", "e0", "e1"), ("neq", "e1", "e2"), ("eq", "e2", "pronto")],
    },
]


def check_factor(f: tuple, assign: dict) -> bool:
    kind = f[0]
    if kind == "eq":
        return assign[f[1]] == f[2]
    if kind == "in":
        return assign[f[1]] in f[2]
    if kind == "neq":
        return assign[f[1]] != assign[f[2]]
    if kind == "same":
        return assign[f[1]] == assign[f[2]]
    if kind == "implies":
        return assign[f[1]] != f[2] or assign[f[3]] == f[4]
    if kind == "xor":
        return (assign[f[1]] == f[2]) != (assign[f[3]] == f[4])
    raise SystemExit(f"fator desconhecido: {kind}")


def solve_factors(vars_: dict, factors: list) -> tuple[bool, int, list[str]]:
    """Enumeracao deterministica (dominios pequenos) + núcleo UNSAT minimo guloso."""
    names = list(vars_)
    assignments = [dict(zip(names, combo)) for combo in itertools.product(*(vars_[n] for n in names))]
    sat = sum(1 for a in assignments if all(check_factor(f, a) for f in factors))
    if sat:
        return True, sat, []
    core = list(range(len(factors)))
    changed = True
    while changed:
        changed = False
        for i in list(core):
            trial = [j for j in core if j != i]
            if not any(all(check_factor(factors[j], a) for j in trial) for a in assignments):
                core = trial
                changed = True
                break
    return False, 0, [f"f{j}" for j in core]


def _rows_from(instructions: list[dict], split: str = "c06d") -> list[dict]:
    rows: list[dict] = []
    for item in instructions:
        sat, solutions, witness = solve_factors(item["vars"], item["factors"])
        nodes: list[dict] = []
        edges: list[dict] = []
        var_ids: dict[str, str] = {}
        for j, (name, domain) in enumerate(item["vars"].items()):
            vid = f"v{j}"
            var_ids[name] = vid
            nodes.append({"id": vid, "type": "var", "value": name, "domain": domain})
        for j, f in enumerate(item["factors"]):
            fid = f"f{j}"
            kind = f[0]
            node: dict = {"id": fid, "type": "factor", "value": kind}
            if kind in ("eq", "in"):
                node["args"] = [var_ids[f[1]]]
                node["params"] = {"value": f[2]}
            elif kind in ("neq", "same"):
                node["args"] = [var_ids[f[1]], var_ids[f[2]]]
            elif kind == "implies":
                node["args"] = [var_ids[f[1]], var_ids[f[3]]]
                node["params"] = {"if": f[2], "then": f[4]}
            elif kind == "xor":
                node["args"] = [var_ids[f[1]], var_ids[f[3]]]
                node["params"] = {"left": f[2], "right": f[4]}
            nodes.append(node)
            for arg in node["args"]:
                edges.append({"from": fid, "to": arg, "type": "arg"})
        rows.append(
            {
                "schema": C06D_SCHEMA,
                "split": split,
                "text": item["text"],
                "expected": {"satisfiable": sat, "solutions": solutions, "unsat_core": witness},
                "graph": {"authority_cap": AUTHORITY_CAP, "nodes": nodes, "edges": edges},
            }
        )
    return rows


def c06d_rows() -> list[dict]:
    return _rows_from(C06D_INSTRUCTIONS)


def c06f_rows() -> list[dict]:
    return _rows_from(C06F_INSTRUCTIONS, "c06f")


def c06h_rows() -> list[dict]:
    return _rows_from(C06H_INSTRUCTIONS, "c06h")


def c06i_rows() -> list[dict]:
    return _rows_from(C06I_INSTRUCTIONS, "c06i")


def c06j_rows() -> list[dict]:
    return _rows_from(C06J_INSTRUCTIONS, "c06j")


def c06k_rows() -> list[dict]:
    return _rows_from(C06K_INSTRUCTIONS, "c06k")


def c06l_rows() -> list[dict]:
    return _rows_from(C06L_INSTRUCTIONS, "c06l")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--source", type=Path, default=Path("tools/gi02_formalize_probe.py"))
    ap.add_argument("--format", choices=["c06l", "c06k", "c06j", "c06i", "c06h", "c06f", "c06d", "csp", "graph", "flat"], default="graph")
    ap.add_argument("--out", type=Path, default=None)
    args = ap.parse_args()

    if args.format == "graph":
        data, reject = extract(args.source)
        rows = graph_rows(data, reject)
        out = args.out or Path("data/gi02_formalize_graph_fixture_2026-12-19.jsonl")
    elif args.format == "c06d":
        rows = c06d_rows()
        out = args.out or Path("data/gi02_formalize_c06d_2026-12-19.jsonl")
    elif args.format == "c06f":
        rows = c06f_rows()
        out = args.out or Path("data/gi02_formalize_c06f_2026-12-19.jsonl")
    elif args.format == "c06h":
        rows = c06h_rows()
        out = args.out or Path("data/gi02_formalize_c06h_2026-12-19.jsonl")
    elif args.format == "c06i":
        rows = c06i_rows()
        out = args.out or Path("data/gi02_formalize_c06i_2026-12-19.jsonl")
    elif args.format == "c06j":
        rows = c06j_rows()
        out = args.out or Path("data/gi02_formalize_c06j_2026-12-19.jsonl")
    elif args.format == "c06k":
        rows = c06k_rows()
        out = args.out or Path("data/gi02_formalize_c06k_2026-12-19.jsonl")
    elif args.format == "c06l":
        rows = c06l_rows()
        out = args.out or Path("data/gi02_formalize_c06l_2026-12-19.jsonl")
    elif args.format == "csp":
        rows = csp_rows()
        out = args.out or Path("data/gi02_formalize_csp_instructions_2026-12-19.jsonl")
    else:
        data, reject = extract(args.source)
        rows = flat_rows(data, reject)
        out = args.out or Path("data/gi02_formalize_fixture_v2.jsonl")

    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", encoding="utf-8", newline="\n") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")

    by_split: dict[str, int] = {}
    for r in rows:
        by_split[r["split"]] = by_split.get(r["split"], 0) + 1
    types = sorted({n["type"] for r in rows for n in r.get("graph", {}).get("nodes", [])})
    print(json.dumps({"out": str(out), "format": args.format, "rows": len(rows),
                      "by_split": by_split, "node_types": types}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
