//! Macro Pass↑ v3 — cold_depth=1 vs macros (after depth=2).
//!
//! Pré-reg: docs/W31_MACRO_PASS_LIFT_V3_PREREG_2026-12-24.md

use aether_engine::quasi_qi::n6_oob::*;

const SEEDS: [u64; 5] = [
    0x4E36_1601,
    0x4E36_1602,
    0x4E36_1603,
    0x4E36_1604,
    0x4E36_1605,
];

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    let n0 = if smoke { 6 } else { 10 };
    let n_eval = if smoke { 8 } else { 16 };

    let mut ok = 0usize;
    let mut rows = Vec::new();
    let mut sum_pass_b = 0usize;
    let mut sum_pass_a = 0usize;
    let mut sum_pairs = 0usize;
    let mut sum_fa = 0usize;
    let mut sum_macros = 0usize;
    let mut hard_seeds = 0usize;

    for &seed in seeds {
        let r = run_macro_pass_lift_seed_depth(seed, n0, n_eval, 1, &OOB_LIB, 1);
        let pass_frac = if r.eval_pairs > 0 {
            r.pass_before as f64 / r.eval_pairs as f64
        } else {
            1.0
        };
        let hard = pass_frac <= 0.70 && r.eval_pairs > 0;
        if hard {
            hard_seeds += 1;
        }
        let lift = r.pass_after > r.pass_before;
        let seed_ok = r.macros > 0 && r.false_act == 0 && lift && hard;
        if seed_ok {
            ok += 1;
        }
        sum_pass_b += r.pass_before;
        sum_pass_a += r.pass_after;
        sum_pairs += r.eval_pairs;
        sum_fa += r.false_act;
        sum_macros += r.macros;
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"macros\":{},\"pairs\":{},\"pass_before\":{},\"pass_after\":{},\"pass_frac_before\":{pass_frac:.4},\"hard\":{hard},\"lift\":{lift},\"false_act\":{},\"ok\":{seed_ok}}}",
            r.macros, r.eval_pairs, r.pass_before, r.pass_after, r.false_act
        ));
    }

    let need = if smoke { 1 } else { 3 };
    let verdict = if ok >= need && sum_fa == 0 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };

    let body = format!(
        "{{\n  \"schema\":\"aether.macro_pass_lift_v3/1\",\n  \"promotes_gate\":false,\n  \"promotes_e1_product\":false,\n  \"decisao\":\"{}\",\n  \"seeds_ok\":\"{}/{}\",\n  \"hard_seeds\":\"{}/{}\",\n  \"macros_total\":{},\n  \"pass_before\":{},\n  \"pass_after\":{},\n  \"pairs\":{},\n  \"false_act\":{},\n  \"cold_depth\":1,\n  \"contraste\":\"v1/v2 hard=0 SONDA_NOGO\",\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        verdict.as_str(),
        ok,
        seeds.len(),
        hard_seeds,
        seeds.len(),
        sum_macros,
        sum_pass_b,
        sum_pass_a,
        sum_pairs,
        sum_fa,
        rows.join(",")
    );
    std::fs::write("data/macro_pass_lift_v3_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!(
        "macro_pass_lift_v3 {} hard={}/{} pass {}→{} pairs={} fa={}",
        verdict.as_str(),
        hard_seeds,
        seeds.len(),
        sum_pass_b,
        sum_pass_a,
        sum_pairs,
        sum_fa
    );
}
