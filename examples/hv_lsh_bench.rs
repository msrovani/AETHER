//! Medição A/B do LSH do `HvBank` (CSR plano zero-alloc vs `Vec<Vec<u32>>`).
//!
//! Usa só a API pública estável (`load`, `build_lsh`, `top_k_into`, `count`,
//! `atom_words`, `words`), então compila tanto na implementação antiga quanto
//! na nova: o mesmo binário de medição roda dos dois lados do A/B.
//!
//! ```text
//! cargo run --release --example hv_lsh_bench -- \
//!   data/rounds/20261117_b1/hv/bank.bin data/rounds/20261117_b1/hv/bank.idx
//! ```

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::Path;
use std::time::Instant;

use aether_engine::core::hv::HvBank;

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

fn main() {
    let mut args = std::env::args().skip(1);
    let bank_path = args
        .next()
        .unwrap_or_else(|| "data/rounds/20261117_b1/hv/bank.bin".into());
    let idx_path = args
        .next()
        .unwrap_or_else(|| "data/rounds/20261117_b1/hv/bank.idx".into());
    let mut bank = HvBank::load(Path::new(&bank_path), Path::new(&idx_path)).expect("bank");
    let n = bank.count();

    // Build do LSH: mínimo de 5 (cada build sobrescreve as tabelas).
    let mut builds = Vec::with_capacity(5);
    for _ in 0..5 {
        let t = Instant::now();
        bank.build_lsh(4, 16);
        builds.push(t.elapsed().as_secs_f64() * 1e3);
    }
    builds.sort_by(f64::total_cmp);
    let build_ms = builds[0];
    let rss = working_set();

    // Consultas: 5.000, cada uma sobre um átomo existente.
    let nq = 5_000usize;
    let mut q = vec![0u64; bank.words];
    let mut out = [(u32::MAX, 0u128); 10];
    let mut us = Vec::with_capacity(nq);
    for i in 0..nq {
        q.copy_from_slice(bank.atom_words(i % n));
        let t = Instant::now();
        let _ = bank.top_k_into(&q, 10, &mut out);
        us.push(t.elapsed().as_nanos() as u64);
    }
    us.sort_unstable();
    let pct = |p: usize| us[(us.len() * p / 100).min(us.len() - 1)] as f64 / 1e3;

    // Alocações em 1.000 consultas armadas (após warmup das 5.000 acima).
    ALLOCS.with(|c| c.set(0));
    ARMED.with(|a| a.set(true));
    for i in 0..1_000 {
        q.copy_from_slice(bank.atom_words(i % n));
        let _ = bank.top_k_into(&q, 10, &mut out);
    }
    ARMED.with(|a| a.set(false));
    let allocs = ALLOCS.with(|c| c.get());

    println!(
        "n={n} build_ms={build_ms:.2} rss_mb={:.1} p50_us={:.2} p95_us={:.2} p99_us={:.2} p999_us={:.2} allocs_1000q={allocs}",
        rss as f64 / 1_048_576.0,
        pct(50),
        pct(95),
        pct(99),
        pct(999),
    );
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
