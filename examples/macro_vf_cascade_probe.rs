//! Cascata macro×verify-first — ataca NOGO raiz macros=0.
//!
//! Pré-reg: docs/W31_MACRO_VF_CASCADE_PREREG_2026-12-24.md
//! Artefato: data/macro_vf_cascade_2026-12-24.json

use aether_engine::quasi_qi::n6_oob::*;

const SEEDS: [u64; 5] = [
    0x4E36_1201,
    0x4E36_1202,
    0x4E36_1203,
    0x4E36_1204,
    0x4E36_1205,
];

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    let n0 = if smoke { 6 } else { 10 };
    let n_eval = if smoke { 6 } else { 12 };
    let suffix_len = 1usize;

    let mut ok = 0usize;
    let mut rows = Vec::new();
    let mut sum_macros = 0usize;
    let mut sum_pass_b = 0usize;
    let mut sum_pass_a = 0usize;
    let mut sum_ev_b = 0usize;
    let mut sum_ev_a = 0usize;
    let mut sum_fa = 0usize;
    let mut macro_seeds = 0usize;

    for &seed in seeds {
        let r = run_macro_vf_cascade_seed(seed, n0, n_eval, suffix_len, &OOB_LIB);
        let ratio = if r.evals_after > 0 {
            r.evals_before as f64 / r.evals_after as f64
        } else {
            0.0
        };
        let macros_ok = r.macros > 0;
        let pass_ok = r.pass_after >= r.pass_before;
        let compress_ok =
            r.evals_after as f64 * 1.30 <= r.evals_before as f64 || r.pass_after > r.pass_before;
        let seed_ok = macros_ok && r.false_act == 0 && pass_ok && compress_ok && r.eval_pairs > 0;
        if macros_ok {
            macro_seeds += 1;
        }
        if seed_ok {
            ok += 1;
        }
        sum_macros += r.macros;
        sum_pass_b += r.pass_before;
        sum_pass_a += r.pass_after;
        sum_ev_b += r.evals_before;
        sum_ev_a += r.evals_after;
        sum_fa += r.false_act;
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"macros\":{},\"eval_pairs\":{},\"pass_before\":{},\"pass_after\":{},\"evals_before\":{},\"evals_after\":{},\"ratio\":{ratio:.4},\"false_act\":{},\"ok\":{seed_ok}}}",
            r.macros,
            r.eval_pairs,
            r.pass_before,
            r.pass_after,
            r.evals_before,
            r.evals_after,
            r.false_act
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
        "{{\n  \"schema\":\"aether.macro_vf_cascade/1\",\n  \"promotes_gate\":false,\n  \"promotes_e1_product\":false,\n  \"nota\":\"nao_e_C14_ataque_raiz_macros0\",\n  \"decisao\":\"{}\",\n  \"seeds_ok\":\"{}/{}\",\n  \"macro_seeds\":\"{}/{}\",\n  \"macros_total\":{},\n  \"pass_before\":{},\n  \"pass_after\":{},\n  \"evals_before\":{},\n  \"evals_after\":{},\n  \"ratio_evals\":{:.4},\n  \"false_act\":{},\n  \"motif\":\"HFlip,Rot90\",\n  \"n0\":{},\n  \"suffix_len\":{},\n  \"no_conf_remix\":true,\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        verdict.as_str(),
        ok,
        seeds.len(),
        macro_seeds,
        seeds.len(),
        sum_macros,
        sum_pass_b,
        sum_pass_a,
        sum_ev_b,
        sum_ev_a,
        ratio_all,
        sum_fa,
        n0,
        suffix_len,
        rows.join(",")
    );
    std::fs::write("data/macro_vf_cascade_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!(
        "macro_vf_cascade {} macros_seeds={}/{} pass {}→{} evals {}→{} (×{:.2}) fa={}",
        verdict.as_str(),
        macro_seeds,
        seeds.len(),
        sum_pass_b,
        sum_pass_a,
        sum_ev_b,
        sum_ev_a,
        ratio_all,
        sum_fa
    );
}
