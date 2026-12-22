//! Sonda S1 do programa unificado não-token (`docs/PROGRAMA_NOTOKEN_UNIFICADO.md`).
//!
//! **Sonda ≠ gate.** Este teste mede, imprime os cinco números e grava
//! `target/notoken/s1_phase_precision.json`; ele não promove default nem claim.
//!
//! Pergunta: fase quantizada em 8 bits mantém a capacidade do FHRR em `f32`, e o
//! cleanup denso (Modern Hopfield) converge dentro do teto de 8 iterações?
//!
//! Rodar:
//! `cargo test --release --no-default-features --features m5 --test notoken_unified_probe -- --ignored --nocapture`

#![allow(clippy::needless_range_loop)]

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;
use std::time::Instant;

use aether_engine::core::certificate;
use aether_engine::core::fhrr::FhrrStore;
use aether_engine::core::logic_pipeline::BsbCore;
use aether_engine::core::reservoir::{
    mackey_glass, narma10, Reservoir, ReservoirConfig, RidgeReadout, RlsReadout,
};
use aether_engine::phase_memory::dense_recall;

const SEED: u64 = 0xA37E_2026;
/// Dimensão canônica (`core::phase_language::D`).
const DIM: usize = 160;
const TRACES: usize = 6;
const RECALL_TARGET: f64 = 0.95;
/// Teto de iterações de cleanup decidido na revisão R1 do programa.
const CLEANUP_CAP: usize = 8;
const DENSE_LAMBDA: f32 = 20.0;
/// Erro angular médio aceitável nas posições ocultas (rad).
const ANGULAR_GATE: f32 = 0.15;
const M_SWEEP: [usize; 6] = [8, 16, 32, 64, 128, 256];
const BITS_SWEEP: [u32; 6] = [4, 6, 8, 10, 12, 24];
const DENSE_M: [usize; 7] = [128, 256, 512, 1024, 2048, 4096, 8192];
const ITER_SWEEP: [usize; 4] = [1, 2, 4, 8];

fn random_phases(rng: &mut ChaCha8Rng, dim: usize) -> Vec<f32> {
    (0..dim).map(|_| rng.gen::<f32>() * TAU).collect()
}

/// Fase → índice inteiro de `2^bits` bins → fase. É o qFHRR desta sonda.
fn quantize(phases: &[f32], bits: u32) -> Vec<f32> {
    let bins = 1u32 << bits;
    phases
        .iter()
        .map(|&p| {
            let q = ((p / TAU) * bins as f32).round() as i64;
            let q = q.rem_euclid(bins as i64) as f32;
            q * TAU / bins as f32
        })
        .collect()
}

fn wrapped_abs(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % TAU;
    if d > std::f32::consts::PI {
        d -= TAU;
    }
    if d < -std::f32::consts::PI {
        d += TAU;
    }
    d.abs()
}

struct StoreRun {
    recall: f64,
    /// Fração em que a consulta da entidade `i` devolve o valor `(i+1) mod m`
    /// (rótulo falso). Perto de `1/m` = sem vazamento.
    control: f64,
    bytes: usize,
    old_recall: f64,
    new_recall: f64,
}

fn store_run(m: usize, bits: u32, seed: u64) -> StoreRun {
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ ((bits as u64) << 32) ^ (m as u64));
    let relation = quantize(&random_phases(&mut rng, DIM), bits);
    let mut entities: Vec<Vec<f32>> = Vec::with_capacity(m);
    let mut store = FhrrStore::with_traces(DIM, TRACES).expect("store");
    for _ in 0..m {
        let e = quantize(&random_phases(&mut rng, DIM), bits);
        let v = quantize(&random_phases(&mut rng, DIM), bits);
        store.add_fact(&e, &relation, &v).expect("add_fact");
        entities.push(e);
    }

    let mask = vec![true; DIM];
    let mut hits = 0usize;
    let mut ctrl = 0usize;
    for i in 0..m {
        let h = store
            .query_match(&entities[i], &relation, &mask)
            .expect("query");
        if h.value_index == i {
            hits += 1;
        }
        if h.value_index == (i + 1) % m {
            ctrl += 1;
        }
    }

    let w = 32.min(m / 2).max(1);
    let mut old = 0usize;
    let mut new = 0usize;
    for i in 0..w {
        let h = store
            .query_match(&entities[i], &relation, &mask)
            .expect("q old");
        if h.value_index == i {
            old += 1;
        }
        let j = m - w + i;
        let h = store
            .query_match(&entities[j], &relation, &mask)
            .expect("q new");
        if h.value_index == j {
            new += 1;
        }
    }

    StoreRun {
        recall: hits as f64 / m as f64,
        control: ctrl as f64 / m as f64,
        bytes: store.memory_bytes(),
        old_recall: old as f64 / w as f64,
        new_recall: new as f64 / w as f64,
    }
}

/// Erro angular médio nas posições ocultas e bytes dos padrões.
/// `control = true` desalinha padrões e pistas (a pista não está no banco).
fn dense_run(
    m: usize,
    iters: usize,
    seed: u64,
    control: bool,
    hidden_target: usize,
) -> (f32, usize) {
    let mut rng = ChaCha8Rng::seed_from_u64(
        seed ^ ((iters as u64) << 32) ^ (m as u64) ^ if control { 0xDEAD_BEEF } else { 0 },
    );
    let patterns: Vec<Vec<f32>> = (0..m).map(|_| random_phases(&mut rng, DIM)).collect();
    let bank: Vec<Vec<f32>> = if control {
        // Controle: banco INDEPENDENTE. A pista consultada não está nele, então o
        // erro de reconstrução tem que ser alto. (Permutar o mesmo conjunto não
        // serve: o padrão continua presente no banco.)
        let mut rng2 = ChaCha8Rng::seed_from_u64(seed ^ 0x5EED_0001 ^ (m as u64));
        (0..m).map(|_| random_phases(&mut rng2, DIM)).collect()
    } else {
        patterns.clone()
    };

    let hidden = hidden_target.min(DIM - 8);
    // stride 37 é coprimo de 160: posições ocultas distintas.
    let hide: Vec<usize> = (0..hidden).map(|h| (h * 37 + 11) % DIM).collect();
    let mut is_hidden = vec![false; DIM];
    for &h in &hide {
        is_hidden[h] = true;
    }

    let n_q = m.min(20);
    let mut err = 0.0f32;
    let mut count = 0usize;
    for q in 0..n_q {
        let p = &patterns[q];
        let mut cue = vec![Some(0.0f32); DIM];
        for j in 0..DIM {
            cue[j] = if is_hidden[j] { None } else { Some(p[j]) };
        }
        let out = dense_recall(&bank, &cue, DENSE_LAMBDA, iters);
        for j in 0..DIM {
            if is_hidden[j] {
                err += wrapped_abs(out[j], p[j]);
                count += 1;
            }
        }
    }
    (err / count as f32, m * DIM * std::mem::size_of::<f32>())
}

/// B0 não é sonda de mecanismo: é a régua congelada da Onda 0
/// (`docs/ONDA0_FECHAMENTO_2026-12-18.md`, `docs/ESTRELA_NORTE_NOTOKEN.md`).
/// Materializa o baseline que cada sonda precisa superar na sua dimensão.
/// (Antes chamado S0; renomeado para não colidir com o S0 de corpo/snapshot do
/// projeto.)
#[test]
fn b0_baseline_ruler() {
    const COVERAGE_GLOBAL: f64 = 1.00;
    const COVERAGE_MIN_TRACK: f64 = 1.00;
    const WORKFLOWS_GE3: f64 = 1.00;
    const CANDIDATE_REDUCTION: f64 = 0.75;
    const P50_T2_MS: f64 = 1.271;
    const FALSE_ACT: u64 = 0;

    let artifact = Path::new("target/onda0/onda0_q3_roteiro_report.json");
    let artifact_present = artifact.exists();
    let json = format!(
        "{{\n  \"baseline\": \"B0\",\n  \"kind\": \"regua (nao sonda)\",\n  \"source\": \"docs/ONDA0_FECHAMENTO_2026-12-18.md + docs/ESTRELA_NORTE_NOTOKEN.md\",\n  \"artifact_present\": {artifact_present},\n  \"artifact_path\": \"target/onda0/onda0_q3_roteiro_report.json\",\n  \"coverage_global\": {COVERAGE_GLOBAL},\n  \"coverage_min_track\": {COVERAGE_MIN_TRACK},\n  \"workflows_ge3_steps\": {WORKFLOWS_GE3},\n  \"candidate_reduction\": {CANDIDATE_REDUCTION},\n  \"p50_t2_ms\": {P50_T2_MS},\n  \"false_act\": {FALSE_ACT},\n  \"note\": \"regua: cada sonda reporta delta na sua dimensao contra B0; nao promove gate\"\n}}\n"
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("b0_baseline.json"), json).expect("write b0 artifact");

    assert!((0.0..=1.0).contains(&COVERAGE_GLOBAL));
    assert!((0.0..=1.0).contains(&COVERAGE_MIN_TRACK));
    assert_eq!(FALSE_ACT, 0, "invariante G5/G7");
    assert!(P50_T2_MS <= 50.0, "G6: p50 acima do teto de 50 ms");
    assert!(
        CANDIDATE_REDUCTION >= 0.30,
        "metrica de aquisicao: piso 30%"
    );
}

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s1_phase_precision_capacity() {
    let t0 = Instant::now();

    let mut store_rows: Vec<(u32, usize)> = Vec::new();
    for bits in BITS_SWEEP {
        let mut k_max = 0usize;
        for m in M_SWEEP {
            let r = store_run(m, bits, SEED);
            if r.recall >= RECALL_TARGET {
                k_max = m;
            }
        }
        store_rows.push((bits, k_max));
    }

    let k_of = |bits: u32| {
        store_rows
            .iter()
            .find(|(b, _)| *b == bits)
            .map(|(_, k)| *k)
            .unwrap_or(0)
    };
    let float_k = k_of(24);
    let k8 = k_of(8);
    let ratio8 = if float_k == 0 {
        0.0
    } else {
        k8 as f64 / float_k as f64
    };

    let mut dense_rows: Vec<(usize, usize)> = Vec::new();
    for iters in ITER_SWEEP {
        let mut m_max = 0usize;
        for m in DENSE_M {
            let (err, _) = dense_run(m, iters, SEED, false, 64);
            if err < ANGULAR_GATE {
                m_max = m;
            }
        }
        dense_rows.push((iters, m_max));
    }

    let ref128 = store_run(128, 8, SEED);
    let ctrl_store = store_run(64, 8, SEED).control;
    let (dense_ctrl, dense_bytes) = dense_run(256, CLEANUP_CAP, SEED, true, 64);
    let elapsed = t0.elapsed().as_secs_f64();

    let verdict = if ratio8 >= 0.9 {
        "GO-8bit"
    } else if ratio8 >= 0.5 {
        "CONDICIONAL-8bit"
    } else {
        "NO-GO-8bit"
    };

    eprintln!("S1 SONDA (nao gate) seed={SEED} D={DIM} K={TRACES} cleanup_cap={CLEANUP_CAP}");
    eprintln!("bits  K_max(recall >= {RECALL_TARGET})");
    for (b, k) in &store_rows {
        eprintln!("  {b:>2}  {k}");
    }
    eprintln!("iters M_max(erro < {ANGULAR_GATE} rad)");
    for (i, m) in &dense_rows {
        eprintln!("  {i:>2}  {m}");
    }
    eprintln!(
        "5 numeros: qualidade ratio8={ratio8:.3}; amostras={}; cpu_wall={elapsed:.3}s; heap_m128={} B; interferencia(old-new)={:.3}",
        M_SWEEP.iter().sum::<usize>() * BITS_SWEEP.len(),
        ref128.bytes,
        ref128.old_recall - ref128.new_recall
    );
    eprintln!(
        "controles: store_m64={ctrl_store:.4} (1/m = 0.0156); dense_m256={dense_ctrl:.4} rad (deve ser alto)"
    );

    let store_json = store_rows
        .iter()
        .map(|(b, k)| format!("    {{\"bits\": {b}, \"k_max\": {k}}}"))
        .collect::<Vec<_>>()
        .join(",\n");
    let dense_json = dense_rows
        .iter()
        .map(|(i, m)| format!("    {{\"iters\": {i}, \"m_max\": {m}}}"))
        .collect::<Vec<_>>()
        .join(",\n");
    let json = format!(
        "{{\n  \"probe\": \"S1\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"dim\": {DIM},\n  \"traces\": {TRACES},\n  \"recall_target\": {RECALL_TARGET},\n  \"cleanup_cap\": {CLEANUP_CAP},\n  \"store_capacity\": [\n{store_json}\n  ],\n  \"dense_capacity\": [\n{dense_json}\n  ],\n  \"five_numbers\": {{\n    \"qualidade_ratio_8bit_vs_float\": {ratio8:.4},\n    \"amostras_fatos_consultados\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_bytes_m128\": {},\n    \"interferencia_old_minus_new_m128\": {:.4}\n  }},\n  \"control_store_m64_bits8\": {ctrl_store:.4},\n  \"control_dense_m256_iters8_rad\": {dense_ctrl:.4},\n  \"dense_pattern_bytes_m256\": {dense_bytes},\n  \"verdict\": \"{verdict}\"\n}}\n",
        M_SWEEP.iter().sum::<usize>() * BITS_SWEEP.len(),
        ref128.bytes,
        ref128.old_recall - ref128.new_recall
    );

    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s1_phase_precision.json"), json).expect("write artifact");

    // Validade da sonda (não é o critério GO/NO-GO).
    assert!(
        float_k >= 8,
        "capacidade float {float_k} < 8: sonda invalida"
    );
    assert!(
        ctrl_store <= 0.20,
        "controle do store {ctrl_store} alto demais (vazamento?)"
    );
    assert!(
        dense_ctrl >= 0.5,
        "controle denso {dense_ctrl} rad baixo demais (vazamento?)"
    );
}

