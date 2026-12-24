//! W-31 (slice E1) — sonda N6 OOF 5 seeds: currículo E1 com braços A0/A1/A2.
//!
//! Saída: `data/n6_oof_probe_2026-12-19_subq.json` (`aether.n6_curriculum/1`).
//! GO de currículo só com 5/5 **e** parecer W-30; E2/E3 ficam `UNKNOWN` neste
//! slice (não medidos ≠ GO).
//!
//! **Nota HITL-E1-1 (2026-12-24):** este probe ainda usa `e1_verdict` legado
//! (ponta-a-ponta / sem A0). Sondas novas devem usar `e1_verdict_seed` +
//! `e1_sonda_verdict` / `e1_product_verdict` (ver `examples/n6_c12_probe.rs`).

use aether_engine::quasi_qi::arena::Transform;
use aether_engine::quasi_qi::n6_ood::{
    e1_curriculum_ramp_bound_with, e1_curriculum_ramp_with, e1_curriculum_with_depth,
    e1_per_task_best_first_diag, e1_per_task_diag_with_bound, e1_per_task_obs_equiv_diag,
    e1_verdict, heldout_vocab, leak, ops_hash, BoundKind, E1Verdict, N6Op, SearchStop,
};

const LIB: [Transform; 12] = [
    Transform::Identity,
    Transform::HFlip,
    Transform::VFlip,
    Transform::Rot90,
    Transform::Rot180,
    Transform::GravityDown,
    Transform::MajorityNeighbor,
    Transform::KeepLargest,
    Transform::CropToContent,
    Transform::Tile2x2,
    Transform::ColorSwap(0, 2),
    Transform::FillEnclosed(1),
];

const TASKS: usize = 50;
const PERIOD: usize = 10;

