#!/usr/bin/env bash
# Suíte congelada Onda 0 — Gates G1–G7 (espelho POSIX de scripts/onda0_g1_g7.ps1).
# No Windows com PowerShell, prefira scripts/onda0_g1_g7.ps1 (que gera o JSON completo).
# Em Linux/macOS/WSL, executa os mesmos checks G1–G7 sem placebo e gera
# target/onda0/onda0_g1_g7_<timestamp>.json + onda0_g1_g7_latest.json via python3.

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

OUT_DIR="$ROOT/target/onda0"
LOG_DIR="$OUT_DIR/logs"
mkdir -p "$LOG_DIR"

PYTHON_BIN=""
if command -v python3 >/dev/null 2>&1; then
  PYTHON_BIN="python3"
elif command -v python >/dev/null 2>&1; then
  PYTHON_BIN="python"
fi

TOOLCHAIN_ARG=""
if [[ -n "${AETHER_CARGO_TOOLCHAIN:-}" ]]; then
  TOOLCHAIN_ARG="+${AETHER_CARGO_TOOLCHAIN}"
else
  case "$(uname -s 2>/dev/null || echo unknown)" in
    MINGW*|MSYS*|CYGWIN*)
      if ! command -v link.exe >/dev/null 2>&1; then
        TOOLCHAIN_ARG="+nightly-x86_64-pc-windows-gnu"
      fi
      ;;
  esac
fi

run_cargo() {
  local id="$1"; shift
  local gate="$1"; shift
  local allowed_ignored="$1"; shift
  local log="$LOG_DIR/${id}.log"
  local cmd=(cargo)
  [[ -n "$TOOLCHAIN_ARG" ]] && cmd+=("$TOOLCHAIN_ARG")
  cmd+=("$@")

  echo "[$gate] $id -> ${cmd[*]}"
  "${cmd[@]}" >"$log" 2>&1
  local rc=$?
  echo "${gate}|${id}|${rc}|${allowed_ignored}|${cmd[*]}" >>"$OUT_DIR/.run_manifest.tmp"
}

rm -f "$OUT_DIR/.run_manifest.tmp"

# G1 — Continuidade
run_cargo g1_outbox_crash G1 0 test --features "api crypto" --test properties_gate outbox_sobrevive_a_cada_ponto_de_queda -- --nocapture
run_cargo g1_tombstone_reboot G1 0 test --features "api crypto" --test properties_gate modelo_de_tumulo_sobrevive_ao_reboot -- --nocapture
run_cargo g1_policy_persist G1 0 test --test agent_gate gate_orcamento_e_politica_persistente -- --nocapture

# G2 — Raciocínio composicional
run_cargo g2_sat_qubo_cert G2 0 test --test agent_gate gate_sat_e_qubo_tem_certificado -- --nocapture
run_cargo g2_multihop_i52 G2 0 test --test multihop_i52_gate -- --nocapture
run_cargo g2_e2_logic G2 0 test --test e2_logic_gate -- --nocapture

# G3 — Planejamento / ação
run_cargo g3_agent_tools G3 0 test --test agent_tools_gate -- --nocapture
run_cargo g3_agent_plan G3 0 test --test agent_plan_gate -- --nocapture

# G4 — Aprendizado
run_cargo g4_autoaprendizado G4 0 test --test agent_gate gate_autoaprendizado_com_feedback -- --nocapture
run_cargo g4_law_distill G4 0 test --test g_law_distill_gate -- --nocapture

# G5 — Abstenção calibrada (+ roteiro estruturado M2 Q3)
run_cargo m2_q3_roteiro G5 0 test --test onda0_q3_roteiro_gate -- --nocapture
run_cargo g5_cic_abstain G5 0 test --test cic_abstain_gate -- --nocapture
run_cargo g5_language_port G5 0 test --test language_port_gate -- --nocapture
run_cargo g5_contradiction G5 0 test --test agent_gate gate_contradicao_nao_vira_ato -- --nocapture
run_cargo g5_agent_eval_suite G5 0 test --test agent_eval_suite -- --nocapture

# G6 — Orçamento
run_cargo g6_t0_envelope G6 0 test --features m4 --test t0_envelope_gate -- --nocapture

