//! Painel aether-lab (fork HITL pacote A) — métricas LAB_* Propose-only.
//!
//! Lê artefatos em `data/lab_*.json`. Nunca promove gate nem Effect.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// Snapshot agregado do fork lab para o hub.
#[derive(Clone, Debug, Default)]
pub struct LabForkView {
    pub present: bool,
    pub error: Option<String>,
    pub rows: Vec<LabArtifactRow>,
}

/// Uma linha de artefato LAB_*.
#[derive(Clone, Debug, Default)]
pub struct LabArtifactRow {
    pub path: PathBuf,
    pub op: String,
    pub decisao: String,
    pub action: String,
    pub authority: u8,
    pub effect_allowed: bool,
    pub promotes_gate: bool,
    pub ok: bool,
    pub summary: String,
}

#[derive(Default, Deserialize)]
struct RawLab {
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    action: String,
    #[serde(default)]
    authority: u8,
    #[serde(default)]
    effect_allowed: bool,
    #[serde(default)]
    promotes_gate: bool,
    #[serde(default)]
    op: String,
    #[serde(default)]
    decisao: String,
    #[serde(default)]
    metrics: serde_json::Value,
    #[serde(default)]
    note: String,
}

const ARTIFACTS: &[&str] = &[
    "data/lab_smoke_2026-12-24.json",
    "data/lab_cinto_2026-12-24.json",
    "data/lab_dense_am_2026-12-24.json",
    "data/lab_gibbs_2026-12-24.json",
    "data/lab_sandbox_2026-12-24.json",
    "data/lab_bridge_2026-12-24.json",
];

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Carrega artefatos LAB_* conhecidos (fail-soft se ausentes).
pub fn load_lab_fork_view() -> LabForkView {
    let root = workspace_root();
    let mut rows = Vec::new();
    let mut errors = Vec::new();
    for rel in ARTIFACTS {
        let path = root.join(rel);
        if !path.is_file() {
            continue;
        }
        match load_one(&path) {
            Ok(row) => rows.push(row),
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    LabForkView {
        present: !rows.is_empty(),
        error: if errors.is_empty() {
            None
        } else {
            Some(errors.join("; "))
        },
        rows,
    }
}

fn load_one(path: &Path) -> Result<LabArtifactRow, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let raw: RawLab = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let summary = summarize(&raw);
    Ok(LabArtifactRow {
        path: path.to_path_buf(),
        op: if raw.op.is_empty() {
            "unknown".into()
        } else {
            raw.op
        },
        decisao: if raw.decisao.is_empty() {
            "UNKNOWN".into()
        } else {
            raw.decisao
        },
        action: if raw.action.is_empty() {
            "propose".into()
        } else {
            raw.action
        },
        authority: raw.authority,
        effect_allowed: raw.effect_allowed,
        promotes_gate: raw.promotes_gate,
        ok: raw.ok,
        summary,
    })
}

fn summarize(raw: &RawLab) -> String {
    if !raw.note.is_empty() {
        return raw.note.clone();
    }
    match raw.metrics.as_object() {
        Some(m) => {
            let keys: Vec<&str> = m.keys().take(4).map(|s| s.as_str()).collect();
            format!("metrics: {}", keys.join(","))
        }
        None => "sem metrics".into(),
    }
}

/// Linha curta do programa (topo do cartão).
pub fn lab_fork_program_line(v: &LabForkView) -> String {
    if !v.present {
        return "aether-lab: sem artefatos LAB_* ainda".into();
    }
    let n = v.rows.len();
    let unsafe_n = v
        .rows
        .iter()
        .filter(|r| r.effect_allowed || r.action != "propose" || r.authority > 120 || r.promotes_gate)
        .count();
    if unsafe_n > 0 {
        format!("aether-lab: {n} artefato(s) · ALERTA cinto ({unsafe_n} fora de Propose-only)")
    } else {
        format!("aether-lab: {n} artefato(s) · Propose-only · zero Effect · não promove gate")
    }
}

/// Ficha de detalhe (hover / painel).
pub fn lab_fork_detail(v: &LabForkView) -> String {
    let mut lines = vec![
        "Fork HITL pacote A — aether-lab (pytorch-sidecar).".into(),
        "T0/CapGate intocados. Botão só roda smoke Propose.".into(),
        String::new(),
    ];
    if let Some(err) = &v.error {
        lines.push(format!("avisos: {err}"));
    }
    for r in &v.rows {
        lines.push(format!(
            "· {} | {} | action={} auth={} effect_allowed={} promotes_gate={} | {}",
            r.op,
            r.decisao,
            r.action,
            r.authority,
            r.effect_allowed,
            r.promotes_gate,
            r.path.file_name().and_then(|s| s.to_str()).unwrap_or("?")
        ));
        lines.push(format!("  {}", r.summary));
    }
    if v.rows.is_empty() {
        lines.push("Nenhum data/lab_*.json encontrado.".into());
    }
    lines.join("\n")
}