fn main() {
    let seeds = [
        0x4E36_0001u64,
        0x4E36_0002,
        0x4E36_0003,
        0x4E36_0004,
        0x4E36_0005,
    ];
    let depth: usize = std::env::var("AETHER_N6_DEPTH")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|d| *d >= 1)
        .unwrap_or(3);
    let ramp = std::env::var("AETHER_N6_RAMP").ok().as_deref() == Some("1");
    let train_pairs: usize = std::env::var("AETHER_N6_TRAIN_PAIRS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let val_pairs: usize = std::env::var("AETHER_N6_VAL_PAIRS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    // W-31j: o default deriva da config e NUNCA sobrescreve artefato existente.
    let explicit_out = std::env::var("AETHER_N6_OUT").ok();
    let out_path = explicit_out.clone().unwrap_or_else(|| {
        format!(
            "data/n6_oof_probe_2026-12-19_subq_d{depth}_t{train_pairs}v{val_pairs}_ramp{}.json",
            u8::from(ramp)
        )
    });
    if explicit_out.is_none() && std::path::Path::new(&out_path).exists() {
        panic!("artefato ja existe: {out_path} (defina AETHER_N6_OUT para outro path)");
    }
    // C-05: poda por equivalencia observacional (pre-registro congelado; nao promove N6/E1).
    if std::env::var("AETHER_N6_C05").ok().as_deref() == Some("1") {
        let path = "data/n6_c05_obs_equiv_2026-12-23.json";
        assert!(
            !std::path::Path::new(path).exists(),
            "artefato ja existe: {path}"
        );
        assert!(
            depth == 3 && ramp && train_pairs == 8 && val_pairs == 3,
            "config difere do pre-registro C-05"
        );
        let mut seed_rows: Vec<String> = Vec::new();
        let mut rows: Vec<String> = Vec::new();
        let (mut seeds_g1, mut stop_diff, mut winner_diff, mut false_act) = (0, 0, 0, 0);
        for seed in seeds {
            let diag = e1_per_task_obs_equiv_diag(
                TASKS,
                seed,
                &LIB,
                PERIOD,
                depth,
                train_pairs,
                val_pairs,
            );
            let mut ratios: Vec<f64> = diag
                .iter()
                .map(|d| d.generated_oe as f64 / d.evaluated_exact as f64)
                .collect();
            ratios.sort_by(f64::total_cmp);
            let mediana = ratios[ratios.len() / 2];
            seeds_g1 += usize::from(mediana <= 0.50);
            let s_stop = diag.iter().filter(|d| d.stop_exact != d.stop_oe).count();
            let s_winner = diag.iter().filter(|d| !d.same_winner).count();
            let s_false = diag.iter().filter(|d| d.false_act_oe).count();
            stop_diff += s_stop;
            winner_diff += s_winner;
            false_act += s_false;
            let cert = |stop: SearchStop| usize::from(stop == SearchStop::Certified);
            seed_rows.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"mediana_oe_exato\":{mediana:.6},\"stop_diff\":{s_stop},\"winner_diff\":{s_winner},\"false_act_oe\":{s_false},\"total_exato\":{},\"total_oe\":{},\"total_oe_sem_macros\":{},\"cert_oe\":{},\"cert_oe_sem_macros\":{},\"false_act_sem_macros\":{}}}",
                diag.iter().map(|d| d.evaluated_exact).sum::<usize>(),
                diag.iter().map(|d| d.generated_oe).sum::<usize>(),
                diag.iter().map(|d| d.generated_no_macros).sum::<usize>(),
                diag.iter().map(|d| cert(d.stop_oe)).sum::<usize>(),
                diag.iter().map(|d| cert(d.stop_no_macros)).sum::<usize>(),
                diag.iter().filter(|d| d.false_act_no_macros).count(),
            ));
            for d in &diag {
                rows.push(format!(
                    "{{\"seed\":\"0x{seed:X}\",\"task\":{},\"macros\":{},\"exato\":{},\"oe\":{},\"oe_sem_macros\":{},\"stop_exato\":\"{:?}\",\"stop_oe\":\"{:?}\",\"stop_sem_macros\":\"{:?}\",\"same_winner\":{},\"false_act_oe\":{}}}",
                    d.index,
                    d.macros,
                    d.evaluated_exact,
                    d.generated_oe,
                    d.generated_no_macros,
                    d.stop_exact,
                    d.stop_oe,
                    d.stop_no_macros,
                    d.same_winner,
                    d.false_act_oe
                ));
            }
        }
        let go = seeds_g1 >= 4 && stop_diff == 0 && winner_diff == 0 && false_act == 0;
        let decisao = if go { "GO" } else { "NOGO" };
        let json = format!(
            "{{\n\"schema\":\"aether.n6_curriculum/1\",\n\"probe\":\"n6_c05_obs_equiv\",\n\"pergunta\":\"A poda por equivalencia observacional reduz os candidatos gerados sem mudar parada nem vencedor?\",\n\"hipotese\":\"C-05 pre-registrado md/L3/mcp/1798062035623012\",\n\"medida\":\"candidatos gerados (inclui duplicados descartados) / avaliados pela busca exata\",\n\"artefato\":\"{path}\",\n\"host\":\"msrov Windows UTC-3\",\n\"seed\":\"0x4E360001..0x4E360005\",\n\"versao\":\"0.9.x\",\n\"decisao\":\"{decisao}\",\n\"justificativa\":\"G1 seeds={seeds_g1}/5 stop_diff={stop_diff} winner_diff={winner_diff} false_act={false_act}; nao promove E1/N6\",\n\"autoridade\":120,\n\"config\":{{\"depth\":{depth},\"ramp\":{ramp},\"train_pairs\":{train_pairs},\"val_pairs\":{val_pairs},\"tasks_per_seed\":{TASKS},\"period\":{PERIOD}}},\n\"seeds\":[\n{}\n],\n\"rows\":[\n{}\n]\n}}\n",
            seed_rows.join(",\n"),
            rows.join(",\n")
        );
        std::fs::write(path, json).expect("c05");
        println!("c05: decisao={decisao} seeds_g1={seeds_g1}/5 stop_diff={stop_diff} winner_diff={winner_diff} false_act={false_act}");
        return;
    }
    // C-04: ordem best-first MDL mantendo parada exata (pre-registro congelado; nao promove N6/E1).
    if std::env::var("AETHER_N6_C04").ok().as_deref() == Some("1") {
        let mut seed_rows: Vec<String> = Vec::new();
        let mut seeds_g1 = 0usize;
        let mut false_act_total = 0usize;
        let mut cert_diff_total = 0usize;
        for seed in seeds {
            let diag = e1_per_task_best_first_diag(
                TASKS,
                seed,
                &LIB,
                PERIOD,
                depth,
                train_pairs,
                val_pairs,
            );
            let mut fit_ratios: Vec<f64> = diag
                .iter()
                .filter(|d| d.first_fit_orig > 0)
                .map(|d| d.first_fit_bf as f64 / d.first_fit_orig as f64)
                .collect();
            fit_ratios.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let med_fit = if fit_ratios.is_empty() {
                f64::NAN
            } else {
                fit_ratios[fit_ratios.len() / 2]
            };
            let mut eval_ratios: Vec<f64> = diag
                .iter()
                .filter(|d| d.evaluated_orig > 0)
                .map(|d| d.evaluated_bf as f64 / d.evaluated_orig as f64)
                .collect();
            eval_ratios.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let med_eval = if eval_ratios.is_empty() {
                f64::NAN
            } else {
                eval_ratios[eval_ratios.len() / 2]
            };
            let s_false: usize = diag.iter().filter(|d| d.false_act_bf).count();
            let s_diff: usize = diag
                .iter()
                .filter(|d| d.certified_orig != d.certified_bf)
                .count();
            false_act_total += s_false;
            cert_diff_total += s_diff;
            if med_fit <= 0.50 {
                seeds_g1 += 1;
            }
            seed_rows.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"mediana_first_fit_bf_orig\":{med_fit:.6},\"mediana_evaluated_bf_orig\":{med_eval:.6},\"certified_diff\":{s_diff},\"false_act_bf\":{s_false}}}"
            ));
        }
        let decisao = if seeds_g1 >= 4 && false_act_total == 0 && cert_diff_total == 0 {
            "GO"
        } else {
            "NOGO"
        };
        let justificativa = format!(
            "C-04 congelado: G1 seeds={seeds_g1}/5 (mediana first_fit_bf/orig<=0,50) false_act_bf={false_act_total} certified_diff={cert_diff_total}; GO_C04 NAO promove E1/N6"
        );
        let json = format!(
            "{{\"schema\":\"aether.n6_curriculum/1\",\"probe\":\"n6_c04_best_first\",\"pergunta\":\"Reordenar n6_space best-first MDL mantendo parada exata reduz first_fit>=2x com certificado intacto?\",\"hipotese\":\"C-04 pre-registrado md/L3/mcp/1798061790254010: mediana(first_fit_bf/orig)<=0,50 em >=4/5 seeds, false_act_bf==0 e certified_diff==0\",\"medida\":\"diag pareado mesma tarefa/espaco (ordem original vs n6_space_best_first, ambos com search_n6_with_stop exato); 5 seeds depth3 ramp train8 val3\",\"artefato\":\"data/n6_c04_best_first_2026-12-23.json\",\"host\":\"msrov Windows UTC-3\",\"versao\":\"0.9.x\",\"decisao\":\"{decisao}\",\"justificativa\":\"{justificativa}\",\"autoridade\":120,\"config\":{{\"depth\":{depth},\"ramp\":true,\"train_pairs\":{train_pairs},\"val_pairs\":{val_pairs},\"tasks_per_seed\":{TASKS},\"seeds_g1\":{seeds_g1},\"false_act_total\":{false_act_total},\"certified_diff_total\":{cert_diff_total}}},\"seeds\":[{}]}}",
            seed_rows.join(",")
        );
        let path = "data/n6_c04_best_first_2026-12-23.json";
        if std::path::Path::new(path).exists() {
            panic!("artefato ja existe: {path} (nao sobrescrever evidencia C-04)");
        }
        std::fs::write(path, json).expect("c04");
        println!(
            "c04: decisao={decisao} seeds_g1={seeds_g1}/5 false_act={false_act_total} cert_diff={cert_diff_total}"
        );
        return;
    }
    // C-03: busca bound pareada + curriculo bound (pre-registro congelado; nao promove N6/E1).
    if std::env::var("AETHER_N6_C03").ok().as_deref() == Some("1") {
        let mut seed_rows: Vec<String> = Vec::new();
        let mut seeds_g1 = 0usize;
        let mut bound_false_total = 0usize;
        let mut curr_false_total = 0usize;
        for seed in seeds {
            let diag = e1_per_task_diag_with_bound(
                TASKS,
                seed,
                &LIB,
                PERIOD,
                depth,
                train_pairs,
                val_pairs,
                BoundKind::CountTimesMin,
            );
            let mut ratios: Vec<f64> = diag
                .iter()
                .filter(|d| d.evaluated > 0)
                .map(|d| d.evaluated_bound as f64 / d.evaluated as f64)
                .collect();
            ratios.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mediana = if ratios.is_empty() {
                f64::NAN
            } else {
                ratios[ratios.len() / 2]
            };
            let diag_false: usize = diag.iter().filter(|d| d.bound_false_act).count();
            bound_false_total += diag_false;
            if mediana <= 0.80 {
                seeds_g1 += 1;
            }
            let a1b = e1_curriculum_ramp_bound_with(
                TASKS,
                seed,
                &LIB,
                false,
                PERIOD,
                depth,
                train_pairs,
                val_pairs,
            );
            let a2b = e1_curriculum_ramp_bound_with(
                TASKS,
                seed,
                &LIB,
                true,
                PERIOD,
                depth,
                train_pairs,
                val_pairs,
            );
            curr_false_total += a1b.false_act + a2b.false_act;
            seed_rows.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"mediana_bound_exact\":{mediana:.6},\"diag_false_act\":{diag_false},\"curr_a1_solved\":{},\"curr_a1_false_act\":{},\"curr_a1_compression\":{:.6},\"curr_a2_false_act\":{},\"curr_a2_compression\":{:.6},\"macros\":{}}}",
                a1b.solved,
                a1b.false_act,
                a1b.compression,
                a2b.false_act,
                a2b.compression,
                a1b.macros
            ));
        }
        let decisao = if seeds_g1 >= 4 && bound_false_total == 0 && curr_false_total == 0 {
            "GO"
        } else {
            "NOGO"
        };
        let justificativa = format!(
            "C-03 congelado: G1 seeds={seeds_g1}/5 diag_false_act={bound_false_total} curriculo_false_act={curr_false_total} referencia r4 false_act=0; GO_C03 NAO promove E1/N6"
        );
        let json = format!(
            "{{\"schema\":\"aether.n6_curriculum/1\",\"probe\":\"n6_c03_bound_search\",\"pergunta\":\"A parada SuffixMass no search comprime avaliados sem falso-ato?\",\"hipotese\":\"C-03 pre-registrado md/L3/mcp/1798061331078006: mediana bound/exact<=0,80 em >=4/5 seeds e false_act_bound==0\",\"medida\":\"diag pareado mesma tarefa/espaco (mediana = elemento central superior ordenado) + curriculo rampa bound A1/yoked; 5 seeds depth3 train8 val3 (ou env)\",\"artefato\":\"data/n6_c03_bound_search_2026-12-23.json\",\"host\":\"msrov Windows UTC-3\",\"versao\":\"0.9.x\",\"decisao\":\"{decisao}\",\"justificativa\":\"{justificativa}\",\"autoridade\":120,\"config\":{{\"depth\":{depth},\"ramp\":true,\"train_pairs\":{train_pairs},\"val_pairs\":{val_pairs},\"tasks_per_seed\":{TASKS},\"seeds_g1\":{seeds_g1},\"bound_false_act_total\":{bound_false_total},\"curriculo_false_act_total\":{curr_false_total}}},\"seeds\":[{}]}}",
            seed_rows.join(",")
        );
        let path = "data/n6_c03_bound_search_2026-12-23.json";
        if std::path::Path::new(path).exists() {
            panic!("artefato ja existe: {path} (nao sobrescrever evidencia C-03)");
        }
        std::fs::write(path, json).expect("c03");
        println!(
            "c03: decisao={decisao} seeds_g1={seeds_g1}/5 diag_false={bound_false_total} curr_false={curr_false_total}"
        );
        return;
    }
    // C-02: diagnostico por tarefa (nao promove; escreve artefato proprio).
    if std::env::var("AETHER_N6_DIAG").ok().as_deref() == Some("1") {
        let mut rows: Vec<String> = Vec::new();
        let mut fails: Vec<String> = Vec::new();
        let bound_suffix = std::env::var("AETHER_N6_BOUND").ok().as_deref() == Some("suffix");
        let bound_kind = if bound_suffix {
            BoundKind::SuffixMass
        } else {
            BoundKind::CountTimesMin
        };
        let mut bound_antes = 0usize;
        let mut false_act_total = 0usize;
        let mut por_seed: Vec<String> = Vec::new();
        for seed in seeds {
            let (mut seed_bound, mut seed_false) = (0usize, 0usize);
            for d in e1_per_task_diag_with_bound(
                TASKS,
                seed,
                &LIB,
                PERIOD,
                depth,
                train_pairs,
                val_pairs,
                bound_kind,
            ) {
                if d.first_bound < d.space_size {
                    seed_bound += 1;
                }
                if d.false_act {
                    seed_false += 1;
                }
                if bound_suffix {
                    rows.push(format!(
                        "{{\"seed\":\"0x{seed:X}\",\"task\":{},\"space_size\":{},\"best_mass_final\":{:.6e},\"first_bound\":{},\"first_fit\":{},\"false_act\":{},\"evaluated\":{},\"solved\":{},\"stop\":\"{:?}\",\"macros\":{}}}",
                        d.index,
                        d.space_size,
                        d.best_mass_final,
                        d.first_bound,
                        d.first_fit,
                        u8::from(d.false_act),
                        d.evaluated,
                        d.solved,
                        d.stop,
                        d.macros
                    ));
                } else {
                    rows.push(format!(
                        "{{\"seed\":\"0x{seed:X}\",\"task\":{},\"evaluated\":{},\"solved\":{},\"stop\":\"{:?}\",\"macros\":{},\"space_size\":{},\"first_fit\":{},\"first_bound\":{}}}",
                        d.index,
                        d.evaluated,
                        d.solved,
                        d.stop,
                        d.macros,
                        d.space_size,
                        d.first_fit,
                        d.first_bound
                    ));
                }
                if !d.solved {
                    fails.push(format!("\"0x{seed:X}#{}:{:?}\"", d.index, d.stop));
                }
            }
            bound_antes += seed_bound;
            false_act_total += seed_false;
            por_seed.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"bound_antes_do_fim\":{seed_bound},\"false_act\":{seed_false}}}"
            ));
        }
        let json = format!(
            "{{\n  \"schema\":\"aether.n6_seed_fail_diag/1\",\n  \"config\":{{\"depth\":{depth},\"ramp\":{ramp},\"train_pairs\":{train_pairs},\"val_pairs\":{val_pairs},\"tasks_per_seed\":{TASKS}}},\n  \"falhas\":[{}],\n  \"rows\":[\n    {}\n  ]\n}}\n",
            fails.join(","),
            rows.join(",\n    ")
        );
        if bound_suffix {
            let decisao = if bound_antes >= 1 && false_act_total == 0 {
                "GO"
            } else {
                "NOGO"
            };
            let justificativa = format!(
                "C-02s congelado: bound_antes_do_fim={bound_antes}/{} false_act_total={false_act_total} referencia_r4_a1_false_act_total=0; GO deste diag NAO promove N6/E1 (search_n6 inalterado)",
                TASKS * 5
            );
            let c02s = format!(
                "{{\"schema\":\"aether.n6_curriculum/1\",\"probe\":\"n6_c02s_bound_apertado_diag\",\"pergunta\":\"O teto exato SuffixMass dispara antes do fim do espaco sem aumentar false_act?\",\"hipotese\":\"C-02s pre-registrado: first_bound < space_size em >=1 tarefa e false_act_total <= referencia r4 (0), sem leitura de task.test no caminho do teto\",\"medida\":\"diag ramp depth3 train8 val3 50 tarefas x 5 seeds com BoundKind::SuffixMass; false_act por tarefa = vencedor do diag que erra task.test (medicao; nao alimenta busca nem teto)\",\"artefato\":\"data/n6_c02s_bound_apertado_2026-12-19.json\",\"host\":\"msrov Windows UTC-3\",\"versao\":\"0.9.x\",\"decisao\":\"{decisao}\",\"justificativa\":\"{justificativa}\",\"autoridade\":120,\"config\":{{\"depth\":{depth},\"ramp\":true,\"train_pairs\":{train_pairs},\"val_pairs\":{val_pairs},\"tasks_per_seed\":{TASKS},\"bound\":\"SuffixMass\",\"seeds\":[\"0x4E360001\",\"0x4E360002\",\"0x4E360003\",\"0x4E360004\",\"0x4E360005\"]}},\"referencia\":{{\"artefato\":\"data/n6_oof_probe_2026-12-19_subq_r4.json\",\"a1_false_act_total\":0}},\"resumo\":{{\"tarefas\":{},\"bound_antes_do_fim\":{bound_antes},\"false_act_total\":{false_act_total},\"por_seed\":[{}]}},\"rows\":[{}]}}",
                TASKS * 5,
                por_seed.join(","),
                rows.join(",")
            );
            let path = "data/n6_c02s_bound_apertado_2026-12-19.json";
            if std::path::Path::new(path).exists() {
                panic!("artefato ja existe: {path} (nao sobrescrever evidencia C-02s)");
            }
            std::fs::write(path, c02s).expect("c02s");
            println!(
                "c02s: decisao={decisao} bound_antes={bound_antes}/{} false_act={false_act_total}",
                TASKS * 5
            );
            return;
        }
        std::fs::write("data/n6_seed_fail_diag_2026-12-19_oc2.json", json).expect("diag");
        println!("diag: {} falhas de {} tarefas", fails.len(), TASKS * 5);
        return;
    }
    let mut rows = Vec::new();
    let mut all_go = true;
    let mut false_act_total = 0usize;
    for seed in seeds {
        let a0 = e1_curriculum_with_depth(TASKS, seed, &LIB, false, false, PERIOD, depth);
        let (a1, a2) = if ramp {
            (
                e1_curriculum_ramp_with(
                    TASKS,
                    seed,
                    &LIB,
                    false,
                    PERIOD,
                    depth,
                    train_pairs,
                    val_pairs,
                ),
                e1_curriculum_ramp_with(
                    TASKS,
                    seed,
                    &LIB,
                    true,
                    PERIOD,
                    depth,
                    train_pairs,
                    val_pairs,
                ),
            )
        } else {
            (
                e1_curriculum_with_depth(TASKS, seed, &LIB, true, false, PERIOD, depth),
                e1_curriculum_with_depth(TASKS, seed, &LIB, true, true, PERIOD, depth),
            )
        };
        let verdict = e1_verdict(&a1, &a2);
        if verdict != E1Verdict::Go {
            all_go = false;
        }
        false_act_total += a1.false_act + a2.false_act;
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"a0_compression\":{:.6},\"a1_compression\":{:.6},\"a2_yoked_compression\":{:.6},\"a1_solved\":{},\"a1_macros\":{},\"a1_false_act\":{},\"e1_verdict\":\"{:?}\"}}",
            a0.compression, a1.compression, a2.compression, a1.solved, a1.macros, a1.false_act, verdict
        ));
    }
    let lib_ops: Vec<N6Op> = LIB.iter().map(|t| N6Op::N5(*t)).collect();
    let library_hash = ops_hash(&lib_ops);
    let heldout_hash = ops_hash(&heldout_vocab());
    let vazou = leak(&lib_ops);
    let decisao = if all_go && false_act_total == 0 {
        "GO"
    } else {
        "NOGO"
    };
    let justificativa = if decisao == "GO" {
        "E1 5/5 GO e false_act=0; E2/E3 nao medidos neste slice"
    } else if !all_go {
        "E1 nao fechou 5/5"
    } else {
        "false_act > 0"
    };
    let json = format!(
        "{{\n  \"schema\":\"aether.n6_curriculum/1\",\n  \"probe\":\"n6_oof_2026-12-19_subq\",\n  \"pergunta\":\"E1 comprime busca no N6 OOF em 5 seeds?\",\n  \"hipotese\":\"Macros MDL/Stitch extraidas de provas fechadas comprimem >=50% e yoked nao acompanha\",\n  \"medida\":\"candidatos avaliados ate certificado unico; 50 tarefas; extracao a cada 10\",\n  \"artefato\":\"{out_path}\",\n  \"host\":\"msrov Windows UTC-3\",\n  \"versao\":\"0.9.x\",\n  \"depth\":{depth},\n  \"ramp\":{ramp},\n  \"train_pairs\":{train_pairs},\n  \"val_pairs\":{val_pairs},\n  \"seed\":\"0x4E360001..0x4E360005\",\n  \"decisao\":\"{decisao}\",\n  \"justificativa\":\"{justificativa}\",\n  \"autoridade\":120,\n  \"library_hash\":{library_hash},\n  \"heldout_hash\":{heldout_hash},\n  \"leak\":{vazou},\n  \"e2_false_act\":null,\n  \"e3_ece\":null,\n  \"tau\":null,\n  \"tau_rule\":\"quantile_roc\",\n  \"seeds\":[\n    {}\n  ]\n}}\n",
        rows.join(",\n    ")
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write(&out_path, json).expect("artefato");
    for row in &rows {
        println!("{row}");
    }
    println!("decisao: {decisao} ({justificativa})");
}
