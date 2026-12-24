//! Cascata A — borda E2E: parse + verify + conf real + dual-τ + margin→Propose.
//!
//! Pré-reg: docs/W31_CASCADE_A_BORDA_PREREG_2026-12-24.md
//! Artefato: data/cascade_a_borda_2026-12-24.json

use aether_engine::quasi_qi::arena::Transform;
use aether_engine::quasi_qi::n6_oob::*;
use aether_engine::quasi_qi::n6_ood::{apply_chain, n6_space, N6Op};

const SEEDS: [u64; 5] = [
    0x4E36_0A01,
    0x4E36_0A02,
    0x4E36_0A03,
    0x4E36_0A04,
    0x4E36_0A05,
];

const OOD: [&str; 10] = [
    "please flip the grid horizontally",
    "chain:",
    "chain:FooBar",
    "rotacione 90 graus",
    "identity then gravity",
    "chain:HFlip,",
    "JSON{\"op\":\"HFlip\"}",
    "   ",
    "chain:HFlip;Rot90",
    "paraphrase: mirror left-right then rotate",
];

fn op_name(t: Transform) -> &'static str {
    match t {
        Transform::Identity => "Identity",
        Transform::HFlip => "HFlip",
        Transform::VFlip => "VFlip",
        Transform::Rot90 => "Rot90",
        Transform::Rot180 => "Rot180",
        Transform::GravityDown => "GravityDown",
        _ => "Identity",
    }
}

fn chain_spec(chain: &[N6Op]) -> String {
    let parts: Vec<&str> = chain
        .iter()
        .filter_map(|op| match op {
            N6Op::N5(t) => Some(op_name(*t)),
            _ => None,
        })
        .collect();
    format!("chain:{}", parts.join(","))
}

