//! Benchmark `criterion` do Tema 1 — Álgebra Não-Abeliana `D4 ⊂ O(2)` + Binding Antissimétrico
//! vs `FhrrStore` (baseline comutativo do AETHER).

#![deny(unsafe_code)]

use aether_engine::core::fhrr::FhrrStore;
use criterion::{black_box, criterion_group, criterion_main, Criterion};

const BLOCKS: usize = 80;
const D_DIM: usize = BLOCKS * 2;

#[derive(Clone, Copy)]
struct Mat2([f32; 4]);

impl Mat2 {
    const ID: Self = Self([1.0, 0.0, 0.0, 1.0]);
    const fn d4(idx: u8) -> Self {
        match idx & 7 {
            0 => Self([1.0, 0.0, 0.0, 1.0]),
            1 => Self([0.0, -1.0, 1.0, 0.0]),
            2 => Self([-1.0, 0.0, 0.0, -1.0]),
            3 => Self([0.0, 1.0, -1.0, 0.0]),
            4 => Self([1.0, 0.0, 0.0, -1.0]),
            5 => Self([0.0, 1.0, 1.0, 0.0]),
            6 => Self([-1.0, 0.0, 0.0, 1.0]),
            _ => Self([0.0, -1.0, -1.0, 0.0]),
        }
    }
    #[inline]
    fn mul(self, rhs: Self) -> Self {
        let [a, b, c, d] = self.0;
        let [e, f, g, h] = rhs.0;
        Self([a * e + b * g, a * f + b * h, c * e + d * g, c * f + d * h])
    }
    #[inline]
    fn frob_inner(self, other: Self) -> f32 {
        (self.0[0] * other.0[0]
            + self.0[1] * other.0[1]
            + self.0[2] * other.0[2]
            + self.0[3] * other.0[3])
            * 0.5
    }
}

#[derive(Clone, Copy)]
struct D4HyperOp([Mat2; BLOCKS]);

impl D4HyperOp {
    fn from_d4(idx: u8) -> Self {
        Self([Mat2::d4(idx); BLOCKS])
    }
    #[inline]
    fn compose_into(&self, rhs: &Self, out: &mut Self) {
        for i in 0..BLOCKS {
            out.0[i] = self.0[i].mul(rhs.0[i]);
        }
    }
    #[inline]
    fn similarity(&self, other: &Self) -> f32 {
        let mut acc = 0.0f32;
        for i in 0..BLOCKS {
            acc += self.0[i].frob_inner(other.0[i]);
        }
        acc / BLOCKS as f32
    }
}

fn antisymmetric_wedge(x: &[f32; D_DIM], y: &[f32; D_DIM], out: &mut [f32; BLOCKS]) {
    for b in 0..BLOCKS {
        let i = 2 * b;
        out[b] = x[i] * y[i + 1] - x[i + 1] * y[i];
    }
}

fn bench_d4_vs_fhrr(c: &mut Criterion) {
    let mut g = c.benchmark_group("tema1_d4_binding");
    let cb: [D4HyperOp; 8] = std::array::from_fn(|i| D4HyperOp::from_d4(i as u8));
    let mut out = D4HyperOp([Mat2::ID; BLOCKS]);

    g.bench_function("d4_bind_80blocks", |b| {
        b.iter(|| {
            cb[1].compose_into(black_box(&cb[4]), &mut out);
            black_box(out.0[0].0[0])
        })
    });

    g.bench_function("d4_compose_L16_and_cleanup8", |b| {
        let seq = [1usize, 4, 1, 5, 2, 4, 3, 6, 1, 7, 2, 5, 3, 4, 1, 6];
        b.iter(|| {
            let mut st = D4HyperOp([Mat2::ID; BLOCKS]);
            for &op in &seq {
                cb[op].compose_into(&st, &mut out);
                st = out;
            }
            let mut best = f32::NEG_INFINITY;
            for item in &cb {
                best = best.max(st.similarity(item));
            }
            black_box(best)
        })
    });

    let x = [0.7f32; D_DIM];
    let y = [-0.5f32; D_DIM];
    let mut w_out = [0.0f32; BLOCKS];
    g.bench_function("antisymmetric_wedge_D160", |b| {
        b.iter(|| {
            antisymmetric_wedge(black_box(&x), black_box(&y), &mut w_out);
            black_box(w_out[0])
        })
    });

    let mut store = FhrrStore::new(D_DIM).unwrap();
    let e = vec![0.3f32; D_DIM];
    let r = vec![1.1f32; D_DIM];
    let v = vec![2.2f32; D_DIM];
    for i in 0..8 {
        let off = i as f32 * 0.27;
        let ei: Vec<f32> = e.iter().map(|z| z + off).collect();
        let ri: Vec<f32> = r.iter().map(|z| z + off).collect();
        let vi: Vec<f32> = v.iter().map(|z| z + off).collect();
        store.add_fact(&ei, &ri, &vi).unwrap();
    }
    let mask = vec![true; D_DIM];
    let mut sc = store.scratch(8);
    g.bench_function("fhrr_baseline_query_into_8facts_D160", |b| {
        b.iter(|| {
            black_box(
                store
                    .query_into(black_box(&e), black_box(&r), &mask, &mut sc)
                    .unwrap()
                    .value_index,
            )
        })
    });

    g.finish();
}

criterion_group!(benches, bench_d4_vs_fhrr);
criterion_main!(benches);
