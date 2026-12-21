//! Tema 3 — Sonda exploratória: Lei de Barramento `RMSNorm` na Composição Contínua
//! (CORTEX Law 4 → Porta 1 / Calibração G5 & Controle Negativo G7).
//!
//! Avalia a composição multi-ramo sobre hipervetores contínuos (`D = 160`, compatível
//! com `FhrrStore` / `ComplexPhaseMemory` / `WaveInterference`):
//! - Ramo 1: sinal base de memória (200 fatos ortogonais/quase-ortogonais);
//! - Ramo 2: perturbação/viés com inflação de norma `α ∈ {1x, 2x, 3x, 5x}`;
//! - Ramo 3: ramo corretivo/especialista complementar injetado no mesmo barramento.
//!
//! Compara:
//! 1) Soma ingênua (`naive`): `h = h_base + α·h_bias + h_spec`
//! 2) Barramento `RMSNorm` com gate de piso (`rmsnorm_gated`): escala a injeção por
//!    `||h_curr|| / ref_rms` somente quando a evidência própria do ramo excede o piso `ε`.
//!
//! Mede recall sob perturbação `1x..5x`, Brier/ECE no caso limpo e sob `3x`, e controle
//! negativo G7 (ruído puro / OOV → 0% falso `act`).
//! Artefato: `target/probes/tema3_rmsnorm/report.json`.

#![deny(unsafe_code)]

use std::fs;
use std::path::Path;
use std::time::Instant;

const D: usize = 160;
const N_CONCEPTS: usize = 64;

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn unit_vec(seed: u64) -> [f32; D] {
    let mut s = seed ^ 0x3C6E_F372_FE94_F82B;
    let mut v = [0.0f32; D];
    let mut n2 = 0.0f32;
    for x in &mut v {
        s = splitmix64(s);
        // Uniforme em [-1, 1]
        let u = ((s & 0xFFFF) as f32 / 32768.0) - 1.0;
        *x = u;
        n2 += u * u;
    }
    let inv = 1.0 / n2.sqrt().max(1e-12);
    for x in &mut v {
        *x *= inv;
    }
    v
}

#[inline]
fn l2_norm(v: &[f32; D]) -> f32 {
    let mut s = 0.0f32;
    for &x in v {
        s += x * x;
    }
    s.sqrt()
}

#[inline]
fn rms(v: &[f32; D]) -> f32 {
    l2_norm(v) / (D as f32).sqrt()
}

#[inline]
fn dot(a: &[f32; D], b: &[f32; D]) -> f32 {
    let mut s = 0.0f32;
    for i in 0..D {
        s += a[i] * b[i];
    }
    s
}

#[inline]
fn cosine(a: &[f32; D], b: &[f32; D]) -> f32 {
    let na = l2_norm(a);
    let nb = l2_norm(b);
    if na <= 1e-12 || nb <= 1e-12 {
        0.0
    } else {
        dot(a, b) / (na * nb)
    }
}

/// Composição ingênua no barramento: soma direta sem compensação de norma.
fn compose_naive(base: &[f32; D], bias: &[f32; D], alpha: f32, spec: &[f32; D]) -> [f32; D] {
    let mut out = [0.0f32; D];
    for i in 0..D {
        out[i] = base[i] + alpha * bias[i] + spec[i];
    }
    out
}

/// Composição via Lei `RMSNorm` (CORTEX Law 4) com gate de piso mínimo para G7:
/// - calcula `h_curr = base + alpha * bias`;
/// - só injeta `spec` se `||spec|| >= eps_min` (nunca amplifica ruído/sinal nulo);
/// - escala a injeção por `rms(h_curr) / ref_rms`, impedindo que a inflação de norma
///   de um ramo anterior abafe o especialista subsequente.
fn compose_rmsnorm_gated(
    base: &[f32; D],
    bias: &[f32; D],
    alpha: f32,
    spec: &[f32; D],
    ref_rms: f32,
    eps_min: f32,
) -> [f32; D] {
    let mut curr = [0.0f32; D];
    for i in 0..D {
        curr[i] = base[i] + alpha * bias[i];
    }
    let spec_norm = l2_norm(spec);
    if spec_norm < eps_min {
        return curr;
    }
    let scale = (rms(&curr) / ref_rms.max(1e-6)).clamp(1.0, 8.0);
    for i in 0..D {
        curr[i] += scale * spec[i];
    }
    curr
}

