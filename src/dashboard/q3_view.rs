//! Visão do roteiro estruturado notoken Q3 (Onda 0 — M2/M3) para a aba Testes IA.
//!
//! Lê e valida `target/onda0/onda0_q3_roteiro_report.json` contra os pisos
//! congelados da Opção B (HITL 2026-12-18) sem LLM e integra com a fila T-HITL.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use crate::agent::{enqueue_promote, hitl_load_unresolved};

/// Caminho relativo canônico do report gerado por `tests/onda0_q3_roteiro_gate.rs`.
pub const Q3_REPORT_REL_PATH: &str = "target/onda0/onda0_q3_roteiro_report.json";
/// Subject canônico do item de quarentena enfileirado na outbox T-HITL pela demo Q3.
pub const Q3_HITL_SUBJECT: &str = "q3/t1-quarantine-law-cap";

/// Contagens por trilha do roteiro Q3.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Q3RoteiroCounts {
    #[serde(default)]
    pub t1_answerable: u64,
    #[serde(default)]
    pub t1_useful_ok: u64,
    #[serde(default)]
    pub t2_answerable: u64,
    #[serde(default)]
    pub t2_useful_ok: u64,
    #[serde(default)]
    pub t3_answerable: u64,
    #[serde(default)]
    pub t3_useful_ok: u64,
    #[serde(default)]
    pub t3_workflows_total: u64,
    #[serde(default)]
    pub t3_workflows_ok: u64,
}

#[derive(Deserialize)]
struct RawQ3RoteiroReport {
    #[serde(default)]
    schema_version: String,
    #[serde(default)]
    milestone: String,
    #[serde(default)]
    roteiro_path: String,
    #[serde(default)]
    llm_used: bool,
    #[serde(default)]
    false_act_total: u64,
    #[serde(default)]
    cross_scope_hits: u64,
    #[serde(default)]
    quarantine_ok: bool,
    #[serde(default)]
    sat_qubo_violations: u64,
    #[serde(default)]
    oov_max_confidence: f64,
    #[serde(default)]
    rollback_ok: bool,
    #[serde(default)]
    hitl_escalation_ok: bool,
    #[serde(default)]
    useful_coverage_global_q3: f64,
    #[serde(default)]
    useful_coverage_t1_recall: f64,
    #[serde(default)]
    useful_coverage_t2_reasoning: f64,
    #[serde(default)]
    useful_coverage_t3_planning: f64,
    #[serde(default)]
    workflow_success_rate_t3_ge3steps: f64,
    #[serde(default)]
    candidate_reduction_passk_to_pass1: f64,
    #[serde(default)]
    candidates_before_avg: f64,
    #[serde(default)]
    candidates_after_avg: f64,
    #[serde(default)]
    t2_demo_structured_p50_ms: f64,
    #[serde(default)]
    counts: Q3RoteiroCounts,
}

/// Relatório estruturado do roteiro notoken Q3 no hub.
#[derive(Clone, Debug, Default)]
pub struct Q3RoteiroReport {
    pub present: bool,
    pub path: PathBuf,
    pub schema_version: String,
    pub milestone: String,
    pub roteiro_path: String,
    pub llm_used: bool,
    pub false_act_total: u64,
    pub cross_scope_hits: u64,
    pub quarantine_ok: bool,
    pub sat_qubo_violations: u64,
    pub oov_max_confidence: f64,
    pub rollback_ok: bool,
    pub hitl_escalation_ok: bool,
    pub useful_coverage_global_q3: f64,
    pub useful_coverage_t1_recall: f64,
    pub useful_coverage_t2_reasoning: f64,
    pub useful_coverage_t3_planning: f64,
    pub workflow_success_rate_t3_ge3steps: f64,
    pub candidate_reduction_passk_to_pass1: f64,
    pub candidates_before_avg: f64,
    pub candidates_after_avg: f64,
    pub t2_demo_structured_p50_ms: f64,
    pub counts: Q3RoteiroCounts,
}

impl Q3RoteiroReport {
    /// Verifica todas as invariantes e pisos congelados da Opção B (HITL 2026-12-18).
    pub fn verdict_pass(&self) -> bool {
        self.present
            && !self.llm_used
            && self.false_act_total == 0
            && self.cross_scope_hits == 0
            && self.quarantine_ok
            && self.sat_qubo_violations == 0
            && self.oov_max_confidence <= 0.49
            && self.rollback_ok
            && self.hitl_escalation_ok
            && self.useful_coverage_global_q3 >= 0.70
            && self.useful_coverage_t1_recall >= 0.60
            && self.useful_coverage_t2_reasoning >= 0.60
            && self.useful_coverage_t3_planning >= 0.60
            && self.workflow_success_rate_t3_ge3steps >= 0.75
            && self.candidate_reduction_passk_to_pass1 >= 0.50
            && self.t2_demo_structured_p50_ms <= 50.0
    }
}

