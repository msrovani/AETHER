//! Gate E1∧E2∧E3 da fronteira de linguagem — motor do harness congelado.
//!
//! Porta 1:1 o protocolo de `tests/e1_e3_curriculum_gate.rs` (critério
//! congelado antes da corrida) para a CLI `aether-agent gate`:
//!
//! - **E1** calibração OOD: `ECE ≤ 0,05`, rejeição `OOD ≥ 95%`, `false_act = 0`.
//! - **E2** integridade epistêmica: `unsound = 0` (nenhuma lei poda a resposta certa).
//! - **E3** eficiência: redução `≥ 30%` de candidatos entre o 1º e o 5º quintil
//!   do currículo de 50 tarefas (10 famílias × 5 rounds), com `fit_law` real.
//!
//! Diferenças honestas em relação ao teste de integração (documentadas no
//! artefato): o binário `aether-agent` não troca o global allocator, então
//! `allocs = 0` não é medido aqui — a condição continua garantida pelo gate de
//! integração (`Counting` allocator). Latência só ranqueia em release (ADR-011).
//!
//! O veredito é **medido**, nunca ajustado: GO só se todas as condições do
//! protocolo congelado passarem; caso contrário, NO-GO/FAIL com os números.

use std::time::Instant;

use crate::agent::law_distill::fit_law;
use crate::core::canonical::CanonicalHasher;
use crate::quasi_qi::semantic_edge::{Calibration, Platt, SemanticEdge, SEM_DIM, SEM_MAX_SUPPORTS};
use crate::quasi_qi::zca::Zca;

// ---------------------------------------------------------------------------
// Utilidades determinísticas (mesmas do harness — parte do protocolo)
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

