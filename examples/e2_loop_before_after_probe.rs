//! E2 laço Antes/Depois — verify-first em cadeias len=3 (OOF mais duro).
//!
//! Pré-reg: docs/W31_E2_LOOP_BEFORE_AFTER_PREREG_2026-12-24.md
//! Artefato: data/e2_loop_before_after_2026-12-24.json

use aether_engine::quasi_qi::n6_oob::*;

const SEEDS: [u64; 5] = [
    0x4E36_1001,
    0x4E36_1002,
    0x4E36_1003,
    0x4E36_1004,
    0x4E36_1005,
];

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    let n_tasks = if smoke { 6 } else { 20 };
    let chain_len = 3usize;

    let mut ok = 0usize;
    let mut rows = Vec::new();
    let mut sum_pass_b = 0usize;
    let mut sum_pass_a = 0usize;
    let mut sum_ev_b = 0usize;
    let mut sum_ev_a = 0usize;
    let mut sum_fa = 0usize;

    for &seed in seeds {
        let r = run_e2_loop_before_after(seed, n_tasks, &OOB_LIB, chain_len);
        let ratio = if r.evals_after > 0 {
            r.evals_before as f64 / r.evals_after as f64
        } else {
            0.0
        };
        let pass_ok = r.pass_after >= r.pass_before;
        let compress_ok =
            r.evals_after as f64 * 1.30 <= r.evals_before as f64 || r.pass_after > r.pass_before;
        let seed_ok = r.false_act == 0 && pass_ok && compress_ok && r.pairs > 0;
        if seed_ok {
            ok += 1;
        }
        sum_pass_b += r.pass_before;
        sum_pass_a += r.pass_after;
        sum_ev_b += r.evals_before;
        sum_ev_a += r.evals_after;
        sum_fa += r.false_act;
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"pairs\":{},\"pass_before\":{},\"pass_after\":{},\"evals_before\":{},\"evals_after\":{},\"ratio\":{ratio:.4},\"false_act\":{},\"ok\":{seed_ok}}}",
            r.pairs, r.pass_before, r.pass_after, r.evals_before, r.evals_after, r.false_act
        ));
    }

    let need = if smoke { 1 } else { 3 };
    let verdict = if ok >= need && sum_fa == 0 {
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
        "{{\n  \"schema\":\"aether.e2_loop_before_after/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"seeds_ok\":\"{}/{}\",\n  \"chain_len\":{},\n  \"pass_before\":{},\n  \"pass_after\":{},\n  \"evals_before\":{},\n  \"evals_after\":{},\n  \"ratio_evals\":{:.4},\n  \"false_act\":{},\n  \"no_conf_remix\":true,\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        verdict.as_str(),
        ok,
        seeds.len(),
        chain_len,
        sum_pass_b,
        sum_pass_a,
        sum_ev_b,
        sum_ev_a,
        ratio_all,
        sum_fa,
        rows.join(",")
    );
    std::fs::write("data/e2_loop_before_after_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!(
        "e2_loop_before_after {} pass {}→{} evals {}→{} (×{:.2}) fa={}",
        verdict.as_str(),
        sum_pass_b,
        sum_pass_a,
        sum_ev_b,
        sum_ev_a,
        ratio_all,
        sum_fa
    );
}
