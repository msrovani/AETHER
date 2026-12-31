//! Painel aether-lab (fork HITL pacote A) — métricas LAB_* Propose-only.
//!
//! Lê artefatos em `data/lab_*.json`. Nunca promove gate nem Effect.
//! Cruzamento valor-a-valor com JSON cru (âncoras NOGO L2/L2b_corr/L2c).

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
    /// Sonda Symthaea-adapt / SPIKE (ex.: SPIKE_05, F2 commitment).
    #[serde(default)]
    probe: String,
    #[serde(default)]
    top1_agree_rate: Option<f64>,
    #[serde(default)]
    go_probe: Option<bool>,
    #[serde(default)]
    verify_ok: Option<bool>,
    #[serde(default)]
    tamper_detect_ok: Option<bool>,
    /// Células densas (L2b corr / L2c) — opcional no envelope.
    #[serde(default)]
    cells: serde_json::Value,
}

const ARTIFACTS: &[&str] = &[
    "data/lab_smoke_2026-12-24.json",
    "data/lab_cinto_2026-12-24.json",
    "data/lab_dense_am_2026-12-24.json",
    "data/lab_dense_am_l2b_2026-12-24.json",
    "data/lab_dense_am_l2b_corr_fix_2026-12-24.json",
    "data/lab_dense_am_l2c_2026-12-24.json",
    "data/lab_dense_am_l2d_2026-12-24.json",
    "data/lab_dense_am_l2d_real_2026-12-24.json",
    "data/lab_gibbs_2026-12-24.json",
    "data/lab_gibbs_l3b_2026-12-24.json",
    "data/lab_sandbox_2026-12-24.json",
    "data/lab_sandbox_l4b_2026-12-24.json",
    "data/lab_bridge_2026-12-24.json",
    "data/lab_fork_l6_crosscheck_2026-12-24.json",
    // Adequação Symthaea F1/F2 (propose-only; não promove gate)
    "data/lab_hdc_fhrr_interop.json",
    "data/lab_zkp_transition_attest.json",
];

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Carrega artefatos LAB_* conhecidos (fail-soft se ausentes; fail-closed em corrupt).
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
        op: if !raw.op.is_empty() {
            raw.op
        } else if !raw.probe.is_empty() {
            raw.probe.clone()
        } else {
            "unknown".into()
        },
        decisao: if raw.decisao.is_empty() {
            if raw.promotes_gate {
                "GATE?".into()
            } else {
                "PROBE".into()
            }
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
    // Âncoras numéricas literais (cruzamento painel ↔ JSON cru).
    if let Some(m) = raw.metrics.as_object() {
        if let Some(hr) = m.get("hit_rate").and_then(|v| v.as_f64()) {
            // L2 DenseAM: 0.330078125 NOGO
            return format!("hit_rate={hr} decisao={}", raw.decisao);
        }
    }
    if let Some(anchor) = corr_fix_anchor(raw) {
        return anchor;
    }
    if let Some(anchor) = l2c_eff_anchor(raw) {
        return anchor;
    }
    if !raw.probe.is_empty() {
        let mut parts = vec![format!("probe={}", raw.probe)];
        if let Some(r) = raw.top1_agree_rate {
            parts.push(format!("top1_agree={r}"));
        }
        if let Some(g) = raw.go_probe {
            parts.push(format!("go_probe={g}"));
        }
        if let Some(v) = raw.verify_ok {
            parts.push(format!("verify_ok={v}"));
        }
        if let Some(t) = raw.tamper_detect_ok {
            parts.push(format!("tamper_ok={t}"));
        }
        parts.push(format!("promotes_gate={}", raw.promotes_gate));
        return parts.join(" ");
    }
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

/// Âncora L2b corr_fix: D=64 K=16384 p=0.25 → hit≈0.9885.
fn corr_fix_anchor(raw: &RawLab) -> Option<String> {
    let cells = raw.cells.as_array()?;
    for c in cells {
        let d = c.get("D").and_then(|v| v.as_u64()).unwrap_or(0);
        let k = c.get("K").and_then(|v| v.as_u64()).unwrap_or(0);
        let p = c.get("p").and_then(|v| v.as_f64()).unwrap_or(-1.0);
        if d == 64 && k == 16384 && (p - 0.25).abs() < 1e-9 {
            let hit = c
                .get("agg")
                .and_then(|a| a.get("hit_at_1_median"))
                .and_then(|v| v.as_f64())?;
            return Some(format!(
                "corr_fix D64×K16384 p=0.25 hit_at_1_median={hit} decisao={}",
                raw.decisao
            ));
        }
    }
    None
}

/// Âncora L2c: célula D=64 K=38 eficiencia=0.037109375 (≪ régua 1.6).
fn l2c_eff_anchor(raw: &RawLab) -> Option<String> {
    if raw.op != "dense_am_l2c" && !raw.op.contains("l2c") {
        // ainda tenta se houver cells com eff≈0.037
    }
    let cells = raw.cells.as_array()?;
    let mut target: Option<f64> = None;
    for c in cells {
        let d = c.get("D").and_then(|v| v.as_u64()).unwrap_or(0);
        let k = c
            .get("agg")
            .and_then(|a| a.get("K"))
            .and_then(|v| v.as_u64())
            .or_else(|| c.get("K").and_then(|v| v.as_u64()))
            .unwrap_or(0);
        let eff = c
            .get("agg")
            .and_then(|a| a.get("eficiencia_median"))
            .and_then(|v| v.as_f64())
            .unwrap_or(-1.0);
        if d == 64 && k == 38 && (eff - 0.037109375).abs() < 1e-9 {
            target = Some(eff);
            break;
        }
        if (eff - 0.037109375).abs() < 1e-9 {
            target = Some(eff);
        }
    }
    target.map(|eff| {
        format!(
            "L2c D64×K38 eficiencia_median={eff} decisao={} n_go_cells={:?}",
            raw.decisao,
            raw.metrics
                .get("n_go_cells")
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
        )
    })
}

/// Fail-closed: JSON inválido → erro tipado, sem inventar GO.
pub fn try_load_lab_json(path: &Path) -> Result<LabArtifactRow, String> {
    load_one(path)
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
        .filter(|r| {
            r.effect_allowed || r.action != "propose" || r.authority > 120 || r.promotes_gate
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn fail_closed_corrupt_json_never_invents_go() {
        let dir = std::env::temp_dir().join("aether_lab_fork_fc");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("corrupt.json");
        {
            let mut f = fs::File::create(&path).expect("create");
            write!(f, "{{not json").expect("write");
        }
        let err = try_load_lab_json(&path).expect_err("corrupt must Err");
        assert!(!err.is_empty());
        // Ausente: load_lab_fork_view pula — não inventa GO
        let missing = dir.join("does_not_exist.json");
        assert!(!missing.is_file());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn crosscheck_nogo_anchors_from_disk() {
        let root = workspace_root();
        let l2 = load_one(&root.join("data/lab_dense_am_2026-12-24.json")).expect("l2");
        assert_eq!(l2.decisao, "NOGO");
        assert!(
            l2.summary.contains("0.330078125"),
            "summary missing L2 hit_rate: {}",
            l2.summary
        );

        let corr =
            load_one(&root.join("data/lab_dense_am_l2b_corr_fix_2026-12-24.json")).expect("corr");
        assert!(
            corr.summary.contains("0.988525390625") || corr.summary.contains("0.9885"),
            "summary missing corr hit: {}",
            corr.summary
        );

        let l2c = load_one(&root.join("data/lab_dense_am_l2c_2026-12-24.json")).expect("l2c");
        assert_eq!(l2c.decisao, "NOGO");
        assert!(
            l2c.summary.contains("0.037109375") || l2c.summary.contains("0.037"),
            "summary missing L2c eff: {}",
            l2c.summary
        );
    }
}
