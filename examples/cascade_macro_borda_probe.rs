//! Cascata Macro×Borda×VF — compõe GOs A + macro_vf + E2 verify-first.
//!
//! Pré-reg: docs/W31_CASCADE_MACRO_BORDA_PREREG_2026-12-24.md
//! Artefato: data/cascade_macro_borda_2026-12-24.json

use aether_engine::quasi_qi::n6_oob::*;

const SEEDS: [u64; 5] = [
    0x4E36_1301,
    0x4E36_1302,
    0x4E36_1303,
    0x4E36_1304,
    0x4E36_1305,
];

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    let n0 = if smoke { 6 } else { 10 };
    let n_eval = if smoke { 6 } else { 12 };

    let mut ok = 0usize;
    let mut rows = Vec::new();
    let mut sum_macros = 0usize;
    let mut sum_pass_b = 0usize;
    let mut sum_pass_a = 0usize;
    let mut sum_ev_b = 0usize;
    let mut sum_ev_a = 0usize;
    let mut sum_fa = 0usize;
    let mut sum_parse_ok = 0usize;
    let mut sum_parse_n = 0usize;
    let mut sum_ood = 0usize;
    let mut sum_rej = 0usize;

    for &seed in seeds {
        let r = run_cascade_macro_borda_seed(seed, n0, n_eval, 1, &OOB_LIB);
        let c = &r.core;
        let ratio = if c.evals_after > 0 {
            c.evals_before as f64 / c.evals_after as f64
        } else {
            0.0
        };
        let parse_full = r.parse_ok == r.parse_n && r.parse_n > 0;
        let pass_ok = c.pass_after >= c.pass_before;
        let compress_ok =
            c.evals_after as f64 * 1.30 <= c.evals_before as f64 || c.pass_after > c.pass_before;
        let seed_ok = c.macros > 0
            && parse_full
            && c.false_act == 0
            && r.ood_act == 0
            && pass_ok
            && compress_ok
            && c.eval_pairs > 0;
        if seed_ok {
            ok += 1;
        }
        sum_macros += c.macros;
        sum_pass_b += c.pass_before;
        sum_pass_a += c.pass_after;
        sum_ev_b += c.evals_before;
        sum_ev_a += c.evals_after;
        sum_fa += c.false_act;
        sum_parse_ok += r.parse_ok;
        sum_parse_n += r.parse_n;
        sum_ood += r.ood_act;
        sum_rej += r.reject_bad;
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"macros\":{},\"parse_ok\":{},\"parse_n\":{},\"pass_before\":{},\"pass_after\":{},\"evals_before\":{},\"evals_after\":{},\"ratio\":{ratio:.4},\"false_act\":{},\"ood_act\":{},\"reject_bad\":{},\"ok\":{seed_ok}}}",
            c.macros,
            r.parse_ok,
            r.parse_n,
            c.pass_before,
            c.pass_after,
            c.evals_before,
            c.evals_after,
            c.false_act,
            r.ood_act,
            r.reject_bad
        ));
    }

    let need = if smoke { 1 } else { 3 };
    let verdict = if ok >= need && sum_fa == 0 && sum_ood == 0 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    let ratio_all = if sum_ev_a > 0 {
        sum_ev_b as f64 / sum_ev_a as f64
    } else {
        0.0
    };

    let body = format!(
        "{{\n  \"schema\":\"aether.cascade_macro_borda/1\",\n  \"promotes_gate\":false,\n  \"promotes_e1_product\":false,\n  \"decisao\":\"{}\",\n  \"seeds_ok\":\"{}/{}\",\n  \"macros_total\":{},\n  \"parse_ok\":\"{}/{}\",\n  \"pass_before\":{},\n  \"pass_after\":{},\n  \"evals_before\":{},\n  \"evals_after\":{},\n  \"ratio_evals\":{:.4},\n  \"false_act\":{},\n  \"ood_act\":{},\n  \"reject_bad\":{},\n  \"compose\":\"cascataA_parse_verify+macro_mdl+e2_verify_first\",\n  \"no_conf_remix\":true,\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        verdict.as_str(),
        ok,
        seeds.len(),
        sum_macros,
        sum_parse_ok,
        sum_parse_n,
        sum_pass_b,
        sum_pass_a,
        sum_ev_b,
        sum_ev_a,
        ratio_all,
        sum_fa,
        sum_ood,
        sum_rej,
        rows.join(",")
    );
    std::fs::write("data/cascade_macro_borda_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!(
        "cascade_macro_borda {} macros={} parse={}/{} pass {}→{} evals {}→{} (×{:.2}) fa={} ood={}",
        verdict.as_str(),
        sum_macros,
        sum_parse_ok,
        sum_parse_n,
        sum_pass_b,
        sum_pass_a,
        sum_ev_b,
        sum_ev_a,
        ratio_all,
        sum_fa,
        sum_ood
    );
}
