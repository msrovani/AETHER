//! Probe da memória honeycomb 1D (arXiv:2504.03102) em Rust.
//!
//! `m` ciclos de `n_c` nós colados por um vértice: `n = m(n_c−1)+1`.
//! Kuramoto (gradiente da energia de fases) com frequências iguais; os estados
//! estáveis têm vetor de enrolamento `k` por ciclo, com
//! `N_eq = (2⌈n_c/4⌉−1)^m` memórias e nenhuma espúria (teorema do paper).
//!
//! Mede distintas encontradas, oclusão de fases e custo por passo.
//!
//! ```text
//! cargo run --release --example honeycomb_probe
//! ```

use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};
use std::time::Instant;

/// Inits por configuração de bacia.
const SAMPLES: usize = 20_000;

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
    fn uniform(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
}

fn graph(m: usize, nc: usize) -> (usize, Vec<(usize, usize)>) {
    let n = m * (nc - 1) + 1;
    let mut edges = Vec::with_capacity(n - 1 + m);
    for i in 0..(n - 1) {
        edges.push((i, i + 1));
    }
    for p in 0..m {
        let i = p * (nc - 1);
        edges.push((i, i + nc - 1));
    }
    (n, edges)
}

fn grad(theta: &[f64], edges: &[(usize, usize)], g: &mut [f64]) {
    g.fill(0.0);
    for &(a, b) in edges {
        let s = (theta[b] - theta[a]).sin();
        g[a] -= s;
        g[b] += s;
    }
}

fn converge(
    theta: &mut [f64],
    edges: &[(usize, usize)],
    fixed: Option<&[bool]>,
    iters: usize,
    eta: f64,
) {
    let mut g = vec![0.0; theta.len()];
    for _ in 0..iters {
        grad(theta, edges, &mut g);
        let mut mx = 0.0f64;
        for i in 0..theta.len() {
            if fixed.is_some_and(|f| f[i]) {
                continue;
            }
            theta[i] -= eta * g[i];
            mx = mx.max(g[i].abs());
        }
        if mx < 1e-10 {
            break;
        }
    }
}

fn winding(theta: &[f64], m: usize, nc: usize) -> Vec<i32> {
    let wrap = |x: f64| (x + PI).rem_euclid(TAU) - PI;
    (0..m)
        .map(|p| {
            let a = p * (nc - 1);
            let mut acc = 0.0;
            for i in a..(a + nc - 1) {
                acc += wrap(theta[i + 1] - theta[i]);
            }
            acc += wrap(theta[a] - theta[a + nc - 1]);
            (acc / TAU).round() as i32
        })
        .collect()
}

/// Escreve o equilíbrio do enrolamento `k` (diferenças constantes por ciclo).
fn set_winding(theta: &mut [f64], k: &[i32], nc: usize) {
    theta.fill(0.0);
    for (p, &kp) in k.iter().enumerate() {
        let a = p * (nc - 1);
        let delta = TAU * f64::from(kp) / nc as f64;
        for j in 1..nc {
            theta[a + j] = theta[a] + j as f64 * delta;
        }
    }
}

/// Índice da configuração → vetor de enrolamento.
fn index_to_k(mut idx: usize, m: usize, base: usize) -> Vec<i32> {
    let k_max = (base as i32 - 1) / 2;
    (0..m)
        .map(|_| {
            let d = (idx % base) as i32 - k_max;
            idx /= base;
            d
        })
        .collect()
}