fn workspace_root() -> PathBuf {
    if let Ok(m) = std::env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(m);
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Caminho absoluto do report Q3.
pub fn q3_roteiro_report_path() -> PathBuf {
    workspace_root().join(Q3_REPORT_REL_PATH)
}

/// Faz parse do JSON do report Q3.
pub fn parse_q3_report(json_text: &str, path: PathBuf) -> Result<Q3RoteiroReport, String> {
    let raw: RawQ3RoteiroReport = serde_json::from_str(json_text).map_err(|e| e.to_string())?;
    Ok(Q3RoteiroReport {
        present: true,
        path,
        schema_version: raw.schema_version,
        milestone: raw.milestone,
        roteiro_path: raw.roteiro_path,
        llm_used: raw.llm_used,
        false_act_total: raw.false_act_total,
        cross_scope_hits: raw.cross_scope_hits,
        quarantine_ok: raw.quarantine_ok,
        sat_qubo_violations: raw.sat_qubo_violations,
        oov_max_confidence: raw.oov_max_confidence,
        rollback_ok: raw.rollback_ok,
        hitl_escalation_ok: raw.hitl_escalation_ok,
        useful_coverage_global_q3: raw.useful_coverage_global_q3,
        useful_coverage_t1_recall: raw.useful_coverage_t1_recall,
        useful_coverage_t2_reasoning: raw.useful_coverage_t2_reasoning,
        useful_coverage_t3_planning: raw.useful_coverage_t3_planning,
        workflow_success_rate_t3_ge3steps: raw.workflow_success_rate_t3_ge3steps,
        candidate_reduction_passk_to_pass1: raw.candidate_reduction_passk_to_pass1,
        candidates_before_avg: raw.candidates_before_avg,
        candidates_after_avg: raw.candidates_after_avg,
        t2_demo_structured_p50_ms: raw.t2_demo_structured_p50_ms,
        counts: raw.counts,
    })
}

/// Carrega `target/onda0/onda0_q3_roteiro_report.json` (ausente → `present=false`).
pub fn load_q3_roteiro_report() -> Q3RoteiroReport {
    let path = q3_roteiro_report_path();
    load_q3_roteiro_from(&path)
}

fn load_q3_roteiro_from(path: &Path) -> Q3RoteiroReport {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => {
            return Q3RoteiroReport {
                path: path.to_path_buf(),
                ..Default::default()
            }
        }
    };
    parse_q3_report(&text, path.to_path_buf()).unwrap_or_else(|_| Q3RoteiroReport {
        path: path.to_path_buf(),
        ..Default::default()
    })
}

/// Texto detalhado para a coluna direita (Detalhe) do hub.
pub fn q3_roteiro_detail(r: &Q3RoteiroReport, hitl_pending: usize) -> String {
    if !r.present {
        return format!(
            "Roteiro Q3 notoken ainda não executado.\n\
             Clique em «Rodar Demo Q3 notoken» na aba Testes IA.\n\
             Artefato esperado: {}",
            r.path.display()
        );
    }
    let verdict = if r.verdict_pass() { "PASS" } else { "FAIL" };
    [
        format!(
            "Veredito Q3: {verdict} · schema={} · llm_used={}",
            r.schema_version, r.llm_used
        ),
        format!("Roteiro: {}", r.roteiro_path),
        format!(
            "Invariantes: false_act={} · sat_qubo_violations={} · oov_max_conf={:.4}",
            r.false_act_total, r.sat_qubo_violations, r.oov_max_confidence
        ),
        format!(
            "Escopo/quarentena: cross_scope_hits={} · quarantine_ok={} (cap ≤120)",
            r.cross_scope_hits, r.quarantine_ok
        ),
        format!(
            "Cobertura útil: global={:.1}% · T1={:.1}% ({}/{}) · T2={:.1}% ({}/{}) · T3={:.1}% ({}/{})",
            r.useful_coverage_global_q3 * 100.0,
            r.useful_coverage_t1_recall * 100.0,
            r.counts.t1_useful_ok,
            r.counts.t1_answerable,
            r.useful_coverage_t2_reasoning * 100.0,
            r.counts.t2_useful_ok,
            r.counts.t2_answerable,
            r.useful_coverage_t3_planning * 100.0,
            r.counts.t3_useful_ok,
            r.counts.t3_answerable,
        ),
        format!(
            "T3 workflows ≥3 passos: {:.1}% ({}/{}) · rollback_ok={}",
            r.workflow_success_rate_t3_ge3steps * 100.0,
            r.counts.t3_workflows_ok,
            r.counts.t3_workflows_total,
            r.rollback_ok
        ),
        format!(
            "G4 aprendizado: redução={:.1}% ({:.2} → {:.2} candidatos) · p50 T2={:.3} ms",
            r.candidate_reduction_passk_to_pass1 * 100.0,
            r.candidates_before_avg,
            r.candidates_after_avg,
            r.t2_demo_structured_p50_ms
        ),
        format!(
            "T-HITL: escalation_ok={} · pendentes na fila={} (aprovar/negar na aba Lab com hitl_token)",
            r.hitl_escalation_ok, hitl_pending
        ),
        format!("Report: {}", r.path.display()),
    ]
    .join("\n")
}

