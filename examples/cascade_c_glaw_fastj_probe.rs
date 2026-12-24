//! Cascata C — E-SINDy-lite (bootstrap) × Fast-J (eixo separado).
//!
//! Pré-reg: docs/W31_CASCADE_C_GLAW_FASTJ_PREREG_2026-12-24.md
//! Artefato: data/cascade_c_glaw_fastj_2026-12-24.json
//! Requer `--features agent`. Sem claim Fast-J→SINDy.

use aether_engine::agent::law_distill::{fit_law, DistilledLaw};
use aether_engine::agent::{SpecialistRegistry, SPECIALIST_DIM};

const SEEDS: [u64; 5] = [
    0x4E36_0C01,
    0x4E36_0C02,
    0x4E36_0C03,
    0x4E36_0C04,
    0x4E36_0C05,
];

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
        let i = (st as usize) % n;
        out.push(train[i]);
    }
    out
}

fn residual(phase: &[f32; SPECIALIST_DIM]) -> f32 {
    phase.iter().map(|p| p.abs()).sum::<f32>() / SPECIALIST_DIM as f32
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

    // --- Eixo lei (E-SINDy-lite) ---
    let mut law_rows = Vec::new();
    let mut mask_stable_seeds = 0usize;
    let mut median_ok_seeds = 0usize;
    let mut baseline_ok = 0usize;
    for &seed in &SEEDS {
        let full = series(seed, 80, a, b, dt);
        let (train, held) = full.split_at(50);
        // Diagnóstico: fit contínuo estilo OOB-06 (não entra no GO da cascata).
        let base_err = fit_law(train, held, dt)
            .map(|l| l.candidate.held_out_err)
            .unwrap_or(1.0);
        let base_ok = base_err < 0.04;
        if base_ok {
            baseline_ok += 1;
        }
        let mut errs = Vec::new();
        let mut structures: Vec<[u8; 32]> = Vec::new();
        let mut boot_ok = 0usize;
        for k in 0u64..5 {
            let bt = bootstrap_train(train, seed.wrapping_add(k * 17 + 1));
            match fit_law(&bt, held, dt) {
                Some(l) => {
                    errs.push(l.candidate.held_out_err);
                    structures.push(l.structure);
                    if l.candidate.held_out_err < 0.04 && !l.terms.is_empty() {
                        boot_ok += 1;
                    }
                    let _: &DistilledLaw = &l;
                }
                None => {
                    errs.push(1.0);
                    structures.push([0u8; 32]);
                }
            }
        }
        let med = median_f64(&mut errs);
        let med_ok = med < 0.04;
        // Máscara idêntica: maioria da estrutura de referência (boot 0) em ≥4/5
        let ref_s = structures[0];
        let same = structures
            .iter()
            .filter(|s| **s == ref_s && **s != [0u8; 32])
            .count();
        let mask_ok = same >= 4;
        if med_ok {
            median_ok_seeds += 1;
        }
        if mask_ok {
            mask_stable_seeds += 1;
        }
        law_rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"baseline_oob06_err\":{base_err:.6},\"baseline_ok\":{base_ok},\"held_out_median\":{med:.6},\"median_ok\":{med_ok},\"mask_same\":{same}/5,\"mask_ok\":{mask_ok},\"boot_err_lt_004\":{boot_ok}/5}}"
        ));
    }
    // GO da cascata: critério web E-SINDy bootstrap (não o baseline OOB-06).
    let eixo_lei_ok = median_ok_seeds >= 3 && mask_stable_seeds >= 3;

    // --- Eixo Fast-J (separado) ---
    let mut fastj_changed = 0usize;
    let mut fj_rows = Vec::new();
    for s in 1u16..=5 {
        let mut phase = [1.0f32; SPECIALIST_DIM];
        let r_before = residual(&phase);
        let mut reg = SpecialistRegistry::new();
        let pat = [0.1f32 * f32::from(s); SPECIALIST_DIM];
        assert_eq!(reg.register(&pat), Some(0));
        assert!(reg.activate(0));
        let mut gain = [1.0f32; SPECIALIST_DIM];
        reg.fast_j_gain_into(&mut gain);
        for (p, g) in phase.iter_mut().zip(gain.iter()) {
            *p *= *g;
        }
        let r_after = residual(&phase);
        let changed = (r_after - r_before).abs() > 1e-3;
        if changed {
            fastj_changed += 1;
        }
        fj_rows.push(format!(
            "{{\"seed\":{s},\"r_before\":{r_before:.6},\"r_after\":{r_after:.6},\"changed\":{changed}}}"
        ));
    }
    let eixo_fastj_ok = fastj_changed >= 3;

    let cascade_c_go = eixo_lei_ok && eixo_fastj_ok;
    let verdict = if cascade_c_go {
        "SONDA_GO"
    } else {
        "SONDA_NOGO"
    };

    let body = format!(
        "{{\n  \"schema\":\"aether.cascade_c_glaw_fastj/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{verdict}\",\n  \"cascade_c_go\":{cascade_c_go},\n  \"claims_fastj_improves_sindy\":false,\n  \"eixo_lei\":{{\"ok\":{eixo_lei_ok},\"median_ok_seeds\":{median_ok_seeds}/5,\"mask_stable_seeds\":{mask_stable_seeds}/5,\"baseline_oob06_ok_seeds\":{baseline_ok}/5,\"nota\":\"baseline_oob06 diagnostico; GO exige bootstrap E-SINDy\",\"piso_held_out\":0.04,\"rows\":[{}]}},\n  \"eixo_fastj\":{{\"ok\":{eixo_fastj_ok},\"seeds_changed\":{fastj_changed}/5,\"rows\":[{}]}},\n  \"web_principle\":\"esindy_bootstrap_mask+fastj_axis_separate\",\n  \"autoridade\":120\n}}\n",
        law_rows.join(","),
        fj_rows.join(",")
    );
    std::fs::write("data/cascade_c_glaw_fastj_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!(
        "cascade_c {verdict} lei_ok={eixo_lei_ok} fastj_ok={eixo_fastj_ok} claims_fastj_improves_sindy=false"
    );
}
