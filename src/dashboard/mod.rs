//! Dashboard de métricas AETHER (borda de produto / lab visual).
//!
//! Carrega `target/aether_scorecard.json` e expõe catálogo de tooltips
//! (inferência, coerência, RAG, vazão…). A UI gráfica fica no binário
//! `aether-dashboard` (Windows + feature `dashboard`).

#![allow(clippy::needless_range_loop)]

mod ai_view;
mod cargo_cmd;
mod catalog;
mod console;
mod dec_view;
mod demo_trace;
mod edge_view;
mod f4_view;
mod fmt;
mod gaps;
mod hitl_view;
mod host_probe;
mod jobs;
mod lab_fork_view;
mod model;
mod q3_view;
mod transplant_view;

pub use ai_view::{
    agent_ask_detail, agent_scorecard_line, agent_scorecard_path, api_case_detail,
    collect_wave_gaps, load_agent_drive, load_agent_scorecard, load_api_eval, AgentAskRow,
    AgentDriveReport, AgentScorecardView, ApiEvalCase, ApiEvalReport,
};
pub use catalog::{
    dimension_ficha, dimension_tooltip, global_tooltip, glossary_entries, throughput_tooltip,
    DimFicha,
};
pub use console::{draw_console, ConsolePane};
pub use dec_view::{
    dec_detail, dec_lamps_line, dec_program_line, load_dec_view, request_revert, request_upgrade,
    upgrade_job_pending, DecView,
};
pub use demo_trace::{DemoSample, DemoTrace};
pub use edge_view::{edge_detail, edge_program_line, edge_view_path, load_edge_view, EdgeView};
pub use f4_view::{f4_detail, f4_program_line, load_f4_view, F4View};
pub use fmt::fmt_compact;
pub use gaps::{Gap, GapSeverity};
pub use hitl_view::{
    hitl_detail, hitl_program_line, load_hitl_view, HitlBand, HitlDecisionSummary, HitlQueueItem,
    HitlView,
};
pub use host_probe::{host_report_path, load_host_report, probe_and_save, HostReport};
pub use jobs::{JobKind, JobPhase, JobRunner, JobSnapshot};
pub use lab_fork_view::{
    lab_fork_detail, lab_fork_program_line, load_lab_fork_view, try_load_lab_json, LabArtifactRow,
    LabForkView,
};
pub use model::{
    load_scorecard, DimCard, ScorecardView, ThroughputRegime, ThroughputView,
    SCORECARD_EXPECTED_DIMS,
};
pub use q3_view::{
    ensure_q3_hitl_quarantine_item, load_q3_roteiro_report, parse_q3_report, q3_roteiro_detail,
    q3_roteiro_report_path, Q3RoteiroCounts, Q3RoteiroReport, Q3_HITL_SUBJECT, Q3_REPORT_REL_PATH,
};
pub use transplant_view::{
    dest_detail, gates_detail, load_transplant_view, origin_detail, DonationOrigin,
    TransplantGates, TransplantView, UsoCase,
};
