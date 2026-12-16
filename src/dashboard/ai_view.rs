//! Visões da aba Testes IA: API eval + agent drive + gaps de lab.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::dashboard::gaps::{Gap, GapSeverity};

/// Uma condição de usabilidade da API (exact / paráfrase / escopo…).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ApiEvalCase {
    pub id: String,
    pub title: String,
    pub hits: u64,
    pub total: u64,
    /// `hit` = deve acertar; `abstain` = deve abster.
    pub expect: String,
    pub pass: bool,
    #[serde(default)]
    pub note: String,
}

/// Relatório agregado de `target/aether_api_eval.json`.
#[derive(Clone, Debug, Default)]
pub struct ApiEvalReport {
    pub cases: Vec<ApiEvalCase>,
    pub present: bool,
    pub path: PathBuf,
    pub cue_p50_us: u64,
    pub cue_p99_us: u64,
}

/// Um ask do test drive do agente.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct AgentAskRow {
    pub subject: String,
    pub relation: String,
    pub action: String,
    pub exit: i32,
    #[serde(default)]
    pub detail: String,
}

/// Artefato `target/aether_agent_drive.json`.
#[derive(Clone, Debug, Default)]
pub struct AgentDriveReport {
    pub asks: Vec<AgentAskRow>,
    pub present: bool,
    pub path: PathBuf,
    pub sgdb: String,
}

#[derive(Deserialize)]
struct RawApiEval {
    #[serde(default)]
    cases: Vec<ApiEvalCase>,
    #[serde(default)]
    cue_p50_us: u64,
    #[serde(default)]
    cue_p99_us: u64,
}

#[derive(Deserialize)]
struct RawAgentDrive {
    #[serde(default)]
    asks: Vec<AgentAskRow>,
    #[serde(default)]
    sgdb: String,
}

fn workspace_root() -> PathBuf {
    if let Ok(m) = std::env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(m);
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Caminhos dos artefatos da aba Testes IA.
pub fn ai_artifact_paths() -> (PathBuf, PathBuf) {
    let root = workspace_root();
    (
        root.join("target/aether_api_eval.json"),
        root.join("target/aether_agent_drive.json"),
    )
}

/// Carrega API eval (faltas → present=false).
pub fn load_api_eval() -> ApiEvalReport {
    let (path, _) = ai_artifact_paths();
    match read_api(&path) {
        Ok(mut r) => {
            r.present = true;
            r.path = path;
            r
        }
        Err(_) => ApiEvalReport {
            path,
            ..Default::default()
        },
    }
}

/// Carrega agent drive.
pub fn load_agent_drive() -> AgentDriveReport {
    let (_, path) = ai_artifact_paths();
    match read_agent(&path) {
        Ok(mut r) => {
            r.present = true;
            r.path = path;
            r
        }
        Err(_) => AgentDriveReport {
            path,
            ..Default::default()
        },
    }
}

fn read_api(path: &Path) -> Result<ApiEvalReport, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let raw: RawApiEval = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(ApiEvalReport {
        cases: raw.cases,
        present: true,
        path: path.to_path_buf(),
        cue_p50_us: raw.cue_p50_us,
        cue_p99_us: raw.cue_p99_us,
    })
}

fn read_agent(path: &Path) -> Result<AgentDriveReport, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let raw: RawAgentDrive = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(AgentDriveReport {
        asks: raw.asks,
        present: true,
        path: path.to_path_buf(),
        sgdb: raw.sgdb,
    })
}

/// Gaps heurísticos da onda 0.0.169 (lab + IA).
pub fn collect_wave_gaps() -> Vec<Gap> {
    let root = workspace_root();
    let mut out = Vec::new();
    if !root.join("data/rounds/20261117_b1/manifest.json").exists() {
        out.push(Gap::new(
            "ROUND_B1_MISSING",
            GapSeverity::Warn,
            "Rodada B1 ausente",
            "data/rounds/20261117_b1/manifest.json não encontrado.",
            "Rode o harvest B1 ou restaure a rodada arquivada.",
        ));
    }
    let sgdb_set = std::env::var("AETHER_SGDB_STDIO")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
        || std::env::var("AETHER_SGDB_URL")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
    if !sgdb_set {
        out.push(Gap::new(
            "SGDB_STDIO_UNSET",
            GapSeverity::Info,
            "SGDB não apontado no ambiente",
            "AETHER_SGDB_STDIO / AETHER_SGDB_URL vazios nesta sessão.",
            "Defina stdio:…/mcp_server.exe para o test drive falar com memória real.",
        ));
    }
    let escriba = PathBuf::from(r"C:\Users\msrov\.cache\aether\donors\qwen2_5-7b-instruct-gguf");
    if escriba.exists() {
        out.push(Gap::new(
            "ESCRIBA_READY_OFFLINE",
            GapSeverity::Info,
            "Escriba 7B pronto (offline)",
            "GGUF q4_k_m fora do crate; batch CPU; autoridade 60–120.",
            "Não entra no hub nem no T0. Use harvest/ETL offline.",
        ));
    }
    if !cfg!(feature = "api") {
        out.push(Gap::new(
            "API_FEATURE_OFF",
            GapSeverity::Info,
            "Feature api off neste binário",
            "O hub foi compilado sem --features api; o job ApiEval precisa dela.",
            "Recompile o dashboard com features dashboard,api ou rode o job via cargo test.",
        ));
    }
    out
}

