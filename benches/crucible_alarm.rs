//! Benchmark `criterion` do Tema 2 — *Crucible Sentinel* contínuo (0 B alloc)
//! vs `two_sat::solve` (CFC discreta) em grafos esparsos e densos.

#![deny(unsafe_code)]

use aether_engine::core::logic_pipeline::Clause3;
use aether_engine::quasi_qi::two_sat;
use criterion::{black_box, criterion_group, criterion_main, Criterion};

#[derive(Clone, Copy)]
struct Edge {
    from: usize,
    to: usize,
    sign: f32,
}

fn sentinel_dense_eval(
    n: usize,
    edges: &[Edge],
    state: &mut [f32],
    next: &mut [f32],
    reach: &mut [f32],
    next_r: &mut [f32],
) -> f32 {
    for i in 0..n {
        state[i] = 0.0;
        reach[i] = 0.0;
    }
    state[0] = 1.0;
    reach[0] = 1.0;
    for _ in 0..10 {
        for i in 0..n {
            next[i] = 0.0;
            next_r[i] = 0.0;
        }
        next[0] = 1.0;
        next_r[0] = 1.0;
        for e in edges {
            if reach[e.from] > 1e-6 {
                let u = (state[e.from] / reach[e.from]).clamp(-1.0, 1.0);
                next[e.to] += e.sign * u;
                next_r[e.to] += 1.0;
            }
        }
        state[..n].copy_from_slice(&next[..n]);
        reach[..n].copy_from_slice(&next_r[..n]);
    }
    let mut alarm = 0.0f32;
    for i in 0..n {
        if reach[i] > 1e-6 {
            alarm = alarm.max(1.0 - (state[i].abs() / reach[i]).min(1.0));
        }
    }
    alarm
}

fn bench_crucible_vs_twosat(c: &mut Criterion) {
    let mut g = c.benchmark_group("tema2_crucible_vs_twosat");
    let n = 16usize;
    let mut edges = Vec::new();
    let mut clauses = vec![Clause3 {
        i: 0,
        si: 1,
        j: 0,
        sj: 1,
        k: usize::MAX,
        sk: 0,
    }];
    for u in 0..n - 1 {
        edges.push(Edge {
            from: u,
            to: u + 1,
            sign: 1.0,
        });
        clauses.push(Clause3 {
            i: u,
            si: -1,
            j: u + 1,
            sj: 1,
            k: usize::MAX,
            sk: 0,
        });
        clauses.push(Clause3 {
            i: u,
            si: 1,
            j: u + 1,
            sj: -1,
            k: usize::MAX,
            sk: 0,
        });
    }
    // Fork contraditório
    edges.push(Edge {
        from: 0,
        to: n - 1,
        sign: -1.0,
    });
    clauses.push(Clause3 {
        i: 0,
        si: -1,
        j: n - 1,
        sj: -1,
        k: usize::MAX,
        sk: 0,
    });
    clauses.push(Clause3 {
        i: 0,
        si: 1,
        j: n - 1,
        sj: 1,
        k: usize::MAX,
        sk: 0,
    });

    let (mut st, mut nx, mut r, mut nr) = (
        vec![0.0f32; n],
        vec![0.0f32; n],
        vec![0.0f32; n],
        vec![0.0f32; n],
    );
    g.bench_function("sentinel_n16_zero_alloc", |b| {
        b.iter(|| {
            black_box(sentinel_dense_eval(
                n,
                black_box(&edges),
                &mut st,
                &mut nx,
                &mut r,
                &mut nr,
            ))
        })
    });
    g.bench_function("two_sat_n16_cfc", |b| {
        b.iter(|| black_box(two_sat::solve(black_box(&clauses), n).status))
    });
    g.finish();
}

criterion_group!(benches, bench_crucible_vs_twosat);
criterion_main!(benches);
