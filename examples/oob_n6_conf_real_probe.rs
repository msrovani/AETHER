//! Confiança N6 real: grupos de saída + τ só em C + ECE + dual-τ + posterior.
//!
//! Não sobrescreve artefatos OOB históricos; escreve `*_conf_real_*.json`.
//! Critério: docs/W31_OOB_N6_CONF_REAL_PREREG_2026-12-24.md

use aether_engine::quasi_qi::n6_oob::*;
use aether_engine::quasi_qi::n6_ood::{n6_generate_unsat, n6_space, N6Op, UnsatKind};

fn write(path: &str, body: &str) {
    std::fs::write(path, body).unwrap_or_else(|e| panic!("write {path}: {e}"));
    println!("wrote {path}");
}

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &OOB_SEEDS[..2] } else { &OOB_SEEDS };
    let n_half = if smoke { 20 } else { 40 };
    let depth = 2usize;

    // --- E3 conf real ---
    let mut e3_ok = 0usize;
    let mut rows = Vec::new();
    let mut eces = Vec::new();
    for &seed in seeds {
        let all = e3_rows(seed, n_half * 2, &OOB_LIB, depth);
        let (cal, test) = all.split_at(n_half);
        let (v, tau, ece, cov, fa) = e3_seed_verdict(cal, test);
        if v == SondaVerdict::Go {
            e3_ok += 1;
        }
        eces.push(ece);
        let mean_conf: f64 = test.iter().map(|r| r.conf).sum::<f64>() / test.len().max(1) as f64;
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"tau\":{tau:.4},\"ece\":{ece:.6},\"false_act\":{fa},\"cobertura\":{cov:.4},\"mean_conf\":{mean_conf:.4},\"ok\":{}}}",
            v == SondaVerdict::Go
        ));
    }
    let e3_v = if e3_ok == seeds.len() {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob03_e3_conf_real_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob03_e3_conf_real/1\",\n  \"promotes_gate\":false,\n  \"conf_score\":\"n6_ranked_output_groups\",\n  \"antes\":\"winner_confidence cosmetico ECE~1\",\n  \"decisao\":\"{}\",\n  \"seeds_ok\":\"{}/{}\",\n  \"n_cal\":{},\n  \"n_test\":{},\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
            e3_v.as_str(),
            e3_ok,
            seeds.len(),
            n_half,
            n_half,
            rows.join(",")
        ),
    );

    // --- Dual-τ ---
    let mut dual_ok = 0usize;
    let mut dual_rows = Vec::new();
    for &seed in seeds {
        let all = e3_rows(seed, n_half * 2, &OOB_LIB, depth);
        let (cal, test) = all.split_at(n_half);
        let (q_act, q_prop) = dual_thresholds(cal);
        let fa = test.iter().filter(|r| r.false_act_at(q_act)).count();
        let ece = ece_10(test, q_act);
        let cov = test.iter().filter(|r| r.acted_at(q_act)).count() as f64
            / test.len().max(1) as f64;
        let propose = test
            .iter()
            .filter(|r| r.has_pred && r.conf >= q_prop && r.conf < q_act)
            .count();
        let ok = fa == 0 && ece <= 0.10 && cov > 0.0;
        if ok {
            dual_ok += 1;
        }
        dual_rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"q_act\":{q_act:.4},\"q_prop\":{q_prop:.4},\"ece\":{ece:.6},\"false_act\":{fa},\"cobertura_act\":{cov:.4},\"propose\":{propose},\"ok\":{ok}}}"
        ));
    }
    let oob10 = if dual_ok == seeds.len() {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob10_dual_tau_conf_real_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob10_dual_tau_conf_real/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"seeds_ok\":\"{}/{}\",\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
            oob10.as_str(),
            dual_ok,
            seeds.len(),
            dual_rows.join(",")
        ),
    );

    // --- Posterior top-K (grupos) ---
    let mut act_cov = 0usize;
    let mut solv = 0usize;
    let mut fa = 0usize;
    for &seed in seeds {
        let atoms: Vec<Vec<N6Op>> = OOB_LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect();
        let space = n6_space(&atoms, depth);
        let (task, _) = short_chain_task(seed, &OOB_LIB);
        let dec = n6_ranked_output_groups(&task, &space);
        solv += 1;
        // Act se conf≥0.5 (grupos). ood_mass=1/(1+Σ) com MACRO_OP_BITS≈8 fica ~1
        // sempre — reportado, não usado como gate duro (teatro).
        if dec.act_at(0.5) {
            act_cov += 1;
            if let Some(p) = dec.top_chain() {
                if aether_engine::quasi_qi::n6_ood::apply_chain(p, &task.test.0) != task.test.1 {
                    fa += 1;
                }
            }
        }
        let ut = n6_generate_unsat(seed, UnsatKind::Contradiction);
        let dec_u = n6_ranked_output_groups(&ut.task, &space);
        if dec_u.act_at(0.5) {
            if let Some(p) = dec_u.top_chain() {
                if aether_engine::quasi_qi::n6_ood::apply_chain(p, &ut.task.test.0)
                    != ut.task.test.1
                {
                    fa += 1;
                }
            }
        }
    }
    let cov = act_cov as f64 / solv.max(1) as f64;
    let oob13 = if fa == 0 && cov >= 0.30 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob13_posterior_conf_real_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob13_posterior_conf_real/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"cobertura_act\":{:.4},\n  \"false_act\":{},\n  \"autoridade\":120\n}}\n",
            oob13.as_str(),
            cov,
            fa
        ),
    );

    println!(
        "N6 conf real: e3={} dual={} posterior={}",
        e3_v.as_str(),
        oob10.as_str(),
        oob13.as_str()
    );
}
