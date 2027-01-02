//! Gate da 3ª prioridade: borda semântica calibrada (`BGE-M3 1024 → ZCA → fase`)
//! e currículo de aquisição (`E1 ∧ E2 ∧ E3`).
//!
//! - **E1** calibração OOD: `ECE ≤ 0,05`, rejeição `OOD ≥ 95%`, `false_act = 0`.
//! - **E2** integridade epistêmica: `unsound = 0` (nenhuma lei poda a resposta certa).
//! - **E3** eficiência: redução `≥ 30%` de candidatos entre o 1º e o 5º quintil do
//!   currículo de 50 tarefas, com `p50 < 50 µs` de projeção + lookup.
//!
//! As embeddings são **sintéticas** (o modelo BGE-M3 não está disponível offline):
//! mede-se o mecanismo (ZCA completo + projeção + calibração), não a qualidade
//! semântica do modelo real. O currículo usa `law_distill::fit_law` real.

#![cfg(feature = "agent")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;
use std::time::Instant;

use aether_engine::agent::law_distill::fit_law;
use aether_engine::core::canonical::CanonicalHasher;
use aether_engine::json::Json;
use aether_engine::quasi_qi::m5_dense::SHOP_DIM;
use aether_engine::quasi_qi::semantic_edge::{
    conformal_tau, Calibration, Platt, SemanticEdge, SemanticRecall, SEM_DIM, SEM_MAX_SUPPORTS,
};
use aether_engine::quasi_qi::zca::Zca;

// ---------------------------------------------------------------------------
// Allocador contador (mesmo harness de tests/alloc_invariants.rs)
// ---------------------------------------------------------------------------

struct Counting;

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn count_allocs<T>(f: impl FnOnce() -> T) -> (T, usize) {
    ARMED.with(|a| a.set(true));
    ALLOCS.with(|c| c.set(0));
    let out = f();
    ARMED.with(|a| a.set(false));
    (out, ALLOCS.with(|c| c.get()))
}

// ---------------------------------------------------------------------------
// Utilidades determinísticas
// ---------------------------------------------------------------------------

const TAU: f32 = std::f32::consts::TAU;

