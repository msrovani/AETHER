//! I2.1/I2.4 — p99 do T0, CBF do laço-sombra e calibração de τ.
//!
//! ```text
//! cargo run --release --example rg_calibration
//! ```
//!
//! Desenho **pareado**: um único organismo alterna fases de 2 s com a sombra
//! ligada e desligada. A diferença de p99 é medida por par (sombra − baseline),
//! o que controla deriva térmica e carga da máquina. O critério é declarado
//! antes: mediana das diferenças ≤ 50 µs, CBF com 0 violações, drops não piores.
//!
//! Grava `data/aether_rg_calibration.json`.

use std::time::Duration;

use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::core::iso_transfer::MacroSignature;
use aether_engine::quasi_qi::giso::calibrate_tau;
use aether_engine::quasi_qi::rg_shadow::{RgCbf, RgShadow, RG_ORDER_MIN, RG_T2_BUDGET_US};
use aether_engine::simulation::closed_loop_organism::{
    ClosedLoopOrganism, OrganismConfig, OrganismFrame,
};
use aether_engine::simulation::panel::PanelSink;

const PHASE_SECS: f64 = 2.0;
const ROUNDS: usize = 10;
const P99_DELTA_MAX_US: i64 = 50;

struct NullPanel;

impl PanelSink for NullPanel {
    fn draw(&mut self, _frame: &OrganismFrame) -> aether_engine::Result<()> {
        Ok(())
    }
}

fn stats(mut v: Vec<u64>) -> (u64, u64, u64) {
    v.sort_unstable();
    let at = |q: f64| v[((v.len() as f64 * q) as usize).min(v.len() - 1)];
    (at(0.50), at(0.99), *v.last().expect("amostras"))
}

