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
use std::f64::consts::TAU;
use std::time::Instant;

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
    (0..m)
        .map(|p| {
            let a = theta[p * (nc - 1)];
            let b = theta[p * (nc - 1) + (nc - 1)];
            ((b - a) / TAU).round() as i32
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
