//! E-capacidade do M5: memória de fase de 2 corpos × memória densa (alta ordem).
//!
//! Compara, em D = 160 e com 25% das fases ocultas:
//! * **2 corpos** (Hebbiano): `x ← Σ_μ ξ_μ · Re⟨ξ_μ, x⟩`;
//! * **densa** (Modern Hopfield / DenseAM): `x ← Σ_μ softmax(λ·sim_μ) · ξ_μ`.
//!
//! Padrões e pistas são fasores unitários (cos/sin pré-computados); a pista é
//! reaplicada a cada passo (clamp). Sucesso = erro angular médio < 0,15 rad nas
//! posições ocultas.
//!
//! GO: densa > 8 padrões (e ≥ 2× a de 2 corpos). NO-GO: ≤ 8.
//!
//! ```text
//! cargo run --release --example oscillator_capacity_probe
//! ```
//!
//! Artefato: `target/aether_m5_capacity.json`.

use std::f64::consts::TAU;
use std::time::Instant;

const D: usize = 160;
const ITERS: usize = 40;
const MASKED: f64 = 0.25;
const ERR: f64 = 0.15;
const SEEDS: u64 = 10;
const CUES: usize = 3;
const LAMBDA: f64 = 32.0;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Padrão de fases com cos/sin pré-computados (o laço interno não tem trig).
struct Pat {
    th: Vec<f64>,
    re: Vec<f64>,
    im: Vec<f64>,
}

impl Pat {
    fn from_phases(th: Vec<f64>) -> Self {
        let re = th.iter().map(|p| p.cos()).collect();
        let im = th.iter().map(|p| p.sin()).collect();
        Self { th, re, im }
    }
}

fn random_patterns(rng: &mut Rng, p: usize) -> Vec<Pat> {
    (0..p)
        .map(|_| Pat::from_phases((0..D).map(|_| rng.unit() * TAU).collect()))
        .collect()
}

fn circ_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}

/// Recupera um padrão a partir da pista (fase onde visível).
fn recall(pats: &[Pat], cue: &[Option<f64>], dense: bool, init_seed: u64) -> Vec<f64> {
    let mut rng = Rng::new(init_seed);
    let mut re = vec![0.0f64; D];
    let mut im = vec![0.0f64; D];
    for j in 0..D {
        let p = cue[j].unwrap_or_else(|| rng.unit() * TAU);
        re[j] = p.cos();
        im[j] = p.sin();
    }
    let mut w = vec![0.0f64; pats.len()];
    let mut nre = vec![0.0f64; D];
    let mut nim = vec![0.0f64; D];
    for _ in 0..ITERS {
        for (mu, pat) in pats.iter().enumerate() {
            let mut acc = 0.0;
            for j in 0..D {
                acc += pat.re[j] * re[j] + pat.im[j] * im[j];
            }
            w[mu] = acc / D as f64;
        }
        if dense {
            let mx = w.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let mut sum = 0.0;
            for v in w.iter_mut() {
                *v = ((*v - mx) * LAMBDA).exp();
                sum += *v;
            }
            for v in w.iter_mut() {
                *v /= sum;
            }
        } // senão: 2 corpos usa a similaridade crua
        nre.fill(0.0);
        nim.fill(0.0);
        for (mu, pat) in pats.iter().enumerate() {
            let a = w[mu];
            if a == 0.0 {
                continue;
            }
            for j in 0..D {
                nre[j] += a * pat.re[j];
                nim[j] += a * pat.im[j];
            }
        }
        for j in 0..D {
            if let Some(p) = cue[j] {
                re[j] = p.cos();
                im[j] = p.sin();
            } else {
                let m = (nre[j] * nre[j] + nim[j] * nim[j]).sqrt().max(1e-12);
                re[j] = nre[j] / m;
                im[j] = nim[j] / m;
            }
        }
    }
    (0..D).map(|j| im[j].atan2(re[j])).collect()
}

/// Taxa de sucesso para P padrões (seeds × pistas).
fn success_rate(p: usize, dense: bool, seed0: u64) -> f64 {
    let mut ok = 0usize;
    let mut total = 0usize;
    for s in 0..SEEDS {
        let mut rng = Rng::new(seed0 ^ (s << 8) ^ p as u64);
        let pats = random_patterns(&mut rng, p);
        for t in 0..CUES {
            let target = (s as usize + t) % p;
            let cue: Vec<Option<f64>> = (0..D)
                .map(|j| {
                    if rng.unit() < MASKED {
                        None
                    } else {
                        Some(pats[target].th[j])
                    }
                })
                .collect();
            let got = recall(
                &pats,
                &cue,
                dense,
                seed0 ^ (s << 16) ^ (t as u64) ^ p as u64,
            );
            let mut err = 0.0;
            let mut n = 0usize;
            for j in 0..D {
                if cue[j].is_none() {
                    err += circ_diff(got[j], pats[target].th[j]);
                    n += 1;
                }
            }
            if n > 0 && err / (n as f64) < ERR {
                ok += 1;
            }
            total += 1;
        }
    }
    ok as f64 / total as f64
}

fn capacity(dense: bool, seed: u64) -> usize {
    let mut last = 0usize;
    for p in [1usize, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024] {
        if success_rate(p, dense, seed) >= 0.9 {
            last = p;
        } else {
            break;
        }
    }
    last
}

/// Custo médio de um recall (µs), 20 repetições.
fn time_recall(p: usize, dense: bool) -> f64 {
    let mut rng = Rng::new(0x71CE ^ p as u64);
    let pats = random_patterns(&mut rng, p);
    let cue: Vec<Option<f64>> = (0..D)
        .map(|j| {
            if j % 4 == 0 {
                None
            } else {
                Some(pats[0].th[j])
            }
        })
        .collect();
    let reps = 20;
    let t = Instant::now();
    for _ in 0..reps {
        let _ = recall(&pats, &cue, dense, 1);
    }
    t.elapsed().as_secs_f64() * 1e6 / reps as f64
}

fn main() {
    let hebb = capacity(false, 0x5EED);
    let dense = capacity(true, 0x5EED);
    println!(
        "M5 capacidade (D={D}, {:.0}% oculto, erro < {ERR} rad)",
        MASKED * 100.0
    );
    println!("{:-<52}", "");
    println!("  2 corpos (Hebbiano) : {hebb:>4} padrões");
    println!("  densa (λ={LAMBDA:<5})     : {dense:>4} padrões");
    let go = dense > 8 && dense >= 2 * hebb.max(1);
    println!(
        "  veredito            : {}",
        if go { "GO" } else { "NO-GO" }
    );
    println!();
    println!("  custo por recall (µs):");
    for p in [8usize, 128, 512] {
        println!(
            "    P={p:<4} 2 corpos={:>8.1}  densa={:>8.1}",
            time_recall(p, false),
            time_recall(p, true)
        );
    }

    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"dim\": {D},\n  \"masked_frac\": {MASKED},\n  \"err_rad\": {ERR},\n  \"lambda\": {LAMBDA},\n  \"capacity_two_body\": {hebb},\n  \"capacity_dense\": {dense},\n  \"go\": {go}\n}}\n"
    );
    std::fs::write("target/aether_m5_capacity.json", json).expect("artefato");
    println!("artefato: target/aether_m5_capacity.json");
}