// ---------------------------------------------------------------------------
// S2 — aprendizado local no readout
// ridge (global, fechado) × delta (local, online) × RLS (local, online)
// ---------------------------------------------------------------------------

fn mackey_pairs(n: usize) -> (Vec<f32>, Vec<f32>) {
    let series = mackey_glass(n + 1, 17, 1.0);
    (series[..n].to_vec(), series[1..=n].to_vec())
}

fn collect_states(inputs: &[f32], cfg: ReservoirConfig, washout: usize) -> Vec<Vec<f32>> {
    let mut res = Reservoir::new(cfg).expect("reservoir");
    let mut out = Vec::with_capacity(inputs.len().saturating_sub(washout));
    for (t, &u) in inputs.iter().enumerate() {
        let s = res.step(u);
        if t >= washout {
            out.push(s.to_vec());
        }
    }
    out
}

/// Padroniza por dimensão usando só as estatísticas do treino.
fn standardize(train: &mut [Vec<f32>], test: &mut [Vec<f32>]) {
    let dim = train[0].len();
    let n = train.len() as f64;
    let mut mean = vec![0.0f64; dim];
    for s in train.iter() {
        for j in 0..dim {
            mean[j] += s[j] as f64;
        }
    }
    for m in mean.iter_mut() {
        *m /= n;
    }
    let mut sd = vec![0.0f64; dim];
    for s in train.iter() {
        for j in 0..dim {
            let d = s[j] as f64 - mean[j];
            sd[j] += d * d;
        }
    }
    for v in sd.iter_mut() {
        *v = (*v / n).sqrt().max(1e-6);
    }
    for s in train.iter_mut().chain(test.iter_mut()) {
        for j in 0..dim {
            s[j] = ((s[j] as f64 - mean[j]) / sd[j]) as f32;
        }
    }
}

fn nmse(pred: &[f64], target: &[f64]) -> f64 {
    let mean = target.iter().sum::<f64>() / target.len() as f64;
    let var: f64 = target.iter().map(|t| (t - mean) * (t - mean)).sum();
    let se: f64 = pred
        .iter()
        .zip(target)
        .map(|(p, t)| (p - t) * (p - t))
        .sum();
    se / var.max(1e-12)
}

fn dot(w: &[f64], b: f64, s: &[f32]) -> f64 {
    b + w.iter().zip(s).map(|(a, x)| a * (*x as f64)).sum::<f64>()
}

struct Learned {
    w: Vec<f64>,
    b: f64,
}

fn delta_train(x: &[Vec<f32>], y: &[f32], dim: usize, epochs: usize) -> Learned {
    delta_train_cfg(x, y, dim, 0.5 / dim as f64, epochs)
}

fn delta_train_cfg(x: &[Vec<f32>], y: &[f32], dim: usize, eta: f64, epochs: usize) -> Learned {
    let mut w = vec![0.0f64; dim];
    let mut b = 0.0f64;
    for _ in 0..epochs {
        for (s, &t) in x.iter().zip(y) {
            let e = t as f64 - dot(&w, b, s);
            for j in 0..dim {
                w[j] += eta * e * s[j] as f64;
            }
            b += eta * e;
        }
    }
    Learned { w, b }
}

fn delta_continue(l: &mut Learned, x: &[Vec<f32>], y: &[f32], dim: usize, eta: f64, epochs: usize) {
    for _ in 0..epochs {
        for (s, &t) in x.iter().zip(y) {
            let e = t as f64 - dot(&l.w, l.b, s);
            for j in 0..dim {
                l.w[j] += eta * e * s[j] as f64;
            }
            l.b += eta * e;
        }
    }
}

