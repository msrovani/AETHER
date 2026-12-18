# Matriz de validação do Tema 4 (cache LRU fundido + split q*) por classe de hardware.
# Lê target/probes/tema4_gpu_qstar/report_<hw_class>.json (gerados por
# examples/adaptive_gpu_cache_probe.rs) e decide o veredito FINAL.
# Regra: um host só prova o seu hw_class. GO final exige todas as classes obrigatórias.
# Stdlib apenas (sem dependências novas).
from __future__ import annotations

import glob
import json
import os
import sys

REPORT_DIR = os.path.join("target", "probes", "tema4_gpu_qstar")
MATRIX_OUT = os.path.join(REPORT_DIR, "matrix.json")

# Classes obrigatórias para fechar o GO/NO-GO do Tema 4.
REQUIRED_CLASSES = ("nvidia_pcie", "amd_pcie", "intel_uma", "amd_uma", "cpu_only")
# Classes opcionais: entram na tabela se medidas, mas não bloqueiam o GO final.
OPTIONAL_CLASSES = ("intel_pcie", "apple_uma", "virtual", "other")

GPU_EXPECTED = "GO_LOCAL_HW_PENDENTE"
CPU_EXPECTED = "HARDWARE_INCOMPATIBLE"


def load_reports(report_dir: str) -> dict[str, dict]:
    """Carrega um relatório por classe; ignora arquivos sem `hw_class` (relatórios legados)."""
    reports: dict[str, dict] = {}
    for path in sorted(glob.glob(os.path.join(report_dir, "report_*.json"))):
        with open(path, encoding="utf-8") as fh:
            data = json.load(fh)
        hw_class = data.get("hw_class")
        if not hw_class:
            print(f"[aviso] ignorado (sem hw_class): {path}", file=sys.stderr)
            continue
        reports[hw_class] = data
    return reports


def classify(hw_class: str, report: dict) -> str:
    """Classifica uma medição como 'ok', 'no-go', 'retry' ou 'inconclusivo'."""
    verdict = report.get("verdict", "")
    if verdict == "NO-GO":
        return "no-go"
    if verdict == "HOST_OVERLOADED_RETRY":
        return "retry"
    if hw_class == "cpu_only":
        ok = verdict == CPU_EXPECTED and report.get("fallback_force_off_ok") is True
        return "ok" if ok else "inconclusivo"
    return "ok" if verdict == GPU_EXPECTED else "inconclusivo"


def decide_final(statuses: dict[str, str]) -> str:
    """Veredito final: NO-GO vence; retry e classe obrigatória ausente impedem GO."""
    if any(s == "no-go" for s in statuses.values()):
        return "NO-GO"
    if any(s == "retry" for s in statuses.values()):
        return "RETRY_NECESSARIO"
    missing = [c for c in REQUIRED_CLASSES if c not in statuses]
    if missing:
        return "PENDING_HW_MATRIX"
    if any(s == "inconclusivo" for s in statuses.values()):
        return "INCONCLUSIVO"
    return "GO"


def main() -> int:
    reports = load_reports(REPORT_DIR)
    statuses = {hw: classify(hw, rep) for hw, rep in reports.items()}
    final = decide_final(statuses)

    print(f"{'hw_class':<14}{'verdict':<26}{'status':<14}{'obrigatoria':<12}{'adapter'}")
    for hw in sorted(set(REQUIRED_CLASSES) | set(reports)):
        rep = reports.get(hw)
        required = "sim" if hw in REQUIRED_CLASSES else "nao"
        if rep is None:
            print(f"{hw:<14}{'(nao medido)':<26}{'-':<14}{required:<12}-")
            continue
        adapter = (rep.get("hardware_caps") or {}).get("adapter", "")
        print(f"{hw:<14}{rep.get('verdict', ''):<26}{statuses[hw]:<14}{required:<12}{adapter}")

    print(f"\nVEREDITO FINAL TEMA 4: {final}")
    missing = [c for c in REQUIRED_CLASSES if c not in statuses]
    if missing:
        print(f"Faltam classes obrigatorias: {', '.join(missing)}")

    os.makedirs(REPORT_DIR, exist_ok=True)
    with open(MATRIX_OUT, "w", encoding="utf-8") as fh:
        json.dump(
            {
                "tema": "Tema 4 — matriz de hardware (LRU fundido + q*)",
                "required_classes": list(REQUIRED_CLASSES),
                "optional_classes": list(OPTIONAL_CLASSES),
                "statuses": statuses,
                "missing_required": missing,
                "final_verdict": final,
            },
            fh,
            indent=2,
            ensure_ascii=False,
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