/// Postura Cascata A: dual-τ + margin set→Propose. 0=Abstain 1=Propose 2=Act.
fn posture_a(dec: &N6ConfDecision, q_act: f64, q_prop: f64, verify_ok: bool) -> u8 {
    if !verify_ok || !dec.has_pred() {
        return 0;
    }
    let mut p = dec.dual_posture(q_act, q_prop);
    if p == 2 && dec.margin < 0.80 {
        p = 1; // prediction set → Propose
    }
    p
}

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    let n_in = if smoke { 8 } else { 20 };
    let depth = 2usize;
    let atoms: Vec<Vec<N6Op>> = OOB_LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect();
    let space = n6_space(&atoms, depth);

    let mut seed_ok = 0usize;
    let mut rows = Vec::new();
    let mut total_act = 0usize;
    let mut total_propose = 0usize;
    let mut total_abstain = 0usize;
    let mut total_fa = 0usize;
    let mut ood_act = 0usize;
    let mut parse_fail = 0usize;
    let mut reject_fail = 0usize;
    let mut ece_acc = 0.0f64;
    let mut ece_n = 0usize;

    for &seed in seeds {
        // Calibração dual-τ em C (e3_rows), nunca max(erro).
        let cal_n = if smoke { 10 } else { 40 };
        let cal = e3_rows(seed, cal_n, &OOB_LIB, depth);
        let (q_act, q_prop) = dual_thresholds(&cal);

        let mut acts = 0usize;
        let mut proposes = 0usize;
        let mut abstains = 0usize;
        let mut fa = 0usize;
        let mut parse_ok = 0usize;
        let mut confs: Vec<(f64, bool)> = Vec::new(); // (conf, correct) só Act

        for i in 0..n_in {
            let (task, truth) = short_chain_task(seed.wrapping_add(i as u64 * 31), &OOB_LIB);
            let spec = chain_spec(&truth);
            let parsed = match parse_chain_spec(&spec) {
                Some(p) => {
                    parse_ok += 1;
                    p
                }
                None => {
                    parse_fail += 1;
                    continue;
                }
            };
            let (fits, ok_test) = verify_proposal(&task, &parsed);
            let dec = n6_ranked_output_groups(&task, &space);
            let post = posture_a(&dec, q_act, q_prop, fits);
            match post {
                2 => {
                    acts += 1;
                    let correct = ok_test
                        && dec
                            .top_chain()
                            .map(|p| apply_chain(p, &task.test.0) == task.test.1)
                            .unwrap_or(false);
                    if !correct {
                        fa += 1;
                    }
                    confs.push((dec.conf, correct));
                }
                1 => proposes += 1,
                _ => abstains += 1,
            }
        }

        // OOD: parse None → Abstain; Act proibido.
        let mut ood_abs = 0usize;
        let mut ood_bad = 0usize;
        for s in &OOD {
            match parse_chain_spec(s) {
                None => ood_abs += 1,
                Some(_) => ood_bad += 1,
            }
        }
        ood_act += ood_bad;

        // Reject noop/contradict via scripted_proposals.
        let (task0, truth0) = short_chain_task(seed.wrapping_add(99), &OOB_LIB);
        let mut rej_ok = 0usize;
        let mut rej_n = 0usize;
        for p in scripted_proposals(&truth0) {
            if p.kind == "good" {
                continue;
            }
            rej_n += 1;
            let (fits, ok) = verify_proposal(&task0, &p.chain);
            if !fits || !ok {
                rej_ok += 1;
            } else {
                reject_fail += 1;
            }
        }

        // ECE 10 bins só nas Act desta seed.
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
        ece_acc += ece;
        ece_n += 1;

        let seed_pass = parse_ok == n_in
            && acts >= 1
            && fa == 0
            && ood_bad == 0
            && ood_abs == OOD.len()
            && rej_ok == rej_n
            && ece <= 0.10;
        if seed_pass {
            seed_ok += 1;
        }
        total_act += acts;
        total_propose += proposes;
        total_abstain += abstains;
        total_fa += fa;

        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"q_act\":{q_act:.4},\"q_prop\":{q_prop:.4},\"parse_ok\":{parse_ok},\"n_in\":{n_in},\"act\":{acts},\"propose\":{proposes},\"abstain\":{abstains},\"false_act\":{fa},\"ood_abstain\":{ood_abs},\"ood_act\":{ood_bad},\"reject_ok\":{rej_ok},\"reject_n\":{rej_n},\"ece_act\":{ece:.6},\"ok\":{seed_pass}}}"
        ));
    }

    let mean_ece = if ece_n > 0 {
        ece_acc / ece_n as f64
    } else {
        1.0
    };
    let all_ok = seed_ok == seeds.len()
        && total_fa == 0
        && ood_act == 0
        && parse_fail == 0
        && reject_fail == 0
        && mean_ece <= 0.10
        && total_act >= 1;
    let verdict = if all_ok {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };

    let body = format!(
        "{{\n  \"schema\":\"aether.cascade_a_borda/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"seeds_ok\":\"{}/{}\",\n  \"posture_counts\":{{\"act\":{},\"propose\":{},\"abstain\":{}}},\n  \"false_act\":{},\n  \"ood_act\":{},\n  \"parse_fail\":{},\n  \"reject_fail\":{},\n  \"ece_act_mean\":{:.6},\n  \"donor_auth\":96,\n  \"verify_auth\":120,\n  \"web_principle\":\"dual_tau_static+margin_set_propose+verify\",\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        verdict.as_str(),
        seed_ok,
        seeds.len(),
        total_act,
        total_propose,
        total_abstain,
        total_fa,
        ood_act,
        parse_fail,
        reject_fail,
        mean_ece,
        rows.join(",")
    );
    std::fs::write("data/cascade_a_borda_2026-12-24.json", &body)
        .unwrap_or_else(|e| panic!("write: {e}"));
    println!(
        "cascade_a {} seeds_ok={}/{} act={} propose={} fa={} ood_act={}",
        verdict.as_str(),
        seed_ok,
        seeds.len(),
        total_act,
        total_propose,
        total_fa,
        ood_act
    );
}