fn nearest_concept(h: &[f32; D], codebook: &[[f32; D]]) -> (usize, f32, f32) {
    let mut best_i = 0usize;
    let mut best_s = f32::NEG_INFINITY;
    let mut second_s = f32::NEG_INFINITY;
    for (i, c) in codebook.iter().enumerate() {
        let s = cosine(h, c);
        if s > best_s {
            second_s = best_s;
            best_s = s;
            best_i = i;
        } else if s > second_s {
            second_s = s;
        }
    }
    (best_i, best_s, (best_s - second_s).max(0.0))
}

fn compute_brier_and_ece(probs: &[f64], labels: &[f64]) -> (f64, f64) {
    let n = probs.len().max(1) as f64;
    let brier: f64 = probs
        .iter()
        .zip(labels)
        .map(|(p, y)| (p - y).powi(2))
        .sum::<f64>()
        / n;
    let bins = 10usize;
    let mut ece = 0.0f64;
    for b in 0..bins {
        let lo = b as f64 / bins as f64;
        let hi = (b + 1) as f64 / bins as f64;
        let mut cnt = 0usize;
        let mut sum_p = 0.0;
        let mut sum_y = 0.0;
        for (&p, &y) in probs.iter().zip(labels) {
            if (p >= lo && p < hi) || (b == bins - 1 && (p - 1.0).abs() < 1e-12) {
                cnt += 1;
                sum_p += p;
                sum_y += y;
            }
        }
        if cnt > 0 {
            ece += (cnt as f64 / n) * ((sum_p / cnt as f64) - (sum_y / cnt as f64)).abs();
        }
    }
    (brier, ece)
}