/// Texto de detalhe de um caso API.
pub fn api_case_detail(c: &ApiEvalCase) -> String {
    format!(
        "{} — {}\nexpect={}  hits={}/{}  pass={}\n{}",
        c.id, c.title, c.expect, c.hits, c.total, c.pass, c.note
    )
}

/// Texto de detalhe de um ask do agente.
pub fn agent_ask_detail(a: &AgentAskRow) -> String {
    format!(
        "{} | {}\naction={}  exit={}\n{}",
        a.subject, a.relation, a.action, a.exit, a.detail
    )
}

/// Placar T-EVAL (A2) — `target/aether_agent_scorecard.json`.
#[derive(Clone, Debug, Default)]
pub struct AgentScorecardView {
    /// Artefato existe?
    pub present: bool,
    /// Caminho lido.
    pub path: PathBuf,
    /// `run_id` determinístico do dataset.
    pub run_id: String,
    /// SHA-256 do dataset.
    pub dataset_sha256: String,
    /// Casos.
    pub cases: u64,
    /// Acurácia de ação no T0.
    pub action_accuracy: f64,
    /// false-act no T0.
    pub false_act: u64,
    /// Cobertura útil da métrica de aquisição.
    pub useful_coverage: f64,
    /// `Pass@K` estimado.
    pub pass_at_k: f64,
    /// `Pass@1`.
    pub pass_at_1: f64,
    /// Tarefas resolvidas.
    pub tasks_resolved: u64,
    /// Sondas executadas.
    pub probes: u64,
    /// Gate verde?
    pub ok: bool,
    /// Tiers declarados N/A nesta execução.
    pub tiers_na: Vec<String>,
}

#[derive(Deserialize)]
struct RawAgentScorecard {
    #[serde(default)]
    run_id: String,
    #[serde(default)]
    dataset_sha256: String,
    #[serde(default)]
    cases: u64,
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    tiers: Vec<RawAgentTier>,
}

#[derive(Deserialize)]
struct RawAgentTier {
    #[serde(default)]
    tier: String,
    #[serde(default)]
    ready: bool,
    #[serde(default)]
    metrics: Option<RawAgentT0>,
}

#[derive(Deserialize)]
struct RawAgentT0 {
    #[serde(default)]
    action_accuracy: f64,
    #[serde(default)]
    false_act: u64,
    #[serde(default)]
    acquisition: Option<RawAcquisition>,
}

#[derive(Deserialize, Default)]
struct RawAcquisition {
    #[serde(default)]
    useful_coverage: f64,
    #[serde(default)]
    pass_at_k: f64,
    #[serde(default)]
    pass_at_1: f64,
    #[serde(default)]
    tasks_resolved: u64,
    #[serde(default)]
    probes: u64,
}

/// Caminho do placar T-EVAL.
pub fn agent_scorecard_path() -> PathBuf {
    workspace_root().join("target/aether_agent_scorecard.json")
}

/// Carrega o placar T-EVAL (falta → present=false, sem erro de UI).
pub fn load_agent_scorecard() -> AgentScorecardView {
    let path = agent_scorecard_path();
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => {
            return AgentScorecardView {
                path,
                ..Default::default()
            }
        }
    };
    let raw: RawAgentScorecard = match serde_json::from_str(&text) {
        Ok(r) => r,
        Err(_) => {
            return AgentScorecardView {
                path,
                ..Default::default()
            }
        }
    };
    let mut tiers_na = Vec::new();
    let mut t0_action_accuracy = 0.0;
    let mut false_act = 0;
    let mut useful_coverage = 0.0;
    let mut pass_at_k = 0.0;
    let mut pass_at_1 = 0.0;
    let mut tasks_resolved = 0;
    let mut probes = 0;
    for tier in &raw.tiers {
        if !tier.ready {
            tiers_na.push(tier.tier.clone());
        }
        if let Some(m) = &tier.metrics {
            t0_action_accuracy = m.action_accuracy;
            false_act = m.false_act;
            if let Some(a) = &m.acquisition {
                useful_coverage = a.useful_coverage;
                pass_at_k = a.pass_at_k;
                pass_at_1 = a.pass_at_1;
                tasks_resolved = a.tasks_resolved;
                probes = a.probes;
            }
        }
    }
    AgentScorecardView {
        present: true,
        path,
        run_id: raw.run_id,
        dataset_sha256: raw.dataset_sha256,
        cases: raw.cases,
        action_accuracy: t0_action_accuracy,
        false_act,
        useful_coverage,
        pass_at_k,
        pass_at_1,
        tasks_resolved,
        probes,
        ok: raw.ok,
        tiers_na,
    }
}

/// Linha de resumo do placar T-EVAL (para a aba Testes IA).
pub fn agent_scorecard_line(v: &AgentScorecardView) -> String {
    if !v.present {
        return format!(
            "Sem T-EVAL — rode `aether-agent eval --suite bench/agent/suite.jsonl` ({})",
            v.path.display()
        );
    }
    format!(
        "T-EVAL ok={} n={} action_accuracy={:.3} false_act={} acq progress={:.3} pass@1={:.3} pass@k={:.3} resolved={}/{} run_id={} sha256={}…",
        v.ok,
        v.cases,
        v.action_accuracy,
        v.false_act,
        v.useful_coverage * v.pass_at_1,
        v.pass_at_1,
        v.pass_at_k,
        v.tasks_resolved,
        v.probes,
        v.run_id,
        &v.dataset_sha256[..v.dataset_sha256.len().min(12)]
    )
}
