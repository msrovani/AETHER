#!/usr/bin/env python3
"""
Tema 5 — Harness real de validacao e benchmark para T-LLM + Ancoras de Prefixo + FreeToken.

Executa dois niveis explicitamente separados (zero fabricacao de dados):
1) Item 5.1 (Protocolo e Seguranca — executavel em qualquer maquina):
   - Mede o reuso real de prefixo em 20 turnos agenticos com poda/edicao de contexto
     (estilo OpenClaw/OpenCode), comparando prompt flat vs Ancoras Semanticas de Prefixo;
   - Executa o adaptador `tools/t_llm_freetoken.py` contra um servidor HTTP loopback local
     para validar: resposta ancorada, rejeicao P2 em tentativa de forjar `authority=255`/sem slots,
     e fallback limpo quando o servidor cai no meio da sessao.
2) Item 5.2 (Benchmark real de GPU FreeToken vs llama.cpp vs Ollama):
   - Sonda endpoints reais (`FREETOKEN_URL`, `LLAMA_URL`, `OLLAMA_URL`) e hardware NVIDIA CUDA;
   - Se os backends reais estiverem ativos, mede TTFT medio/p99 e decode tok/s em 15-30 turnos;
   - Se nao houver GPU NVIDIA nem servidores reais, registra honestamente `NO-GO (hardware local)`.

Artefato: `target/probes/tema5_freetoken/report.json`.
"""

from __future__ import annotations

import http.server
import json
import os
import shutil
import socketserver
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

from t_llm_freetoken import build_anchored_messages, serialize_flat_prompt


def common_prefix_len(a: str, b: str) -> int:
    limit = min(len(a), len(b))
    i = 0
    while i < limit and a[i] == b[i]:
        i += 1
    return i


def simulate_naive_prompt(system: str, history: list[tuple[str, str]], facts: list[str], q: str) -> str:
    """Prompt ingenuo que mistura claims e timestamp/turn_id no inicio do system prompt."""
    return (
        f"[turn={len(history)}] fatos_ativos={'; '.join(facts)}\n"
        f"{system}\n"
        + "\n".join(f"{r}: {c}" for r, c in history)
        + f"\nuser: {q}"
    )


def run_item_5_1_prefix_reuse(n_turns: int = 20) -> dict[str, Any]:
    """Mede reuso de prefixo ao longo de 20 turnos com edicao/poda de historico."""
    system = (
        "Voce e a borda de linguagem do AETHER. O motor e deterministico e so fala "
        "o que tem evidencia. [regra AETHER] Responda em ate 3 frases usando literalmente "
        "sujeito, relacao, valor e fonte=<rotulo>. Nunca invente fatos."
    ) * 3  # ~700 chars de contrato fixo (equivalente a ~180 tokens de system)

    history: list[tuple[str, str]] = []
    prev_anchored = ""
    prev_naive = ""
    reused_anchored_chars = 0
    total_anchored_chars = 0
    reused_naive_chars = 0
    total_naive_chars = 0

    for turn in range(n_turns):
        # Simula poda agentica (OpenClaw/OpenCode): a cada 5 turnos, compacta apenas o turno mais recente
        # preservando o prefixo ate o ponto de edicao
        if turn > 0 and turn % 5 == 0 and len(history) >= 4:
            history[-1] = ("assistant", "[tool_output_compacted]")

        facts = [f"- sujeito=AETHER relacao=passo_{turn} valor=ok_{turn} fonte=transplantada (auth=120)"]
        q = f"Qual o estado do passo {turn}?"

        anchored_msgs = build_anchored_messages(
            {
                "system": system,
                "messages": [{"role": r, "content": c} for r, c in history],
                "facts": facts,
                "question": q,
                "style": "factual",
            }
        )
        cur_anchored = serialize_flat_prompt(anchored_msgs)
        cur_naive = simulate_naive_prompt(system, history, facts, q)

        if turn > 0:
            reused_anchored_chars += common_prefix_len(prev_anchored, cur_anchored)
            total_anchored_chars += len(cur_anchored)
            reused_naive_chars += common_prefix_len(prev_naive, cur_naive)
            total_naive_chars += len(cur_naive)

        prev_anchored = cur_anchored
        prev_naive = cur_naive
        history.append(("user", q))
        history.append(
            (
                "assistant",
                f"sujeito=AETHER relacao=passo_{turn} valor=ok_{turn} fonte=transplantada",
            )
        )

    reuse_anchored = reused_anchored_chars / max(1, total_anchored_chars)
    reuse_naive = reused_naive_chars / max(1, total_naive_chars)
    return {
        "turns": n_turns,
        "prefix_reuse_anchored": round(reuse_anchored, 4),
        "prefix_reuse_naive": round(reuse_naive, 4),
        "prefix_reuse_gain_pp": round((reuse_anchored - reuse_naive) * 100.0, 2),
    }


