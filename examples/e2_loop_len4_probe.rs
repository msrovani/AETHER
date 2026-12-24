//! E2 laço len=4 Antes/Depois — carga mais dura.
//!
//! Pré-reg: docs/W31_E2_LOOP_LEN4_PREREG_2026-12-24.md
//! Artefato: data/e2_loop_len4_2026-12-24.json

use aether_engine::quasi_qi::n6_oob::*;

const SEEDS: [u64; 5] = [
    0x4E36_1101,
    0x4E36_1102,
    0x4E36_1103,
    0x4E36_1104,
    0x4E36_1105,
];

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    // depth-4: espaço ~O(6^4); menos tarefas por seed que len=3.
    let n_tasks = if smoke { 4 } else { 12 };
    let chain_len = 4usize;

    let mut ok = 0usize;
    let mut rows = Vec::new();
    let mut sum_pass_b = 0usize;
    let mut sum_pass_a = 0usize;
    let mut sum_ev_b = 0usize;
    let mut sum_ev_a = 0usize;
    let mut sum_fa = 0usize;
    let mut sum_pairs = 0usize;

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
        sum_pairs += r.pairs;
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"pairs\":{},\"pass_before\":{},\"pass_after\":{},\"evals_before\":{},\"evals_after\":{},\"ratio\":{ratio:.4},\"false_act\":{},\"ok\":{seed_ok}}}",
            r.pairs, r.pass_before, r.pass_after, r.evals_before, r.evals_after, r.false_act
        ));
    }

    let need = if smoke { 1 } else { 3 };
    let verdict = if ok >= need && sum_fa == 0 && sum_pairs > 0 {
        SondaVerdict::Go
    } else if sum_pairs == 0 {
        SondaVerdict::Unknown
    } else {
        SondaVerdict::Nogo
    };
    let ratio_all = if sum_ev_a > 0 {
        sum_ev_b as f64 / sum_ev_a as f64
    } else {
        0.0
    };

    let body = format!(
        "{{\n  \"schema\":\"aether.e2_loop_len4/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"seeds_ok\":\"{}/{}\",\n  \"chain_len\":{},\n  \"n_tasks_per_seed\":{},\n  \"pairs\":{},\n  \"pass_before\":{},\n  \"pass_after\":{},\n  \"evals_before\":{},\n  \"evals_after\":{},\n  \"ratio_evals\":{:.4},\n  \"false_act\":{},\n  \"contraste_len3\":\"pass 47→47 evals ×1.87\",\n  \"no_conf_remix\":true,\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        verdict.as_str(),
        ok,
        seeds.len(),
        chain_len,
        n_tasks,
        sum_pairs,
        sum_pass_b,
        sum_pass_a,
        sum_ev_b,
        sum_ev_a,
        ratio_all,
        sum_fa,
        rows.join(",")
    );
    std::fs::write("data/e2_loop_len4_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!(
        "e2_loop_len4 {} pairs={} pass {}→{} evals {}→{} (×{:.2}) fa={}",
        verdict.as_str(),
        sum_pairs,
        sum_pass_b,
        sum_pass_a,
        sum_ev_b,
        sum_ev_a,
        ratio_all,
        sum_fa
    );
}
