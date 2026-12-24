//! G-LAW EnbPI-lite — quantil adaptativo em janela deslizante de resíduos.
//!
//! Pré-reg: docs/W31_GLAW_ENBPI_LITE_PREREG_2026-12-24.md
//! Artefato: data/glaw_enbpi_lite_2026-12-24.json
//! Não sobrescreve glaw_residual_cp (split-CP NOGO).

use aether_engine::agent::law_distill::fit_law_point_residuals;

const SEEDS: [u64; 5] = [
    0x4E36_0E01,
    0x4E36_0E02,
    0x4E36_0E03,
    0x4E36_0E04,
    0x4E36_0E05,
];

const ALPHA: f64 = 0.10;
const W: usize = 20;
const TRAIN_N: usize = 40;
const SERIES_N: usize = 100;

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

fn conformal_quantile(scores: &[f64], alpha: f64) -> f64 {
    if scores.is_empty() {
        return f64::INFINITY;
    }
    let mut s: Vec<f64> = scores.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len();
    let rank = ((n + 1) as f64 * (1.0 - alpha)).ceil() as usize;
    let idx = rank.saturating_sub(1).min(n - 1);
    s[idx]
}

/// Cobertura EnbPI-lite: em cada i≥W, q dos W resíduos anteriores.
fn sliding_coverage(resid: &[f64], w: usize, alpha: f64) -> (f64, usize, usize) {
    if resid.len() <= w {
        return (0.0, 0, 0);
    }
    let mut covered = 0usize;
    let mut n = 0usize;
    for i in w..resid.len() {
        let window = &resid[i - w..i];
        let q = conformal_quantile(window, alpha);
        n += 1;
        if resid[i] <= q {
            covered += 1;
        }
    }
    let cov = covered as f64 / n.max(1) as f64;
    (cov, covered, n)
}

fn main() {
    let dt = 0.05f32;
    let a = -0.3f32;
    let b = -0.5f32;
    let mut ok = 0usize;
    let mut rows = Vec::new();

    for &seed in &SEEDS {
        let full = series(seed, SERIES_N, a, b, dt);
        let train = &full[..TRAIN_N];
        let eval = &full[TRAIN_N..];

        let Some((law, resid)) = fit_law_point_residuals(train, eval, dt) else {
            rows.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"ok\":false,\"reason\":\"fit_none\"}}"
            ));
            continue;
        };

        let mean_err = law.candidate.held_out_err;
        let form_ok = !law.terms.is_empty() && mean_err < 0.04;
        let (coverage, covered, n_checks) = sliding_coverage(&resid, W, ALPHA);
        let cov_ok = coverage >= (1.0 - ALPHA);
        let seed_ok = form_ok && cov_ok;
        if seed_ok {
            ok += 1;
        }

        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"mean_err\":{mean_err:.6},\"form_ok\":{form_ok},\"coverage\":{coverage:.4},\"covered\":{covered},\"n_checks\":{n_checks},\"W\":{W},\"cov_ok\":{cov_ok},\"n_resid\":{},\"ok\":{seed_ok}}}",
            resid.len()
        ));
    }

    let verdict = if ok >= 3 { "SONDA_GO" } else { "SONDA_NOGO" };
    let body = format!(
        "{{\n  \"schema\":\"aether.glaw_enbpi_lite/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{verdict}\",\n  \"seeds_ok\":{ok}/5,\n  \"alpha\":{ALPHA},\n  \"W\":{W},\n  \"train_n\":{TRAIN_N},\n  \"piso_held_out\":0.04,\n  \"protocol\":\"enbpi_lite_sliding_quantile_single_fit_no_row_bootstrap\",\n  \"claims_fastj_improves_sindy\":false,\n  \"contraste\":\"nao_reescreve_glaw_residual_cp_split\",\n  \"web_principle\":\"enbpi_sliding_residual_cp\",\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        rows.join(",")
    );
    std::fs::write("data/glaw_enbpi_lite_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!("glaw_enbpi_lite {verdict} ok={ok}/5 W={W} alpha={ALPHA}");
}