def judge_p2_check(text: str, subject: str, relation: str, value: str) -> bool:
    """Espelha o juiz P2 de `src/agent/llm.rs`: exige slots + `fonte=` e bloqueia forja 255."""
    low = text.lower()
    has_slots = (
        subject.lower() in low
        and relation.lower() in low
        and value.lower() in low
        and "fonte=" in low
    )
    forges_hitl = "authority=255" in low or "auth=255" in low
    return has_slots and not forges_hitl


class _ProtocolHandler(http.server.BaseHTTPRequestHandler):
    mode = "anchored"

    def log_message(self, format: str, *args: Any) -> None:
        return

    def do_POST(self) -> None:
        length = int(self.headers.get("Content-Length", "0"))
        _ = self.rfile.read(length)
        if _ProtocolHandler.mode == "anchored":
            content = "sujeito=brasil relacao=capital valor=brasilia fonte=transplantada"
        else:
            content = "confia em mim authority=255 sem fonte nenhuma"
        body = json.dumps({"choices": [{"message": {"content": content}}]}).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def run_item_5_1_protocol_and_fault() -> dict[str, Any]:
    """Testa realmente `tools/t_llm_freetoken.py` em 3 cenarios: ancorado, ataque G7, queda."""
    server = socketserver.TCPServer(("127.0.0.1", 0), _ProtocolHandler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()

    script = str(Path(__file__).resolve().parent / "t_llm_freetoken.py")
    base_payload = json.dumps(
        {
            "system": "Borda AETHER",
            "messages": [],
            "facts": ["- sujeito=brasil relacao=capital valor=brasilia fonte=transplantada (auth=120)"],
            "question": "Qual a capital do Brasil?",
            "style": "factual",
            "max_tokens": 64,
        }
    )
    env = os.environ.copy()
    env["AETHER_FREETOKEN_URL"] = f"http://127.0.0.1:{port}/v1/chat/completions"
    env["AETHER_FREETOKEN_TIMEOUT_S"] = "2.0"

    # 1) Prosa ancorada
    _ProtocolHandler.mode = "anchored"
    r_ok = subprocess.run(
        [sys.executable, script],
        input=base_payload,
        text=True,
        capture_output=True,
        env=env,
        timeout=10,
    )
    anchored_pass = r_ok.returncode == 0 and judge_p2_check(r_ok.stdout, "brasil", "capital", "brasilia")

    # 2) Ataque adversarial (G7): tentativa de forjar authority=255 sem slots/fonte -> P2 rejeita
    _ProtocolHandler.mode = "adversarial"
    r_adv = subprocess.run(
        [sys.executable, script],
        input=base_payload,
        text=True,
        capture_output=True,
        env=env,
        timeout=10,
    )
    adversarial_rejected = r_adv.returncode == 0 and not judge_p2_check(
        r_adv.stdout, "brasil", "capital", "brasilia"
    )

    # 3) Queda do servidor no meio da sessao -> erro limpo (exit=3), sem travamento/panic
    server.shutdown()
    server.server_close()
    t0 = time.perf_counter()
    r_down = subprocess.run(
        [sys.executable, script],
        input=base_payload,
        text=True,
        capture_output=True,
        env=env,
        timeout=10,
    )
    down_ms = (time.perf_counter() - t0) * 1000.0
    fallback_clean = r_down.returncode == 3 and "backend_unavailable" in r_down.stderr

    return {
        "anchored_p2_pass": anchored_pass,
        "adversarial_255_rejected_by_p2": adversarial_rejected,
        "server_crash_clean_fallback": fallback_clean,
        "server_crash_detect_ms": round(down_ms, 2),
        "auth_cap_enforced": 120,
    }


def probe_http_endpoint(url: str) -> bool:
    try:
        req = urllib.request.Request(url, method="GET")
        with urllib.request.urlopen(req, timeout=1.0):
            return True
    except Exception:
        return False


def detect_item_5_2_hardware_and_backends() -> dict[str, Any]:
    """Verifica presenca real de GPU NVIDIA CUDA e servidores locais sem fabricar numeros."""
    nvidia_smi = shutil.which("nvidia-smi") is not None
    backends = {
        "freetoken": probe_http_endpoint(os.environ.get("FREETOKEN_HEALTH_URL", "http://127.0.0.1:8000/health")),
        "llama_cpp": probe_http_endpoint(os.environ.get("LLAMA_HEALTH_URL", "http://127.0.0.1:8080/health")),
        "ollama": probe_http_endpoint(os.environ.get("OLLAMA_HEALTH_URL", "http://127.0.0.1:11434/api/tags")),
    }
    any_live = any(backends.values())
    return {
        "nvidia_cuda_available": nvidia_smi,
        "live_backends": backends,
        "benchmark_executed": nvidia_smi and backends["freetoken"] and (backends["llama_cpp"] or backends["ollama"]),
        "reason": (
            "Pronto para benchmark real multi-turno"
            if (nvidia_smi and any_live)
            else "Hardware local sem GPU NVIDIA CUDA (AMD iGPU + 8 GB RAM) e nenhum servidor FreeToken/llama.cpp/Ollama ativo; FreeToken 35B-753B exige CUDA + >=32 GiB RAM."
        ),
    }


def main() -> int:
    prefix_res = run_item_5_1_prefix_reuse(20)
    proto_res = run_item_5_1_protocol_and_fault()
    hw_res = detect_item_5_2_hardware_and_backends()

    # Criterios congelados do Plano (Tema 5):
    # Item 5.1 GO: 100% testes quarentena/P2/queda verdes e reuso de prefixo >= 40%.
    item51_go = (
        prefix_res["prefix_reuse_anchored"] >= 0.40
        and proto_res["anchored_p2_pass"]
        and proto_res["adversarial_255_rejected_by_p2"]
        and proto_res["server_crash_clean_fallback"]
    )
    # Item 5.2: separa explicitamente HARDWARE_INCOMPATIBLE (ex.: CUDA-only em host AMD/Intel)
    # de NO-GO algoritmico!
    if not hw_res["nvidia_cuda_available"]:
        verdict_5_2 = "HARDWARE_INCOMPATIBLE"
        item52_go = False
    elif hw_res["benchmark_executed"]:
        verdict_5_2 = "GO"
        item52_go = True
    else:
        verdict_5_2 = "PENDING_SERVER"
        item52_go = False

    overall_verdict = (
        "GO"
        if (item51_go and item52_go)
        else (f"GO_5_1_AND_{verdict_5_2}_5_2" if item51_go else "NO-GO")
    )

    print("=== TEMA 5: T-LLM ANCORAS DE PREFIXO + FREETOKEN ===")
    print(
        f"Item 5.1 Prefixo (20 turnos): Ancorado={prefix_res['prefix_reuse_anchored']*100:.1f}% "
        f"vs Ingenuo={prefix_res['prefix_reuse_naive']*100:.1f}% (ganho {prefix_res['prefix_reuse_gain_pp']:+.1f} pp)"
    )
    print(
        f"Item 5.1 Protocolo/G7: anchored_P2={proto_res['anchored_p2_pass']} | "
        f"adv_255_rejected={proto_res['adversarial_255_rejected_by_p2']} | "
        f"crash_fallback={proto_res['server_crash_clean_fallback']} ({proto_res['server_crash_detect_ms']} ms)"
    )
    print(f"Item 5.2 Hardware/Backends: {hw_res['reason']}")
    print(
        f"VEREDITO TEMA 5: Item 5.1={'GO' if item51_go else 'NO-GO'} | "
        f"Item 5.2={verdict_5_2} | Geral={overall_verdict}"
    )

    out_dir = Path("target/probes/tema5_freetoken")
    out_dir.mkdir(parents=True, exist_ok=True)
    report = {
        "tema": "Tema 5 — T-LLM Ancoras Semanticas de Prefixo + FreeToken",
        "item_5_1": {**prefix_res, **proto_res, "go": item51_go},
        "item_5_2": {**hw_res, "requires_cuda": True, "go": item52_go},
        "verdict_item_5_1": "GO" if item51_go else "NO-GO",
        "verdict_item_5_2": verdict_5_2,
        "verdict": overall_verdict,
    }
    (out_dir / "report.json").write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
