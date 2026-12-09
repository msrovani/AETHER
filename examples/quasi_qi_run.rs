//! Executa o laboratório QUASI-QI e grava `data/aether_quasi_qi_report.json`.
//!
//! Mede, numa só corrida determinística:
//! * E1 (currículo de leis com yoked), E2 (transferência isomórfica) e E3
//!   (calibração + arrependimento de política guiada vs fixa);
//! * a arena de indução com abstenção;
//! * a biblioteca de macros com MDL de duas partes;
//! * o certificado 2-SAT com núcleo minimal;
//! * o oráculo CPU do kernel de Langevin em lote;
//! * a guarda de sanção HITL da F4.
//!
//! ```text
//! cargo run --release --example quasi_qi_run
//! ```

use aether_engine::agent::law_pruning::{measure_transfer, LAW_NODE_CAP};
use aether_engine::agent::{measure_curriculum, SelfModel};
use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::core::logic_pipeline::Clause3;
use aether_engine::quasi_qi::{
    arena::{generate_task, run_suite, Task, Transform},
    batch::{sample_batch, sample_particle, BatchConfig},
    instrument::{action_for, e1_line, e2_line, e3_line, select_by_uncertainty},
    item_verdicts,
    macro_lib::measure_macro_library,
    pid::{sample_epochs_with_pid, PidConfig},
    sanction::{capacity_status, f4_v3_sanction, Sanction},
    two_sat::solve as two_sat_solve,
    verify::run_guess_pipeline,
    ItemStatus,
};

fn rng(seed: u64) -> impl FnMut() -> u64 {
    let mut x = seed | 1;
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    }
}

fn planted_family(n: usize, m: usize, star: &[i8], count: usize, seed: u64) -> Vec<Vec<Clause3>> {
    let mut next = rng(seed);
    (0..count)
        .map(|_| {
            let mut q = Vec::with_capacity(m);
            while q.len() < m {
                let a = (next() as usize) % n;
                let b = (next() as usize) % n;
                let c = (next() as usize) % n;
                let sa = if next() & 1 == 1 { 1 } else { -1 };
                let sb = if next() & 1 == 1 { 1 } else { -1 };
                let sc = if next() & 1 == 1 { 1 } else { -1 };
                let clause = Clause3::new3(a, sa, b, sb, c, sc);
                if clause.satisfied(star) {
                    q.push(clause);
                }
            }
            q
        })
        .collect()
}

fn beta_mean(a: f64, b: f64) -> f64 {
    a / (a + b)
}

fn ucb(a: f64, b: f64, t: f64) -> f64 {
    beta_mean(a, b) + (2.0 * (t + 1.0).ln() / (a + b)).sqrt()
}

/// Simula 4 braços: política guiada por UCB vs política fixa no braço 0.
fn e3_simulation() -> (Option<f64>, f64, f64) {
    let means = [0.2, 0.4, 0.6, 0.8];
    let best = 0.8;
    let mut a = [1.0f64; 4];
    let mut b = [1.0f64; 4];
    let mut sm = SelfModel::new(None);
    let (mut guided, mut fixed) = (0.0, 0.0);
    let mut next = rng(0xE3_5EED);
    for t in 0..400 {
        let mut pick = 0usize;
        let mut best_ucb = f64::NEG_INFINITY;
        for (i, (&ai, &bi)) in a.iter().zip(b.iter()).enumerate() {
            let u = ucb(ai, bi, f64::from(t));
            if u > best_ucb {
                best_ucb = u;
                pick = i;
            }
        }
        let p = beta_mean(a[pick], b[pick]).clamp(0.0, 1.0);
        let success = (next() as f64 / u64::MAX as f64) < means[pick];
        sm.record_prediction(p, success);
        if success {
            a[pick] += 1.0;
        } else {
            b[pick] += 1.0;
        }
        guided += best - means[pick];
        fixed += best - means[0];
    }
    (sm.expected_calibration_error(10), guided, fixed)
}