fn main() {
    let mut rng = Rng::new(0xA37E);
    println!("honeycomb 1D (arXiv:2504.03102) em Rust");
    for nc in [5usize, 7, 9] {
        for m in [2usize, 3, 4] {
            let (n, edges) = graph(m, nc);
            let expect = (2 * nc.div_ceil(4) - 1).pow(m as u32);
            let mut seen = BTreeSet::new();
            let samples = 2_000;
            for _ in 0..samples {
                let mut th: Vec<f64> = (0..n).map(|_| rng.uniform(0.0, TAU)).collect();
                converge(&mut th, &edges, None, 20_000, 0.05);
                seen.insert(winding(&th, m, nc));
            }
            println!(
                "  nc={nc} m={m} n={n:>3} N_eq={expect:>7} distintas={:>6}",
                seen.len()
            );
        }
    }

    // Oclusão de fases sobre um alvo estável.
    let (m, nc) = (4usize, 5usize);
    let (n, edges) = graph(m, nc);
    let mut target: Vec<f64> = (0..n).map(|_| rng.uniform(0.0, TAU)).collect();
    converge(&mut target, &edges, None, 20_000, 0.05);
    let kt = winding(&target, m, nc);
    println!("\noclusão (nc={nc}, m={m}, n={n}, alvo k={kt:?}):");
    for frac in [0.0f64, 0.25, 0.40] {
        let trials = 100;
        let mut ok = 0;
        for _ in 0..trials {
            let mut fixed = vec![false; n];
            for f in fixed.iter_mut() {
                *f = rng.unit() >= frac;
            }
            let mut th = target.clone();
            for i in 0..n {
                if !fixed[i] {
                    th[i] = rng.uniform(0.0, TAU);
                }
            }
            converge(&mut th, &edges, Some(&fixed), 20_000, 0.05);
            ok += usize::from(winding(&th, m, nc) == kt);
        }
        println!("  oclusão {:.0}%: recupera {ok}/{trials}", frac * 100.0);
    }

    // Caracterização das bacias: histograma por configuração de enrolamento.
    println!("\nbacias (nc=5, {SAMPLES} inits uniformes):");
    for m in [2usize, 3, 4] {
        let (n, edges) = graph(m, nc);
        let base = 2 * nc.div_ceil(4) - 1;
        let expect = base.pow(m as u32);
        let mut hist = vec![0usize; expect];
        let mut outside = 0usize;
        for _ in 0..SAMPLES {
            let mut th: Vec<f64> = (0..n).map(|_| rng.uniform(0.0, TAU)).collect();
            converge(&mut th, &edges, None, 20_000, 0.05);
            let k = winding(&th, m, nc);
            let mut idx = 0usize;
            let mut ok = true;
            for (p, &kp) in k.iter().enumerate() {
                let digit = kp + (base as i32 - 1) / 2;
                if !(0..base as i32).contains(&digit) {
                    ok = false;
                    break;
                }
                idx += digit as usize * base.pow(p as u32);
            }
            if ok {
                hist[idx] += 1;
            } else {
                outside += 1;
            }
        }
        let observed = hist.iter().filter(|c| **c > 0).count();
        let max_basin = hist.iter().copied().max().unwrap_or(0);
        let threshold = (SAMPLES / (10 * expect)).max(1);
        let usable = hist.iter().filter(|c| **c >= threshold).count();
        println!(
            "  m={m} n={n} N_eq={expect} alcançadas={observed} ({:.0}%) \
             utilizáveis(>=1/10 uniforme)={usable} bacia_max={max_basin} fora_da_faixa={outside}",
            100.0 * observed as f64 / expect as f64
        );
    }

    // Bacia POR CONFIGURAÇÃO sob oclusão: a capacidade utilizável real.
    println!("\nbacia por configuração sob oclusão (nc=5, 5 tentativas cada):");
    for m in [3usize, 4] {
        let (n, edges) = graph(m, nc);
        let base = 2 * nc.div_ceil(4) - 1;
        let expect = base.pow(m as u32);
        let trials = 5usize;
        let mut recovered = [0usize; 2];
        let mut total_ok = [0usize; 2];
        for idx in 0..expect {
            let k = index_to_k(idx, m, base);
            for (fi, frac) in [0.25f64, 0.40].iter().enumerate() {
                let mut ok = 0usize;
                for _ in 0..trials {
                    let mut fixed = vec![false; n];
                    for f in fixed.iter_mut() {
                        *f = rng.unit() >= *frac;
                    }
                    let mut th = vec![0.0f64; n];
                    set_winding(&mut th, &k, nc);
                    for i in 0..n {
                        if !fixed[i] {
                            th[i] = rng.uniform(0.0, TAU);
                        }
                    }
                    converge(&mut th, &edges, Some(&fixed), 5_000, 0.05);
                    ok += usize::from(winding(&th, m, nc) == k);
                }
                total_ok[fi] += ok;
                recovered[fi] += usize::from(ok * 2 >= trials);
            }
        }
        for (fi, frac) in [0.25f64, 0.40].iter().enumerate() {
            println!(
                "  m={m} oclusão {:.0}%: configs com >=50% de recuperação={}/{} ({:.0}%) · taxa média={:.2}",
                frac * 100.0,
                recovered[fi],
                expect,
                100.0 * recovered[fi] as f64 / expect as f64,
                total_ok[fi] as f64 / (expect * trials) as f64
            );
        }
    }

    // Custo por passo do gradiente.
    let (n, edges) = graph(10, 5);
    let th: Vec<f64> = (0..n).map(|_| rng.uniform(0.0, TAU)).collect();
    let mut g = vec![0.0; n];
    let reps = 100_000;
    let t = Instant::now();
    for _ in 0..reps {
        grad(&th, &edges, &mut g);
    }
    let us = t.elapsed().as_secs_f64() * 1e6 / reps as f64;
    println!("\ncusto: {us:.3} us/passo (n={n}, arestas={})", edges.len());
    std::hint::black_box(&g);
}