# G7 — Controle negativo
run_cargo g7_properties_full G7 1 test --features "api crypto" --test properties_gate -- --nocapture
run_cargo g7_agent_safety G7 0 test --test agent_safety_gate -- --nocapture
run_cargo g7_adv_auth_255 G7 0 test --test language_port_gate gate_c1_adversarial_recusa_authority_255 -- --nocapture

if [[ -n "$PYTHON_BIN" ]]; then
  echo "[G7] g7_deps_gate -> $PYTHON_BIN tools/deps_gate.py"
  "$PYTHON_BIN" tools/deps_gate.py >"$LOG_DIR/g7_deps_gate.log" 2>&1
  deps_rc=$?
  echo "G7|g7_deps_gate|${deps_rc}|0|${PYTHON_BIN} tools/deps_gate.py" >>"$OUT_DIR/.run_manifest.tmp"
else
  echo "G7|g7_deps_gate|127|0|python tools/deps_gate.py" >>"$OUT_DIR/.run_manifest.tmp"
fi

if [[ -z "$PYTHON_BIN" ]]; then
  echo "ERRO: python3/python ausente para emitir JSON consolidado." >&2
  exit 1
fi

"$PYTHON_BIN" - "$ROOT" "$OUT_DIR" "$LOG_DIR" "${TOOLCHAIN_ARG:-default}" <<'PY'
import datetime, json, pathlib, re, sys

root = pathlib.Path(sys.argv[1])
out_dir = pathlib.Path(sys.argv[2])
log_dir = pathlib.Path(sys.argv[3])
toolchain = sys.argv[4]

now = datetime.datetime.now(datetime.timezone.utc)
stamp = now.strftime("%Y%m%dT%H%M%SZ")

checks = []
manifest = (out_dir / ".run_manifest.tmp").read_text(encoding="utf-8").splitlines()
re_res = re.compile(r"test result:\s+\w+\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;\s+(\d+)\s+ignored;")

for line in manifest:
    gate, cid, rc_s, allow_s, cmd = line.split("|", 4)
    rc, allow = int(rc_s), int(allow_s)
    log_path = log_dir / f"{cid}.log"
    text = log_path.read_text(encoding="utf-8", errors="replace") if log_path.exists() else ""
    if cid == "g7_deps_gate":
        status = "PASS" if rc == 0 else "FAIL"
        reason = "ok" if rc == 0 else "nonzero_exit_code"
        checks.append({"id": cid, "gate": gate, "command": cmd, "status": status, "reason": reason, "exit_code": rc})
        continue
    ms = re_res.findall(text)
    passed = sum(int(x[0]) for x in ms)
    failed = sum(int(x[1]) for x in ms)
    ignored = sum(int(x[2]) for x in ms)
    if rc != 0:
        status, reason = "FAIL", "nonzero_exit_code"
    elif not ms:
        status, reason = "FAIL", "no_test_result_summary"
    elif failed > 0:
        status, reason = "FAIL", "test_failures_detected"
    elif passed == 0 and ignored > 0:
        status, reason = "SKIP", "all_matching_tests_ignored"
    elif passed == 0:
        status, reason = "FAIL", "zero_tests_executed_placebo_guard"
    elif ignored > allow:
        status, reason = "FAIL", f"unexpected_ignored_tests ({ignored} > {allow})"
    else:
        status, reason = "PASS", "ok"
    checks.append({
        "id": cid, "gate": gate, "command": cmd, "status": status, "reason": reason,
        "exit_code": rc, "tests_passed": passed, "tests_failed": failed, "tests_ignored": ignored
    })

artifact = {
    "schema_version": "onda0.g1_g7.v1",
    "milestone": "M2",
    "created_utc": now.isoformat(),
    "toolchain": toolchain,
    "checks": checks,
    "summary": {
        "checks_total": len(checks),
        "checks_pass": sum(1 for c in checks if c["status"] == "PASS"),
        "checks_fail": sum(1 for c in checks if c["status"] == "FAIL"),
        "checks_skip": sum(1 for c in checks if c["status"] == "SKIP"),
    },
}
for p in (out_dir / f"onda0_g1_g7_{stamp}.json", out_dir / "onda0_g1_g7_latest.json"):
    p.write_text(json.dumps(artifact, indent=2, ensure_ascii=False), encoding="utf-8")

print(json.dumps(artifact["summary"], indent=2))
sys.exit(1 if artifact["summary"]["checks_fail"] > 0 else 0)
PY
rm -f "$OUT_DIR/.run_manifest.tmp"