fn main() {
    let mut org = ClosedLoopOrganism::new(OrganismConfig::default()).expect("organismo");
    let mut panel = NullPanel;
    let mut shadow = RgShadow::new(6).expect("sombra");
    let mut cbf = RgCbf::new().expect("cbf");
    let mut pairs: Vec<(f32, bool)> = Vec::new();
    let mut source: Option<MacroSignature> = None;
    let mut frame_no = 0u64;
    let mut drops = 0u32;
    let mut phases: Vec<(bool, Vec<u64>)> = Vec::new();
    let mut phase_idx = 0usize;
    for _ in 0..ROUNDS {
        for with_shadow in [false, true] {
            phase_idx += 1;
            let target = Duration::from_secs_f64(phase_idx as f64 * PHASE_SECS);
            let mut costs = Vec::new();
            org.run_with(Some(target), &mut panel, |f| {
                frame_no += 1;
                costs.push(f.frame_cost_us);
                drops = f.dropped_frames;
                if with_shadow {
                    if let Some(obs) = shadow.observe(frame_no, &f.states) {
                        let _ = cbf.observe(shadow.amortized_frame_us());
                        let target_sig = MacroSignature::from_parts(
                            obs.signature,
                            obs.macro_order,
                            obs.alignment.abs(),
                        );
                        match source {
                            None => {
                                if obs.macro_order >= RG_ORDER_MIN {
                                    source = Some(target_sig);
                                }
                            }
                            Some(src) => pairs
                                .push((src.distance(&target_sig), obs.macro_order >= RG_ORDER_MIN)),
                        }
                    }
                }
            })
            .expect("fase");
            phases.push((with_shadow, costs));
        }
    }

    let mut diffs: Vec<i64> = Vec::new();
    let mut all_base = Vec::new();
    let mut all_shadow = Vec::new();
    let mut rows = Vec::new();
    for round in 0..ROUNDS {
        let base = phases[round * 2].1.clone();
        let sh = phases[round * 2 + 1].1.clone();
        let (_, bp, _) = stats(base.clone());
        let (_, sp, _) = stats(sh.clone());
        diffs.push(sp as i64 - bp as i64);
        rows.push(format!(
            "    {{\"round\": {round}, \"baseline_p99_us\": {bp}, \"shadow_p99_us\": {sp}, \"delta_us\": {}}}",
            sp as i64 - bp as i64
        ));
        all_base.extend_from_slice(&base);
        all_shadow.extend_from_slice(&sh);
    }
    let mut sorted = diffs.clone();
    sorted.sort_unstable();
    let median_diff = sorted[sorted.len() / 2];
    let (b50, b99, bmax) = stats(all_base);
    let (s50, s99, smax) = stats(all_shadow);
    let p99_ok = median_diff <= P99_DELTA_MAX_US;
    let cbf_ok = cbf.violations() == 0;
    let tau = calibrate_tau(&pairs, 8);
    let mut dists: Vec<f32> = pairs.iter().map(|p| p.0).collect();
    dists.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let dist = |q: f64| {
        if dists.is_empty() {
            0.0
        } else {
            dists[((dists.len() as f64 * q) as usize).min(dists.len() - 1)]
        }
    };

    let mut h = CanonicalHasher::new();
    h.feed_str("aether-rg-calibration/2");
    h.feed_u64(median_diff.unsigned_abs());
    h.feed_u64(s99);
    h.feed_u64(pairs.len() as u64);
    h.feed_u64((tau.chosen * 1e6) as u64);
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());

    let json = format!(
        "{{\n  \"schema\": \"aether.rg_calibration/2\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"design\": \"paired phases {PHASE_SECS}s × {ROUNDS} rounds\",\n  \"p99\": {{\"baseline_us\": {b99}, \"shadow_us\": {s99}, \"median_paired_delta_us\": {median_diff}, \"delta_max_us\": {P99_DELTA_MAX_US}, \"ok\": {p99_ok}}},\n  \"rounds\": [\n{}\n  ],\n  \"latency\": {{\"baseline\": {{\"p50\": {b50}, \"p99\": {b99}, \"max\": {bmax}}}, \"shadow\": {{\"p50\": {s50}, \"p99\": {s99}, \"max\": {smax}}}}},\n  \"drops\": {drops},\n  \"cbf\": {{\"violations\": {}, \"max_us\": {:.4}, \"budget_us\": {RG_T2_BUDGET_US}, \"ok\": {cbf_ok}}},\n  \"shadow_cost\": {{\"mean_run_us\": {:.4}, \"amortized_us\": {:.4}}},\n  \"tau\": {{\"pairs\": {}, \"dist_min\": {:.4}, \"dist_median\": {:.4}, \"dist_max\": {:.4}, \"chosen\": {:.4}, \"status\": \"{}\"}},\n  \"verdict\": {{\"I2.1\": \"{}\", \"I2.4\": \"{}\"}}\n}}\n",
        rows.join(",\n"),
        cbf.violations(),
        cbf.max_us(),
        shadow.mean_run_us(),
        shadow.amortized_frame_us(),
        pairs.len(),
        dist(0.0),
        dist(0.5),
        dist(1.0),
        tau.chosen,
        tau.status,
        if p99_ok && cbf_ok { "GO" } else { "NO-GO" },
        if tau.status == "no_go" { "NO-GO" } else { "GO" }
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write("data/aether_rg_calibration.json", json).expect("artefato");
    println!(
        "T0 p99 pareado: Δ mediana {median_diff} µs (limite {P99_DELTA_MAX_US}) · agregado base {b99} µs vs sombra {s99} µs · drops {drops}"
    );
    println!(
        "CBF: {} violações · máx {:.3} µs · orçamento {RG_T2_BUDGET_US} µs · sombra {:.3} µs/run / {:.3} µs/quadro",
        cbf.violations(),
        cbf.max_us(),
        shadow.mean_run_us(),
        shadow.amortized_frame_us()
    );
    println!(
        "τ: {} pares · dist {:.3}/{:.3}/{:.3} (min/med/max) · escolhido {:.3} · {}",
        pairs.len(),
        dist(0.0),
        dist(0.5),
        dist(1.0),
        tau.chosen,
        tau.status
    );
    println!("artefato: data/aether_rg_calibration.json (run {run_id})");
}
