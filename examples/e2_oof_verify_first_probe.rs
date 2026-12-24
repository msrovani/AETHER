//! E2 OOF verify-first — transferência iso com custo=1; controlo família OOF.
//!
//! Pré-reg: docs/W31_E2_OOF_VERIFY_FIRST_PREREG_2026-12-24.md
//! Artefato: data/e2_oof_verify_first_2026-12-24.json
//! Não remixa conf. Não sobrescreve data/oob03_e2_*.json.

use aether_engine::quasi_qi::n6_oob::*;

const SEEDS: [u64; 5] = [
    0x4E36_0F01,
    0x4E36_0F02,
    0x4E36_0F03,
    0x4E36_0F04,
    0x4E36_0F05,
];

fn median(xs: &mut [f64]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    xs.sort_by(f64::total_cmp);
    xs[xs.len() / 2]
}

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    let n_tasks = if smoke { 8 } else { 20 };
    let depth = 2usize;

    let mut reps = Vec::new();
    let mut rows = Vec::new();
    for &seed in seeds {
        let r = run_e2_verify_first_seed(seed, n_tasks, &OOB_LIB, depth);
        let mut ratios = r.ratios.clone();
        let med = median(&mut ratios);
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"closed\":{},\"n_ratios\":{},\"median_ratio\":{med:.6},\"false_act\":{},\"yoked_bad\":{}}}",
            r.closed,
            r.ratios.len(),
            r.false_act,
            r.yoked_bad_act
        ));
        reps.push(r);
    }

    let v = e2_sonda_verdict(&reps);
    let mut all: Vec<f64> = reps.iter().flat_map(|r| r.ratios.clone()).collect();
    let med = median(&mut all);
    let fa: usize = reps.iter().map(|r| r.false_act).sum();
    let yoked: usize = reps.iter().map(|r| r.yoked_bad_act).sum();
    // Controlo OOF: yoked_bad deve ser 0 para GO (já incluso em e2 se fa>0).
    let final_v = if yoked > 0 && v == SondaVerdict::Go {
        SondaVerdict::Nogo
    } else {
        v
    };

    let body = format!(
        "{{\n  \"schema\":\"aether.e2_oof_verify_first/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"mediana_ratio\":{:.6},\n  \"piso\":1.30,\n  \"false_act\":{},\n  \"yoked_oof_bad\":{},\n  \"antes_oob03_e2_mediana\":0.976744,\n  \"metric\":\"verify_first_cost_1_if_fits_iso\",\n  \"no_conf_remix\":true,\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        final_v.as_str(),
        med,
        fa,
        yoked,
        rows.join(",")
    );
    std::fs::write("data/e2_oof_verify_first_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!(
        "e2_oof_verify_first {} mediana={:.4} fa={} yoked_oof={}",
        final_v.as_str(),
        med,
        fa,
        yoked
    );
}