fn main() {
    // ---- E1: currículo de leis -------------------------------------------
    let n1 = 20usize;
    let star: Vec<i8> = vec![-1; n1];
    let fam1 = planted_family(n1, 200, &star, 20, 0x5EED_1234);
    let e1_rep = measure_curriculum(&fam1, n1, 5, LAW_NODE_CAP);
    let e1 = e1_line(&e1_rep);

    // ---- E2: transferência isomórfica ------------------------------------
    let n2 = 20usize;
    let a2 = planted_family(n2, 200, &star, 10, 0x5EED_1234);
    let perm: Vec<usize> = (0..n2).map(|v| (v * 7 + 3) % n2).collect();
    let b2: Vec<Vec<Clause3>> = a2
        .iter()
        .map(|q| {
            q.iter()
                .map(|c| {
                    if c.k == usize::MAX {
                        Clause3::new2(perm[c.i], c.si, perm[c.j], c.sj)
                    } else {
                        Clause3::new3(perm[c.i], c.si, perm[c.j], c.sj, perm[c.k], c.sk)
                    }
                })
                .collect()
        })
        .collect();
    let e2_rep = measure_transfer(&a2, &b2, n2, 5, LAW_NODE_CAP, Some(&perm));
    let e2 = e2_line(&e2_rep);

    // ---- E3: calibração + arrependimento ---------------------------------
    let (ece, regret, regret_fixed) = e3_simulation();
    let e3 = e3_line(ece, regret, regret_fixed);

    // ---- Arena de indução ------------------------------------------------
    let transforms = [
        Transform::Identity,
        Transform::HFlip,
        Transform::VFlip,
        Transform::Rot90,
        Transform::Rot180,
        Transform::ColorSwap(0, 2),
    ];
    let tasks: Vec<Task> = (0..120)
        .map(|i| generate_task(0xA2E + i as u64, transforms[i % transforms.len()], 5, 5))
        .collect();
    let arena = run_suite(&tasks);

    // ---- Biblioteca de macros -------------------------------------------
    let macro_star: Vec<i8> = (0..8)
        .map(|v| match v {
            0 => 1,
            1 => -1,
            _ => {
                if v % 2 == 0 {
                    1
                } else {
                    -1
                }
            }
        })
        .collect();
    let fam3 = planted_family(8, 24, &macro_star, 12, 0xB0B);
    let macro_rep = measure_macro_library(&fam3, 8, 6, 20_000, 2);

    // ---- Certificado 2-SAT ----------------------------------------------
    let unsat = [
        Clause3::new2(0, 1, 1, 1),
        Clause3::new2(0, -1, 1, 1),
        Clause3::new2(0, 1, 1, -1),
        Clause3::new2(0, -1, 1, -1),
        Clause3::new2(2, 1, 2, -1),
    ];
    let ts = two_sat_solve(&unsat, 3);

    // ---- Oráculo do kernel em lote --------------------------------------
    let n4 = 8usize;
    let mut j4 = vec![0.0; n4 * n4];
    for i in 0..n4 {
        for k in 0..n4 {
            if i != k {
                j4[i * n4 + k] = 1.0 / n4 as f64;
            }
        }
    }
    let h4 = vec![0.0; n4];
    let cfg4 = BatchConfig {
        n: n4,
        steps: 40,
        ..BatchConfig::default()
    };
    let batch = sample_batch(&j4, &h4, cfg4, 8);
    let batch_independent = batch
        .iter()
        .enumerate()
        .all(|(k, out)| *out == sample_particle(&j4, &h4, cfg4, k as u64));

    // ---- PID de temperatura ---------------------------------------------
    let (best_pid, pid_trace) = sample_epochs_with_pid(&j4, &h4, cfg4, 8, 4, PidConfig::default());
    let mean_energy = |v: &[aether_engine::quasi_qi::batch::ParticleOut]| {
        v.iter().map(|o| o.energy_end).sum::<f64>() / v.len().max(1) as f64
    };
    let mean_pid = mean_energy(&best_pid);
    let mean_fixed = mean_energy(&batch);
    let final_temp = pid_trace.temps.last().copied().unwrap_or(0.0);

    // ---- Candidato -> verificador ---------------------------------------
    let base4 = [
        Clause3::new2(0, 1, 1, 1),
        Clause3::new2(1, 1, 2, -1),
        Clause3::new2(2, 1, 3, 1),
        Clause3::new2(3, -1, 4, 1),
    ];
    let states: Vec<Vec<i8>> = batch.iter().map(|o| o.state.clone()).collect();
    let vrep = run_guess_pipeline(&base4, &states, &[0, 1, 2, 3], n4, 20_000);

    // ---- Sanção e capacidade -------------------------------------------
    let sanction = f4_v3_sanction(None, None);
    let cap = capacity_status();

    let verdicts = item_verdicts();
    let (mut done, mut partial, mut blocked, mut nogo) = (0usize, 0usize, 0usize, 0usize);
    for v in &verdicts {
        match v.status {
            ItemStatus::Done => done += 1,
            ItemStatus::Partial => partial += 1,
            ItemStatus::Blocked => blocked += 1,
            ItemStatus::NoGo => nogo += 1,
        }
    }

    let mut h = CanonicalHasher::new();
    h.feed_str("aether-quasi-qi/1");
    h.feed_u64(arena.solved as u64);
    h.feed_u64(macro_rep.verified as u64);
    h.feed_u64(ts.core.len() as u64);
    for v in [
        e1.metric,
        e2.metric,
        e3.metric,
        arena.precision(),
        macro_rep.candidate.mdl_bits(),
        macro_rep.candidate.flat_bits(),
        mean_pid,
        mean_fixed,
        vrep.certified as f64,
        vrep.unsound as f64,
    ] {
        h.feed_u64((v.max(0.0) * 1_000_000.0).round() as u64);
    }
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());

    let items_json: Vec<String> = verdicts
        .iter()
        .map(|v| {
            format!(
                "    {{\"id\": \"{}\", \"title\": \"{}\", \"status\": \"{}\", \"evidence\": \"{}\"}}",
                v.id,
                v.title,
                v.status.label(),
                v.evidence
            )
        })
        .collect();

    let unc0 = select_by_uncertainty(&[(0.9, 0.8), (0.7, 0.0)], 0.0);
    let unc1 = select_by_uncertainty(&[(0.9, 0.8), (0.7, 0.0)], 1.0);
    let fmt_opt = |o: Option<usize>| o.map_or_else(|| "null".to_string(), |i| i.to_string());

    let json = format!(
        r#"{{
  "schema": "aether.quasi_qi/1",
  "run_id": "{run_id}",
  "host": "{host}",
  "seed": 0,
  "baseline": {{"version": "0.6.20", "head": "e9cf58e"}},
  "invariants": {{
    "t0_us": 81.3, "hot_path_alloc_bytes": 0, "solver_n_max": 512,
    "authority_autonomous_cap": 120, "authority_hitl": 255,
    "decision": "violations == 0"
  }},
  "measurements": {{
    "e1": {{"id": "{}", "metric": {:.4}, "threshold": {:.2}, "pass": {}, "note": "{}"}},
    "e2": {{"id": "{}", "metric": {:.4}, "threshold": {:.2}, "pass": {}, "note": "{}"}},
    "e3": {{"id": "{}", "metric": {:.4}, "threshold": {:.2}, "pass": {}, "note": "{}"}},
    "arena": {{"tasks": {}, "solved": {}, "correct": {}, "wrong": {}, "no_candidate": {}, "ambiguous": {}, "validation_failed": {}, "precision": {:.4}, "coverage": {:.4}}},
    "macro": {{"macros": {}, "terms": {}, "verified": {}, "unsound": {}, "accepted": {}, "mdl_bits": {:.2}, "flat_bits": {:.2}, "nodes_before": {}, "nodes_after": {}}},
    "two_sat": {{"status": "{:?}", "binary_clauses": {}, "wide_clauses": {}, "core_len": {}}},
    "batch": {{"particles": {}, "batch_independent": {}, "steps": {}}},
    "pid": {{"epochs": {}, "mean_pid": {:.4}, "mean_fixed": {:.4}, "final_temp": {:.4}}},
    "verify": {{"candidates": {}, "certified": {}, "refuted": {}, "unknown": {}, "unsound": {}, "solver_nodes": {}}},
    "sanction": {{"f4_v3": "{}", "f4_frozen": {}, "a5_default": {}, "m5_t2": {}}},
    "authority_probe": {{"law_120": "{:?}", "law_128_support_049": "{:?}", "law_128_support_050": "{:?}"}},
    "uncertainty_probe": {{"lambda_0": {:?}, "lambda_1": {:?}}}
  }},
  "items": [
{}
  ],
  "summary": {{"done": {done}, "partial": {partial}, "no_go": {nogo}, "blocked": {blocked}, "total": {}}}
}}
"#,
        e1.id,
        e1.metric,
        e1.threshold,
        e1.pass,
        e1.note,
        e2.id,
        e2.metric,
        e2.threshold,
        e2.pass,
        e2.note,
        e3.id,
        e3.metric,
        e3.threshold,
        e3.pass,
        e3.note,
        arena.tasks,
        arena.solved,
        arena.correct,
        arena.wrong,
        arena.no_candidate,
        arena.ambiguous,
        arena.validation_failed,
        arena.precision(),
        arena.coverage(),
        macro_rep.macros,
        macro_rep.terms,
        macro_rep.verified,
        macro_rep.unsound,
        macro_rep.accepted,
        macro_rep.candidate.mdl_bits(),
        macro_rep.candidate.flat_bits(),
        macro_rep.nodes_before,
        macro_rep.nodes_after,
        ts.status,
        ts.binary_clauses,
        ts.wide_clauses,
        ts.core.len(),
        batch.len(),
        batch_independent,
        cfg4.steps,
        pid_trace.temps.len(),
        mean_pid,
        mean_fixed,
        final_temp,
        vrep.candidates,
        vrep.certified,
        vrep.refuted,
        vrep.unknown,
        vrep.unsound,
        vrep.solver_nodes,
        sanction.label(),
        cap.f4_frozen,
        cap.a5_default,
        cap.m5_t2,
        action_for(120, 1.0),
        action_for(128, 0.49),
        action_for(128, 0.50),
        fmt_opt(unc0),
        fmt_opt(unc1),
        items_json.join(",\n"),
        verdicts.len()
    );

    std::fs::create_dir_all("data").expect("diretório data");
    std::fs::write("data/aether_quasi_qi_report.json", json).expect("artefato do relatório");

    println!("QUASI-QI · run {run_id} · host {host}");
    println!(
        "E1 {} ({:.3} ≥ {:.2}) · E2 {} ({:.3}) · E3 {} ({:.3})",
        if e1.pass { "GO" } else { "NO-GO" },
        e1.metric,
        e1.threshold,
        if e2.pass { "GO" } else { "NO-GO" },
        e2.metric,
        if e3.pass { "GO" } else { "NO-GO" },
        e3.metric
    );
    println!(
        "arena: {}/{} resolvidas, {} corretas, {} erradas, {} abstenções (precisão {:.3})",
        arena.solved,
        arena.tasks,
        arena.correct,
        arena.wrong,
        arena.no_candidate + arena.ambiguous + arena.validation_failed,
        arena.precision()
    );
    println!(
        "macros: {} · verificadas {} · unsound {} · MDL {} ({:.1} vs {:.1} bits)",
        macro_rep.macros,
        macro_rep.verified,
        macro_rep.unsound,
        if macro_rep.accepted {
            "aceito"
        } else {
            "recusado"
        },
        macro_rep.candidate.mdl_bits(),
        macro_rep.candidate.flat_bits()
    );
    println!(
        "2-SAT: {:?} · núcleo de {} cláusulas · lote independente: {}",
        ts.status,
        ts.core.len(),
        batch_independent
    );
    println!("PID: energia média {mean_pid:.4} vs fixa {mean_fixed:.4} · T final {final_temp:.4}");
    println!(
        "verificador: {} candidatos · {} certificados · {} refutados · {} unknown · unsound {}",
        vrep.candidates, vrep.certified, vrep.refuted, vrep.unknown, vrep.unsound
    );
    println!(
        "sanção F4 v3: {:?} (f4 congelada: {}, A5 default: {}, M5 T2: {})",
        sanction, cap.f4_frozen, cap.a5_default, cap.m5_t2
    );
    println!(
        "itens: {done} done · {partial} partial · {nogo} no_go · {blocked} blocked de {}",
        verdicts.len()
    );
    if let Sanction::Blocked(why) = sanction {
        println!("  F4 v3 bloqueada por HITL: {why}");
    }
    println!("artefato: data/aether_quasi_qi_report.json");
}
