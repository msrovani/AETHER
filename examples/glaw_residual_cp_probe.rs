//! G-LAW residual conformal — split CP sem bootstrap de linhas.
//!
//! Pré-reg: docs/W31_GLAW_RESIDUAL_CP_PREREG_2026-12-24.md
//! Artefato: data/glaw_residual_cp_2026-12-24.json
//! Contraste: Cascata C bootstrap E-SINDy (NOGO) vs OOB-06 contínuo.

use aether_engine::agent::law_distill::{fit_law, fit_law_point_residuals};

const SEEDS: [u64; 5] = [
    0x4E36_0D01,
    0x4E36_0D02,
    0x4E36_0D03,
    0x4E36_0D04,
    0x4E36_0D05,
];

const ALPHA: f64 = 0.10;

fn series(seed: u64, n: usize, a: f32, b: f32, dt: f32) -> Vec<[f32; 2]> {
    let mut x = [0.1f32, -0.2f32];
    let mut out = Vec::with_capacity(n);
    let mut st = seed;
    for _ in 0..n {
        out.push(x);
        let noise = ((st % 100) as f32) * 1e-5;
        st = st.wrapping_mul(6364136223846793005).wrapping_add(1);
        let nx0 = x[0] + dt * (a * x[0] + noise);
        let nx1 = x[1] + dt * (b * x[1] - noise);
        x = [nx0, nx1];
    }
    out
}

fn bootstrap_train(train: &[[f32; 2]], boot_seed: u64) -> Vec<[f32; 2]> {
    let n = train.len();
    let mut st = boot_seed;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        st = st.wrapping_mul(6364136223846793005).wrapping_add(1);
        out.push(train[(st as usize) % n]);
    }
    out
}

/// Quantil conformal split: índice `ceil((n+1)(1-α))/n` (1-indexed → 0-index).
fn conformal_quantile(mut scores: Vec<f64>, alpha: f64) -> f64 {
    if scores.is_empty() {
        return f64::INFINITY;
    }
    scores.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = scores.len();
    let rank = ((n + 1) as f64 * (1.0 - alpha)).ceil() as usize;
    let idx = rank.saturating_sub(1).min(n - 1);
    scores[idx]
}

fn median_f64(xs: &mut [f64]) -> f64 {
    if xs.is_empty() {
        return 1.0;
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = xs.len() / 2;
    if xs.len() % 2 == 0 {
        (xs[mid - 1] + xs[mid]) * 0.5
    } else {
        xs[mid]
    }
}

fn main() {
    let dt = 0.05f32;
    let a = -0.3f32;
    let b = -0.5f32;
    let mut ok = 0usize;
    let mut rows = Vec::new();

    for &seed in &SEEDS {
        let full = series(seed, 100, a, b, dt);
        let train = &full[0..50];
        let cal = &full[50..75];
        let test = &full[75..100];

        let Some((_law_cal, cal_res)) = fit_law_point_residuals(train, cal, dt) else {
            rows.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"ok\":false,\"reason\":\"fit_cal_none\"}}"
            ));
            continue;
        };
        let Some((law_test, test_res)) = fit_law_point_residuals(train, test, dt) else {
            rows.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"ok\":false,\"reason\":\"fit_test_none\"}}"
            ));
            continue;
        };

        let q = conformal_quantile(cal_res.clone(), ALPHA);
        let covered = test_res.iter().filter(|r| **r <= q).count();
        let coverage = covered as f64 / test_res.len().max(1) as f64;
        let test_mean = law_test.candidate.held_out_err;
        let form_ok = !law_test.terms.is_empty() && test_mean < 0.04;
        let cov_ok = coverage >= (1.0 - ALPHA);
        let seed_ok = form_ok && cov_ok;
        if seed_ok {
            ok += 1;
        }

        // Diagnóstico: bootstrap de linhas (Cascata C) — não entra no GO.
        let mut boot_errs = Vec::new();
        for k in 0u64..5 {
            let bt = bootstrap_train(train, seed.wrapping_add(k * 17 + 1));
            let e = fit_law(&bt, test, dt)
                .map(|l| l.candidate.held_out_err)
                .unwrap_or(1.0);
            boot_errs.push(e);
        }
        let boot_med = median_f64(&mut boot_errs);

        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"test_mean_err\":{test_mean:.6},\"form_ok\":{form_ok},\"q_cal\":{q:.6},\"coverage\":{coverage:.4},\"cov_ok\":{cov_ok},\"n_cal\":{},\"n_test\":{},\"boot_median_err\":{boot_med:.6},\"boot_diag_ok\":{},\"ok\":{seed_ok}}}",
            cal_res.len(),
            test_res.len(),
            boot_med < 0.04
        ));
    }

    let verdict = if ok >= 3 { "SONDA_GO" } else { "SONDA_NOGO" };
    let body = format!(
        "{{\n  \"schema\":\"aether.glaw_residual_cp/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{verdict}\",\n  \"seeds_ok\":{ok}/5,\n  \"alpha\":{ALPHA},\n  \"piso_held_out\":0.04,\n  \"protocol\":\"split_cp_contiguous_no_row_bootstrap\",\n  \"claims_fastj_improves_sindy\":false,\n  \"nota\":\"boot_median_err e diagnostico Cascata C; nao entra no GO\",\n  \"web_principle\":\"esindy_cp_residual_split\",\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        rows.join(",")
    );
    std::fs::write("data/glaw_residual_cp_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!("glaw_residual_cp {verdict} ok={ok}/5 alpha={ALPHA}");
}
