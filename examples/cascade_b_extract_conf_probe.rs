//! Cascata B — extract N0 + MDL Stitch-lite + conf; promotes_e1_product=false.
//!
//! Pré-reg: docs/W31_CASCADE_B_EXTRACT_PREREG_2026-12-24.md
//! Artefato: data/cascade_b_extract_conf_2026-12-24.json

use aether_engine::quasi_qi::n6_oob::*;
use aether_engine::quasi_qi::n6_ood::{
    apply_chain, extract_macros, n6_space, search_n6_with_stop, N6Op,
};

const SEEDS: [u64; 5] = [
    0x4E36_0B01,
    0x4E36_0B02,
    0x4E36_0B03,
    0x4E36_0B04,
    0x4E36_0B05,
];

fn prim_atoms() -> Vec<Vec<N6Op>> {
    OOB_LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect()
}

/// B0/B1 estilo extract_after_n0; B2 aplica extract_macros (MDL+ ∧ usos≥2).
fn run_arm(
    seed: u64,
    n_tasks: usize,
    n0: usize,
    mdl_filter: bool,
) -> (usize, usize, usize, f64, f64) {
    let atoms = prim_atoms();
    let space = n6_space(&atoms, 2);
    let mut solved = 0usize;
    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut bodies: Vec<Vec<N6Op>> = Vec::new();
    let mut fa = 0usize;
    let mut confs: Vec<(f64, bool)> = Vec::new();

    for i in 0..n_tasks {
        let (task, _) = short_chain_task(seed.wrapping_add(i as u64), &OOB_LIB);
        let mut sp = space.clone();
        for b in &bodies {
            sp.insert(0, b.clone());
        }
        let (_, win, _) = search_n6_with_stop(&task, &sp);
        let dec = n6_ranked_output_groups(&task, &sp);
        if let Some(w) = win {
            solved += 1;
            let correct = apply_chain(&w, &task.test.0) == task.test.1;
            if !correct {
                fa += 1;
            }
            // Act se conf≥0.5 (proxy; τ formal abaixo em C agregado)
            if dec.act_at(0.5) {
                confs.push((dec.conf, correct));
                if !correct {
                    // já contado em fa
                }
            }
            if solved >= n0 && w.len() >= 2 {
                proofs.push(w.clone());
                if !mdl_filter && !bodies.iter().any(|b| b == &w) {
                    bodies.push(w);
                }
            }
        }
    }

    let macros = if mdl_filter {
        extract_macros(&proofs).len()
    } else {
        bodies.len()
    };

    // ECE proxy nas Act (conf≥0.5)
    let ece = if confs.is_empty() {
        0.0
    } else {
        let mut e = 0.0;
        for b in 0..10 {
            let lo = b as f64 / 10.0;
            let hi = (b + 1) as f64 / 10.0;
            let bin: Vec<&(f64, bool)> = confs
                .iter()
                .filter(|(c, _)| *c >= lo && (*c < hi || b == 9))
                .collect();
            if bin.is_empty() {
                continue;
            }
            let conf_avg: f64 = bin.iter().map(|(c, _)| *c).sum::<f64>() / bin.len() as f64;
            let acc = bin.iter().filter(|(_, ok)| *ok).count() as f64 / bin.len() as f64;
            e += (bin.len() as f64 / confs.len() as f64) * (conf_avg - acc).abs();
        }
        e
    };
    let cov = confs.len() as f64 / n_tasks.max(1) as f64;
    (macros, solved, fa, ece, cov)
}

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    let n_tasks = if smoke { 16 } else { 40 };

    // Calibração τ em C (primeira seed) para ECE reportado sob τ.
    let cal = e3_rows(SEEDS[0], if smoke { 20 } else { 40 }, &OOB_LIB, 2);
    let tau = choose_tau_quantile(&cal).unwrap_or(0.75);

    let mut b1_macro_seeds = 0usize;
    let mut b2_macro_seeds = 0usize;
    let mut b2_zero_seeds = 0usize;
    let mut any_fa = 0usize;
    let mut ece_max = 0.0f64;
    let mut rows = Vec::new();

    for &seed in seeds {
        let (m0, s0, fa0, ece0, cov0) = run_arm(seed, n_tasks, 0, false);
        let (m1, s1, fa1, ece1, cov1) = run_arm(seed, n_tasks, 10, false);
        let (m2, s2, fa2, ece2, cov2) = run_arm(seed, n_tasks, 10, true);

        if m1 > 0 {
            b1_macro_seeds += 1;
        }
        if m2 > 0 {
            b2_macro_seeds += 1;
        } else {
            b2_zero_seeds += 1;
        }
        any_fa += fa0 + fa1 + fa2;
        ece_max = ece_max.max(ece0).max(ece1).max(ece2);

        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"b0\":{{\"macros\":{m0},\"solved\":{s0},\"fa\":{fa0},\"ece\":{ece0:.6},\"cov\":{cov0:.4}}},\"b1\":{{\"macros\":{m1},\"solved\":{s1},\"fa\":{fa1},\"ece\":{ece1:.6},\"cov\":{cov1:.4}}},\"b2\":{{\"macros\":{m2},\"solved\":{s2},\"fa\":{fa2},\"ece\":{ece2:.6},\"cov\":{cov2:.4}}}}}"
        ));
        let _ = (tau,);
    }

    let need = if smoke { 1 } else { 4 };
    let macros_ok = b1_macro_seeds >= need || b2_macro_seeds >= need;
    let fa_ok = any_fa == 0;
    let ece_ok = ece_max <= 0.10;
    let b2_status = if b2_macro_seeds == 0 {
        "UNKNOWN"
    } else if b2_macro_seeds >= need {
        "SONDA_GO"
    } else {
        "SONDA_NOGO"
    };

    let verdict = if macros_ok && fa_ok && ece_ok {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };

    let body = format!(
        "{{\n  \"schema\":\"aether.cascade_b_extract_conf/1\",\n  \"promotes_gate\":false,\n  \"promotes_e1_product\":false,\n  \"nota\":\"nao_e_C14\",\n  \"decisao\":\"{}\",\n  \"tau_c\":{:.4},\n  \"b1_macro_seeds\":{}/{},\n  \"b2_macro_seeds\":{}/{},\n  \"b2_arm\":\"{}\",\n  \"b2_zero_seeds\":{},\n  \"false_act_total\":{},\n  \"ece_max\":{:.6},\n  \"web_principle\":\"stitch_mdl_positive+abstractbeam_n0_ge2\",\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        verdict.as_str(),
        tau,
        b1_macro_seeds,
        seeds.len(),
        b2_macro_seeds,
        seeds.len(),
        b2_status,
        b2_zero_seeds,
        any_fa,
        ece_max,
        rows.join(",")
    );
    std::fs::write("data/cascade_b_extract_conf_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!(
        "cascade_b {} b1_macros={}/{} b2_macros={}/{} fa={} ece_max={:.4}",
        verdict.as_str(),
        b1_macro_seeds,
        seeds.len(),
        b2_macro_seeds,
        seeds.len(),
        any_fa,
        ece_max
    );
}