fn learned_predict(l: &Learned, x: &[Vec<f32>]) -> Vec<f64> {
    x.iter().map(|s| dot(&l.w, l.b, s)).collect()
}

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s2_local_learning_readout() {
    let t0 = Instant::now();
    let cfg_base = ReservoirConfig::default();
    let washout = 100usize;
    let train_len = 1200usize;
    let test_len = 500usize;
    let seeds: Vec<u64> = (0..10u64).map(|i| SEED ^ ((i + 1) * 0x9E37_79B9)).collect();

    let mg = mackey_pairs(train_len + test_len + washout + 1);
    let (ni, nt) = narma10(train_len + test_len + washout + 1, 42);
    let tasks: Vec<(&str, Vec<f32>, Vec<f32>)> =
        vec![("mackey_glass", mg.0, mg.1), ("narma10", ni, nt)];

    let mut table: Vec<(String, f64, f64, f64, f64, f64, f64)> = Vec::new();
    for (name, inputs, targets) in &tasks {
        let mut ridge_v = Vec::new();
        let mut delta_v = Vec::new();
        let mut rls_v = Vec::new();
        let mut inter_v = Vec::new();
        for &seed in &seeds {
            let cfg = ReservoirConfig { seed, ..cfg_base };
            let mut states = collect_states(inputs, cfg, washout);
            states.truncate(train_len + test_len);
            let y: Vec<f32> = targets[washout..washout + train_len + test_len].to_vec();
            let (mut xtr, mut xte) = (states[..train_len].to_vec(), states[train_len..].to_vec());
            standardize(&mut xtr, &mut xte);
            let (ytr, yte) = (&y[..train_len], &y[train_len..]);
            let yte_f: Vec<f64> = yte.iter().map(|&v| v as f64).collect();

            let mut ridge = RidgeReadout::new(cfg.n).expect("ridge");
            for (s, &t) in xtr.iter().zip(ytr) {
                ridge.observe(s, t).expect("obs");
            }
            ridge.solve(1e-4).expect("solve");
            let pr: Vec<f64> = xte
                .iter()
                .map(|s| ridge.predict(s).expect("pred") as f64)
                .collect();
            ridge_v.push(nmse(&pr, &yte_f));

            let dl = delta_train(&xtr, ytr, cfg.n, 20);
            delta_v.push(nmse(&learned_predict(&dl, &xte), &yte_f));

            let mut rls = RlsReadout::new(cfg.n, 0.99, 1.0).expect("rls");
            for (s, &t) in xtr.iter().zip(ytr) {
                rls.observe(s, t).expect("obs");
            }
            let mut out = [0.0f32; 1];
            let mut pr = Vec::new();
            for s in &xte {
                rls.predict_into(s, &mut out).expect("pred");
                pr.push(out[0] as f64);
            }
            rls_v.push(nmse(&pr, &yte_f));

            // Interferência: treina em A, mede A_test; treina em B, mede A_test de novo.
            let q = train_len / 4;
            let mut l = delta_train(&xtr[..q], &ytr[..q], cfg.n, 20);
            let a_test = &xtr[q..2 * q];
            let a_ref: Vec<f64> = ytr[q..2 * q].iter().map(|&v| v as f64).collect();
            let a1 = nmse(&learned_predict(&l, a_test), &a_ref);
            delta_continue(
                &mut l,
                &xtr[2 * q..4 * q],
                &ytr[2 * q..4 * q],
                cfg.n,
                0.5 / cfg.n as f64,
                20,
            );
            let a2 = nmse(&learned_predict(&l, a_test), &a_ref);
            inter_v.push(a2 - a1);
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (mr, md, ml) = (mean(&ridge_v), mean(&delta_v), mean(&rls_v));
        table.push((
            name.to_string(),
            mr,
            md,
            ml,
            md / mr,
            ml / mr,
            mean(&inter_v),
        ));
    }

    // Controle: alvos embaralhados (reverso) no primeiro task/seed.
    let cfg0 = ReservoirConfig {
        seed: seeds[0],
        ..cfg_base
    };
    let mut states = collect_states(&tasks[0].1, cfg0, washout);
    states.truncate(train_len + test_len);
    let y: Vec<f32> = tasks[0].2[washout..washout + train_len + test_len].to_vec();
    let (mut xtr, mut xte) = (states[..train_len].to_vec(), states[train_len..].to_vec());
    standardize(&mut xtr, &mut xte);
    let mut ctrl_y = y[..train_len].to_vec();
    ctrl_y.reverse();
    let mut ridge = RidgeReadout::new(cfg0.n).expect("ridge");
    for (s, &t) in xtr.iter().zip(&ctrl_y) {
        ridge.observe(s, t).expect("obs");
    }
    ridge.solve(1e-4).expect("solve");
    let yte_f: Vec<f64> = y[train_len..].iter().map(|&v| v as f64).collect();
    let ctrl_ridge = nmse(
        &xte.iter()
            .map(|s| ridge.predict(s).expect("pred") as f64)
            .collect::<Vec<_>>(),
        &yte_f,
    );
    let dl = delta_train(&xtr, &ctrl_y, cfg0.n, 20);
    let ctrl_delta = nmse(&learned_predict(&dl, &xte), &yte_f);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("S2 SONDA (nao gate) H1 decidida: sem backward global, nao sem gradiente");
    eprintln!("task  ridge  delta  rls  delta/ridge  rls/ridge  interferencia");
    for (n, r, d, l, rd, rl, it) in &table {
        eprintln!("{n:>12}  {r:.4}  {d:.4}  {l:.4}  {rd:.3}  {rl:.3}  {it:+.4}");
    }
    eprintln!(
        "5 numeros: qualidade delta/ridge={:.3}; amostras={}; cpu_wall={elapsed:.3}s; heap_readout={} B; interferencia={:+.4}",
        table.iter().map(|r| r.4).sum::<f64>() / table.len() as f64,
        train_len * seeds.len() * tasks.len(),
        (cfg0.n + 1) * std::mem::size_of::<f64>() * 3,
        table.iter().map(|r| r.6).sum::<f64>() / table.len() as f64
    );
    eprintln!(
        "controle (alvos invertidos): ridge={ctrl_ridge:.3} delta={ctrl_delta:.3} (esperado ~1)"
    );

    let rows = table
        .iter()
        .map(|(n, r, d, l, rd, rl, it)| {
            format!(
                "    {{\"task\": \"{n}\", \"ridge_nmse\": {r:.6}, \"delta_nmse\": {d:.6}, \"rls_nmse\": {l:.6}, \"delta_over_ridge\": {rd:.4}, \"rls_over_ridge\": {rl:.4}, \"interference_delta\": {it:.4}}}"
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let verdict = if table.iter().all(|r| r.4 <= 1.2) {
        "GO-local"
    } else {
        "NO-GO-local"
    };
    let json = format!(
        "{{\n  \"probe\": \"S2\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"seeds\": {},\n  \"train_len\": {train_len},\n  \"test_len\": {test_len},\n  \"washout\": {washout},\n  \"h1\": \"decidida 2026-12-21: sem backward global\",\n  \"tasks\": [\n{rows}\n  ],\n  \"five_numbers\": {{\n    \"qualidade_delta_over_ridge\": {:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_readout_bytes\": {},\n    \"interferencia_delta\": {:.4}\n  }},\n  \"control_ridge_inverted\": {ctrl_ridge:.4},\n  \"control_delta_inverted\": {ctrl_delta:.4},\n  \"verdict\": \"{verdict}\"\n}}\n",
        seeds.len(),
        table.iter().map(|r| r.4).sum::<f64>() / table.len() as f64,
        train_len * seeds.len() * tasks.len(),
        (cfg0.n + 1) * std::mem::size_of::<f64>() * 3,
        table.iter().map(|r| r.6).sum::<f64>() / table.len() as f64
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s2_local_learning.json"), json).expect("write s2 artifact");

    assert!(
        table.iter().all(|r| r.1.is_finite() && r.1 > 0.0),
        "ridge invalido"
    );
    assert!(ctrl_ridge > 0.8, "controle ridge {ctrl_ridge} (vazamento?)");
    assert!(ctrl_delta > 0.8, "controle delta {ctrl_delta} (vazamento?)");
}

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s2b_local_learning_tuned() {
    let t0 = Instant::now();
    let cfg_base = ReservoirConfig::default();
    let (washout, train_len, test_len) = (100usize, 1200usize, 500usize);
    let seeds: Vec<u64> = (0..10u64).map(|i| SEED ^ ((i + 1) * 0x9E37_79B9)).collect();
    let mg = mackey_pairs(train_len + test_len + washout + 1);
    let (ni, nt) = narma10(train_len + test_len + washout + 1, 42);
    let tasks: Vec<(&str, Vec<f32>, Vec<f32>)> =
        vec![("mackey_glass", mg.0, mg.1), ("narma10", ni, nt)];
    let etas = [0.001f64, 0.002, 0.005, 0.01, 0.02];
    let epochs_grid = [5usize, 10, 20, 40];

    let mut table: Vec<(String, f64, f64, f64, f64, f64, f64)> = Vec::new();
    for (name, inputs, targets) in &tasks {
        let mut ridge_v = Vec::new();
        let mut delta_v = Vec::new();
        let mut eta_v = Vec::new();
        let mut ep_v = Vec::new();
        let mut inter_v = Vec::new();
        for &seed in &seeds {
            let cfg = ReservoirConfig { seed, ..cfg_base };
            let mut states = collect_states(inputs, cfg, washout);
            states.truncate(train_len + test_len);
            let y: Vec<f32> = targets[washout..washout + train_len + test_len].to_vec();
            let (mut xtr, mut xte) = (states[..train_len].to_vec(), states[train_len..].to_vec());
            standardize(&mut xtr, &mut xte);
            let (ytr, yte) = (&y[..train_len], &y[train_len..]);
            let yte_f: Vec<f64> = yte.iter().map(|&v| v as f64).collect();

            let mut ridge = RidgeReadout::new(cfg.n).expect("ridge");
            for (s, &t) in xtr.iter().zip(ytr) {
                ridge.observe(s, t).expect("obs");
            }
            ridge.solve(1e-4).expect("solve");
            ridge_v.push(nmse(
                &xte.iter()
                    .map(|s| ridge.predict(s).expect("pred") as f64)
                    .collect::<Vec<_>>(),
                &yte_f,
            ));

            // η e épocas escolhidos SÓ na validação interna do treino.
            let inner = train_len - 200;
            let (xi, xv) = (&xtr[..inner], &xtr[inner..]);
            let (yi, yv) = (&ytr[..inner], &ytr[inner..]);
            let yv_f: Vec<f64> = yv.iter().map(|&v| v as f64).collect();
            let mut best = (f64::INFINITY, etas[0], epochs_grid[0]);
            for &eta in &etas {
                for &ep in &epochs_grid {
                    let l = delta_train_cfg(xi, yi, cfg.n, eta, ep);
                    let e = nmse(&learned_predict(&l, xv), &yv_f);
                    if e < best.0 {
                        best = (e, eta, ep);
                    }
                }
            }
            let l = delta_train_cfg(&xtr, ytr, cfg.n, best.1, best.2);
            delta_v.push(nmse(&learned_predict(&l, &xte), &yte_f));
            eta_v.push(best.1);
            ep_v.push(best.2 as f64);

            // Interferência com os mesmos η/épocas escolhidos.
            let q = train_len / 4;
            let mut la = delta_train_cfg(&xtr[..q], &ytr[..q], cfg.n, best.1, best.2);
            let a_test = &xtr[q..2 * q];
            let a_ref: Vec<f64> = ytr[q..2 * q].iter().map(|&v| v as f64).collect();
            let a1 = nmse(&learned_predict(&la, a_test), &a_ref);
            delta_continue(
                &mut la,
                &xtr[2 * q..4 * q],
                &ytr[2 * q..4 * q],
                cfg.n,
                best.1,
                best.2,
            );
            let a2 = nmse(&learned_predict(&la, a_test), &a_ref);
            inter_v.push(a2 - a1);
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (mr, md) = (mean(&ridge_v), mean(&delta_v));
        table.push((
            name.to_string(),
            mr,
            md,
            md / mr,
            mean(&eta_v),
            mean(&ep_v),
            mean(&inter_v),
        ));
    }

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!(
        "S2b SONDA (nao gate) H1 decidida: sem backward global; eta/epocas por validacao interna"
    );
    eprintln!("task  ridge  delta  delta/ridge  eta  epochs  interferencia");
    for (n, r, d, rd, eta, ep, it) in &table {
        eprintln!("{n:>12}  {r:.4}  {d:.4}  {rd:.3}  {eta:.4}  {ep:.1}  {it:+.4}");
    }
    let ratio_mean = table.iter().map(|r| r.3).sum::<f64>() / table.len() as f64;
    eprintln!(
        "5 numeros: qualidade delta/ridge={ratio_mean:.3}; amostras={}; cpu_wall={elapsed:.3}s; heap_readout={} B; interferencia={:+.4}",
        train_len * seeds.len() * tasks.len(),
        (cfg_base.n + 1) * std::mem::size_of::<f64>() * 3,
        table.iter().map(|r| r.6).sum::<f64>() / table.len() as f64
    );

    let rows = table
        .iter()
        .map(|(n, r, d, rd, eta, ep, it)| {
            format!(
                "    {{\"task\": \"{n}\", \"ridge_nmse\": {r:.6}, \"delta_tuned_nmse\": {d:.6}, \"delta_over_ridge\": {rd:.4}, \"eta\": {eta:.4}, \"epochs\": {ep:.1}, \"interference_delta\": {it:.4}}}"
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let verdict = if ratio_mean <= 1.2 {
        "GO-local-tuned"
    } else {
        "NO-GO-local-tuned"
    };
    let json = format!(
        "{{\n  \"probe\": \"S2b\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"seeds\": {},\n  \"train_len\": {train_len},\n  \"test_len\": {test_len},\n  \"washout\": {washout},\n  \"h1\": \"decidida 2026-12-21: sem backward global\",\n  \"validation\": \"ultimos 200 do treino (nunca o teste)\",\n  \"grid\": {{\"eta\": [0.001, 0.002, 0.005, 0.01, 0.02], \"epochs\": [5, 10, 20, 40]}},\n  \"tasks\": [\n{rows}\n  ],\n  \"five_numbers\": {{\n    \"qualidade_delta_over_ridge\": {ratio_mean:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_readout_bytes\": {},\n    \"interferencia_delta\": {:.4}\n  }},\n  \"verdict\": \"{verdict}\"\n}}\n",
        seeds.len(),
        train_len * seeds.len() * tasks.len(),
        (cfg_base.n + 1) * std::mem::size_of::<f64>() * 3,
        table.iter().map(|r| r.6).sum::<f64>() / table.len() as f64
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s2b_local_learning_tuned.json"), json).expect("write s2b artifact");

    assert!(
        table.iter().all(|r| r.1.is_finite() && r.1 > 0.0),
        "ridge invalido"
    );
    assert!(table.iter().all(|r| r.2.is_finite()), "delta invalido");
}

// ---------------------------------------------------------------------------
// S4 — solver guiado por proposta de fase (holdout de família)
// ---------------------------------------------------------------------------

fn ising_instance(n: usize, rng: &mut ChaCha8Rng, degree: usize) -> (Vec<f64>, Vec<f64>) {
    let mut j = vec![0.0f64; n * n];
    for i in 0..n {
        for _ in 0..degree {
            let k = rng.gen_range(0..n);
            if k != i {
                let w = rng.gen::<f64>() * 2.0 - 1.0;
                j[i * n + k] += w;
                j[k * n + i] += w;
            }
        }
    }
    // Viés latente compartilhado pelas famílias A e B + ruído por instância.
    let h: Vec<f64> = (0..n)
        .map(|i| {
            let bias = if (i * 7 + 3) % 10 < 6 { 1.0 } else { -1.0 };
            1.5 * bias + (rng.gen::<f64>() - 0.5)
        })
        .collect();
    (j, h)
}

fn solve_states(
    core: &mut BsbCore,
    j: &[f64],
    h: &[f64],
    n: usize,
    restarts: usize,
    seed: u64,
) -> Vec<Vec<i8>> {
    let mut out = Vec::with_capacity(restarts);
    let mut st = vec![1i8; n];
    for r in 0..restarts {
        core.relax_into(j, h, n, seed.wrapping_add(r as u64), &mut st);
        out.push(st.clone());
    }
    out
}

fn best_energy(states: &[Vec<i8>], j: &[f64], h: &[f64], n: usize) -> (Vec<i8>, f64) {
    let mut best = states[0].clone();
    let mut best_e = f64::INFINITY;
    for s in states {
        let e = certificate::energy(j, h, n, s);
        if e < best_e {
            best_e = e;
            best.copy_from_slice(s);
        }
    }
    (best, best_e)
}

fn phase_overlap(s: &[i8], p: &[f64]) -> f64 {
    s.iter().zip(p).map(|(&x, &y)| x as f64 * y).sum::<f64>() / s.len() as f64
}

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s4_solver_guided_proposal() {
    let t0 = Instant::now();
    let n = 48usize;
    let restarts = 5usize;
    let families = 24usize;
    let lambda = 1.0f64;
    let mut rng = ChaCha8Rng::seed_from_u64(SEED);
    let mut core = BsbCore::new(n, 200, 0.05);

    // Família A: experiência do próprio solver.
    let mut a_solutions: Vec<Vec<i8>> = Vec::new();
    for _ in 0..families {
        let (j, h) = ising_instance(n, &mut rng, 6);
        let states = solve_states(&mut core, &j, &h, n, restarts, rng.gen());
        let (best, _) = best_energy(&states, &j, &h, n);
        a_solutions.push(best);
    }
    // Proposta = média de fase (sinal da média das soluções de A).
    let mut p = vec![0.0f64; n];
    for s in &a_solutions {
        for i in 0..n {
            p[i] += s[i] as f64;
        }
    }
    for v in p.iter_mut() {
        *v /= a_solutions.len() as f64;
    }
    // Controle: mesma distribuição, coordenadas embaralhadas (sem informação).
    let mut p_ctrl = p.clone();
    for i in (1..n).rev() {
        let k = rng.gen_range(0..=i);
        p_ctrl.swap(i, k);
    }

    let mut e_base = Vec::new();
    let mut e_prior = Vec::new();
    let mut e_ctrl = Vec::new();
    let mut ov = Vec::new();
    for _ in 0..families {
        let (j, h) = ising_instance(n, &mut rng, 6);
        let (sb, base) = best_energy(
            &solve_states(&mut core, &j, &h, n, restarts, rng.gen()),
            &j,
            &h,
            n,
        );
        let h_prior: Vec<f64> = (0..n).map(|i| h[i] + lambda * p[i]).collect();
        let (_, ep) = best_energy(
            &solve_states(&mut core, &j, &h_prior, n, restarts, rng.gen()),
            &j,
            &h,
            n,
        );
        let h_ctrl: Vec<f64> = (0..n).map(|i| h[i] + lambda * p_ctrl[i]).collect();
        let ec = best_energy(
            &solve_states(&mut core, &j, &h_ctrl, n, restarts, rng.gen()),
            &j,
            &h,
            n,
        )
        .1;
        e_base.push(base);
        e_prior.push(ep);
        e_ctrl.push(ec);
        ov.push(phase_overlap(&sb, &p));
    }

    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let win_prior =
        e_base.iter().zip(&e_prior).filter(|(b, p)| p < b).count() as f64 / families as f64;
    let win_ctrl =
        e_base.iter().zip(&e_ctrl).filter(|(b, p)| p < b).count() as f64 / families as f64;
    let dh: Vec<f64> = e_prior.iter().zip(&e_base).map(|(p, b)| p - b).collect();
    let dh_ctrl: Vec<f64> = e_ctrl.iter().zip(&e_base).map(|(p, b)| p - b).collect();

    // Interferência: onde a proposta menos se sobrepõe, ela ajuda ou atrapalha?
    let mut order: Vec<usize> = (0..families).collect();
    order.sort_by(|&a, &b| ov[a].partial_cmp(&ov[b]).unwrap());
    let q = families / 4;
    let dh_low = mean(&order[..q].iter().map(|&i| dh[i]).collect::<Vec<_>>());
    let dh_high = mean(
        &order[families - q..]
            .iter()
            .map(|&i| dh[i])
            .collect::<Vec<_>>(),
    );

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!(
        "S4 SONDA (nao gate): holdout de familia; proposta = media de fase de A; lambda={lambda}"
    );
    eprintln!(
        "energia media: base {:.3}  proposta {:.3}  controle {:.3}",
        mean(&e_base),
        mean(&e_prior),
        mean(&e_ctrl)
    );
    eprintln!(
        "vitorias: proposta {win_prior:.2}  controle {win_ctrl:.2}  | delta H medio proposta {:+.4}  controle {:+.4}",
        mean(&dh),
        mean(&dh_ctrl)
    );
    eprintln!(
        "interferencia por sobreposicao: quartil baixo {:+.4}  quartil alto {:+.4}",
        dh_low, dh_high
    );
    eprintln!(
        "5 numeros: qualidade win={win_prior:.2} dH={:+.4}; amostras={}; cpu_wall={elapsed:.3}s; heap={} B; interferencia(baixo-alto)={:+.4}",
        mean(&dh),
        families * restarts * 3,
        n * n * std::mem::size_of::<f64>() + n * std::mem::size_of::<f64>() + restarts * n,
        dh_low - dh_high
    );

    let verdict = if win_prior >= 0.6 && mean(&dh) < 0.0 && win_ctrl <= win_prior {
        "GO-prior"
    } else {
        "NO-GO-prior"
    };
    let json = format!(
        "{{\n  \"probe\": \"S4\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"n\": {n},\n  \"families_a\": {families},\n  \"families_b\": {families},\n  \"restarts\": {restarts},\n  \"lambda\": {lambda},\n  \"mean_energy\": {{\"baseline\": {:.6}, \"prior\": {:.6}, \"control\": {:.6}}},\n  \"win_rate\": {{\"prior\": {win_prior:.4}, \"control\": {win_ctrl:.4}}},\n  \"mean_delta_h\": {{\"prior\": {:.6}, \"control\": {:.6}}},\n  \"interference_by_overlap\": {{\"low\": {dh_low:.6}, \"high\": {dh_high:.6}}},\n  \"five_numbers\": {{\n    \"qualidade_win_prior\": {win_prior:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_bytes\": {},\n    \"interferencia_low_minus_high\": {:.4}\n  }},\n  \"verdict\": \"{verdict}\"\n}}\n",
        mean(&e_base),
        mean(&e_prior),
        mean(&e_ctrl),
        mean(&dh),
        mean(&dh_ctrl),
        families * restarts * 3,
        n * n * std::mem::size_of::<f64>() + n * std::mem::size_of::<f64>() + restarts * n,
        dh_low - dh_high
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s4_solver_guided.json"), json).expect("write s4 artifact");

    assert!(
        e_base.iter().all(|e| e.is_finite()),
        "energia base invalida"
    );
    assert!(
        e_prior.iter().all(|e| e.is_finite()),
        "energia proposta invalida"
    );
}

// ---------------------------------------------------------------------------
// S2c — RLS focado (λ/esquecimento por validação)
// ---------------------------------------------------------------------------

fn rls_fit(x: &[Vec<f32>], y: &[f32], dim: usize, lambda: f32, forget: f32) -> RlsReadout {
    let mut r = RlsReadout::new(dim, lambda, forget).expect("rls");
    for (s, &t) in x.iter().zip(y) {
        r.observe(s, t).expect("obs");
    }
    r
}

fn rls_predict(r: &RlsReadout, x: &[Vec<f32>]) -> Vec<f64> {
    let mut out = [0.0f32; 1];
    let mut p = Vec::with_capacity(x.len());
    for s in x {
        r.predict_into(s, &mut out).expect("pred");
        p.push(out[0] as f64);
    }
    p
}

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s2c_rls_tuned() {
    let t0 = Instant::now();
    let cfg_base = ReservoirConfig::default();
    let (washout, train_len, test_len) = (100usize, 1200usize, 500usize);
    // Ensaio G4: família NOVA de seeds (nunca as da S2c original).
    let rehearsal = std::env::var("AETHER_G4_REHEARSAL").is_ok();
    let seeds: Vec<u64> = if rehearsal {
        (0..10u64)
            .map(|i| SEED ^ 0xC0FFEE ^ ((i + 1) * 0x9E37_79B9))
            .collect()
    } else {
        (0..10u64).map(|i| SEED ^ ((i + 1) * 0x9E37_79B9)).collect()
    };
    let mg = mackey_pairs(train_len + test_len + washout + 1);
    let (ni, nt) = narma10(train_len + test_len + washout + 1, 42);
    let tasks: Vec<(&str, Vec<f32>, Vec<f32>)> =
        vec![("mackey_glass", mg.0, mg.1), ("narma10", ni, nt)];
    let lambdas = [0.01f32, 0.05, 0.1];
    let forgets = [1.0f32, 0.995];

    let mut table: Vec<(String, f64, f64, f64, f64, f64, f64)> = Vec::new();
    for (name, inputs, targets) in &tasks {
        let mut ridge_v = Vec::new();
        let mut rls_v = Vec::new();
        let mut lam_v = Vec::new();
        let mut fg_v = Vec::new();
        let mut inter_v = Vec::new();
        for &seed in &seeds {
            let cfg = ReservoirConfig { seed, ..cfg_base };
            let mut states = collect_states(inputs, cfg, washout);
            states.truncate(train_len + test_len);
            let y: Vec<f32> = targets[washout..washout + train_len + test_len].to_vec();
            let (mut xtr, mut xte) = (states[..train_len].to_vec(), states[train_len..].to_vec());
            standardize(&mut xtr, &mut xte);
            let (ytr, yte) = (&y[..train_len], &y[train_len..]);
            let yte_f: Vec<f64> = yte.iter().map(|&v| v as f64).collect();

            let mut ridge = RidgeReadout::new(cfg.n).expect("ridge");
            for (s, &t) in xtr.iter().zip(ytr) {
                ridge.observe(s, t).expect("obs");
            }
            ridge.solve(1e-4).expect("solve");
            ridge_v.push(nmse(
                &xte.iter()
                    .map(|s| ridge.predict(s).expect("p") as f64)
                    .collect::<Vec<_>>(),
                &yte_f,
            ));

            // λ/esquecimento escolhidos SÓ na validação interna do treino.
            let inner = train_len - 200;
            let (xi, xv) = (&xtr[..inner], &xtr[inner..]);
            let (yi, yv) = (&ytr[..inner], &ytr[inner..]);
            let yv_f: Vec<f64> = yv.iter().map(|&v| v as f64).collect();
            let mut best = (f64::INFINITY, lambdas[0], forgets[0]);
            for &l in &lambdas {
                for &f in &forgets {
                    let r = rls_fit(xi, yi, cfg.n, l, f);
                    let e = nmse(&rls_predict(&r, xv), &yv_f);
                    if e < best.0 {
                        best = (e, l, f);
                    }
                }
            }
            let r = rls_fit(&xtr, ytr, cfg.n, best.1, best.2);
            rls_v.push(nmse(&rls_predict(&r, &xte), &yte_f));
            lam_v.push(best.1 as f64);
            fg_v.push(best.2 as f64);

            // Interferência com os mesmos λ/esquecimento.
            let q = train_len / 4;
            let mut ri = rls_fit(&xtr[..q], &ytr[..q], cfg.n, best.1, best.2);
            let a_test = &xtr[q..2 * q];
            let a_ref: Vec<f64> = ytr[q..2 * q].iter().map(|&v| v as f64).collect();
            let a1 = nmse(&rls_predict(&ri, a_test), &a_ref);
            for (s, &t) in xtr[2 * q..4 * q].iter().zip(&ytr[2 * q..4 * q]) {
                ri.observe(s, t).expect("obs");
            }
            let a2 = nmse(&rls_predict(&ri, a_test), &a_ref);
            inter_v.push(a2 - a1);
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (mr, ml) = (mean(&ridge_v), mean(&rls_v));
        table.push((
            name.to_string(),
            mr,
            ml,
            ml / mr,
            mean(&lam_v),
            mean(&fg_v),
            mean(&inter_v),
        ));
    }

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("S2c SONDA (nao gate): RLS com λ/esquecimento por validacao interna");
    eprintln!("task  ridge  rls  rls/ridge  lambda  forget  interferencia");
    for (n, r, l, rl, la, fg, it) in &table {
        eprintln!("{n:>12}  {r:.4}  {l:.4}  {rl:.3}  {la:.3}  {fg:.3}  {it:+.4}");
    }
    let ratio_mean = table.iter().map(|r| r.3).sum::<f64>() / table.len() as f64;
    eprintln!(
        "5 numeros: qualidade rls/ridge={ratio_mean:.3}; amostras={}; cpu_wall={elapsed:.3}s; heap_readout={} B; interferencia={:+.4}",
        train_len * seeds.len() * tasks.len(),
        (cfg_base.n + 1) * std::mem::size_of::<f64>() * 2,
        table.iter().map(|r| r.6).sum::<f64>() / table.len() as f64
    );

    let rows = table
        .iter()
        .map(|(n, r, l, rl, la, fg, it)| {
            format!(
                "    {{\"task\": \"{n}\", \"ridge_nmse\": {r:.6}, \"rls_nmse\": {l:.6}, \"rls_over_ridge\": {rl:.4}, \"lambda\": {la:.4}, \"forget\": {fg:.4}, \"interference_rls\": {it:.4}}}"
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let verdict = if ratio_mean <= 1.2 {
        "GO-rls"
    } else {
        "NO-GO-rls"
    };
    let json = format!(
        "{{\n  \"probe\": \"S2c\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"seeds\": {},\n  \"train_len\": {train_len},\n  \"test_len\": {test_len},\n  \"washout\": {washout},\n  \"h1\": \"decidida 2026-12-21: sem backward global (nao sem gradiente)\",\n  \"validation\": \"ultimos 200 do treino (nunca o teste)\",\n  \"grid\": {{\"lambda\": [0.01, 0.05, 0.1], \"forget\": [1.0, 0.995]}},\n  \"tasks\": [\n{rows}\n  ],\n  \"five_numbers\": {{\n    \"qualidade_rls_over_ridge\": {ratio_mean:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_readout_bytes\": {},\n    \"interferencia_rls\": {:.4}\n  }},\n  \"verdict\": \"{verdict}\"\n}}\n",
        seeds.len(),
        train_len * seeds.len() * tasks.len(),
        (cfg_base.n + 1) * std::mem::size_of::<f64>() * 2,
        table.iter().map(|r| r.6).sum::<f64>() / table.len() as f64
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    if !rehearsal {
        fs::write(dir.join("s2c_rls_tuned.json"), json).expect("write s2c artifact");
    }

    assert!(
        table.iter().all(|r| r.1.is_finite() && r.1 > 0.0),
        "ridge invalido"
    );
    assert!(table.iter().all(|r| r.2.is_finite()), "rls invalido");

    if rehearsal {
        // Critério congelado em docs/SPEC_G4_RLS_GATE.md ANTES desta corrida:
        // (1) rls/ridge <= 1,2 em TODA tarefa; (2) <= 1,0 em ao menos uma;
        // (3) interferência média <= 0. PASS técnico NÃO é gate: HITL decide.
        let per_task = table.iter().all(|r| r.3 <= 1.2);
        let one_wins = table.iter().any(|r| r.3 <= 1.0);
        let inter = table.iter().map(|r| r.6).sum::<f64>() / table.len() as f64;
        let pass = per_task && one_wins && inter <= 0.0;
        let json = format!(
            "{{\n  \"gate\": \"G4-RLS\",\n  \"kind\": \"ensaio de gate (nao promovido)\",\n  \"spec\": \"docs/SPEC_G4_RLS_GATE.md\",\n  \"seed\": {SEED},\n  \"seeds\": {},\n  \"criterion\": {{\"per_task_ratio_max\": 1.2, \"at_least_one_task_max\": 1.0, \"mean_interference_max\": 0.0}},\n  \"measured\": {{\"per_task\": {}, \"one_wins\": {}, \"mean_interference\": {inter:.4}}},\n  \"technical_pass\": {pass},\n  \"status\": \"{}\",\n  \"note\": \"255/HITL nao concedido por este ensaio\"\n}}\n",
            seeds.len(),
            per_task,
            one_wins,
            if pass {
                "PASS tecnico; HITL pendente"
            } else {
                "FAIL tecnico"
            }
        );
        fs::write(dir.join("g4_rls_gate.json"), json).expect("write g4 artifact");
        eprintln!(
            "G4-RLS ensaio: per_task={per_task} one_wins={one_wins} inter={inter:.4} -> {}",
            if pass {
                "PASS tecnico (HITL pendente)"
            } else {
                "FAIL tecnico"
            }
        );
    }
}

// ---------------------------------------------------------------------------
// S4b — proposta por instância via memória FHRR (não a média)
// ---------------------------------------------------------------------------

fn encode_phase(v: &[f64], n: usize, dim: usize) -> Vec<f32> {
    let mut p = vec![0.0f32; dim];
    for i in 0..n {
        p[i] = if v[i] >= 0.0 {
            0.0
        } else {
            std::f32::consts::PI
        };
    }
    p
}

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s4b_fhrr_proposal() {
    let t0 = Instant::now();
    let n = 48usize;
    let dim = 160usize;
    let restarts = 5usize;
    let families = 24usize;
    let lambda = 1.0f64;
    let mut rng = ChaCha8Rng::seed_from_u64(SEED);
    let mut core = BsbCore::new(n, 200, 0.05);

    // Família A: experiência do solver gravada em FHRR (chave = h, valor = solução).
    let mut a_solutions: Vec<Vec<i8>> = Vec::new();
    let role: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
    let mut mem = FhrrStore::with_traces(dim, 6).expect("fhrr");
    for _ in 0..families {
        let (j, h) = ising_instance(n, &mut rng, 6);
        let states = solve_states(&mut core, &j, &h, n, restarts, rng.gen());
        let (best, _) = best_energy(&states, &j, &h, n);
        let sf: Vec<f64> = best.iter().map(|&x| x as f64).collect();
        mem.add_fact(&encode_phase(&h, n, dim), &role, &encode_phase(&sf, n, dim))
            .expect("add_fact");
        a_solutions.push(best);
    }
    let mask = vec![true; dim];

    let mut e_base = Vec::new();
    let mut e_prop = Vec::new();
    let mut e_ctrl = Vec::new();
    let mut ov = Vec::new();
    let mut fallbacks = 0usize;
    for _ in 0..families {
        let (j, h) = ising_instance(n, &mut rng, 6);
        let (sb, base) = best_energy(
            &solve_states(&mut core, &j, &h, n, restarts, rng.gen()),
            &j,
            &h,
            n,
        );
        let q = mem
            .query_match(&encode_phase(&h, n, dim), &role, &mask)
            .expect("query");
        let proposal: Vec<f64> = if q.value_index < a_solutions.len() {
            a_solutions[q.value_index]
                .iter()
                .map(|&x| x as f64)
                .collect()
        } else {
            fallbacks += 1;
            vec![0.0; n]
        };
        let h_prop: Vec<f64> = (0..n).map(|i| h[i] + lambda * proposal[i]).collect();
        let ep = best_energy(
            &solve_states(&mut core, &j, &h_prop, n, restarts, rng.gen()),
            &j,
            &h,
            n,
        )
        .1;
        // Controle: solução aleatória de A, mesma escala, sem recuperação.
        let pick = rng.gen_range(0..a_solutions.len());
        let ctrl: Vec<f64> = a_solutions[pick].iter().map(|&x| x as f64).collect();
        let h_ctrl: Vec<f64> = (0..n).map(|i| h[i] + lambda * ctrl[i]).collect();
        let ec = best_energy(
            &solve_states(&mut core, &j, &h_ctrl, n, restarts, rng.gen()),
            &j,
            &h,
            n,
        )
        .1;
        e_base.push(base);
        e_prop.push(ep);
        e_ctrl.push(ec);
        ov.push(phase_overlap(&sb, &proposal));
    }

    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let win_prop =
        e_base.iter().zip(&e_prop).filter(|(b, p)| p < b).count() as f64 / families as f64;
    let win_ctrl =
        e_base.iter().zip(&e_ctrl).filter(|(b, p)| p < b).count() as f64 / families as f64;
    let dh: Vec<f64> = e_prop.iter().zip(&e_base).map(|(p, b)| p - b).collect();
    let dh_ctrl: Vec<f64> = e_ctrl.iter().zip(&e_base).map(|(p, b)| p - b).collect();
    let mut order: Vec<usize> = (0..families).collect();
    order.sort_by(|&a, &b| ov[a].partial_cmp(&ov[b]).unwrap());
    let q = families / 4;
    let dh_low = mean(&order[..q].iter().map(|&i| dh[i]).collect::<Vec<_>>());
    let dh_high = mean(
        &order[families - q..]
            .iter()
            .map(|&i| dh[i])
            .collect::<Vec<_>>(),
    );

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("S4b SONDA (nao gate): proposta por instancia via FHRR; lambda={lambda}; fallbacks={fallbacks}");
    eprintln!(
        "energia media: base {:.3}  proposta {:.3}  controle {:.3}",
        mean(&e_base),
        mean(&e_prop),
        mean(&e_ctrl)
    );
    eprintln!(
        "vitorias: proposta {win_prop:.2}  controle {win_ctrl:.2}  | delta H medio proposta {:+.4}  controle {:+.4}",
        mean(&dh),
        mean(&dh_ctrl)
    );
    eprintln!(
        "interferencia por sobreposicao: quartil baixo {:+.4}  quartil alto {:+.4}",
        dh_low, dh_high
    );
    eprintln!(
        "5 numeros: qualidade win={win_prop:.2} dH={:+.4}; amostras={}; cpu_wall={elapsed:.3}s; heap={} B; interferencia(baixo-alto)={:+.4}",
        mean(&dh),
        families * restarts * 3,
        mem.memory_bytes(),
        dh_low - dh_high
    );

    let verdict = if win_prop >= 0.6 && mean(&dh) < 0.0 && win_ctrl <= win_prop {
        "GO-fhrr-prior"
    } else {
        "NO-GO-fhrr-prior"
    };
    let json = format!(
        "{{\n  \"probe\": \"S4b\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"n\": {n},\n  \"dim\": {dim},\n  \"families_a\": {families},\n  \"families_b\": {families},\n  \"restarts\": {restarts},\n  \"lambda\": {lambda},\n  \"fallbacks\": {fallbacks},\n  \"mean_energy\": {{\"baseline\": {:.6}, \"proposal\": {:.6}, \"control\": {:.6}}},\n  \"win_rate\": {{\"proposal\": {win_prop:.4}, \"control\": {win_ctrl:.4}}},\n  \"mean_delta_h\": {{\"proposal\": {:.6}, \"control\": {:.6}}},\n  \"interference_by_overlap\": {{\"low\": {dh_low:.6}, \"high\": {dh_high:.6}}},\n  \"five_numbers\": {{\n    \"qualidade_win_proposal\": {win_prop:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_bytes\": {},\n    \"interferencia_low_minus_high\": {:.4}\n  }},\n  \"verdict\": \"{verdict}\"\n}}\n",
        mean(&e_base),
        mean(&e_prop),
        mean(&e_ctrl),
        mean(&dh),
        mean(&dh_ctrl),
        families * restarts * 3,
        mem.memory_bytes(),
        dh_low - dh_high
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s4b_fhrr_proposal.json"), json).expect("write s4b artifact");

    assert!(
        e_base.iter().all(|e| e.is_finite()),
        "energia base invalida"
    );
    assert!(
        e_prop.iter().all(|e| e.is_finite()),
        "energia proposta invalida"
    );
}

// ---------------------------------------------------------------------------
// S5 — lacuna de energia normalizada como sinal de abstenção
// ---------------------------------------------------------------------------

fn auc(scores: &[f64], positive: &[bool]) -> f64 {
    let mut wins = 0.0f64;
    let mut pos = 0.0f64;
    let mut neg = 0.0f64;
    for i in 0..scores.len() {
        if !positive[i] {
            continue;
        }
        pos += 1.0;
        for j in 0..scores.len() {
            if positive[j] {
                continue;
            }
            if scores[i] > scores[j] {
                wins += 1.0;
            } else if scores[i] == scores[j] {
                wins += 0.5;
            }
        }
    }
    for &p in positive {
        if !p {
            neg += 1.0;
        }
    }
    if pos == 0.0 || neg == 0.0 {
        return 0.5;
    }
    wins / (pos * neg)
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s5_energy_gap_abstention() {
    let t0 = Instant::now();
    let dim = 160usize;
    let traces = 6usize;
    let m = 64usize;
    let mut rng = ChaCha8Rng::seed_from_u64(SEED);
    let relation: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
    let relation_other: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
    let mut store = FhrrStore::with_traces(dim, traces).expect("store");
    let mut entities: Vec<Vec<f32>> = Vec::new();
    for _ in 0..m {
        let e: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
        let v: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
        store.add_fact(&e, &relation, &v).expect("add");
        entities.push(e);
    }
    let mask = vec![true; dim];

    // (is_id, correct, sim, role, margin, margin/|sim|)
    let mut rows: Vec<(bool, bool, f64, f64, f64, f64)> = Vec::new();
    let push = |rows: &mut Vec<(bool, bool, f64, f64, f64, f64)>,
                h: aether_engine::core::fhrr::FhrrMatch,
                is_id: bool,
                expected: Option<usize>| {
        let sim = h.similarity as f64;
        let margin = h.margin as f64;
        rows.push((
            is_id,
            expected.is_some_and(|i| h.value_index == i),
            sim,
            h.role_similarity as f64,
            margin,
            margin / sim.abs().max(1e-6),
        ));
    };
    for i in 0..m {
        let h = store
            .query_match(&entities[i], &relation, &mask)
            .expect("q");
        push(&mut rows, h, true, Some(i));
    }
    for _ in 0..m {
        let e: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
        let h = store.query_match(&e, &relation, &mask).expect("q");
        push(&mut rows, h, false, None);
    }
    for i in 0..m {
        let h = store
            .query_match(&entities[i], &relation_other, &mask)
            .expect("q");
        push(&mut rows, h, false, None);
    }

    let labels: Vec<bool> = rows.iter().map(|r| r.0).collect();
    let scores: [Vec<f64>; 4] = [
        rows.iter().map(|r| r.2).collect(),
        rows.iter().map(|r| r.3).collect(),
        rows.iter().map(|r| r.4).collect(),
        rows.iter().map(|r| r.5).collect(),
    ];
    let names = ["sim", "role", "margin", "margin_norm"];
    let mut per_score: Vec<(String, f64, f64, f64, f64)> = Vec::new();
    for (k, sc) in scores.iter().enumerate() {
        let cal: Vec<usize> = (0..rows.len()).filter(|&i| i % 2 == 0).collect();
        let tst: Vec<usize> = (0..rows.len()).filter(|&i| i % 2 == 1).collect();
        let mut id_cal: Vec<f64> = cal.iter().filter(|&&i| labels[i]).map(|&i| sc[i]).collect();
        id_cal.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let thr = percentile(&id_cal, 0.30);
        let id_t: Vec<usize> = tst.iter().copied().filter(|&i| labels[i]).collect();
        let neg_t: Vec<usize> = tst.iter().copied().filter(|&i| !labels[i]).collect();
        let coverage = id_t.iter().filter(|&&i| sc[i] >= thr).count() as f64 / id_t.len() as f64;
        let abst = neg_t.iter().filter(|&&i| sc[i] < thr).count() as f64 / neg_t.len() as f64;
        let false_act =
            id_t.iter().filter(|&&i| sc[i] >= thr && !rows[i].1).count() as f64 / id_t.len() as f64;
        per_score.push((
            names[k].into(),
            auc(
                &tst.iter().map(|&i| sc[i]).collect::<Vec<_>>(),
                &tst.iter().map(|&i| labels[i]).collect::<Vec<_>>(),
            ),
            coverage,
            abst,
            false_act,
        ));
    }

    // Interferência: margem dos 64 primeiros após gravar mais 64.
    let before: Vec<f64> = (0..m)
        .map(|i| {
            store
                .query_match(&entities[i], &relation, &mask)
                .expect("q")
                .margin as f64
        })
        .collect();
    for _ in 0..m {
        let e: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
        let v: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
        store.add_fact(&e, &relation, &v).expect("add");
    }
    let after: Vec<f64> = (0..m)
        .map(|i| {
            store
                .query_match(&entities[i], &relation, &mask)
                .expect("q")
                .margin as f64
        })
        .collect();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let interference = mean(&after) - mean(&before);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("S5 SONDA (nao gate): lacuna de energia como abstencao; m={m} D={dim}");
    eprintln!("score  AUC  cobertura  abstencao  false_act");
    for (n, a, c, ab, fa) in &per_score {
        eprintln!("{n:>12}  {a:.3}  {c:.3}  {ab:.3}  {fa:.3}");
    }
    let best = per_score
        .iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .expect("score");
    let gap_row = per_score
        .iter()
        .filter(|s| s.0 == "margin" || s.0 == "margin_norm")
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .expect("gap score");
    eprintln!(
        "5 numeros: qualidade AUC(gap {})={:.3}; melhor score geral {} AUC={:.3}; amostras={}; cpu_wall={elapsed:.3}s; heap={} B; interferencia(margem)={interference:+.4}",
        gap_row.0,
        gap_row.1,
        best.0,
        best.1,
        rows.len(),
        store.memory_bytes()
    );

    // O veredito é da HIPÓTESE (lacuna), não do melhor score da tabela: o papel
    // (role) já é um sinal existente e não conta como descoberta desta sonda.
    let verdict = if gap_row.1 > 0.8 && gap_row.3 >= 0.95 && gap_row.2 >= 0.7 && gap_row.4 == 0.0 {
        "GO-gap"
    } else {
        "NO-GO-gap"
    };
    let rows_json = per_score
        .iter()
        .map(|(n, a, c, ab, fa)| {
            format!(
                "    {{\"score\": \"{n}\", \"auc\": {a:.4}, \"coverage\": {c:.4}, \"abstention\": {ab:.4}, \"false_act\": {fa:.4}}}"
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let json = format!(
        "{{\n  \"probe\": \"S5\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"dim\": {dim},\n  \"facts\": {m},\n  \"queries\": {},\n  \"scores\": [\n{rows_json}\n  ],\n  \"gap_auc_melhor\": {:.4},\n  \"best_score_overall\": \"{}\",\n  \"five_numbers\": {{\n    \"qualidade_auc_gap\": {:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_bytes\": {},\n    \"interferencia_margem\": {interference:.4}\n  }},\n  \"verdict\": \"{verdict}\"\n}}\n",
        rows.len(),
        gap_row.1,
        best.0,
        gap_row.1,
        rows.len(),
        store.memory_bytes()
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s5_energy_gap.json"), json).expect("write s5 artifact");

    assert!(per_score.iter().all(|s| s.1.is_finite()), "AUC invalida");
    assert!(interference.is_finite(), "interferencia invalida");
}

// ---------------------------------------------------------------------------
// S1b — fronteira do cleanup denso (máscara mais difícil, 128 ocultas)
// ---------------------------------------------------------------------------

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s1b_dense_cleanup_boundary() {
    let t0 = Instant::now();
    let hidden = 128usize;
    let ms = [256usize, 512, 1024, 2048, 4096, 8192];
    let iters_sweep = [1usize, 2, 4, 8];
    let mut rows: Vec<(usize, usize)> = Vec::new();
    for iters in iters_sweep {
        let mut m_max = 0usize;
        for &m in &ms {
            let (err, _) = dense_run(m, iters, SEED, false, hidden);
            if err < ANGULAR_GATE {
                m_max = m;
            }
        }
        rows.push((iters, m_max));
    }
    let (ctrl, _) = dense_run(256, CLEANUP_CAP, SEED, true, hidden);
    let heap_largest = *ms.last().unwrap() * DIM * std::mem::size_of::<f32>();
    let elapsed = t0.elapsed().as_secs_f64();
    let m1 = rows[0].1;
    let m8 = rows[rows.len() - 1].1;
    let verdict = if m8 > m1 { "GO-iters" } else { "NO-GO-iters" };
    eprintln!("S1b SONDA (nao gate): fronteira do cleanup denso; hidden={hidden} D={DIM}");
    eprintln!("iters  M_max(erro < {ANGULAR_GATE} rad)");
    for (i, m) in &rows {
        eprintln!("  {i:>2}  {m}");
    }
    eprintln!(
        "5 numeros: qualidade M8/M1={:.2}; amostras={}; cpu_wall={elapsed:.3}s; heap_m8192={heap_largest} B; interferencia(M8-M1)={}",
        if m1 == 0 { 0.0 } else { m8 as f64 / m1 as f64 },
        ms.len() * iters_sweep.len() * 20,
        m8 as i64 - m1 as i64
    );

    let rows_json = rows
        .iter()
        .map(|(i, m)| format!("    {{\"iters\": {i}, \"m_max\": {m}}}"))
        .collect::<Vec<_>>()
        .join(",\n");
    let json = format!(
        "{{\n  \"probe\": \"S1b\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"dim\": {DIM},\n  \"hidden\": {hidden},\n  \"m_sweep\": {:?},\n  \"capacity\": [\n{rows_json}\n  ],\n  \"control_m256_rad\": {ctrl:.4},\n  \"five_numbers\": {{\n    \"qualidade_m8_over_m1\": {:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_m8192_bytes\": {heap_largest},\n    \"interferencia_m8_minus_m1\": {}\n  }},\n  \"verdict\": \"{verdict}\"\n}}\n",
        ms,
        if m1 == 0 { 0.0 } else { m8 as f64 / m1 as f64 },
        ms.len() * iters_sweep.len() * 20,
        m8 as i64 - m1 as i64
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s1b_dense_boundary.json"), json).expect("write s1b artifact");

    assert!(ctrl >= 0.5, "controle denso {ctrl} rad baixo demais");
    assert!(rows.iter().all(|r| r.1 <= *ms.last().unwrap()));
}

// ---------------------------------------------------------------------------
// S3 — reservoir de fase (dinâmica de Kuramoto congelada + readout ridge)
// ---------------------------------------------------------------------------

struct PhaseReservoir {
    n: usize,
    rows: Vec<Vec<(usize, f32)>>,
    w_in: Vec<f32>,
    theta: Vec<f32>,
    delta: Vec<f32>,
    leak: f32,
    coupling: f32,
    input_scale: f32,
}

impl PhaseReservoir {
    fn new(n: usize, degree: usize, seed: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let scale = 1.0 / (degree as f32).sqrt();
        let rows: Vec<Vec<(usize, f32)>> = (0..n)
            .map(|_| {
                (0..degree)
                    .map(|_| (rng.gen_range(0..n), (rng.gen::<f32>() * 2.0 - 1.0) * scale))
                    .collect()
            })
            .collect();
        let w_in = (0..n).map(|_| rng.gen::<f32>() * 2.0 - 1.0).collect();
        let theta = (0..n).map(|_| rng.gen::<f32>() * TAU).collect();
        Self {
            n,
            rows,
            w_in,
            theta,
            delta: vec![0.0; n],
            leak: 0.3,
            coupling: 0.5,
            input_scale: 0.5,
        }
    }

    fn step(&mut self, u: f32) {
        for j in 0..self.n {
            let th_j = self.theta[j];
            let mut s = 0.0f32;
            for &(k, w) in &self.rows[j] {
                s += w * (self.theta[k] - th_j).sin();
            }
            self.delta[j] = self.coupling * s + self.input_scale * self.w_in[j] * u;
        }
        for j in 0..self.n {
            self.theta[j] = (self.theta[j] + self.leak * self.delta[j]).rem_euclid(TAU);
        }
    }

    fn features(&self) -> Vec<f32> {
        let mut f = Vec::with_capacity(2 * self.n);
        for j in 0..self.n {
            f.push(self.theta[j].cos());
            f.push(self.theta[j].sin());
        }
        f
    }

    fn heap_bytes(&self) -> usize {
        self.rows
            .iter()
            .map(|r| r.capacity() * std::mem::size_of::<(usize, f32)>())
            .sum::<usize>()
            + (self.w_in.len() + self.theta.len() + self.delta.len()) * std::mem::size_of::<f32>()
    }
}

fn p50(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() {
        0.0
    } else {
        v[v.len() / 2]
    }
}

fn fit_eval_lam(xtr: &[Vec<f32>], ytr: &[f32], xte: &[Vec<f32>], yte: &[f64], lambda: f64) -> f64 {
    let dim = xtr[0].len();
    let mut r = RidgeReadout::new(dim).expect("ridge");
    for (s, &t) in xtr.iter().zip(ytr) {
        r.observe(s, t).expect("obs");
    }
    r.solve(lambda).expect("solve");
    let pred: Vec<f64> = xte
        .iter()
        .map(|s| r.predict(s).expect("pred") as f64)
        .collect();
    nmse(&pred, yte)
}

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s3_phase_reservoir() {
    let t0 = Instant::now();
    let cfg_base = ReservoirConfig::default();
    let (washout, train_len, test_len) = (100usize, 1200usize, 500usize);
    let seeds: [u64; 5] = [SEED, SEED ^ 0x11, SEED ^ 0x22, SEED ^ 0x33, SEED ^ 0x44];
    let mg = mackey_pairs(train_len + test_len + washout + 1);
    let (ni, nt) = narma10(train_len + test_len + washout + 1, 42);
    let tasks: Vec<(&str, Vec<f32>, Vec<f32>)> =
        vec![("mackey_glass", mg.0, mg.1), ("narma10", ni, nt)];

    let fit_eval = |xtr: &[Vec<f32>], ytr: &[f32], xte: &[Vec<f32>], yte: &[f64]| -> f64 {
        // λ escolhido na validação interna (nunca no teste), para os dois braços.
        let inner = xtr.len().saturating_sub(200).max(1);
        let yv: Vec<f64> = ytr[inner..].iter().map(|&v| v as f64).collect();
        let mut best = (f64::INFINITY, 1e-4f64);
        for lam in [1e-4f64, 1e-2, 1.0] {
            let e = fit_eval_lam(&xtr[..inner], &ytr[..inner], &xtr[inner..], &yv, lam);
            if e < best.0 {
                best = (e, lam);
            }
        }
        fit_eval_lam(xtr, ytr, xte, yte, best.1)
    };

    let mut table: Vec<(String, f64, f64, f64, f64, f64)> = Vec::new(); // task, tanh, phase, ratio, p50us, inter
    for (name, inputs, targets) in &tasks {
        let mut tanh_v = Vec::new();
        let mut phase_v = Vec::new();
        let mut p50_v = Vec::new();
        let mut inter_v = Vec::new();
        for &seed in &seeds {
            let mut tanh_states =
                collect_states(inputs, ReservoirConfig { seed, ..cfg_base }, washout);
            tanh_states.truncate(train_len + test_len);

            let mut pr = PhaseReservoir::new(100, 10, seed);
            let mut phase_states = Vec::new();
            let mut times = Vec::new();
            for (t, &u) in inputs.iter().enumerate() {
                let s = Instant::now();
                pr.step(u);
                let dt = s.elapsed().as_secs_f64() * 1e6;
                if t >= washout {
                    phase_states.push(pr.features());
                    times.push(dt);
                }
            }
            phase_states.truncate(train_len + test_len);
            p50_v.push(p50(times));

            let y: Vec<f32> = targets[washout..washout + train_len + test_len].to_vec();
            let (mut tt, mut tp) = (
                tanh_states[..train_len].to_vec(),
                phase_states[..train_len].to_vec(),
            );
            let (mut te_t, mut te_p) = (
                tanh_states[train_len..].to_vec(),
                phase_states[train_len..].to_vec(),
            );
            standardize(&mut tt, &mut te_t);
            standardize(&mut tp, &mut te_p);
            let (ytr, yte) = (&y[..train_len], &y[train_len..]);
            let yte_f: Vec<f64> = yte.iter().map(|&v| v as f64).collect();
            tanh_v.push(fit_eval(&tt, ytr, &te_t, &yte_f));
            phase_v.push(fit_eval(&tp, ytr, &te_p, &yte_f));

            // Interferência: readout treinado em B avaliado em A_test, menos
            // readout treinado em A avaliado em A_test (braço de fase).
            let q = train_len / 4;
            let a_ref: Vec<f64> = ytr[q..2 * q].iter().map(|&v| v as f64).collect();
            let a1 = fit_eval(&tp[..q], &ytr[..q], &tp[q..2 * q], &a_ref);
            let a2 = fit_eval(&tp[2 * q..4 * q], &ytr[2 * q..4 * q], &tp[q..2 * q], &a_ref);
            inter_v.push(a2 - a1);
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (mt, mp) = (mean(&tanh_v), mean(&phase_v));
        table.push((
            name.to_string(),
            mt,
            mp,
            mp / mt,
            mean(&p50_v),
            mean(&inter_v),
        ));
    }

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("S3 SONDA (nao gate): reservoir de fase (Kuramoto congelado) x tanh");
    eprintln!("task  tanh  phase  phase/tanh  p50_us  interferencia");
    for (n, t, p, r, p50v, it) in &table {
        eprintln!("{n:>12}  {t:.4}  {p:.4}  {r:.3}  {p50v:.1}  {it:+.4}");
    }
    let ratio_mean = table.iter().map(|r| r.3).sum::<f64>() / table.len() as f64;
    let p50_max = table.iter().map(|r| r.4).fold(0.0, f64::max);
    let inter_mean = table.iter().map(|r| r.5).sum::<f64>() / table.len() as f64;
    let heap = PhaseReservoir::new(100, 10, SEED).heap_bytes()
        + (2 * 100 + 1) * (2 * 100 + 1) * std::mem::size_of::<f64>();
    eprintln!(
        "5 numeros: qualidade phase/tanh={ratio_mean:.3}; amostras={}; cpu_wall={elapsed:.3}s; heap={heap} B; interferencia={inter_mean:+.4}",
        train_len * seeds.len() * tasks.len()
    );

    let verdict = if ratio_mean <= 2.0 && p50_max <= 10_000.0 {
        "GO-phase"
    } else {
        "NO-GO-phase"
    };
    let rows = table
        .iter()
        .map(|(n, t, p, r, p50v, it)| {
            format!(
                "    {{\"task\": \"{n}\", \"tanh_nmse\": {t:.6}, \"phase_nmse\": {p:.6}, \"phase_over_tanh\": {r:.4}, \"p50_us\": {p50v:.3}, \"interference_phase\": {it:.4}}}"
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let json = format!(
        "{{\n  \"probe\": \"S3\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"seeds\": {},\n  \"n\": 100,\n  \"degree\": 10,\n  \"leak\": 0.3,\n  \"coupling\": 0.5,\n  \"input_scale\": 0.5,\n  \"train_len\": {train_len},\n  \"test_len\": {test_len},\n  \"washout\": {washout},\n  \"tasks\": [\n{rows}\n  ],\n  \"five_numbers\": {{\n    \"qualidade_phase_over_tanh\": {ratio_mean:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_bytes\": {heap},\n    \"interferencia_phase\": {inter_mean:.4}\n  }},\n  \"verdict\": \"{verdict}\"\n}}\n",
        seeds.len(),
        train_len * seeds.len() * tasks.len()
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s3_phase_reservoir.json"), json).expect("write s3 artifact");

    assert!(table.iter().all(|r| r.1.is_finite() && r.2.is_finite()));
    assert!(p50_max <= 10_000.0, "p50 {p50_max} us acima de 10 ms");
}

// ---------------------------------------------------------------------------
// T0-coexistência: PLH + FHRR cabem juntos no envelope de 1,25 MB?
// ---------------------------------------------------------------------------

#[test]
fn t0_coexistence_plh_fhrr() {
    use aether_engine::core::phase_language::PlhMemory;

    // 20 termos por shard × 24 shards ≈ 480 entidades totais. A configuração
    // exata do número de 920 KB da outra sessão precisa ser fornecida; esta é
    // uma configuração plausível e declarada.
    let plh = PlhMemory::new(6, 20, SEED);
    let plh_bytes = plh.memory_bytes();

    let mut rng = ChaCha8Rng::seed_from_u64(SEED);
    let relation: Vec<f32> = (0..DIM).map(|_| rng.gen::<f32>() * TAU).collect();
    let mut store = FhrrStore::with_traces(DIM, TRACES).expect("store");
    for _ in 0..128 {
        let e: Vec<f32> = (0..DIM).map(|_| rng.gen::<f32>() * TAU).collect();
        let v: Vec<f32> = (0..DIM).map(|_| rng.gen::<f32>() * TAU).collect();
        store.add_fact(&e, &relation, &v).expect("add");
    }
    let store_bytes = store.memory_bytes();
    let organism_baseline = 225_460usize; // docs/T0_ENVELOPE.md (medido)
    let total = plh_bytes + store_bytes + organism_baseline;
    let envelope = 1_250_000usize;

    eprintln!(
        "T0-coexistencia: PLH {plh_bytes} B + FHRR(m=128) {store_bytes} B + organismo {organism_baseline} B = {total} B (envelope {envelope}) -> cabe={}",
        total <= envelope
    );
    let json = format!(
        "{{\n  \"probe\": \"T0-coexistencia\",\n  \"kind\": \"diagnostico\",\n  \"plh_config\": \"traces=6, terms=20 por shard (~480 entidades)\",\n  \"plh_bytes\": {plh_bytes},\n  \"fhrr_m128_bytes\": {store_bytes},\n  \"organism_baseline_bytes\": {organism_baseline},\n  \"total_bytes\": {total},\n  \"envelope_bytes\": {envelope},\n  \"fits\": {},\n  \"note\": \"soma de memory_bytes declarados; nao e medicao do allocador no step_into\"\n}}\n",
        total <= envelope
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("t0_coexistence.json"), json).expect("write t0 artifact");

    assert!(plh_bytes > 0 && store_bytes > 0);
}

// ---------------------------------------------------------------------------
// S5b — calibração do score de papel (role/warrant) para abstenção
// ---------------------------------------------------------------------------

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s5b_role_calibration() {
    let t0 = Instant::now();
    let dim = 160usize;
    let m = 64usize;
    let mut rng = ChaCha8Rng::seed_from_u64(SEED ^ 0xB0);
    let relation: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
    let relation_other: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
    let mut store = FhrrStore::with_traces(dim, TRACES).expect("store");
    let mut entities: Vec<Vec<f32>> = Vec::new();
    for _ in 0..m {
        let e: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
        let v: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
        store.add_fact(&e, &relation, &v).expect("add");
        entities.push(e);
    }
    let mask = vec![true; dim];

    let mut id: Vec<(f64, bool)> = Vec::new();
    let mut ood: Vec<f64> = Vec::new();
    let mut amb: Vec<f64> = Vec::new();
    for i in 0..m {
        let h = store
            .query_match(&entities[i], &relation, &mask)
            .expect("q");
        id.push((h.role_similarity as f64, h.value_index == i));
    }
    for _ in 0..m {
        let e: Vec<f32> = (0..dim).map(|_| rng.gen::<f32>() * TAU).collect();
        let h = store.query_match(&e, &relation, &mask).expect("q");
        ood.push(h.role_similarity as f64);
    }
    for i in 0..m {
        let h = store
            .query_match(&entities[i], &relation_other, &mask)
            .expect("q");
        amb.push(h.role_similarity as f64);
    }

    // Limiar na metade de calibração (pares) para cobertura >= 0,70; testa nos ímpares.
    let mut id_cal: Vec<f64> = id
        .iter()
        .enumerate()
        .filter(|(k, _)| k % 2 == 0)
        .map(|(_, v)| v.0)
        .collect();
    id_cal.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let thr = percentile(&id_cal, 0.30);
    let id_t: Vec<&(f64, bool)> = id
        .iter()
        .enumerate()
        .filter(|(k, _)| k % 2 == 1)
        .map(|(_, v)| v)
        .collect();
    let ood_t: Vec<f64> = ood
        .iter()
        .copied()
        .enumerate()
        .filter(|(k, _)| k % 2 == 1)
        .map(|(_, v)| v)
        .collect();
    let amb_t: Vec<f64> = amb
        .iter()
        .copied()
        .enumerate()
        .filter(|(k, _)| k % 2 == 1)
        .map(|(_, v)| v)
        .collect();
    let coverage = id_t.iter().filter(|v| v.0 >= thr).count() as f64 / id_t.len() as f64;
    let false_act = id_t.iter().filter(|v| v.0 >= thr && !v.1).count() as f64 / id_t.len() as f64;
    let abst_ood = ood_t.iter().filter(|&&s| s < thr).count() as f64 / ood_t.len() as f64;
    let abst_amb = amb_t.iter().filter(|&&s| s < thr).count() as f64 / amb_t.len() as f64;
    let min_id = id.iter().map(|v| v.0).fold(f64::INFINITY, f64::min);
    let max_neg = ood
        .iter()
        .chain(amb.iter())
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let margin = min_id - max_neg;
    let elapsed = t0.elapsed().as_secs_f64();

    eprintln!("S5b SONDA (nao gate): calibracao do role/warrant; m={m} D={dim}");
    eprintln!("limiar={thr:.4}  cobertura={coverage:.3}  abst_OOD={abst_ood:.3}  abst_amb={abst_amb:.3}  false_act={false_act:.3}");
    eprintln!("separacao: min(ID)={min_id:.4}  max(neg)={max_neg:.4}  margem={margin:.4}");
    eprintln!("5 numeros: qualidade margem={margin:.4}; amostras={}; cpu_wall={elapsed:.3}s; heap={} B; interferencia=0 (sem escrita)", m * 3, store.memory_bytes());

    let verdict = if coverage >= 0.7 && abst_ood >= 0.95 && abst_amb >= 0.95 && false_act == 0.0 {
        "GO-role"
    } else {
        "NO-GO-role"
    };
    let json = format!(
        "{{\n  \"probe\": \"S5b\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"dim\": {dim},\n  \"facts\": {m},\n  \"threshold\": {thr:.6},\n  \"coverage\": {coverage:.4},\n  \"abstention_ood\": {abst_ood:.4},\n  \"abstention_ambiguous\": {abst_amb:.4},\n  \"false_act\": {false_act:.4},\n  \"min_id_role\": {min_id:.6},\n  \"max_negative_role\": {max_neg:.6},\n  \"separation_margin\": {margin:.6},\n  \"five_numbers\": {{\n    \"qualidade_margem\": {margin:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_bytes\": {},\n    \"interferencia\": 0.0\n  }},\n  \"verdict\": \"{verdict}\"\n}}\n",
        m * 3,
        store.memory_bytes()
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s5b_role_calibration.json"), json).expect("write s5b artifact");

    assert!(thr.is_finite() && margin.is_finite());
}

// ---------------------------------------------------------------------------
// S4c — λ escolhido na família A (validação aninhada), aplicado no holdout B
// ---------------------------------------------------------------------------

#[test]
#[ignore = "sonda: rodar com -- --ignored --nocapture"]
fn s4c_lambda_on_a() {
    let t0 = Instant::now();
    let n = 48usize;
    let restarts = 5usize;
    let families = 24usize;
    let a_fit = 12usize;
    let mut rng = ChaCha8Rng::seed_from_u64(SEED ^ 0x5EED);
    let mut core = BsbCore::new(n, 200, 0.05);

    // Família A: metade para a proposta, metade para escolher λ.
    let a_instances: Vec<(Vec<f64>, Vec<f64>)> = (0..families)
        .map(|_| ising_instance(n, &mut rng, 6))
        .collect();
    let mut a_solutions: Vec<Vec<i8>> = Vec::new();
    for (j, h) in &a_instances[..a_fit] {
        let states = solve_states(&mut core, j, h, n, restarts, rng.gen());
        a_solutions.push(best_energy(&states, j, h, n).0);
    }
    let mut p = vec![0.0f64; n];
    for s in &a_solutions {
        for i in 0..n {
            p[i] += s[i] as f64;
        }
    }
    for v in p.iter_mut() {
        *v /= a_solutions.len() as f64;
    }

    let lambdas = [0.1f64, 0.25, 0.5, 1.0];
    let mut lam_scores: Vec<(f64, f64)> = Vec::new();
    for &lam in &lambdas {
        let mut dh = Vec::new();
        for (j, h) in &a_instances[a_fit..] {
            let base = best_energy(
                &solve_states(&mut core, j, h, n, restarts, rng.gen()),
                j,
                h,
                n,
            )
            .1;
            let h2: Vec<f64> = (0..n).map(|i| h[i] + lam * p[i]).collect();
            let ep = best_energy(
                &solve_states(&mut core, j, &h2, n, restarts, rng.gen()),
                j,
                h,
                n,
            )
            .1;
            dh.push(ep - base);
        }
        lam_scores.push((lam, dh.iter().sum::<f64>() / dh.len() as f64));
    }
    let (best_lam, best_score) =
        lam_scores
            .iter()
            .cloned()
            .fold((lambdas[0], f64::INFINITY), |acc, x| {
                if x.1 < acc.1 {
                    x
                } else {
                    acc
                }
            });

    // Holdout B com o λ escolhido em A.
    let mut e_base = Vec::new();
    let mut e_prop = Vec::new();
    let mut e_ctrl = Vec::new();
    for _ in 0..families {
        let (j, h) = ising_instance(n, &mut rng, 6);
        let base = best_energy(
            &solve_states(&mut core, &j, &h, n, restarts, rng.gen()),
            &j,
            &h,
            n,
        )
        .1;
        let h2: Vec<f64> = (0..n).map(|i| h[i] + best_lam * p[i]).collect();
        let ep = best_energy(
            &solve_states(&mut core, &j, &h2, n, restarts, rng.gen()),
            &j,
            &h,
            n,
        )
        .1;
        let mut pc = p.clone();
        for i in (1..n).rev() {
            let k = rng.gen_range(0..=i);
            pc.swap(i, k);
        }
        let h3: Vec<f64> = (0..n).map(|i| h[i] + best_lam * pc[i]).collect();
        let ec = best_energy(
            &solve_states(&mut core, &j, &h3, n, restarts, rng.gen()),
            &j,
            &h,
            n,
        )
        .1;
        e_base.push(base);
        e_prop.push(ep);
        e_ctrl.push(ec);
    }

    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let win_prop =
        e_base.iter().zip(&e_prop).filter(|(b, p)| p < b).count() as f64 / families as f64;
    let win_ctrl =
        e_base.iter().zip(&e_ctrl).filter(|(b, p)| p < b).count() as f64 / families as f64;
    let dh: Vec<f64> = e_prop.iter().zip(&e_base).map(|(p, b)| p - b).collect();
    let dh_ctrl: Vec<f64> = e_ctrl.iter().zip(&e_base).map(|(p, b)| p - b).collect();
    let transfer_gap = mean(&dh) - best_score;

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!(
        "S4c SONDA (nao gate): λ escolhido em A = {best_lam} (dH_A {best_score:+.4}); holdout B"
    );
    eprintln!(
        "energia media B: base {:.3}  proposta {:.3}  controle {:.3}",
        mean(&e_base),
        mean(&e_prop),
        mean(&e_ctrl)
    );
    eprintln!(
        "vitorias: proposta {win_prop:.2}  controle {win_ctrl:.2}  | dH_B {:+.4}  controle {:+.4}  gap(A->B) {:+.4}",
        mean(&dh),
        mean(&dh_ctrl),
        transfer_gap
    );
    eprintln!(
        "5 numeros: qualidade win={win_prop:.2} dH_B={:+.4}; amostras={}; cpu_wall={elapsed:.3}s; heap={} B; gap_A_para_B={transfer_gap:+.4}",
        mean(&dh),
        660 * restarts,
        n * n * std::mem::size_of::<f64>() + n * std::mem::size_of::<f64>() + restarts * n
    );

    let verdict = if win_prop >= 0.6 && mean(&dh) < 0.0 && win_ctrl <= win_prop {
        "GO-lambda-A"
    } else {
        "NO-GO-lambda-A"
    };
    let lam_json = lam_scores
        .iter()
        .map(|(l, d)| format!("    {{\"lambda\": {l}, \"mean_delta_h_a\": {d:.6}}}"))
        .collect::<Vec<_>>()
        .join(",\n");
    let json = format!(
        "{{\n  \"probe\": \"S4c\",\n  \"kind\": \"sonda\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"n\": {n},\n  \"a_fit\": {a_fit},\n  \"a_val\": {},\n  \"families_b\": {families},\n  \"restarts\": {restarts},\n  \"lambda_selection_a\": [\n{lam_json}\n  ],\n  \"chosen_lambda\": {best_lam},\n  \"mean_energy_b\": {{\"baseline\": {:.6}, \"proposal\": {:.6}, \"control\": {:.6}}},\n  \"win_rate_b\": {{\"proposal\": {win_prop:.4}, \"control\": {win_ctrl:.4}}},\n  \"mean_delta_h_b\": {{\"proposal\": {:.6}, \"control\": {:.6}}},\n  \"transfer_gap_a_to_b\": {transfer_gap:.6},\n  \"five_numbers\": {{\n    \"qualidade_win_proposal\": {win_prop:.4},\n    \"amostras\": {},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_bytes\": {},\n    \"gap_a_para_b\": {transfer_gap:.4}\n  }},\n  \"verdict\": \"{verdict}\"\n}}\n",
        families - a_fit,
        mean(&e_base),
        mean(&e_prop),
        mean(&e_ctrl),
        mean(&dh),
        mean(&dh_ctrl),
        660 * restarts,
        n * n * std::mem::size_of::<f64>() + n * std::mem::size_of::<f64>() + restarts * n
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("s4c_lambda_on_a.json"), json).expect("write s4c artifact");

    assert!(
        e_base.iter().all(|e| e.is_finite()),
        "energia base invalida"
    );
    assert!(best_lam > 0.0 && best_lam <= 1.0);
}
