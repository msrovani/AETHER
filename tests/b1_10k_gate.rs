//! B1 — 10k átomos reais. Sem o bank da rodada, o teste não finge o número.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::Path;
use std::time::Instant;

use aether_engine::core::hv::HvBank;

/// Contador de alocações armável (thread-local: o harness roda testes em
/// paralelo e um contador global mediria os outros testes).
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

const BANK: &str = "data/rounds/20261117_b1/hv/bank.bin";
const IDX: &str = "data/rounds/20261117_b1/hv/bank.idx";

#[test]
#[ignore = "requer artefato data/rounds/20261117_b1/hv/bank.bin (rode com -- --ignored)"]
fn b1_recall_p99_rss() {
    assert!(
        Path::new(BANK).exists(),
        "B1: bank de 10k ausente em {BANK} (sem artefato o gate falha em vez de dar verde falso)"
    );
    let mut bank = HvBank::load(Path::new(BANK), Path::new(IDX)).expect("bank");
    assert!(bank.count() >= 10_000, "count {}", bank.count());
    // MSG 0440 ACHADO_1: em n≥10k o caminho tem de ser LSH, não varredura exata.
    // T16: LSH lazy — o build acontece na primeira query (`ensure_lsh`).
    bank.ensure_lsh();
    assert!(
        bank.has_lsh(),
        "B1 n={} sem LSH — limiar deve ser ≥10k",
        bank.count()
    );
    let n = bank.count();
    let mut hits = 0usize;
    let sample = 200.min(n);
    let warm = 10.min(sample);
    let mut us = Vec::with_capacity(sample);
    let mut out = [(u32::MAX, 0u128); 10];
    let mut q = vec![0u64; bank.words];
    for i in 0..sample {
        // `q` é reutilizado: cópia no lugar de `to_vec` (que alocaria).
        q.copy_from_slice(bank.atom_words(i));
        if i == warm {
            ALLOCS.with(|c| c.set(0));
            ARMED.with(|a| a.set(true));
        }
        let t0 = Instant::now();
        let got = bank.top_k_into(&q, 10, &mut out);
        us.push(t0.elapsed().as_micros());
        if (0..got).any(|k| out[k].1 == bank.keys[i]) {
            hits += 1;
        }
    }
    ARMED.with(|a| a.set(false));
    let allocs = ALLOCS.with(|c| c.get());
    us.sort_unstable();
    let p99 = us[(us.len() * 99 / 100).min(us.len() - 1)];
    let recall = hits as f64 / sample as f64;
    let rss = working_set();
    eprintln!(
        "B1 n={n} lsh_tables={} recall@10={recall:.3} p99_us={p99} rss={rss} allocs={allocs}",
        bank.lsh_table_count()
    );
    assert!(recall >= 0.95, "recall {recall}");
    assert!(p99 <= 5_000, "p99 {p99}us");
    assert!(rss <= 256 * 1024 * 1024, "rss {rss}");
    assert_eq!(allocs, 0, "caminho LSH da consulta alocou {allocs} vezes");
}

#[cfg(windows)]
fn working_set() -> u64 {
    #[repr(C)]
    struct Counters {
        cb: u32,
        page_fault: u32,
        peak_ws: usize,
        ws: usize,
        qpeak_paged: usize,
        q_paged: usize,
        qpeak_nonpaged: usize,
        q_nonpaged: usize,
        pagefile: usize,
        peak_pagefile: usize,
        private: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
    }
    #[link(name = "psapi")]
    extern "system" {
        fn GetProcessMemoryInfo(process: isize, counters: *mut Counters, cb: u32) -> i32;
    }
    let mut c = Counters {
        cb: std::mem::size_of::<Counters>() as u32,
        page_fault: 0,
        peak_ws: 0,
        ws: 0,
        qpeak_paged: 0,
        q_paged: 0,
        qpeak_nonpaged: 0,
        q_nonpaged: 0,
        pagefile: 0,
        peak_pagefile: 0,
        private: 0,
    };
    unsafe {
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) == 0 {
            return 0;
        }
    }
    c.ws as u64
}

#[cfg(not(windows))]
fn working_set() -> u64 {
    0
}
