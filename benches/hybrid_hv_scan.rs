//! Benchmark `criterion` do Tema 4 — Varredura Hamming CPU vs GPU residente (`HvScan`) vs
//! upload+scan sob demanda (miss) em bloco de 4096 átomos × 2048 bits (`1 MiB`).

#![deny(unsafe_code)]

use aether_engine::core::gpu::{self, hv_scan::HvScan};
use criterion::{black_box, criterion_group, criterion_main, Criterion};

const WORDS: usize = 32;
const BLOCK_ATOMS: usize = 4_096;
const Q_BATCH: usize = 8;

fn cpu_scan(block: &[u64], queries: &[u64]) -> u32 {
    let mut best = u32::MAX;
    for atom in 0..BLOCK_ATOMS {
        let a = &block[atom * WORDS..(atom + 1) * WORDS];
        for qi in 0..Q_BATCH {
            let q = &queries[qi * WORDS..(qi + 1) * WORDS];
            let mut d = 0u32;
            for k in 0..WORDS {
                d += (a[k] ^ q[k]).count_ones();
            }
            if d < best {
                best = d;
            }
        }
    }
    best
}

fn bench_hybrid_hv_scan(c: &mut Criterion) {
    let mut g = c.benchmark_group("tema4_hybrid_hv_scan_1MiB");
    let block: Vec<u64> = (0..BLOCK_ATOMS * WORDS)
        .map(|i| (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .collect();
    let queries: Vec<u64> = (0..Q_BATCH * WORDS)
        .map(|i| (i as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .collect();

    g.bench_function("cpu_scan_1block_4096x2048b_q8", |b| {
        b.iter(|| black_box(cpu_scan(black_box(&block), black_box(&queries))))
    });

    if gpu::status().available {
        let mut scan = HvScan::new().expect("HvScan");
        scan.upload_bank(&block, BLOCK_ATOMS, WORDS).unwrap();
        let mut out = vec![0u32; Q_BATCH * BLOCK_ATOMS];
        g.bench_function("gpu_hit_resident_scan_1block_q8", |b| {
            b.iter(|| {
                scan.scan_into(black_box(&queries), Q_BATCH, &mut out)
                    .unwrap();
                black_box(out[0])
            })
        });
        g.bench_function("gpu_miss_upload_and_scan_1block_q8", |b| {
            b.iter(|| {
                scan.upload_bank(black_box(&block), BLOCK_ATOMS, WORDS)
                    .unwrap();
                scan.scan_into(black_box(&queries), Q_BATCH, &mut out)
                    .unwrap();
                black_box(out[0])
            })
        });
    }
    g.finish();
}

criterion_group!(benches, bench_hybrid_hv_scan);
criterion_main!(benches);