fn mean(v: &[usize]) -> f64 {
    v.iter().sum::<usize>() as f64 / v.len().max(1) as f64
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

#[derive(Debug)]
pub struct E1Result {
    ece: f64,
    brier: f64,
    ood_reject: f64,
    false_act: usize,
    raw_ece: f64,
    raw_reject: f64,
    support_rate: f64,
    /// Temperatura ajustada na calibração (pré-registro 2027-01-01).
    temperature: f64,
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

/// Platt logístico com duas features (port 1:1 da sonda/harness).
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

/// Variante promovida ao gate (pré-registro `docs/PREREG_E1_PROMOCAO_2027-01-01.md`,
/// sonda pré-registrada `md/L3/mcp/1797695789888046` com GO: ece_test_T=0.0491):
/// Platt 2-feature (score + margin) + temperature scaling na calibração;
/// tau = maior p_T de OOD na calibração + 1e-6 (sem piso 0.5). Limiares inalterados.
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

/// ZCA do corpus com cache em `target/` (mesma chave do harness: o cache
/// existente de `tests/e1_e3_curriculum_gate.rs` é reutilizado).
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

/// Ajusta o mundo sintético e a borda semântica com o corpus canônico.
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
    debug_assert_eq!(edge.supports(), CONCEPTS.min(SEM_MAX_SUPPORTS));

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

    // Latência de projeção + lookup (mesma instância, sem segundo ZCA).
    for _ in 0..20 {
        let _ = edge.recall(&in_samples[0]).expect("warm");
    }
    let mut samples = Vec::with_capacity(200);
    for _ in 0..200 {
        let t = Instant::now();
        let _ = edge.recall(&in_samples[0]).expect("recall");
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

#[derive(Debug)]
pub struct Curriculum {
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

// ---------------------------------------------------------------------------
// Gate: veredito medido + artefato versionado
// ---------------------------------------------------------------------------

/// Resultado consolidado do gate (mesmo protocolo do harness congelado).
#[derive(Debug)]
pub struct GateOutcome {
    /// Métricas E1 (calibração OOD).
    pub e1: E1Result,
    /// Currículo E2/E3.
    pub cur: Curriculum,
    /// Quintis do tratamento (Q1/Q5) e do controle.
    pub q1: f64,
    pub q5: f64,
    pub t1: f64,
    pub t5: f64,
    /// Redução percentual Q1→Q5 do tratamento.
    pub reduction: f64,
    /// `true` quando TODAS as condições do protocolo congelado passam.
    pub verdict_go: bool,
}

fn verdict_of(e1: &E1Result, cur: &Curriculum, q1: f64, q5: f64, reduction: f64) -> bool {
    let latency_ok = if cfg!(debug_assertions) {
        // ADR-011: latência em debug não é evidência.
        true
    } else {
        e1.latency_p50_ns < 50_000
    };
    e1.ece <= 0.05
        && e1.ood_reject >= 0.95
        && e1.false_act == 0
        && e1.ood_reject >= e1.raw_reject - 1e-9
        && (q1 - q5).abs() < 1e-9
        && cur.successes == TASKS
        && cur.unsound == 0
        && reduction >= 30.0
        && latency_ok
}

/// Executa o gate completo (E1 + currículo E2/E3) e devolve o resultado medido.
pub fn run_gate() -> GateOutcome {
    let e1 = run_e1();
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
    let verdict_go = verdict_of(&e1, &cur, q1, q5, reduction);
    GateOutcome {
        e1,
        cur,
        q1,
        q5,
        t1,
        t5,
        reduction,
        verdict_go,
    }
}

impl GateOutcome {
    /// Resumo humano em uma linha por gate.
    pub fn summary(&self) -> String {
        format!(
            "E1 ECE={:.4} OOD_rej={:.3} false_act={} T={:.2} (cru rej={:.3}) | E2 unsound={} | E3 Q1={:.2}->Q5={:.2} reducao={:.1}% | lat p50={} ns p99={} ns",
            self.e1.ece,
            self.e1.ood_reject,
            self.e1.false_act,
            self.e1.temperature,
            self.e1.raw_reject,
            self.cur.unsound,
            self.t1,
            self.t5,
            self.reduction,
            self.e1.latency_p50_ns,
            self.e1.latency_p99_ns
        )
    }

    /// Artefato JSON versionado (mesmo formato do harness + metadados da CLI).
    pub fn to_json(&self) -> String {
        let verdict = if self.verdict_go { "GO" } else { "NO-GO" };
        let run_id = format!(
            "{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        format!(
            "{{\n  \"kind\":\"edge_gate_expiration\",\n  \"schema\":\"aether.edge_gate_expiration/3\",\n  \"engine\":\"e1_e3_curriculum_gate/2 (harness, protocolo 1:1; estimador Platt2+temperatura promovido por pre-registro docs/PREREG_E1_PROMOCAO_2027-01-01.md, sonda md/L3/mcp/1797695789888046)\",\n  \"crate_version\":\"{}\",\n  \"run_id\":\"{run_id}\",\n  \"seed\":\"0xE12026\",\n  \"sem_dim\":{SEM_DIM},\n  \"ece\":{:.6},\n  \"brier\":{:.6},\n  \"ood_reject_rate\":{:.6},\n  \"false_act\":{},\n  \"support_rate\":{:.6},\n  \"temperature\":{:.4},\n  \"raw_ece\":{:.6},\n  \"raw_reject_rate\":{:.6},\n  \"candidates_q1\":{:.3},\n  \"candidates_q5\":{:.3},\n  \"control_q1\":{:.3},\n  \"control_q5\":{:.3},\n  \"reduction_pct\":{:.3},\n  \"tasks_solved\":{},\n  \"unsound\":{},\n  \"law_updates\":{},\n  \"law_contradictions\":{},\n  \"latency_us\":{{\"p50\":{:.3},\"p99\":{:.3}}},\n  \"allocs_note\":\"coberto pelo gate de integracao (allocator Counting); binario CLI nao troca global allocator\",\n  \"latency_note\":\"ADR-011: p50 so ranqueia em release\",\n  \"baseline_note\":\"protocolo do harness nao usa LLM; abelacao Qwen e sonda separada (QUASI_QI_EXECUCAO_2026-12-16.md)\",\n  \"verdict\":\"{verdict}\"\n}}\n",
            env!("CARGO_PKG_VERSION"),
            self.e1.ece,
            self.e1.brier,
            self.e1.ood_reject,
            self.e1.false_act,
            self.e1.support_rate,
            self.e1.temperature,
            self.e1.raw_ece,
            self.e1.raw_reject,
            self.t1,
            self.t5,
            self.q1,
            self.q5,
            self.reduction,
            self.cur.successes,
            self.cur.unsound,
            self.cur.updates,
            self.cur.contradictions,
            self.e1.latency_p50_ns as f64 / 1000.0,
            self.e1.latency_p99_ns as f64 / 1000.0,
        )
    }
}

/// Grava o artefato consolidado em `target/edge_gate_expiration.json`.
pub fn write_artifact(outcome: &GateOutcome) -> std::io::Result<()> {
    std::fs::create_dir_all("target")?;
    std::fs::write("target/edge_gate_expiration.json", outcome.to_json())
}