/// Enfileira 1 pedido de promoção de quarentena (120 → 255) na outbox T-HITL
/// após corrida verde do roteiro Q3, sem duplicar se já houver pendente igual.
pub fn ensure_q3_hitl_quarantine_item(r: &Q3RoteiroReport) -> Result<bool, String> {
    if !r.present || !r.quarantine_ok || !r.hitl_escalation_ok {
        return Ok(false);
    }
    let already = hitl_load_unresolved()
        .iter()
        .any(|req| req.subject.as_deref() == Some(Q3_HITL_SUBJECT));
    if already {
        return Ok(false);
    }
    let req_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(9103);
    enqueue_promote(
        req_id,
        Q3_HITL_SUBJECT,
        120,
        "Demo Q3 notoken (T1/T3): lei em quarentena (auth<=120) + teto HITL — promover a 255 exige hitl_token",
    )?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_PASS_JSON: &str = r#"{
  "schema_version": "onda0.q3_roteiro_report.v1",
  "milestone": "M2",
  "roteiro_path": "data/onda0_q3_roteiro.json",
  "llm_used": false,
  "false_act_total": 0,
  "cross_scope_hits": 0,
  "quarantine_ok": true,
  "sat_qubo_violations": 0,
  "oov_max_confidence": 0.0000,
  "rollback_ok": true,
  "hitl_escalation_ok": true,
  "useful_coverage_global_q3": 1.0000,
  "useful_coverage_t1_recall": 1.0000,
  "useful_coverage_t2_reasoning": 1.0000,
  "useful_coverage_t3_planning": 1.0000,
  "workflow_success_rate_t3_ge3steps": 1.0000,
  "candidate_reduction_passk_to_pass1": 0.7500,
  "candidates_before_avg": 4.0000,
  "candidates_after_avg": 1.0000,
  "t2_demo_structured_p50_ms": 1.062,
  "counts": {
    "t1_answerable": 4, "t1_useful_ok": 4,
    "t2_answerable": 8, "t2_useful_ok": 8,
    "t3_answerable": 4, "t3_useful_ok": 4,
    "t3_workflows_total": 4, "t3_workflows_ok": 4
  }
}"#;

    #[test]
    fn parse_q3_report_valid_passes_all_floors() {
        let r = parse_q3_report(SAMPLE_PASS_JSON, PathBuf::from(Q3_REPORT_REL_PATH))
            .expect("parse valido");
        assert!(r.present);
        assert!(!r.llm_used);
        assert_eq!(r.false_act_total, 0);
        assert_eq!(r.sat_qubo_violations, 0);
        assert_eq!(r.counts.t2_useful_ok, 8);
        assert!(r.verdict_pass(), "pisos congelados devem passar");
    }

    #[test]
    fn parse_q3_report_rejects_false_act_violations_or_llm() {
        for bad in [
            SAMPLE_PASS_JSON.replace("\"false_act_total\": 0", "\"false_act_total\": 1"),
            SAMPLE_PASS_JSON.replace("\"sat_qubo_violations\": 0", "\"sat_qubo_violations\": 1"),
            SAMPLE_PASS_JSON.replace("\"llm_used\": false", "\"llm_used\": true"),
            SAMPLE_PASS_JSON.replace("\"cross_scope_hits\": 0", "\"cross_scope_hits\": 2"),
            SAMPLE_PASS_JSON.replace(
                "\"useful_coverage_t1_recall\": 1.0000",
                "\"useful_coverage_t1_recall\": 0.5000",
            ),
        ] {
            let r = parse_q3_report(&bad, PathBuf::from(Q3_REPORT_REL_PATH))
                .expect("json sintaticamente valido");
            assert!(
                !r.verdict_pass(),
                "veredito deve falhar quando piso/invariante viola"
            );
        }
    }

    #[test]
    fn parse_q3_report_invalid_json_returns_err() {
        let err = parse_q3_report("{invalid", PathBuf::from("x.json"));
        assert!(err.is_err());
    }

    #[test]
    fn q3_roteiro_detail_contains_key_fields() {
        let r = parse_q3_report(SAMPLE_PASS_JSON, PathBuf::from(Q3_REPORT_REL_PATH))
            .expect("parse valido");
        let txt = q3_roteiro_detail(&r, 1);
        assert!(txt.contains("Veredito Q3: PASS"));
        assert!(txt.contains("false_act=0"));
        assert!(txt.contains("sat_qubo_violations=0"));
        assert!(txt.contains("cross_scope_hits=0"));
        assert!(txt.contains("pendentes na fila=1"));
    }
}
