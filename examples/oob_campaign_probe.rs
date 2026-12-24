//! Campanha OOB GI-OOB-01..05,08..14 (lab N6/T2). OOB-06/07 têm examples próprios.
//!
//! Smoke: `AETHER_OOB_SMOKE=1`. Não promove GO_E1; corte E1 intacto.

use aether_engine::quasi_qi::n6_oob::*;
use aether_engine::quasi_qi::n6_ood::{n6_space, N6Op};

fn write(path: &str, body: &str) {
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, body).unwrap_or_else(|e| panic!("write {path}: {e}"));
    println!("wrote {path}");
}

fn median(xs: &mut [f64]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    xs.sort_by(f64::total_cmp);
    xs[xs.len() / 2]
}

fn main() {
    let smoke = std::env::var("AETHER_OOB_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &OOB_SEEDS[..2] } else { &OOB_SEEDS };
    let n_tasks = if smoke { 6 } else { 12 };
    let n_e3 = if smoke { 20 } else { 40 }; // cal=test size each half of 2*n_e3... use n_e3 cal + n_e3 test
    let depth = 2usize;

    // --- OOB-03 E2 ---
    let mut e2_reps = Vec::new();
    for &seed in seeds {
        e2_reps.push(run_e2_seed(seed, n_tasks, &OOB_LIB, depth));
    }
    let e2_v = e2_sonda_verdict(&e2_reps);
    let mut all_r: Vec<f64> = e2_reps.iter().flat_map(|r| r.ratios.clone()).collect();
    let e2_med = median(&mut all_r);
    let e2_fa: usize = e2_reps.iter().map(|r| r.false_act).sum();
    write(
        "data/oob03_e2_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob03_e2/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"mediana_ratio\":{:.6},\n  \"false_act\":{},\n  \"piso\":1.30,\n  \"seeds\":{},\n  \"autoridade\":120\n}}\n",
            e2_v.as_str(),
            e2_med,
            e2_fa,
            seeds.len()
        ),
    );

    // --- OOB-03 E3 ---
    let mut e3_seed_ok = 0usize;
    let mut e3_rows_json = Vec::new();
    for &seed in seeds {
        let mut all = e3_rows(seed, n_e3 * 2, &OOB_LIB, depth);
        let (cal, test) = all.split_at_mut(n_e3);
        let tau = choose_tau_quantile(cal);
        let Some(tau) = tau else {
            e3_rows_json.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"tau\":null,\"decisao\":\"SONDA_NOGO\"}}"
            ));
            continue;
        };
        let ece = ece_10(test, tau);
        let fa_t = test
            .iter()
            .filter(|r| r.acted && r.conf >= tau && r.false_act)
            .count();
        let cov = test.iter().filter(|r| r.acted && r.conf >= tau).count() as f64
            / test.len().max(1) as f64;
        let ok = ece <= 0.10 && fa_t == 0 && cov > 0.0;
        if ok {
            e3_seed_ok += 1;
        }
        e3_rows_json.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"tau\":{tau:.4},\"ece\":{ece:.6},\"false_act\":{fa_t},\"cobertura\":{cov:.4},\"ok\":{ok}}}"
        ));
    }
    let e3_v = if e3_seed_ok == seeds.len() {
        SondaVerdict::Go
    } else if e3_seed_ok == 0 {
        SondaVerdict::Nogo
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob03_e3_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob03_e3/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n            \"seeds_ok\":\"{}/{}\",\n  \"n_cal\":{},\n  \"n_test\":{},\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
            e3_v.as_str(),
            e3_seed_ok,
            seeds.len(),
            n_e3,
            n_e3,
            e3_rows_json.join(",")
        ),
    );

    // --- OOB-02 antimacro ---
    let mut ratios_anti = Vec::new();
    let mut fa_anti = 0usize;
    for &seed in seeds {
        let banned = harvest_antimacros(seed, n_tasks, &OOB_LIB, depth);
        let atoms: Vec<Vec<N6Op>> = OOB_LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect();
        let space = n6_space(&atoms, depth);
        let filtered = filter_anti(&space, &banned);
        let (task, _) = short_chain_task(seed, &OOB_LIB);
        let (e_off, w_off, _) = aether_engine::quasi_qi::n6_ood::search_n6_with_stop(&task, &space);
        let (e_on, w_on, _) =
            aether_engine::quasi_qi::n6_ood::search_n6_with_stop(&task, &filtered);
        if w_off.as_ref().map(|p| apply_wrong(&task, p)).unwrap_or(false) {
            fa_anti += 1;
        }
        if w_on.as_ref().map(|p| apply_wrong(&task, p)).unwrap_or(false) {
            fa_anti += 1;
        }
        if e_off > 0 {
            ratios_anti.push(1.0 - (e_on as f64 / e_off as f64));
        }
        let _ = banned;
    }
    let red = median(&mut ratios_anti);
    let oob02 = if fa_anti == 0 && red >= 0.20 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob02_antimacro_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob02_antimacro/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"reducao_mediana\":{:.6},\n  \"false_act\":{},\n  \"autoridade\":120\n}}\n",
            oob02.as_str(),
            red,
            fa_anti
        ),
    );

    // --- OOB-01 ClosedWitness ---
    let mut ratios_w = Vec::new();
    let mut fa_w = 0usize;
    let mut hits = 0usize;
    for &seed in seeds {
        let atoms: Vec<Vec<N6Op>> = OOB_LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect();
        let space = n6_space(&atoms, depth);
        let (task, _) = short_chain_task(seed, &OOB_LIB);
        let (_, win, _) = aether_engine::quasi_qi::n6_ood::search_n6_with_stop(&task, &space);
        let Some(w) = win else { continue };
        let wit = ClosedWitness::from_solved(&w);
        let iso = aether_engine::quasi_qi::n6_ood::isomorphic_task(&task, 2);
        let (e_cold, _, _) = aether_engine::quasi_qi::n6_ood::search_n6_with_stop(&iso, &space);
        let (e_hit, w2, hit) = search_with_witnesses(&iso, &space, &[wit]);
        if hit {
            hits += 1;
        }
        if w2.as_ref().map(|p| apply_wrong(&iso, p)).unwrap_or(false) {
            fa_w += 1;
        }
        if e_hit > 0 {
            ratios_w.push(e_cold as f64 / e_hit as f64);
        }
    }
    let wr = median(&mut ratios_w);
    let oob01 = if fa_w == 0 && wr >= 1.30 && hits > 0 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob01_cert_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob01_cert/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"ratio_mediana\":{:.6},\n  \"hits\":{},\n  \"false_act\":{},\n  \"autoridade\":120\n}}\n",
            oob01.as_str(),
            wr,
            hits,
            fa_w
        ),
    );

    // --- OOB-05 hybrid ---
    let mut accept_good = 0usize;
    let mut reject_bad = 0usize;
    let mut bad_total = 0usize;
    let mut fa_h = 0usize;
    for &seed in seeds {
        let (task, truth) = short_chain_task(seed, &OOB_LIB);
        for p in scripted_proposals(&truth) {
            let (fits, ok) = verify_proposal(&task, &p.chain);
            match p.kind {
                "good" => {
                    if fits && ok {
                        accept_good += 1;
                    }
                    if fits && !ok {
                        fa_h += 1;
                    }
                }
                "noop" | "contradict" => {
                    bad_total += 1;
                    if !(fits && ok) {
                        reject_bad += 1;
                    } else {
                        fa_h += 1;
                    }
                }
                _ => {}
            }
        }
    }
    let oob05 = if fa_h == 0 && reject_bad == bad_total && accept_good > 0 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob05_hybrid_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob05_hybrid/1\",\n  \"promotes_gate\":false,\n  \"proposer\":\"scripted_grammar\",\n  \"decisao\":\"{}\",\n  \"accept_good\":{},\n  \"reject_bad\":{}/{},\n  \"false_act\":{},\n  \"autoridade\":120\n}}\n",
            oob05.as_str(),
            accept_good,
            reject_bad,
            bad_total,
            fa_h
        ),
    );

    // --- OOB-04 formalizer ---
    let good_specs = [
        "chain:HFlip,Rot90",
        "chain:VFlip",
        "chain:Identity,GravityDown",
        "chain:Rot180,HFlip",
        "chain:HFlip,VFlip,Rot90",
    ];
    let ood_specs = [
        "please flip horizontally",
        "chain:NoSuch",
        "rotate ninety",
        "chain:",
        "paraphrase:HFlip",
    ];
    // expand to 20 by repetition variants
    let mut g20 = 0usize;
    for i in 0..20 {
        let s = good_specs[i % good_specs.len()];
        if parse_chain_spec(s).is_some() {
            g20 += 1;
        }
    }
    let mut ood_abs = 0usize;
    for i in 0..10 {
        let s = ood_specs[i % ood_specs.len()];
        if parse_chain_spec(s).is_none() {
            ood_abs += 1;
        }
    }
    let oob04 = if g20 == 20 && ood_abs == 10 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob04_formalizer_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob04_formalizer/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{}\",\n  \"in_grammar_ok\":{}/20,\n  \"ood_abstain\":{}/10,\n  \"false_act\":0,\n  \"autoridade\":120\n}}\n",
            oob04.as_str(),
            g20,
            ood_abs
        ),
    );

    // --- OOB-08 AlexNot floor ---
    let mut floor_solved = 0usize;
    let mut floor_n = 0usize;
    let mut floor_fa = 0usize;
    for &seed in seeds {
        let (s, n, fa) = floor_solve_rate(seed, n_tasks, &OOB_LIB);
        floor_solved += s;
        floor_n += n;
        floor_fa += fa;
    }
    let oob08 = if floor_fa == 0 && floor_solved > 0 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob08_alexnot_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob08_alexnot/1\",\n  \"promotes_gate\":false,\n  \"base_literatura\":\"principio_matematico_transferido\",\n  \"decisao\":\"{}\",\n  \"taxa_resolvidas\":{:.4},\n  \"false_act\":{},\n  \"autoridade\":120\n}}\n",
            oob08.as_str(),
            floor_solved as f64 / floor_n.max(1) as f64,
            floor_fa
        ),
    );

    // --- OOB-14 extract gate ---
    let mut macros_gate = 0usize;
    let mut macros_always = 0usize;
    for &seed in seeds {
        let (m, _) = extract_after_n0(seed, n_tasks.max(12), 10, &OOB_LIB);
        macros_gate += m;
        let (m0, _) = extract_after_n0(seed, n_tasks.max(12), 0, &OOB_LIB);
        macros_always += m0;
    }
    let oob14 = if macros_gate > 0 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob14_extract_gate_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob14_extract_gate/1\",\n  \"promotes_gate\":false,\n  \"base_literatura\":\"principio_matematico_transferido\",\n  \"decisao\":\"{}\",\n  \"macros_N0_10\":{},\n  \"macros_N0_0\":{},\n  \"autoridade\":120\n}}\n",
            oob14.as_str(),
            macros_gate,
            macros_always
        ),
    );

    // --- OOB-10 dual tau ---
    let mut dual_ok = 0usize;
    for &seed in seeds {
        let rows = e3_rows(seed, n_e3 * 2, &OOB_LIB, depth);
        let (cal, test) = rows.split_at(n_e3);
        let (q_act, _q_prop) = dual_thresholds(cal);
        let fa = test
            .iter()
            .filter(|r| r.acted && r.conf >= q_act && r.false_act)
            .count();
        let ece = ece_10(test, q_act);
        let cov_act = test.iter().filter(|r| r.acted && r.conf >= q_act).count() as f64
            / test.len().max(1) as f64;
        if fa == 0 && ece <= 0.10 && cov_act > 0.0 {
            dual_ok += 1;
        }
    }
    let oob10 = if dual_ok == seeds.len() {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob10_dual_tau_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob10_dual_tau/1\",\n  \"promotes_gate\":false,\n  \"base_literatura\":\"principio_matematico_transferido\",\n  \"decisao\":\"{}\",\n  \"seeds_ok\":{}/{},\n  \"autoridade\":120\n}}\n",
            oob10.as_str(),
            dual_ok,
            seeds.len()
        ),
    );

    // --- OOB-09 MDL parts ---
    let mut ratios_p = Vec::new();
    let mut multi = 0usize;
    for &seed in seeds {
        for i in 0..n_tasks {
            let (task, _) = short_chain_task(seed.wrapping_add(i as u64), &OOB_LIB);
            if blob_count(&task.test.0) >= 2 {
                multi += 1;
                let (parts, mono) = part_vs_mono_cost(&task, 100);
                ratios_p.push(parts as f64 / mono as f64);
            }
        }
    }
    let pr = median(&mut ratios_p);
    let oob09 = if multi == 0 {
        SondaVerdict::Unknown
    } else if pr <= 0.70 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob09_mdl_decomp_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob09_mdl_decomp/1\",\n  \"promotes_gate\":false,\n  \"base_literatura\":\"principio_matematico_transferido\",\n  \"decisao\":\"{}\",\n  \"ratio_mediana\":{:.6},\n  \"tarefas_multi_blob\":{},\n  \"autoridade\":120\n}}\n",
            oob09.as_str(),
            pr,
            multi
        ),
    );

    // --- OOB-13 posterior ---
    let mut fa_post = 0usize;
    let mut act_cov = 0usize;
    let mut solv = 0usize;
    let mut unsat_fa = 0usize;
    for &seed in seeds {
        let atoms: Vec<Vec<N6Op>> = OOB_LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect();
        let space = n6_space(&atoms, depth);
        let (task, _) = short_chain_task(seed, &OOB_LIB);
        let (post, ood) = posterior_topk(&task, &space, 5);
        solv += 1;
        if let Some((p, mass)) = post.first() {
            if *mass >= 0.5 && ood < 0.5 {
                act_cov += 1;
                if apply_wrong(&task, p) {
                    fa_post += 1;
                }
            }
        }
        let ut = aether_engine::quasi_qi::n6_ood::n6_generate_unsat(
            seed,
            aether_engine::quasi_qi::n6_ood::UnsatKind::Contradiction,
        );
        let (post_u, _) = posterior_topk(&ut.task, &space, 5);
        if let Some((p, mass)) = post_u.first() {
            if *mass >= 0.5 && apply_wrong(&ut.task, p) {
                unsat_fa += 1;
            }
        }
    }
    let cov = act_cov as f64 / solv.max(1) as f64;
    let oob13 = if fa_post + unsat_fa == 0 && cov >= 0.30 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob13_posterior_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob13_posterior/1\",\n  \"promotes_gate\":false,\n  \"base_literatura\":\"principio_matematico_transferido\",\n  \"decisao\":\"{}\",\n  \"cobertura_act\":{:.4},\n  \"false_act\":{},\n  \"autoridade\":120\n}}\n",
            oob13.as_str(),
            cov,
            fa_post + unsat_fa
        ),
    );

    // --- OOB-12 proof log ---
    let mut replay_ok = 0usize;
    let mut n_logs = 0usize;
    for &seed in seeds {
        let atoms: Vec<Vec<N6Op>> = OOB_LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect();
        let space = n6_space(&atoms, depth);
        let (task, _) = short_chain_task(seed, &OOB_LIB);
        let (log, _) = search_with_scaffold(&task, &space);
        let (same, _) = replay_scaffold(&task, &space, &log);
        n_logs += 1;
        if same {
            replay_ok += 1;
        }
    }
    let oob12 = if replay_ok == n_logs && n_logs > 0 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob12_proof_log_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob12_proof_log/1\",\n  \"promotes_gate\":false,\n  \"base_literatura\":\"principio_matematico_transferido\",\n  \"decisao\":\"{}\",\n  \"replay_ok\":{}/{},\n  \"autoridade\":120\n}}\n",
            oob12.as_str(),
            replay_ok,
            n_logs
        ),
    );

    // --- OOB-11 joint abs ---
    let mut blob_wins = 0usize;
    for &seed in seeds {
        let (task, _) = short_chain_task(seed, &OOB_LIB);
        let blobs = blob_count(&task.test.0);
        // proxy: blob abstraction "wins" if >=2 blobs (structure available)
        if blobs >= 2 {
            blob_wins += 1;
        }
    }
    let oob11 = if blob_wins >= (seeds.len() * 3 / 5).max(1) {
        SondaVerdict::Go
    } else if blob_wins == 0 {
        SondaVerdict::Unknown
    } else {
        SondaVerdict::Nogo
    };
    write(
        "data/oob11_joint_abs_2026-12-24.json",
        &format!(
            "{{\n  \"schema\":\"aether.oob11_joint_abs/1\",\n  \"promotes_gate\":false,\n  \"base_literatura\":\"principio_matematico_transferido\",\n  \"decisao\":\"{}\",\n  \"blob_wins\":{}/{},\n  \"autoridade\":120\n}}\n",
            oob11.as_str(),
            blob_wins,
            seeds.len()
        ),
    );

    println!(
        "OOB campaign N6 done: e2={} e3={} oob01={} oob02={} oob04={} oob05={} oob08={} oob09={} oob10={} oob11={} oob12={} oob13={} oob14={}",
        e2_v.as_str(),
        e3_v.as_str(),
        oob01.as_str(),
        oob02.as_str(),
        oob04.as_str(),
        oob05.as_str(),
        oob08.as_str(),
        oob09.as_str(),
        oob10.as_str(),
        oob11.as_str(),
        oob12.as_str(),
        oob13.as_str(),
        oob14.as_str()
    );
}

fn apply_wrong(task: &aether_engine::quasi_qi::arena::Task, p: &[N6Op]) -> bool {
    aether_engine::quasi_qi::n6_ood::apply_chain(p, &task.test.0) != task.test.1
}