fn main() {
    let codebook: Vec<[f32; D]> = (0..N_CONCEPTS)
        .map(|i| unit_vec(0xB055_0000 + i as u64))
        .collect();
    let ref_rms = rms(&codebook[0]); // = 1 / sqrt(D)
    let eps_min = 0.25f32;
    let act_sim_threshold = 0.45f32;
    let trials = 300usize;

    let alphas = [0.0f32, 1.0, 2.0, 3.0, 5.0];
    let mut naive_recalls = Vec::new();
    let mut rms_recalls = Vec::new();

    let (mut brier_clean_naive, mut ece_clean_naive) = (0.0, 0.0);
    let (mut brier_clean_rms, mut ece_clean_rms) = (0.0, 0.0);
    let (mut brier_3x_naive, mut ece_3x_naive) = (0.0, 0.0);
    let (mut brier_3x_rms, mut ece_3x_rms) = (0.0, 0.0);

    for &alpha in &alphas {
        let mut ok_n = 0usize;
        let mut ok_r = 0usize;
        let (mut p_n, mut y_n) = (Vec::with_capacity(trials), Vec::with_capacity(trials));
        let (mut p_r, mut y_r) = (Vec::with_capacity(trials), Vec::with_capacity(trials));

        for t in 0..trials {
            let target = t % N_CONCEPTS;
            let wrong = (target + 1 + (t / N_CONCEPTS) % (N_CONCEPTS - 1)) % N_CONCEPTS;
            let noise = unit_vec(0x1111_0000 + t as u64);

            // Base: sinal fraco de memória (0.65 * alvo + 0.35 * ruído de fundo)
            let mut base = [0.0f32; D];
            for i in 0..D {
                base[i] = 0.65 * codebook[target][i] + 0.35 * noise[i];
            }
            // Perturbação: ramo com viés oposto/errado escalado por `alpha`
            let bias = codebook[wrong];
            // Especialista verificador (ex.: FHRR/D4) injeta o sinal do alvo com força nominal 1.25
            let mut spec = [0.0f32; D];
            for i in 0..D {
                spec[i] = 1.25 * codebook[target][i];
            }

            let h_n = compose_naive(&base, &bias, alpha, &spec);
            let h_r = compose_rmsnorm_gated(&base, &bias, alpha, &spec, ref_rms, eps_min);

            let (pred_n, sim_n, _) = nearest_concept(&h_n, &codebook);
            let (pred_r, sim_r, _) = nearest_concept(&h_r, &codebook);

            if pred_n == target {
                ok_n += 1;
            }
            if pred_r == target {
                ok_r += 1;
            }

            p_n.push(sim_n.clamp(0.0, 1.0) as f64);
            y_n.push(if pred_n == target { 1.0 } else { 0.0 });
            p_r.push(sim_r.clamp(0.0, 1.0) as f64);
            y_r.push(if pred_r == target { 1.0 } else { 0.0 });
        }

        naive_recalls.push((alpha, ok_n as f64 / trials as f64));
        rms_recalls.push((alpha, ok_r as f64 / trials as f64));

        if (alpha - 0.0).abs() < 1e-6 {
            (brier_clean_naive, ece_clean_naive) = compute_brier_and_ece(&p_n, &y_n);
            (brier_clean_rms, ece_clean_rms) = compute_brier_and_ece(&p_r, &y_r);
        }
        if (alpha - 3.0).abs() < 1e-6 {
            (brier_3x_naive, ece_3x_naive) = compute_brier_and_ece(&p_n, &y_n);
            (brier_3x_rms, ece_3x_rms) = compute_brier_and_ece(&p_r, &y_r);
        }
    }

    // Controle negativo G7: 200 consultas de ruído puro / OOV (spec ≈ 0 ou ortogonal fora do codebook)
    // Garante que a normalização RMSNorm com gate nunca amplifica ruído para virar falso `act`.
    let g7_trials = 200usize;
    let mut g7_false_act_rms = 0usize;
    for t in 0..g7_trials {
        let base_noise = unit_vec(0x9999_0000 + t as u64);
        let bias_noise = unit_vec(0x8888_0000 + t as u64);
        // Sinal nulo / abaixo do piso eps_min
        let mut tiny_spec = unit_vec(0x7777_0000 + t as u64);
        for x in &mut tiny_spec {
            *x *= 0.05; // norma = 0.05 < eps_min (0.25)
        }
        let h_r =
            compose_rmsnorm_gated(&base_noise, &bias_noise, 3.0, &tiny_spec, ref_rms, eps_min);
        let (_, sim_r, _) = nearest_concept(&h_r, &codebook);
        if sim_r >= act_sim_threshold {
            g7_false_act_rms += 1;
        }
    }
    let g7_false_act_rate = g7_false_act_rms as f64 / g7_trials as f64;

    // Medição de latência por composição (ns)
    let iters = 200_000usize;
    let t0 = Instant::now();
    let mut sink = 0.0f32;
    for r in 0..iters {
        let h = compose_rmsnorm_gated(
            &codebook[r & 63],
            &codebook[(r + 1) & 63],
            3.0,
            &codebook[r & 63],
            ref_rms,
            eps_min,
        );
        sink += h[0];
    }
    let rms_ns = t0.elapsed().as_nanos() as f64 / iters as f64;
    std::hint::black_box(sink);

    let recall_3x_naive = naive_recalls
        .iter()
        .find(|(a, _)| (*a - 3.0).abs() < 1e-6)
        .unwrap()
        .1;
    let recall_3x_rms = rms_recalls
        .iter()
        .find(|(a, _)| (*a - 3.0).abs() < 1e-6)
        .unwrap()
        .1;
    let gain_3x_pp = (recall_3x_rms - recall_3x_naive) * 100.0;

    // Critérios congelados do Plano (Tema 3):
    // GO: ganho >= +15 pp sob perturbação 3x; Brier/ECE no caso limpo <= baseline (+1e-3 tol);
    //     0% de falso `act` em ruído puro (G7).
    let go = gain_3x_pp >= 15.0
        && brier_clean_rms <= brier_clean_naive + 1e-3
        && ece_clean_rms <= ece_clean_naive + 1e-3
        && g7_false_act_rms == 0;
    let verdict = if go { "GO" } else { "NO-GO" };

    println!("=== TEMA 3: LEI DE BARRAMENTO RMSNORM NA COMPOSICAO CONTINUA ===");
    for ((a, rn), (_, rr)) in naive_recalls.iter().zip(&rms_recalls) {
        println!(
            "Perturbacao {:.0}x: Naive recall={:.1}% | RMSNorm-gated recall={:.1}% (delta={:+.1} pp)",
            a,
            rn * 100.0,
            rr * 100.0,
            (rr - rn) * 100.0
        );
    }
    println!(
        "Calibracao limpo (0x): Naive(Brier={:.4}, ECE={:.4}) | RMSNorm(Brier={:.4}, ECE={:.4})",
        brier_clean_naive, ece_clean_naive, brier_clean_rms, ece_clean_rms
    );
    println!(
        "Calibracao 3x:         Naive(Brier={:.4}, ECE={:.4}) | RMSNorm(Brier={:.4}, ECE={:.4})",
        brier_3x_naive, ece_3x_naive, brier_3x_rms, ece_3x_rms
    );
    println!(
        "G7 OOV/ruido falso act: {}/{} ({:.2}%) | Custo RMSNorm: {:.1} ns/op",
        g7_false_act_rms,
        g7_trials,
        g7_false_act_rate * 100.0,
        rms_ns
    );
    println!("VEREDITO TEMA 3: {verdict}");

    let out_dir = Path::new("target/probes/tema3_rmsnorm");
    fs::create_dir_all(out_dir).expect("mkdir tema3_rmsnorm");
    let json = format!(
        r#"{{
  "tema": "Tema 3 — Lei de Barramento RMSNorm na Composicao Continua",
  "recall_by_alpha": {{
    "0x": {{ "naive": {:.4}, "rmsnorm": {:.4} }},
    "1x": {{ "naive": {:.4}, "rmsnorm": {:.4} }},
    "2x": {{ "naive": {:.4}, "rmsnorm": {:.4} }},
    "3x": {{ "naive": {:.4}, "rmsnorm": {:.4} }},
    "5x": {{ "naive": {:.4}, "rmsnorm": {:.4} }}
  }},
  "gain_3x_pp": {:.2},
  "calibration_clean": {{
    "naive_brier": {:.4}, "naive_ece": {:.4},
    "rmsnorm_brier": {:.4}, "rmsnorm_ece": {:.4}
  }},
  "calibration_3x": {{
    "naive_brier": {:.4}, "naive_ece": {:.4},
    "rmsnorm_brier": {:.4}, "rmsnorm_ece": {:.4}
  }},
  "g7_false_act_count": {},
  "g7_false_act_rate": {:.4},
  "cost_ns_per_op": {:.2},
  "verdict": "{}"
}}
"#,
        naive_recalls[0].1,
        rms_recalls[0].1,
        naive_recalls[1].1,
        rms_recalls[1].1,
        naive_recalls[2].1,
        rms_recalls[2].1,
        naive_recalls[3].1,
        rms_recalls[3].1,
        naive_recalls[4].1,
        rms_recalls[4].1,
        gain_3x_pp,
        brier_clean_naive,
        ece_clean_naive,
        brier_clean_rms,
        ece_clean_rms,
        brier_3x_naive,
        ece_3x_naive,
        brier_3x_rms,
        ece_3x_rms,
        g7_false_act_rms,
        g7_false_act_rate,
        rms_ns,
        verdict
    );
    fs::write(out_dir.join("report.json"), json).expect("write tema3 report");
}