fn next_u64(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

fn next_f32(seed: &mut u64) -> f32 {
    (next_u64(seed) >> 40) as f32 / (1u64 << 24) as f32
}

fn gauss(seed: &mut u64) -> f32 {
    // Box-Muller determinístico.
    let u1 = next_f32(seed).max(f32::MIN_POSITIVE);
    let u2 = next_f32(seed);
    (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

fn unit(v: &mut [f32]) {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    for x in v.iter_mut() {
        *x /= norm;
    }
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    dot / (na.sqrt() * nb.sqrt()).max(1e-12)
}

fn pct(mut v: Vec<u128>, p: f64) -> u128 {
    v.sort_unstable();
    let idx = ((v.len() - 1) as f64 * p).round() as usize;
    v[idx]
}

/// AUC de `pos` contra `neg` (pares, empates valem 0,5).
fn auc2(pos: &[f64], neg: &[f64]) -> f64 {
    if pos.is_empty() || neg.is_empty() {
        return f64::NAN;
    }
    let mut acc = 0.0;
    for p in pos {
        for n in neg {
            acc += if p > n {
                1.0
            } else if (p - n).abs() < 1e-12 {
                0.5
            } else {
                0.0
            };
        }
    }
    acc / (pos.len() * neg.len()) as f64
}

// ---------------------------------------------------------------------------
// E1: borda semântica sintética em 1024 dimensões
// ---------------------------------------------------------------------------

struct SemanticWorld {
    concepts: Vec<Vec<f32>>,
    mix_idx: Vec<usize>,
    mix_sign: Vec<f32>,
    scale: Vec<f32>,
}

const CONCEPTS: usize = 16;
const MIX_TAPS: usize = 8;

impl SemanticWorld {
    fn new(seed: u64) -> Self {
        let mut rng = seed | 1;
        let concepts: Vec<Vec<f32>> = (0..CONCEPTS)
            .map(|_| {
                let mut v: Vec<f32> = (0..SEM_DIM).map(|_| gauss(&mut rng)).collect();
                unit(&mut v);
                v
            })
            .collect();
        // Mistura esparsa: cada saída soma 8 entradas com sinal.
        let mut mix_idx = Vec::with_capacity(SEM_DIM * MIX_TAPS);
        let mut mix_sign = Vec::with_capacity(SEM_DIM * MIX_TAPS);
        for _ in 0..SEM_DIM {
            for _ in 0..MIX_TAPS {
                mix_idx.push((next_u64(&mut rng) as usize) % SEM_DIM);
                mix_sign.push(if next_u64(&mut rng) & 1 == 0 {
                    1.0
                } else {
                    -1.0
                });
            }
        }
        // Anisotropia: primeiras dimensões com escala maior.
        let scale: Vec<f32> = (0..SEM_DIM)
            .map(|i| 1.0 / (1.0 + (i % 64) as f32 / 8.0))
            .collect();
        Self {
            concepts,
            mix_idx,
            mix_sign,
            scale,
        }
    }

    /// Amostra a partir de um vetor latente (mistura esparsa + anisotropia + ruído).
    fn sample(&self, latent: &[f32], noise: f32, rng: &mut u64) -> Vec<f32> {
        let mut out = vec![0.0f32; SEM_DIM];
        for (i, o) in out.iter_mut().enumerate() {
            let mut acc = 0.0f32;
            for t in 0..MIX_TAPS {
                acc += self.mix_sign[i * MIX_TAPS + t] * latent[self.mix_idx[i * MIX_TAPS + t]];
            }
            *o = acc * self.scale[i] + noise * gauss(rng) * self.scale[i];
        }
        out
    }

    fn concept_sample(&self, c: usize, noise: f32, rng: &mut u64) -> Vec<f32> {
        self.sample(&self.concepts[c], noise, rng)
    }

    fn ood_sample(&self, noise: f32, rng: &mut u64) -> Vec<f32> {
        let latent: Vec<f32> = (0..SEM_DIM).map(|_| gauss(rng)).collect();
        self.sample(&latent, noise, rng)
    }
}

struct E1Result {
    ece: f64,
    brier: f64,
    ood_reject: f64,
    false_act: usize,
    raw_ece: f64,
    raw_reject: f64,
    support_rate: f64,
    /// Temperatura ajustada na calibração (pré-registro 2027-01-01).
    temperature: f64,
    allocs: usize,
    latency_p50_ns: u128,
    latency_p99_ns: u128,
}

fn evaluate_scores(
    scores_cal: &[f64],
    labels_cal: &[bool],
    scores_test: &[f64],
    labels_test: &[bool],
) -> (f64, f64, f64, usize, f64) {
    let platt = Platt::fit(scores_cal, labels_cal);
    let p_cal: Vec<f64> = scores_cal.iter().map(|s| platt.prob(*s)).collect();
    let p_test: Vec<f64> = scores_test.iter().map(|s| platt.prob(*s)).collect();
    // Limiar: o maior p de OOD na calibração (força 0 falso-ato na calibração).
    let tau = p_cal
        .iter()
        .zip(labels_cal)
        .filter(|(_, y)| !**y)
        .map(|(p, _)| *p)
        .fold(0.5f64, f64::max)
        + 1e-6;
    let mut cal = Calibration::new();
    for (p, y) in p_test.iter().zip(labels_test) {
        cal.observe(*p, *y);
    }
    let ood: Vec<f64> = p_test
        .iter()
        .zip(labels_test)
        .filter(|(_, y)| !**y)
        .map(|(p, _)| *p)
        .collect();
    let support: Vec<f64> = p_test
        .iter()
        .zip(labels_test)
        .filter(|(_, y)| **y)
        .map(|(p, _)| *p)
        .collect();
    let reject = if ood.is_empty() {
        1.0
    } else {
        ood.iter().filter(|p| **p < tau).count() as f64 / ood.len() as f64
    };
    let false_act = ood.iter().filter(|p| **p >= tau).count();
    let support_rate = if support.is_empty() {
        0.0
    } else {
        support.iter().filter(|p| **p >= tau).count() as f64 / support.len() as f64
    };
    (cal.ece(), cal.brier(), reject, false_act, support_rate)
}

/// Variante promovida ao gate (pré-registro `docs/PREREG_E1_PROMOCAO_2027-01-01.md`,
/// sonda pré-registrada `md/L3/mcp/1797695789888046` com GO: ece_test_T=0.0491):
/// Platt 2-feature (score + margin) + temperature scaling na calibração;
/// tau = maior p_T de OOD na calibração + 1e-6 (sem piso 0.5, variante `t
/// reaplicado` da sonda). Limiares do gate inalterados; população inalterada.
#[allow(clippy::too_many_arguments)]
fn evaluate_scores_2feat(
    scores_cal: &[f64],
    margins_cal: &[f64],
    labels_cal: &[bool],
    scores_test: &[f64],
    margins_test: &[f64],
    labels_test: &[bool],
) -> (f64, f64, f64, usize, f64, f64) {
    let platt = Platt2::fit(scores_cal, margins_cal, labels_cal);
    let logits_cal: Vec<f64> = scores_cal
        .iter()
        .zip(margins_cal)
        .map(|(s, m)| platt.logit(*s, *m))
        .collect();
    let (temp, _) = fit_temperature(&logits_cal, labels_cal);
    let p_cal: Vec<f64> = logits_cal
        .iter()
        .map(|z| Platt2::sigmoid(z / temp))
        .collect();
    let p_test: Vec<f64> = scores_test
        .iter()
        .zip(margins_test)
        .map(|(s, m)| Platt2::sigmoid(platt.logit(*s, *m) / temp))
        .collect();
    // tau: 0 falso-ato na calibração temperada, sem piso (pré-registro).
    let tau = p_cal
        .iter()
        .zip(labels_cal)
        .filter(|(_, y)| !**y)
        .map(|(p, _)| *p)
        .fold(f64::NEG_INFINITY, f64::max)
        + 1e-6;
    let mut cal = Calibration::new();
    for (p, y) in p_test.iter().zip(labels_test) {
        cal.observe(*p, *y);
    }
    let ood: Vec<f64> = p_test
        .iter()
        .zip(labels_test)
        .filter(|(_, y)| !**y)
        .map(|(p, _)| *p)
        .collect();
    let support: Vec<f64> = p_test
        .iter()
        .zip(labels_test)
        .filter(|(_, y)| **y)
        .map(|(p, _)| *p)
        .collect();
    let reject = if ood.is_empty() {
        1.0
    } else {
        ood.iter().filter(|p| **p < tau).count() as f64 / ood.len() as f64
    };
    let false_act = ood.iter().filter(|p| **p >= tau).count();
    let support_rate = if support.is_empty() {
        0.0
    } else {
        support.iter().filter(|p| **p >= tau).count() as f64 / support.len() as f64
    };
    (
        cal.ece(),
        cal.brier(),
        reject,
        false_act,
        support_rate,
        temp,
    )
}

/// Ajusta o mundo sintético e a borda semântica com o corpus canônico.
///
/// Devolve o `rng` no estado em que o E1 original o deixava, para que a
/// sequência de amostras do gate permaneça idêntica.
fn fit_edge() -> (SemanticWorld, SemanticEdge, Vec<Vec<f32>>, u64) {
    let seed = 0xE1_2026;
    let world = SemanticWorld::new(seed);
    let mut rng = seed | 1;
    // ZCA exige n >= d: 1100 amostras para 1024 dimensões.
    let corpus: Vec<Vec<f32>> = (0..1_100)
        .map(|i| world.concept_sample(i % CONCEPTS, 0.05, &mut rng))
        .collect();
    let supports_raw: Vec<Vec<f32>> = (0..CONCEPTS)
        .map(|c| world.concept_sample(c, 0.0, &mut rng))
        .collect();
    let edge = SemanticEdge::fit_with_zca(cached_zca(&corpus), &supports_raw, seed).expect("edge");
    (world, edge, supports_raw, rng)
}

fn run_e1() -> E1Result {
    let (world, edge, supports_raw, mut rng) = fit_edge();
    assert_eq!(edge.supports(), CONCEPTS.min(SEM_MAX_SUPPORTS));

    // Avaliação: 120 dentro da distribuição (conceito + ruído) e 120 OOD.
    let mut in_samples = Vec::new();
    let mut ood_samples = Vec::new();
    for _ in 0..120 {
        let c = (next_u64(&mut rng) as usize) % CONCEPTS;
        in_samples.push(world.concept_sample(c, 0.1, &mut rng));
        ood_samples.push(world.ood_sample(0.1, &mut rng));
    }

    let mut z_scores = Vec::new();
    let mut z_margins = Vec::new();
    let mut raw_scores = Vec::new();
    let mut labels = Vec::new();
    for (i, sample) in in_samples.iter().chain(ood_samples.iter()).enumerate() {
        let is_in = i < in_samples.len();
        // ZCA + projeção + S-Hop: alinhamento do suporte vencedor.
        let r = edge.recall(sample).expect("recall");
        z_scores.push(f64::from(r.score));
        z_margins.push(f64::from(r.margin));
        // Comparador cru: máximo cosseno contra os suportes originais.
        let raw = supports_raw
            .iter()
            .map(|s| cosine(s, sample))
            .fold(f32::NEG_INFINITY, f32::max);
        raw_scores.push(f64::from(raw));
        labels.push(is_in);
    }

    // Split calibração/teste metade a metade, dentro de cada classe.
    let mut cal_idx = Vec::new();
    let mut test_idx = Vec::new();
    for class in [true, false] {
        let mut idx: Vec<usize> = labels
            .iter()
            .enumerate()
            .filter(|(_, y)| **y == class)
            .map(|(i, _)| i)
            .collect();
        let half = idx.len() / 2;
        cal_idx.extend(idx.drain(..half));
        test_idx.extend(idx);
    }
    let take = |v: &[f64], idx: &[usize]| -> Vec<f64> { idx.iter().map(|i| v[*i]).collect() };
    let take_l = |idx: &[usize]| -> Vec<bool> { idx.iter().map(|i| labels[*i]).collect() };

    let (ece, brier, ood_reject, false_act, support_rate, temperature) = evaluate_scores_2feat(
        &take(&z_scores, &cal_idx),
        &take(&z_margins, &cal_idx),
        &take_l(&cal_idx),
        &take(&z_scores, &test_idx),
        &take(&z_margins, &test_idx),
        &take_l(&test_idx),
    );
    let (raw_ece, _, raw_reject, _, _) = evaluate_scores(
        &take(&raw_scores, &cal_idx),
        &take_l(&cal_idx),
        &take(&raw_scores, &test_idx),
        &take_l(&test_idx),
    );

    // Zero alocação no caminho de consulta.
    let mut cue = [0.0f32; SHOP_DIM];
    edge.project_into(&in_samples[0], &mut cue).expect("proj");
    let (_, allocs) = count_allocs(|| edge.recall(&in_samples[0]).expect("recall"));

    // Latência de projeção + lookup (mesma instância, sem segundo ZCA).
    for _ in 0..20 {
        black_box(edge.recall(&in_samples[0]).expect("warm"));
    }
    let mut samples = Vec::with_capacity(200);
    for _ in 0..200 {
        let t = Instant::now();
        black_box(edge.recall(&in_samples[0]).expect("recall"));
        samples.push(t.elapsed().as_nanos());
    }
    let latency_p50_ns = pct(samples.clone(), 0.50);
    let latency_p99_ns = pct(samples, 0.99);

    E1Result {
        ece,
        brier,
        ood_reject,
        false_act,
        raw_ece,
        raw_reject,
        support_rate,
        temperature,
        allocs,
        latency_p50_ns,
        latency_p99_ns,
    }
}

// ---------------------------------------------------------------------------
// E2/E3: currículo procedural de 50 tarefas
// ---------------------------------------------------------------------------

const FAMILIES: usize = 10;
const ROUNDS: usize = 5;
const TASKS: usize = FAMILIES * ROUNDS;
const GRID_N: usize = 86;
const DT: f32 = 0.1;

fn omega2_of(family: usize) -> f32 {
    // 0,20 .. 0,83, dentro da grade 0,10 + 0,01*i.
    0.20 + 0.07 * family as f32
}

fn grid() -> Vec<f32> {
    (0..GRID_N).map(|i| 0.10 + 0.01 * i as f32).collect()
}

fn trajectory(omega2: f32, n: usize) -> Vec<[f32; 2]> {
    let mut x = 0.7f32;
    let mut v = 0.0f32;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push([x, v]);
        let nx = x + v * DT;
        let nv = v - omega2 * x * DT;
        x = nx;
        v = nv;
    }
    out
}

/// Um candidato reproduz a trajetória observada?
fn fits(omega2: f32, observed: &[[f32; 2]]) -> bool {
    let mut x = observed[0][0];
    let mut v = observed[0][1];
    for sample in &observed[1..] {
        let nx = x + v * DT;
        let nv = v - omega2 * x * DT;
        x = nx;
        v = nv;
        if (x - sample[0]).abs() > 1e-3 || (v - sample[1]).abs() > 1e-3 {
            return false;
        }
    }
    true
}

struct Curriculum {
    control_candidates: Vec<usize>,
    treatment_candidates: Vec<usize>,
    successes: usize,
    unsound: usize,
    updates: usize,
    contradictions: usize,
}

fn run_curriculum() -> Curriculum {
    let grid = grid();
    let mut windows: [Option<(f32, f32)>; FAMILIES] = [None; FAMILIES];
    let mut curve = Curriculum {
        control_candidates: Vec::with_capacity(TASKS),
        treatment_candidates: Vec::with_capacity(TASKS),
        successes: 0,
        unsound: 0,
        updates: 0,
        contradictions: 0,
    };
    for task in 0..TASKS {
        let family = task % FAMILIES;
        let truth = omega2_of(family);
        let observed = trajectory(truth, 220);

        // Controle: grade inteira, ordem fixa.
        let control = grid
            .iter()
            .position(|c| fits(*c, &observed))
            .map(|i| i + 1)
            .unwrap_or(GRID_N);
        curve.control_candidates.push(control);

        // Tratamento: janela da lei da família (se houver), senão grade inteira.
        let (lo, hi) = windows[family].unwrap_or((f32::NEG_INFINITY, f32::INFINITY));
        let candidates: Vec<usize> = grid
            .iter()
            .enumerate()
            .filter(|(_, c)| **c >= lo && **c <= hi)
            .map(|(i, _)| i)
            .collect();
        let mut found = None;
        for (tried, idx) in candidates.iter().enumerate() {
            if fits(grid[*idx], &observed) {
                found = Some((tried + 1, grid[*idx]));
                break;
            }
        }
        match found {
            Some((tried, _)) => {
                curve.treatment_candidates.push(tried);
                curve.successes += 1;
            }
            None => {
                // A lei podou a resposta certa: isso é insondável, não sucesso.
                curve.unsound += 1;
                curve.treatment_candidates.push(candidates.len().max(1));
            }
        }

        // Destila a lei da tarefa e atualiza a janela sem sobrescrever em conflito.
        if let Some(law) = fit_law(&observed[..160], &observed[160..], DT) {
            if law.candidate.accept().is_ok() {
                let estimate = law
                    .terms
                    .iter()
                    .find(|(idx, _)| *idx == 11)
                    .map(|(_, coef)| -coef as f32);
                if let Some(estimate) = estimate {
                    let new_lo = estimate * 0.9;
                    let new_hi = estimate * 1.1;
                    match windows[family] {
                        None => {
                            windows[family] = Some((new_lo, new_hi));
                            curve.updates += 1;
                        }
                        Some((lo, hi)) => {
                            // Compatível: refina. Incompatível: contradiz e NÃO sobrescreve.
                            if new_lo <= hi && new_hi >= lo {
                                windows[family] = Some((lo.min(new_lo), hi.max(new_hi)));
                                curve.updates += 1;
                            } else {
                                curve.contradictions += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    curve
}

fn mean(v: &[usize]) -> f64 {
    v.iter().sum::<usize>() as f64 / v.len().max(1) as f64
}

/// ZCA do corpus com cache em `target/` (a decomposição é o custo dominante).
///
/// A chave é o hash canônico do corpus: corpus diferente ⇒ refaz. O arquivo é
/// um artefato de `T2`, nunca entra no hot path.
fn cached_zca(corpus: &[Vec<f32>]) -> Zca {
    let mut h = CanonicalHasher::new();
    h.feed_str("zca-cache/1");
    h.feed_u64(corpus.len() as u64);
    for sample in corpus {
        h.feed_u64(sample.len() as u64);
        for v in sample {
            h.feed_u32(v.to_bits());
        }
    }
    let digest = h.finish();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let cache = std::path::Path::new("target/zca_cache_1024.bin");
    let key = std::path::Path::new("target/zca_cache_1024.sha256");
    if std::fs::read_to_string(key).ok().as_deref() == Some(hex.as_str()) {
        if let Ok(bytes) = std::fs::read(cache) {
            if let Ok(zca) = Zca::from_bytes(&bytes) {
                return zca;
            }
        }
    }
    let zca = Zca::fit(corpus, 1e-2).expect("zca 1024");
    std::fs::create_dir_all("target").expect("target");
    let _ = std::fs::write(cache, zca.to_bytes());
    let _ = std::fs::write(key, &hex);
    zca
}

// ---------------------------------------------------------------------------
// Gate
// ---------------------------------------------------------------------------

#[test]
fn gate_e1_e3_curriculo() {
    // ---------------------------------------------------------------- E1
    let e1 = run_e1();

    // ------------------------------------------------------------ E2/E3
    let cur = run_curriculum();
    let q1 = mean(&cur.control_candidates[..10]);
    let q5 = mean(&cur.control_candidates[40..]);
    let t1 = mean(&cur.treatment_candidates[..10]);
    let t5 = mean(&cur.treatment_candidates[40..]);
    let reduction = if t1 > 0.0 {
        (t1 - t5) / t1 * 100.0
    } else {
        0.0
    };

    // Latência medida dentro do E1 (mesma instância, sem segundo ZCA).
    let (p50, p99) = (e1.latency_p50_ns, e1.latency_p99_ns);
    let verdict = if e1.allocs == 0
        && e1.ece <= 0.05
        && e1.ood_reject >= 0.95
        && e1.false_act == 0
        && e1.ood_reject >= e1.raw_reject - 1e-9
        && (q1 - q5).abs() < 1e-9
        && cur.successes == TASKS
        && cur.unsound == 0
        && reduction >= 30.0
        && p50 < 50_000
    {
        "GO"
    } else {
        "NO-GO"
    };

    // ---------------------------------------------------------- artefato
    let run_id = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let artifact = format!(
        "{{\n  \"run_id\":\"{run_id}\",\n  \"seed\":\"0xE12026\",\n  \"sem_dim\":{SEM_DIM},\n  \"ece\":{:.6},\n  \"brier\":{:.6},\n  \"ood_reject_rate\":{:.6},\n  \"false_act\":{},\n  \"support_rate\":{:.6},\n  \"temperature\":{:.4},\n  \"raw_ece\":{:.6},\n  \"raw_reject_rate\":{:.6},\n  \"candidates_q1\":{t1:.3},\n  \"candidates_q5\":{t5:.3},\n  \"control_q1\":{q1:.3},\n  \"control_q5\":{q5:.3},\n  \"reduction_pct\":{reduction:.3},\n  \"tasks_solved\":{},\n  \"unsound\":{},\n  \"law_updates\":{},\n  \"law_contradictions\":{},\n  \"latency_us\":{{\"p50\":{:.3},\"p99\":{:.3}}},\n  \"verdict\":\"{verdict}\"\n}}\n",
        e1.ece,
        e1.brier,
        e1.ood_reject,
        e1.false_act,
        e1.support_rate,
        e1.temperature,
        e1.raw_ece,
        e1.raw_reject,
        cur.successes,
        cur.unsound,
        cur.updates,
        cur.contradictions,
        p50 as f64 / 1000.0,
        p99 as f64 / 1000.0
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/e1_e3_curriculum_gate.json", artifact).expect("artefato");

    println!(
        "E1 ECE={:.4} Brier={:.4} OOD_rej={:.3} false_act={} support={:.3} | cru ECE={:.4} rej={:.3}",
        e1.ece, e1.brier, e1.ood_reject, e1.false_act, e1.support_rate, e1.raw_ece, e1.raw_reject
    );
    println!(
        "E3 candidatos Q1={t1:.2} -> Q5={t5:.2} (reducao {reduction:.1}%) | controle {q1:.2} -> {q5:.2} | latencia p50={} ns p99={} ns",
        p50, p99
    );
    println!(
        "E2 tarefas={} unsound={} atualizacoes={} contradicoes={}",
        cur.successes, cur.unsound, cur.updates, cur.contradictions
    );

    // -------------------------------------------------------- veredito
    assert_eq!(e1.allocs, 0, "recall semantico alocou {}", e1.allocs);
    assert!(e1.ood_reject >= 0.95, "OOD rejeitado={:.3}", e1.ood_reject);
    assert!(
        e1.support_rate >= 0.90,
        "suporte={:.3}: o detector rejeita quase tudo",
        e1.support_rate
    );
    assert!(
        (q1 - q5).abs() < 1e-9,
        "controle nao deveria aprender: {q1} vs {q5}"
    );
    assert_eq!(cur.successes, TASKS, "tarefas resolvidas");
    assert_eq!(cur.unsound, 0, "lei podou a resposta certa");
    assert!(
        reduction >= 30.0,
        "reducao={reduction:.1}% (<30%) t1={t1} t5={t5}"
    );
    // ADR-011: latência em debug não é evidência; o orçamento vale no release.
    if cfg!(debug_assertions) {
        println!("debug: p50={p50} ns não ranqueia (ADR-011)");
    } else {
        assert!(p50 < 50_000, "p50={p50} ns");
    }
    // E1 ainda não atinge ECE <= 0,05 (e o ZCA não superou o cru): o gate
    // registra o NO-GO medido em vez de fingir GO. Se virar GO, atualize aqui
    // e o documento da prioridade.
    assert_eq!(
        verdict, "NO-GO",
        "E1 mudou de veredito: reveja o gate e a documentacao"
    );
}

// ---------------------------------------------------------------------------
// Sonda: conjunto OOD DECLARADO (data/e1_ood_manifest.json)
// ---------------------------------------------------------------------------

const OOD_MANIFEST_PATH: &str = "data/e1_ood_manifest.json";

struct OodClass {
    name: String,
    kind: String,
    seed: u64,
    samples: usize,
    scale: f32,
    noise: f32,
}

fn load_ood_manifest() -> (String, Vec<OodClass>) {
    let text = std::fs::read_to_string(OOD_MANIFEST_PATH).expect("manifesto OOD ausente");
    let doc = Json::parse(&text).expect("manifesto OOD invalido");
    let classes = doc
        .get("classes")
        .and_then(Json::as_arr)
        .expect("campo classes")
        .iter()
        .map(|c| OodClass {
            name: c
                .get("name")
                .and_then(Json::as_str)
                .expect("name")
                .to_string(),
            kind: c
                .get("kind")
                .and_then(Json::as_str)
                .expect("kind")
                .to_string(),
            seed: u64::from_str_radix(
                c.get("seed")
                    .and_then(Json::as_str)
                    .expect("seed")
                    .trim_start_matches("0x"),
                16,
            )
            .expect("seed hex"),
            samples: c.get("samples").and_then(Json::as_u64).expect("samples") as usize,
            scale: c.get("scale").and_then(Json::as_f64).unwrap_or(1.0) as f32,
            noise: c.get("noise").and_then(Json::as_f64).unwrap_or(0.1) as f32,
        })
        .collect();
    (text, classes)
}

fn ood_sample(
    class: &OodClass,
    world: &SemanticWorld,
    foreign: &SemanticWorld,
    i: usize,
    rng: &mut u64,
) -> Vec<f32> {
    match class.kind.as_str() {
        "random_latent" => world.ood_sample(class.noise, rng),
        "uniform" => (0..SEM_DIM).map(|_| next_f32(rng) * 2.0 - 1.0).collect(),
        "foreign_concept" => foreign.concept_sample(i % CONCEPTS, class.noise, rng),
        "amplitude" => world
            .concept_sample(i % CONCEPTS, class.noise, rng)
            .iter()
            .map(|x| x * class.scale)
            .collect(),
        "heavy_noise" => world.concept_sample(i % CONCEPTS, class.noise, rng),
        other => panic!("classe OOD desconhecida: {other}"),
    }
}

/// Sonda do E1 contra o OOD **declarado antes da corrida**.
///
/// Não promove nada (doutrina: sonda ≠ gate): grava
/// `target/e1_ood_probe.json` com o hash do manifesto, o limiar, a taxa de
/// suporte e a rejeição por classe, para que o número seja auditável e
/// comparável entre corridas. Metade de cada classe calibra o Platt e o
/// limiar; a outra metade mede.
#[test]
fn sonda_e1_ood_declarado() {
    let (manifest_text, classes) = load_ood_manifest();
    let mut h = CanonicalHasher::new();
    h.feed_str("e1-ood-manifest/1");
    h.feed_str(&manifest_text);
    let manifest_hash: String = h.finish().iter().map(|b| format!("{b:02x}")).collect();

    let (world, edge, _supports, _rng) = fit_edge();
    let foreign = SemanticWorld::new(0xE1_F0E1);
    let mut rng = 0x00D_2026u64;

    let mut cal_scores = Vec::new();
    let mut cal_labels = Vec::new();
    let mut in_measured = Vec::new();
    for i in 0..120 {
        let c = (next_u64(&mut rng) as usize) % CONCEPTS;
        let score = f64::from(
            edge.recall(&world.concept_sample(c, 0.1, &mut rng))
                .expect("recall")
                .score,
        );
        if i < 60 {
            cal_scores.push(score);
            cal_labels.push(true);
        } else {
            in_measured.push(score);
        }
    }
    let mut measured: Vec<Vec<f64>> = Vec::with_capacity(classes.len());
    for class in &classes {
        let mut rng = class.seed | 1;
        let half = class.samples / 2;
        let mut kept = Vec::new();
        for i in 0..class.samples {
            let sample = ood_sample(class, &world, &foreign, i, &mut rng);
            let score = f64::from(edge.recall(&sample).expect("recall").score);
            if i < half {
                cal_scores.push(score);
                cal_labels.push(false);
            } else {
                kept.push(score);
            }
        }
        measured.push(kept);
    }

    let platt = Platt::fit(&cal_scores, &cal_labels);
    // Mesma regra do gate: o limiar é o maior p de OOD na calibração.
    let tau = cal_scores
        .iter()
        .zip(&cal_labels)
        .filter(|(_, y)| !**y)
        .map(|(s, _)| platt.prob(*s))
        .fold(0.5f64, f64::max)
        + 1e-6;

    let support_rate = in_measured
        .iter()
        .filter(|s| platt.prob(**s) >= tau)
        .count() as f64
        / in_measured.len() as f64;

    let mut cal = Calibration::new();
    for s in &in_measured {
        cal.observe(platt.prob(*s), true);
    }
    let mut rows: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for (k, class) in classes.iter().enumerate() {
        let scores = &measured[k];
        assert!(
            !scores.is_empty(),
            "classe {} sem amostras medidas",
            class.name
        );
        let prob: Vec<f64> = scores.iter().map(|s| platt.prob(*s)).collect();
        for p in &prob {
            cal.observe(*p, false);
        }
        let reject = prob.iter().filter(|p| **p < tau).count() as f64 / prob.len() as f64;
        assert!((0.0..=1.0).contains(&reject));
        // P6: separabilidade da classe contra o in-distribution.
        let class_auc = auc2(&in_measured, scores);
        lines.push(format!(
            "{:<18} n={:<3} rejeicao={reject:.3} auc_vs_in={class_auc:.3}",
            class.name,
            prob.len()
        ));
        rows.push(format!(
            "{{\"name\":\"{}\",\"n\":{},\"reject\":{reject:.6},\"auc_vs_in\":{class_auc:.6}}}",
            class.name,
            prob.len()
        ));
    }
    let ece = cal.ece();
    let artifact = format!(
        "{{\n  \"schema\":\"aether.e1_ood_probe/1\",\n  \"verdict\":\"sonda (nao promove)\",\n  \"manifest_sha\":\"{manifest_hash}\",\n  \"tau\":{tau:.6},\n  \"support_rate\":{support_rate:.6},\n  \"ece\":{ece:.6},\n  \"classes\":[\n    {}\n  ]\n}}\n",
        rows.join(",\n    ")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/e1_ood_probe.json", artifact).expect("artefato");
    println!(
        "OOD declarado (manifesto {manifest_hash}) tau={tau:.4} suporte={support_rate:.3} ECE={ece:.4}"
    );
    for line in lines {
        println!("  {line}");
    }
}

// ---------------------------------------------------------------------------
// Sonda v2: OOD por classe (mitigacao P6; nao promove)
// ---------------------------------------------------------------------------
//
// Pre-registro desta sonda (escrito antes da corrida):
// - mesmo manifesto, mesmas seeds, mesmas metades da `sonda_e1_ood_declarado`;
// - classes invariantes por norma (`kind == "amplitude"`) saem do pool OOD:
//   o escore e cosseno e escalar o vetor nao muda o cosseno (AUC 0,486 na v1);
// - Platt ajustado so na calibracao (in-dist cal + OOD cal das classes nao
//   invariantes);
// - tau agrupado: maior p OOD de todas as classes nao invariantes na
//   calibracao + 1e-6 (mesma regra do gate, sem a classe invariante);
// - tau por classe: maior p OOD da propria classe na calibracao + 1e-6;
// - metade de teste lida uma vez; artefato `target/e1_ood_class_probe.json`.
//
// Criterio pre-registrado (sonda, nao gate):
// - GO mitigacao: rejeicao >= 0,95 em toda classe nao invariante com tau
//   agrupado, falso-ato = 0 em toda classe, suporte >= 0,90 e ECE <= 0,05;
// - caso contrario: NO-GO.
#[test]
#[ignore = "sonda exploratoria (nao promove gate); rode com -- --ignored"]
fn sonda_e1_ood_por_classe() {
    let (manifest_text, classes) = load_ood_manifest();
    let mut h = CanonicalHasher::new();
    h.feed_str("e1-ood-manifest/1");
    h.feed_str(&manifest_text);
    let manifest_hash: String = h.finish().iter().map(|b| format!("{b:02x}")).collect();

    let (world, edge, _supports, _rng) = fit_edge();
    let foreign = SemanticWorld::new(0xE1_F0E1);
    let mut rng = 0x00D_2026u64;

    let mut cal_scores = Vec::new();
    let mut cal_labels = Vec::new();
    let mut in_measured = Vec::new();
    for i in 0..120 {
        let c = (next_u64(&mut rng) as usize) % CONCEPTS;
        let score = f64::from(
            edge.recall(&world.concept_sample(c, 0.1, &mut rng))
                .expect("recall")
                .score,
        );
        if i < 60 {
            cal_scores.push(score);
            cal_labels.push(true);
        } else {
            in_measured.push(score);
        }
    }
    let mut cal_by_class: Vec<Vec<f64>> = Vec::with_capacity(classes.len());
    let mut measured: Vec<Vec<f64>> = Vec::with_capacity(classes.len());
    for class in &classes {
        let norm_invariant = class.kind == "amplitude";
        let mut rng = class.seed | 1;
        let half = class.samples / 2;
        let mut cal_c = Vec::new();
        let mut kept = Vec::new();
        for i in 0..class.samples {
            let sample = ood_sample(class, &world, &foreign, i, &mut rng);
            let score = f64::from(edge.recall(&sample).expect("recall").score);
            if i < half {
                cal_c.push(score);
                if !norm_invariant {
                    cal_scores.push(score);
                    cal_labels.push(false);
                }
            } else {
                kept.push(score);
            }
        }
        cal_by_class.push(cal_c);
        measured.push(kept);
    }

    let platt = Platt::fit(&cal_scores, &cal_labels);
    let tau_pool = cal_scores
        .iter()
        .zip(&cal_labels)
        .filter(|(_, y)| !**y)
        .map(|(s, _)| platt.prob(*s))
        .fold(0.5f64, f64::max)
        + 1e-6;
    let support_pool = in_measured
        .iter()
        .filter(|s| platt.prob(**s) >= tau_pool)
        .count() as f64
        / in_measured.len() as f64;

    let mut cal = Calibration::new();
    for s in &in_measured {
        cal.observe(platt.prob(*s), true);
    }
    let mut rows: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let mut all_ok = support_pool >= 0.90;
    let mut min_support_class = 1.0f64;
    for (k, class) in classes.iter().enumerate() {
        let scores = &measured[k];
        assert!(
            !scores.is_empty(),
            "classe {} sem amostras medidas",
            class.name
        );
        let prob: Vec<f64> = scores.iter().map(|s| platt.prob(*s)).collect();
        let class_auc = auc2(&in_measured, scores);
        if class.kind == "amplitude" {
            lines.push(format!(
                "{:<18} n={:<3} EXCLUIDA (invariante por norma) auc_vs_in={class_auc:.3}",
                class.name,
                prob.len()
            ));
            rows.push(format!(
                "{{\"name\":\"{}\",\"n\":{},\"included\":false,\"auc_vs_in\":{class_auc:.6}}}",
                class.name,
                prob.len()
            ));
            continue;
        }
        for p in &prob {
            cal.observe(*p, false);
        }
        let tau_class = cal_by_class[k]
            .iter()
            .map(|s| platt.prob(*s))
            .fold(0.5f64, f64::max)
            + 1e-6;
        let reject_pool = prob.iter().filter(|p| **p < tau_pool).count() as f64 / prob.len() as f64;
        let false_act = prob.iter().filter(|p| **p >= tau_pool).count();
        let reject_class =
            prob.iter().filter(|p| **p < tau_class).count() as f64 / prob.len() as f64;
        let support_class = in_measured
            .iter()
            .filter(|s| platt.prob(**s) >= tau_class)
            .count() as f64
            / in_measured.len() as f64;
        min_support_class = min_support_class.min(support_class);
        all_ok = all_ok && reject_pool >= 0.95 && false_act == 0;
        lines.push(format!(
            "{:<18} n={:<3} rej_pool={reject_pool:.3} falso_ato={false_act} rej_classe={reject_class:.3} tau_classe={tau_class:.4} suporte_classe={support_class:.3} auc_vs_in={class_auc:.3}",
            class.name,
            prob.len()
        ));
        rows.push(format!(
            "{{\"name\":\"{}\",\"n\":{},\"included\":true,\"reject_pool\":{reject_pool:.6},\"false_act\":{false_act},\"reject_class\":{reject_class:.6},\"tau_class\":{tau_class:.6},\"support_class\":{support_class:.6},\"auc_vs_in\":{class_auc:.6}}}",
            class.name,
            prob.len()
        ));
    }
    let ece = cal.ece();
    let brier = cal.brier();
    let verdict = if all_ok && ece <= 0.05 {
        "GO mitigacao"
    } else {
        "NO-GO"
    };
    let artifact = format!(
        "{{\n  \"schema\":\"aether.e1_ood_probe/2\",\n  \"verdict\":\"{verdict}\",\n  \"note\":\"sonda (nao promove)\",\n  \"manifest_sha\":\"{manifest_hash}\",\n  \"excluded_norm_invariant\":[\"amplitude\"],\n  \"tau_pool\":{tau_pool:.6},\n  \"support_pool\":{support_pool:.6},\n  \"min_support_class\":{min_support_class:.6},\n  \"ece\":{ece:.6},\n  \"brier\":{brier:.6},\n  \"classes\":[\n    {}\n  ]\n}}\n",
        rows.join(",\n    ")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/e1_ood_class_probe.json", artifact).expect("artefato");
    println!(
        "OOD por classe (manifesto {manifest_hash}) tau_pool={tau_pool:.4} suporte_pool={support_pool:.3} ece={ece:.4} verdict={verdict}"
    );
    for line in lines {
        println!("  {line}");
    }
}

// ---------------------------------------------------------------------------
// Sonda v3: Platt 2-features (score + margem) na OOD por classe (não promove)
// ---------------------------------------------------------------------------
//
// Pré-registro desta sonda (escrito antes da corrida):
// - mesmo manifesto, seeds, metades e exclusão da classe `amplitude` da v2;
// - features: `score` e `margin` já expostos por `SemanticRecall`;
// - Platt 2-D `p = σ(a·score + c·margin + b)`, 500 passos, lr 0,5, só na
//   metade de calibração (in-dist cal + OOD cal das classes não invariantes);
// - τ agrupado: maior p OOD da calibração + 1e-6; τ por classe idem;
// - metade de teste lida uma vez; artefato `target/e1_ood_2feat_probe.json`.
//
// Critério pré-registrado (sonda, não gate; o mesmo da v2):
// - GO mitigação: rejeição >= 0,95 em toda classe não invariante com τ
//   agrupado, falso-ato = 0 em toda classe, suporte >= 0,90 e ECE <= 0,05;
// - caso contrário: NO-GO.

/// Platt logístico com duas features (sonda T2; não entra no gate).
struct Platt2 {
    a: f64,
    c: f64,
    b: f64,
}

impl Platt2 {
    fn sigmoid(x: f64) -> f64 {
        if x >= 0.0 {
            1.0 / (1.0 + (-x).exp())
        } else {
            let e = x.exp();
            e / (1.0 + e)
        }
    }

    fn fit(scores: &[f64], margins: &[f64], labels: &[bool]) -> Self {
        let (mut a, mut c, mut b) = (1.0f64, 1.0f64, 0.0f64);
        let lr = 0.5f64;
        let n = scores.len().max(1) as f64;
        for _ in 0..500 {
            let (mut ga, mut gc, mut gb) = (0.0, 0.0, 0.0);
            for ((s, m), y) in scores.iter().zip(margins).zip(labels) {
                let p = Self::sigmoid(a * *s + c * *m + b);
                let e = p - if *y { 1.0 } else { 0.0 };
                ga += e * *s;
                gc += e * *m;
                gb += e;
            }
            a -= lr * ga / n;
            c -= lr * gc / n;
            b -= lr * gb / n;
        }
        Self { a, c, b }
    }

    fn prob(&self, score: f64, margin: f64) -> f64 {
        Self::sigmoid(self.a * score + self.c * margin + self.b)
    }

    fn logit(&self, score: f64, margin: f64) -> f64 {
        self.a * score + self.c * margin + self.b
    }
}

fn nll_temp(logits: &[f64], labels: &[bool], t: f64) -> f64 {
    let n = logits.len().max(1) as f64;
    let mut s = 0.0;
    for (z, y) in logits.iter().zip(labels) {
        let p = Platt2::sigmoid(*z / t).clamp(1e-12, 1.0 - 1e-12);
        s += if *y { -p.ln() } else { -(1.0 - p).ln() };
    }
    s / n
}

/// Grade pré-registrada: T em [0,05; 5,00] passo 0,01, NLL só na calibração.
fn fit_temperature(logits: &[f64], labels: &[bool]) -> (f64, f64) {
    let mut best_t = 1.0;
    let mut best_nll = nll_temp(logits, labels, 1.0);
    let mut k = 5;
    while k <= 500 {
        let t = k as f64 / 100.0;
        let nll = nll_temp(logits, labels, t);
        if nll < best_nll {
            best_nll = nll;
            best_t = t;
        }
        k += 1;
    }
    (best_t, best_nll)
}

fn ece_bins(ps: &[f64], ys: &[bool]) -> (f64, f64, Vec<String>) {
    let mut cal = Calibration::new();
    let mut bins = [(0u64, 0.0f64, 0.0f64); 10];
    for (p, y) in ps.iter().zip(ys) {
        cal.observe(*p, *y);
        let pc = if p.is_finite() {
            p.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let idx = ((pc * 10.0) as usize).min(9);
        bins[idx].0 += 1;
        bins[idx].1 += pc;
        bins[idx].2 += if *y { 1.0 } else { 0.0 };
    }
    let mut rows = Vec::new();
    for (i, (n, p_sum, y_sum)) in bins.iter().enumerate() {
        if *n == 0 {
            continue;
        }
        let mean_p = p_sum / *n as f64;
        let mean_y = y_sum / *n as f64;
        rows.push(format!(
            "{{\"bin\":{i},\"n\":{n},\"mean_p\":{mean_p:.6},\"mean_y\":{mean_y:.6},\"gap\":{:.6}}}",
            (mean_p - mean_y).abs()
        ));
    }
    (cal.ece(), cal.brier(), rows)
}

fn summarize_p(ps: &[f64]) -> (f64, f64, f64) {
    if ps.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let min = ps.iter().copied().fold(f64::INFINITY, f64::min);
    let max = ps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mean = ps.iter().sum::<f64>() / ps.len() as f64;
    (mean, min, max)
}

fn recall_score_margin(edge: &SemanticEdge, sample: &[f32]) -> (f64, f64) {
    let r = edge.recall(sample).expect("recall");
    (f64::from(r.score), f64::from(r.margin))
}

#[test]
#[ignore = "sonda exploratoria (nao promove gate); rode com -- --ignored"]
fn sonda_e1_ood_2feat() {
    let (manifest_text, classes) = load_ood_manifest();
    let mut h = CanonicalHasher::new();
    h.feed_str("e1-ood-manifest/1");
    h.feed_str(&manifest_text);
    let manifest_hash: String = h.finish().iter().map(|b| format!("{b:02x}")).collect();

    let (world, edge, _supports, _rng) = fit_edge();
    let foreign = SemanticWorld::new(0xE1_F0E1);
    let mut rng = 0x00D_2026u64;

    let mut cal_scores = Vec::new();
    let mut cal_margins = Vec::new();
    let mut cal_labels = Vec::new();
    let mut in_scores = Vec::new();
    let mut in_margins = Vec::new();
    for i in 0..120 {
        let c = (next_u64(&mut rng) as usize) % CONCEPTS;
        let (score, margin) = recall_score_margin(&edge, &world.concept_sample(c, 0.1, &mut rng));
        if i < 60 {
            cal_scores.push(score);
            cal_margins.push(margin);
            cal_labels.push(true);
        } else {
            in_scores.push(score);
            in_margins.push(margin);
        }
    }
    let mut cal_by_class: Vec<Vec<(f64, f64)>> = Vec::with_capacity(classes.len());
    let mut measured: Vec<Vec<(f64, f64)>> = Vec::with_capacity(classes.len());
    let mut included: Vec<bool> = Vec::with_capacity(classes.len());
    for class in &classes {
        let norm_invariant = class.kind == "amplitude";
        included.push(!norm_invariant);
        let mut rng = class.seed | 1;
        let half = class.samples / 2;
        let mut cal_c = Vec::new();
        let mut kept = Vec::new();
        for i in 0..class.samples {
            let sample = ood_sample(class, &world, &foreign, i, &mut rng);
            let pair = recall_score_margin(&edge, &sample);
            if i < half {
                cal_c.push(pair);
                if !norm_invariant {
                    cal_scores.push(pair.0);
                    cal_margins.push(pair.1);
                    cal_labels.push(false);
                }
            } else {
                kept.push(pair);
            }
        }
        cal_by_class.push(cal_c);
        measured.push(kept);
    }

    let platt = Platt2::fit(&cal_scores, &cal_margins, &cal_labels);
    let tau_pool = cal_scores
        .iter()
        .zip(&cal_margins)
        .zip(&cal_labels)
        .filter(|(_, y)| !**y)
        .map(|((s, m), _)| platt.prob(*s, *m))
        .fold(0.5f64, f64::max)
        + 1e-6;
    println!("diagnostico v3: p OOD de calibracao (nao entra no criterio)");
    for (k, class) in classes.iter().enumerate() {
        if !included[k] {
            continue;
        }
        let probs: Vec<f64> = cal_by_class[k]
            .iter()
            .map(|(s, m)| platt.prob(*s, *m))
            .collect();
        let n_hi = probs.iter().filter(|p| **p >= 0.5).count();
        let max_p = probs.iter().copied().fold(0.0f64, f64::max);
        let min_p = probs.iter().copied().fold(1.0f64, f64::min);
        println!(
            "  cal {:<18} n={:<3} p>=0.5: {n_hi}  min_p={min_p:.4} max_p={max_p:.4}",
            class.name,
            probs.len()
        );
    }
    let in_cal_lo = cal_scores
        .iter()
        .zip(&cal_margins)
        .zip(&cal_labels)
        .filter(|(_, y)| **y)
        .filter(|((s, m), _)| platt.prob(**s, **m) < tau_pool)
        .count();
    println!("  cal in-dist abaixo de tau_pool: {in_cal_lo}/60");
    let support_pool = in_scores
        .iter()
        .zip(&in_margins)
        .filter(|(s, m)| platt.prob(**s, **m) >= tau_pool)
        .count() as f64
        / in_scores.len() as f64;

    let mut cal = Calibration::new();
    for (s, m) in in_scores.iter().zip(&in_margins) {
        cal.observe(platt.prob(*s, *m), true);
    }
    let mut rows: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let mut all_ok = support_pool >= 0.90;
    let mut min_support_class = 1.0f64;
    for (k, class) in classes.iter().enumerate() {
        let pairs = &measured[k];
        assert!(
            !pairs.is_empty(),
            "classe {} sem amostras medidas",
            class.name
        );
        let scores: Vec<f64> = pairs.iter().map(|p| p.0).collect();
        let class_auc = auc2(&in_scores, &scores);
        if !included[k] {
            lines.push(format!(
                "{:<18} n={:<3} EXCLUIDA (invariante por norma) auc_vs_in={class_auc:.3}",
                class.name,
                pairs.len()
            ));
            rows.push(format!(
                "{{\"name\":\"{}\",\"n\":{},\"included\":false,\"auc_vs_in\":{class_auc:.6}}}",
                class.name,
                pairs.len()
            ));
            continue;
        }
        let prob: Vec<f64> = pairs.iter().map(|(s, m)| platt.prob(*s, *m)).collect();
        for p in &prob {
            cal.observe(*p, false);
        }
        let tau_class = cal_by_class[k]
            .iter()
            .map(|(s, m)| platt.prob(*s, *m))
            .fold(0.5f64, f64::max)
            + 1e-6;
        let reject_pool = prob.iter().filter(|p| **p < tau_pool).count() as f64 / prob.len() as f64;
        let false_act = prob.iter().filter(|p| **p >= tau_pool).count();
        let reject_class =
            prob.iter().filter(|p| **p < tau_class).count() as f64 / prob.len() as f64;
        let support_class = in_scores
            .iter()
            .zip(&in_margins)
            .filter(|(s, m)| platt.prob(**s, **m) >= tau_class)
            .count() as f64
            / in_scores.len() as f64;
        min_support_class = min_support_class.min(support_class);
        all_ok = all_ok && reject_pool >= 0.95 && false_act == 0;
        lines.push(format!(
            "{:<18} n={:<3} rej_pool={reject_pool:.3} falso_ato={false_act} rej_classe={reject_class:.3} tau_classe={tau_class:.4} suporte_classe={support_class:.3} auc_vs_in={class_auc:.3}",
            class.name,
            prob.len()
        ));
        rows.push(format!(
            "{{\"name\":\"{}\",\"n\":{},\"included\":true,\"reject_pool\":{reject_pool:.6},\"false_act\":{false_act},\"reject_class\":{reject_class:.6},\"tau_class\":{tau_class:.6},\"support_class\":{support_class:.6},\"auc_vs_in\":{class_auc:.6}}}",
            class.name,
            prob.len()
        ));
    }
    let ece = cal.ece();
    let brier = cal.brier();
    let verdict = if all_ok && ece <= 0.05 {
        "GO mitigacao"
    } else {
        "NO-GO"
    };
    let artifact = format!(
        "{{\n  \"schema\":\"aether.e1_ood_probe/3\",\n  \"verdict\":\"{verdict}\",\n  \"note\":\"sonda (nao promove); Platt 2-features score+margin\",\n  \"manifest_sha\":\"{manifest_hash}\",\n  \"excluded_norm_invariant\":[\"amplitude\"],\n  \"platt\":{{\"a\":{:.6},\"c\":{:.6},\"b\":{:.6}}},\n  \"tau_pool\":{tau_pool:.6},\n  \"support_pool\":{support_pool:.6},\n  \"min_support_class\":{min_support_class:.6},\n  \"ece\":{ece:.6},\n  \"brier\":{brier:.6},\n  \"classes\":[\n    {}\n  ]\n}}\n",
        platt.a,
        platt.c,
        platt.b,
        rows.join(",\n    ")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/e1_ood_2feat_probe.json", artifact).expect("artefato");
    println!(
        "OOD 2-feat (manifesto {manifest_hash}) a={:.4} c={:.4} b={:.4} tau_pool={tau_pool:.4} suporte_pool={support_pool:.3} ece={ece:.4} verdict={verdict}",
        platt.a, platt.c, platt.b
    );
    for line in lines {
        println!("  {line}");
    }
}

// ---------------------------------------------------------------------------
// Sonda N6: regra de limiar conformal (não promove)
// ---------------------------------------------------------------------------
//
// Pré-registro desta sonda:
// - os escores comparados são `score`, `margin`, `score + margin` e
//   `score × margin`, todos já expostos por `SemanticRecall`;
// - a escolha do escore usa SÓ a metade de calibração, por AUC (empate: a
//   ordem acima);
// - o limiar é o quantil conformal de OOD calibrado com `alpha = 0,05`;
// - a metade de teste é lida uma vez e apenas reportada.
// A sonda NÃO altera o veredito do gate nem promove a regra.

struct ThresholdRow {
    name: &'static str,
    auc_cal: f64,
    tau: f64,
    false_act: usize,
    support_rate: f64,
    ece: f64,
    reject_rate: f64,
}

fn auc(scores: &[f64], labels: &[bool]) -> f64 {
    let pos: Vec<f64> = scores
        .iter()
        .zip(labels)
        .filter(|(_, y)| **y)
        .map(|(s, _)| *s)
        .collect();
    let neg: Vec<f64> = scores
        .iter()
        .zip(labels)
        .filter(|(_, y)| !**y)
        .map(|(s, _)| *s)
        .collect();
    if pos.is_empty() || neg.is_empty() {
        return 0.5;
    }
    let mut acc = 0.0;
    for p in &pos {
        for n in &neg {
            acc += if p > n {
                1.0
            } else if (p - n).abs() < 1e-12 {
                0.5
            } else {
                0.0
            };
        }
    }
    acc / (pos.len() * neg.len()) as f64
}

type ScoreFn = fn(&SemanticRecall) -> f64;

#[test]
fn sonda_e1_limiar_conformal() {
    const ALPHA: f64 = 0.05;
    let (world, edge, _supports, mut rng) = fit_edge();
    let mut in_samples = Vec::new();
    let mut ood_samples = Vec::new();
    for _ in 0..120 {
        let c = (next_u64(&mut rng) as usize) % CONCEPTS;
        in_samples.push(world.concept_sample(c, 0.1, &mut rng));
        ood_samples.push(world.ood_sample(0.1, &mut rng));
    }
    let mut reads: Vec<(bool, SemanticRecall)> = Vec::with_capacity(240);
    for s in &in_samples {
        reads.push((true, edge.recall(s).expect("recall")));
    }
    for s in &ood_samples {
        reads.push((false, edge.recall(s).expect("recall")));
    }
    // Mesmo split do gate: metade de cada classe calibra, metade mede.
    let mut cal_idx = Vec::new();
    let mut test_idx = Vec::new();
    for class in [true, false] {
        let mut idx: Vec<usize> = reads
            .iter()
            .enumerate()
            .filter(|(_, (y, _))| *y == class)
            .map(|(i, _)| i)
            .collect();
        let half = idx.len() / 2;
        cal_idx.extend(idx.drain(..half));
        test_idx.extend(idx);
    }
    let arms: [(&str, ScoreFn); 4] = [
        ("score", |r| f64::from(r.score)),
        ("margin", |r| f64::from(r.margin)),
        ("score_plus_margin", |r| f64::from(r.score + r.margin)),
        ("score_times_margin", |r| f64::from(r.score * r.margin)),
    ];
    let mut rows: Vec<ThresholdRow> = Vec::new();
    for (name, f) in arms {
        let cal_s: Vec<f64> = cal_idx.iter().map(|i| f(&reads[*i].1)).collect();
        let cal_y: Vec<bool> = cal_idx.iter().map(|i| reads[*i].0).collect();
        let test_s: Vec<f64> = test_idx.iter().map(|i| f(&reads[*i].1)).collect();
        let test_y: Vec<bool> = test_idx.iter().map(|i| reads[*i].0).collect();
        let auc_cal = auc(&cal_s, &cal_y);
        let platt = Platt::fit(&cal_s, &cal_y);
        let ood_p: Vec<f64> = cal_s
            .iter()
            .zip(&cal_y)
            .filter(|(_, y)| !**y)
            .map(|(s, _)| platt.prob(*s))
            .collect();
        let Some(tau) = conformal_tau(&ood_p, ALPHA) else {
            continue;
        };
        let mut calib = Calibration::new();
        let (mut false_act, mut support, mut support_total) = (0usize, 0usize, 0usize);
        let (mut reject, mut ood_total) = (0usize, 0usize);
        for (s, y) in test_s.iter().zip(&test_y) {
            let p = platt.prob(*s);
            calib.observe(p, *y);
            if *y {
                support_total += 1;
                if p >= tau {
                    support += 1;
                }
            } else {
                ood_total += 1;
                if p >= tau {
                    false_act += 1;
                } else {
                    reject += 1;
                }
            }
        }
        rows.push(ThresholdRow {
            name,
            auc_cal,
            tau,
            false_act,
            support_rate: support as f64 / support_total.max(1) as f64,
            ece: calib.ece(),
            reject_rate: reject as f64 / ood_total.max(1) as f64,
        });
    }
    assert_eq!(rows.len(), 4, "todos os braços têm amostra para conformal");
    for r in &rows {
        assert!(r.tau.is_finite());
        assert!((0.0..=1.0).contains(&r.support_rate));
        assert!((0.0..=1.0).contains(&r.reject_rate));
        assert!((0.0..=1.0).contains(&r.ece));
    }
    let selected = rows
        .iter()
        .max_by(|a, b| {
            a.auc_cal
                .partial_cmp(&b.auc_cal)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .expect("linhas");
    let body: Vec<String> = rows
        .iter()
        .map(|r| {
            format!(
                "{{\"arm\":\"{}\",\"auc_cal\":{:.6},\"tau\":{:.6},\"false_act\":{},\"support_rate\":{:.6},\"ece\":{:.6},\"reject_rate\":{:.6}}}",
                r.name, r.auc_cal, r.tau, r.false_act, r.support_rate, r.ece, r.reject_rate
            )
        })
        .collect();
    let artifact = format!(
        "{{\n  \"schema\":\"aether.e1_threshold_probe/1\",\n  \"verdict\":\"sonda (nao promove)\",\n  \"alpha\":{ALPHA},\n  \"selection\":\"auc na calibracao; empate pela ordem declarada\",\n  \"selected\":\"{}\",\n  \"arms\":[\n    {}\n  ]\n}}\n",
        selected.name,
        body.join(",\n    ")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/e1_threshold_probe.json", artifact).expect("artefato");
    println!(
        "{:<18} auc_cal={:.3} tau={:.3} falso_act={} suporte={:.3} ECE={:.4} rejeicao={:.3}",
        selected.name,
        selected.auc_cal,
        selected.tau,
        selected.false_act,
        selected.support_rate,
        selected.ece,
        selected.reject_rate
    );
    for r in &rows {
        println!(
            "  {:<18} auc_cal={:.3} tau={:.3} falso_act={} suporte={:.3} ECE={:.4} rejeicao={:.3}",
            r.name, r.auc_cal, r.tau, r.false_act, r.support_rate, r.ece, r.reject_rate
        );
    }
}

// ---------------------------------------------------------------------------
// Sonda v4: mesmo Platt 2-feat da v3, tau SEM piso 0,5 (não promove)
// ---------------------------------------------------------------------------
//
// Pré-registro (nsgdb md/L3/mcp/1797695338054032; escrito antes da corrida):
// - mesmo manifesto, seeds, metades, exclusão `amplitude` e Platt 2-D da v3;
// - tau_pool = max p OOD da calibração + 1e-6, SEM fold(0.5);
// - tau_class = max p OOD da própria classe na calibração + 1e-6, SEM piso;
// - ECE = Calibration Platt no teste (in-dist + OOD incluído), mesma def. v3;
// - GO: suporte >= 0,90 E falso-ato = 0 em toda classe incluída E ECE <= 0,05;
// - caso contrário: NO-GO. Não altera o gate E1 nem a sonda v3.
#[test]
#[ignore = "sonda exploratoria (nao promove gate); rode com -- --ignored"]
fn sonda_e1_ood_2feat_tau_sem_piso() {
    let (manifest_text, classes) = load_ood_manifest();
    let mut h = CanonicalHasher::new();
    h.feed_str("e1-ood-manifest/1");
    h.feed_str(&manifest_text);
    let manifest_hash: String = h.finish().iter().map(|b| format!("{b:02x}")).collect();

    let (world, edge, _supports, _rng) = fit_edge();
    let foreign = SemanticWorld::new(0xE1_F0E1);
    let mut rng = 0x00D_2026u64;

    let mut cal_scores = Vec::new();
    let mut cal_margins = Vec::new();
    let mut cal_labels = Vec::new();
    let mut in_scores = Vec::new();
    let mut in_margins = Vec::new();
    for i in 0..120 {
        let c = (next_u64(&mut rng) as usize) % CONCEPTS;
        let (score, margin) = recall_score_margin(&edge, &world.concept_sample(c, 0.1, &mut rng));
        if i < 60 {
            cal_scores.push(score);
            cal_margins.push(margin);
            cal_labels.push(true);
        } else {
            in_scores.push(score);
            in_margins.push(margin);
        }
    }
    let mut cal_by_class: Vec<Vec<(f64, f64)>> = Vec::with_capacity(classes.len());
    let mut measured: Vec<Vec<(f64, f64)>> = Vec::with_capacity(classes.len());
    let mut included: Vec<bool> = Vec::with_capacity(classes.len());
    for class in &classes {
        let norm_invariant = class.kind == "amplitude";
        included.push(!norm_invariant);
        let mut rng = class.seed | 1;
        let half = class.samples / 2;
        let mut cal_c = Vec::new();
        let mut kept = Vec::new();
        for i in 0..class.samples {
            let sample = ood_sample(class, &world, &foreign, i, &mut rng);
            let pair = recall_score_margin(&edge, &sample);
            if i < half {
                cal_c.push(pair);
                if !norm_invariant {
                    cal_scores.push(pair.0);
                    cal_margins.push(pair.1);
                    cal_labels.push(false);
                }
            } else {
                kept.push(pair);
            }
        }
        cal_by_class.push(cal_c);
        measured.push(kept);
    }

    let platt = Platt2::fit(&cal_scores, &cal_margins, &cal_labels);
    let tau_pool = cal_scores
        .iter()
        .zip(&cal_margins)
        .zip(&cal_labels)
        .filter(|(_, y)| !**y)
        .map(|((s, m), _)| platt.prob(*s, *m))
        .fold(f64::NEG_INFINITY, f64::max)
        + 1e-6;
    let support_pool = in_scores
        .iter()
        .zip(&in_margins)
        .filter(|(s, m)| platt.prob(**s, **m) >= tau_pool)
        .count() as f64
        / in_scores.len() as f64;

    let mut cal = Calibration::new();
    for (s, m) in in_scores.iter().zip(&in_margins) {
        cal.observe(platt.prob(*s, *m), true);
    }
    let mut rows: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let mut all_ok = support_pool >= 0.90;
    let mut min_support_class = 1.0f64;
    let mut false_act_total = 0usize;
    for (k, class) in classes.iter().enumerate() {
        let pairs = &measured[k];
        assert!(
            !pairs.is_empty(),
            "classe {} sem amostras medidas",
            class.name
        );
        let scores: Vec<f64> = pairs.iter().map(|p| p.0).collect();
        let class_auc = auc2(&in_scores, &scores);
        if !included[k] {
            lines.push(format!(
                "{:<18} n={:<3} EXCLUIDA (invariante por norma) auc_vs_in={class_auc:.3}",
                class.name,
                pairs.len()
            ));
            rows.push(format!(
                "{{\"name\":\"{}\",\"n\":{},\"included\":false,\"auc_vs_in\":{class_auc:.6}}}",
                class.name,
                pairs.len()
            ));
            continue;
        }
        let prob: Vec<f64> = pairs.iter().map(|(s, m)| platt.prob(*s, *m)).collect();
        for p in &prob {
            cal.observe(*p, false);
        }
        let tau_class = cal_by_class[k]
            .iter()
            .map(|(s, m)| platt.prob(*s, *m))
            .fold(f64::NEG_INFINITY, f64::max)
            + 1e-6;
        let reject_pool = prob.iter().filter(|p| **p < tau_pool).count() as f64 / prob.len() as f64;
        let false_act = prob.iter().filter(|p| **p >= tau_pool).count();
        false_act_total += false_act;
        let reject_class =
            prob.iter().filter(|p| **p < tau_class).count() as f64 / prob.len() as f64;
        let support_class = in_scores
            .iter()
            .zip(&in_margins)
            .filter(|(s, m)| platt.prob(**s, **m) >= tau_class)
            .count() as f64
            / in_scores.len() as f64;
        min_support_class = min_support_class.min(support_class);
        all_ok = all_ok && false_act == 0;
        lines.push(format!(
            "{:<18} n={:<3} rej_pool={reject_pool:.3} falso_ato={false_act} rej_classe={reject_class:.3} tau_classe={tau_class:.4} suporte_classe={support_class:.3} auc_vs_in={class_auc:.3}",
            class.name,
            prob.len()
        ));
        rows.push(format!(
            "{{\"name\":\"{}\",\"n\":{},\"included\":true,\"reject_pool\":{reject_pool:.6},\"false_act\":{false_act},\"reject_class\":{reject_class:.6},\"tau_class\":{tau_class:.6},\"support_class\":{support_class:.6},\"auc_vs_in\":{class_auc:.6}}}",
            class.name,
            prob.len()
        ));
    }
    let ece = cal.ece();
    let brier = cal.brier();
    let verdict = if all_ok && ece <= 0.05 {
        "GO mitigacao"
    } else {
        "NO-GO"
    };
    let artifact = format!(
        "{{\n  \"schema\":\"aether.e1_ood_probe/4\",\n  \"verdict\":\"{verdict}\",\n  \"note\":\"sonda (nao promove); Platt 2-features; tau=max p OOD cal + 1e-6 sem piso 0.5\",\n  \"prereg_key\":\"md/L3/mcp/1797695338054032\",\n  \"manifest_sha\":\"{manifest_hash}\",\n  \"excluded_norm_invariant\":[\"amplitude\"],\n  \"platt\":{{\"a\":{:.6},\"c\":{:.6},\"b\":{:.6}}},\n  \"tau_pool\":{tau_pool:.6},\n  \"support_pool\":{support_pool:.6},\n  \"min_support_class\":{min_support_class:.6},\n  \"false_act_total\":{false_act_total},\n  \"ece\":{ece:.6},\n  \"brier\":{brier:.6},\n  \"classes\":[\n    {}\n  ]\n}}\n",
        platt.a,
        platt.c,
        platt.b,
        rows.join(",\n    ")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/e1_ood_2feat_tau_probe.json", artifact).expect("artefato");
    println!(
        "OOD 2-feat tau-sem-piso (manifesto {manifest_hash}) a={:.4} c={:.4} b={:.4} tau_pool={tau_pool:.6} suporte_pool={support_pool:.3} falso_ato={false_act_total} ece={ece:.4} verdict={verdict}",
        platt.a, platt.c, platt.b
    );
    for line in lines {
        println!("  {line}");
    }
}

// ---------------------------------------------------------------------------
// Sonda ECE: diagnóstico do Platt 2-feat + temperature scaling honesto
// ---------------------------------------------------------------------------
//
// Pré-registro (nsgdb md/L3/mcp/1797695789888046; escrito antes da corrida):
// - mesmo manifesto, seeds, metades, exclusão `amplitude` e Platt 2-D da v4;
// - Platt ajustado SÓ na metade de calibração; teste lido uma vez;
// - diagnóstico: ECE_cal vs ECE_teste, 10 bins, p in-dist/OOD, NLL;
// - variante: temperature scaling T por NLL SÓ na calibração
//   (grade T=0,05..5,00 passo 0,01), Platt congelado;
// - ECE = Calibration 10 bins, in-dist teste + OOD teste incluído;
// - GO desta sonda: ECE_teste da variante <= 0,05; senão NO-GO;
// - se τ reaplicado (max p_T OOD cal + 1e-6, SEM piso 0,5): reportar
//   suporte e falso-ato; não entram no GO (foco ECE). Não altera o gate E1.
#[test]
#[ignore = "sonda exploratoria (nao promove gate); rode com -- --ignored"]
fn sonda_e1_ood_2feat_ece_cal() {
    let (manifest_text, classes) = load_ood_manifest();
    let mut h = CanonicalHasher::new();
    h.feed_str("e1-ood-manifest/1");
    h.feed_str(&manifest_text);
    let manifest_hash: String = h.finish().iter().map(|b| format!("{b:02x}")).collect();

    let (world, edge, _supports, _rng) = fit_edge();
    let foreign = SemanticWorld::new(0xE1_F0E1);
    let mut rng = 0x00D_2026u64;

    let mut cal_scores = Vec::new();
    let mut cal_margins = Vec::new();
    let mut cal_labels = Vec::new();
    let mut in_scores = Vec::new();
    let mut in_margins = Vec::new();
    for i in 0..120 {
        let c = (next_u64(&mut rng) as usize) % CONCEPTS;
        let (score, margin) = recall_score_margin(&edge, &world.concept_sample(c, 0.1, &mut rng));
        if i < 60 {
            cal_scores.push(score);
            cal_margins.push(margin);
            cal_labels.push(true);
        } else {
            in_scores.push(score);
            in_margins.push(margin);
        }
    }
    let mut cal_ood_pairs: Vec<(f64, f64)> = Vec::new();
    let mut test_ood_pairs: Vec<(f64, f64)> = Vec::new();
    let mut test_ood_by_class: Vec<Vec<(f64, f64)>> = Vec::with_capacity(classes.len());
    let mut included: Vec<bool> = Vec::with_capacity(classes.len());
    for class in &classes {
        let norm_invariant = class.kind == "amplitude";
        included.push(!norm_invariant);
        let mut rng = class.seed | 1;
        let half = class.samples / 2;
        let mut kept = Vec::new();
        for i in 0..class.samples {
            let sample = ood_sample(class, &world, &foreign, i, &mut rng);
            let pair = recall_score_margin(&edge, &sample);
            if i < half {
                if !norm_invariant {
                    cal_scores.push(pair.0);
                    cal_margins.push(pair.1);
                    cal_labels.push(false);
                    cal_ood_pairs.push(pair);
                }
            } else if !norm_invariant {
                kept.push(pair);
                test_ood_pairs.push(pair);
            } else {
                kept.push(pair);
            }
        }
        test_ood_by_class.push(kept);
    }

    let platt = Platt2::fit(&cal_scores, &cal_margins, &cal_labels);
    let cal_logits: Vec<f64> = cal_scores
        .iter()
        .zip(&cal_margins)
        .map(|(s, m)| platt.logit(*s, *m))
        .collect();
    let nll_cal_t1 = nll_temp(&cal_logits, &cal_labels, 1.0);
    let (temp, nll_cal_t) = fit_temperature(&cal_logits, &cal_labels);

    let mut cal_ps = Vec::new();
    let mut cal_ps_t = Vec::new();
    for (s, m) in cal_scores.iter().zip(&cal_margins) {
        cal_ps.push(platt.prob(*s, *m));
        cal_ps_t.push(Platt2::sigmoid(platt.logit(*s, *m) / temp));
    }
    let (ece_cal, brier_cal, _) = ece_bins(&cal_ps, &cal_labels);
    let (ece_cal_t, _, _) = ece_bins(&cal_ps_t, &cal_labels);

    let mut test_ps = Vec::new();
    let mut test_ps_t = Vec::new();
    let mut test_ys = Vec::new();
    let mut in_ps = Vec::new();
    let mut in_ps_t = Vec::new();
    for (s, m) in in_scores.iter().zip(&in_margins) {
        let p = platt.prob(*s, *m);
        let pt = Platt2::sigmoid(platt.logit(*s, *m) / temp);
        in_ps.push(p);
        in_ps_t.push(pt);
        test_ps.push(p);
        test_ps_t.push(pt);
        test_ys.push(true);
    }
    let mut ood_ps = Vec::new();
    let mut ood_ps_t = Vec::new();
    for (s, m) in &test_ood_pairs {
        let p = platt.prob(*s, *m);
        let pt = Platt2::sigmoid(platt.logit(*s, *m) / temp);
        ood_ps.push(p);
        ood_ps_t.push(pt);
        test_ps.push(p);
        test_ps_t.push(pt);
        test_ys.push(false);
    }
    let (ece_test, brier_test, bins_test) = ece_bins(&test_ps, &test_ys);
    let (ece_test_t, brier_test_t, bins_test_t) = ece_bins(&test_ps_t, &test_ys);
    let test_logits: Vec<f64> = in_scores
        .iter()
        .zip(&in_margins)
        .map(|(s, m)| platt.logit(*s, *m))
        .chain(test_ood_pairs.iter().map(|(s, m)| platt.logit(*s, *m)))
        .collect();
    let nll_test_t1 = nll_temp(&test_logits, &test_ys, 1.0);
    let nll_test_t = nll_temp(&test_logits, &test_ys, temp);

    let (in_mean, in_min, in_max) = summarize_p(&in_ps);
    let (ood_mean, ood_min, ood_max) = summarize_p(&ood_ps);
    let (in_mean_t, in_min_t, in_max_t) = summarize_p(&in_ps_t);
    let (ood_mean_t, ood_min_t, ood_max_t) = summarize_p(&ood_ps_t);

    let tau_pool_t = cal_ood_pairs
        .iter()
        .map(|(s, m)| Platt2::sigmoid(platt.logit(*s, *m) / temp))
        .fold(f64::NEG_INFINITY, f64::max)
        + 1e-6;
    let support_t =
        in_ps_t.iter().filter(|p| **p >= tau_pool_t).count() as f64 / in_ps_t.len() as f64;
    let mut false_act_t = 0usize;
    let mut class_rows = Vec::new();
    for (k, class) in classes.iter().enumerate() {
        if !included[k] {
            class_rows.push(format!(
                "{{\"name\":\"{}\",\"included\":false}}",
                class.name
            ));
            continue;
        }
        let fa = test_ood_by_class[k]
            .iter()
            .filter(|(s, m)| Platt2::sigmoid(platt.logit(*s, *m) / temp) >= tau_pool_t)
            .count();
        false_act_t += fa;
        class_rows.push(format!(
            "{{\"name\":\"{}\",\"included\":true,\"false_act_t\":{fa}}}",
            class.name
        ));
    }

    let verdict = if ece_test_t <= 0.05 { "GO" } else { "NO-GO" };
    let artifact = format!(
        "{{\n  \"schema\":\"aether.e1_ood_probe/5\",\n  \"verdict\":\"{verdict}\",\n  \"note\":\"sonda (nao promove); diagnostico ECE Platt 2-feat + temperature scaling na calibracao\",\n  \"prereg_key\":\"md/L3/mcp/1797695789888046\",\n  \"manifest_sha\":\"{manifest_hash}\",\n  \"excluded_norm_invariant\":[\"amplitude\"],\n  \"platt\":{{\"a\":{:.6},\"c\":{:.6},\"b\":{:.6}}},\n  \"baseline\":{{\"ece_cal\":{ece_cal:.6},\"ece_test\":{ece_test:.6},\"brier_cal\":{brier_cal:.6},\"brier_test\":{brier_test:.6},\"nll_cal\":{nll_cal_t1:.6},\"nll_test\":{nll_test_t1:.6},\"in_p\":{{\"mean\":{in_mean:.6},\"min\":{in_min:.6},\"max\":{in_max:.6}}},\"ood_p\":{{\"mean\":{ood_mean:.6},\"min\":{ood_min:.6},\"max\":{ood_max:.6}}},\"bins_test\":[{}]}},\n  \"temperature\":{{\"t\":{temp:.4},\"nll_cal\":{nll_cal_t:.6},\"nll_test\":{nll_test_t:.6},\"ece_cal\":{ece_cal_t:.6},\"ece_test\":{ece_test_t:.6},\"brier_test\":{brier_test_t:.6},\"in_p\":{{\"mean\":{in_mean_t:.6},\"min\":{in_min_t:.6},\"max\":{in_max_t:.6}}},\"ood_p\":{{\"mean\":{ood_mean_t:.6},\"min\":{ood_min_t:.6},\"max\":{ood_max_t:.6}}},\"tau_pool\":{tau_pool_t:.6},\"support\":{support_t:.6},\"false_act\":{false_act_t},\"bins_test\":[{}]}},\n  \"classes\":[\n    {}\n  ]\n}}\n",
        platt.a,
        platt.c,
        platt.b,
        bins_test.join(","),
        bins_test_t.join(","),
        class_rows.join(",\n    ")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/e1_ood_2feat_ece_probe.json", artifact).expect("artefato");
    println!(
        "ECE 2-feat (manifesto {manifest_hash}) a={:.4} c={:.4} b={:.4} ece_cal={ece_cal:.4} ece_test={ece_test:.4} T={temp:.2} ece_test_T={ece_test_t:.4} suporte_T={support_t:.3} falso_ato_T={false_act_t} verdict={verdict}",
        platt.a, platt.c, platt.b
    );
    println!(
        "  p_in mean/min/max={in_mean:.4}/{in_min:.4}/{in_max:.4} p_ood={ood_mean:.4}/{ood_min:.4}/{ood_max:.4}"
    );
    println!(
        "  T p_in mean/min/max={in_mean_t:.4}/{in_min_t:.4}/{in_max_t:.4} p_ood={ood_mean_t:.4}/{ood_min_t:.4}/{ood_max_t:.4} tau={tau_pool_t:.6}"
    );
    println!("  bins_test baseline:");
    for row in &bins_test {
        println!("    {row}");
    }
    println!("  bins_test T:");
    for row in &bins_test_t {
        println!("    {row}");
    }
}
