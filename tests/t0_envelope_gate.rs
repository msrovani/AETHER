//! Gate do envelope do `T0` (Fase 1 da adequação).
//!
//! O invariante operacional é: `step_into` do organismo com **0 alocações**,
//! working set dentro de 1,25 MB e determinismo bit-a-bit. As demais camadas
//! (`T1/T2`) podem alocar de forma limitada; `alloc_invariants` continua como
//! banco de provas delas, mas não é o contrato do `T0`.
//!
//! Mede a pegada de heap do organismo (proxy do working set) após o warm-up e
//! conta alocações no passo quente com o allocador instrumentado.

#![cfg(all(feature = "m4", feature = "agent"))]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use aether_engine::simulation::closed_loop_organism::{
    ClosedLoopOrganism, OrganismConfig, OrganismFrame,
};

struct Counting;

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn track(delta: isize) {
    let now = if delta >= 0 {
        LIVE.fetch_add(delta as usize, Ordering::Relaxed) + delta as usize
    } else {
        LIVE.fetch_sub((-delta) as usize, Ordering::Relaxed) - (-delta) as usize
    };
    PEAK.fetch_max(now, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        track(layout.size() as isize);
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        track(layout.size() as isize);
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        track(new_size as isize - layout.size() as isize);
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        track(-(layout.size() as isize));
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

#[test]
fn gate_t0_envelope() {
    const BUDGET: usize = 1_250_000;
    let cfg = OrganismConfig {
        steps: 60,
        // Exercita o caminho de perturbação no T0 (não desliga com 3600s).
        perturb_after: std::time::Duration::ZERO,
        ..Default::default()
    };
    let n = cfg.decision_dim;
    let live_start = LIVE.load(Ordering::Relaxed);
    let mut organism = ClosedLoopOrganism::new(cfg.clone()).expect("organismo");
    let mut frame = OrganismFrame::with_capacity(60, n);

    // Primeiro passo dispara `perturb_oscillatory` (canal bounded): deve ser 0-alloc.
    let (_, perturb_allocs) =
        count_allocs(|| organism.step_into(&mut frame).expect("perturb step"));
    assert!(
        frame.perturbed,
        "perturbação física não foi exercitada no passo quente do T0"
    );
    assert_eq!(
        perturb_allocs, 0,
        "step_into com perturbação alocou {perturb_allocs} vezes"
    );

    for _ in 0..31 {
        organism.step_into(&mut frame).expect("warmup");
    }
    let live_warm = LIVE.load(Ordering::Relaxed);
    let footprint = live_warm.saturating_sub(live_start);
    assert!(
        footprint <= BUDGET,
        "pegada de heap do organismo {footprint} B > {BUDGET} B"
    );

    // Passo quente pós-warmup: zero alocações.
    let (_, hot) = count_allocs(|| organism.step_into(&mut frame).expect("step"));
    assert_eq!(hot, 0, "step_into alocou {hot} vezes");

    // Repetir não retém memória (sem fragmentação/vazamento entre passos).
    let live_before = LIVE.load(Ordering::Relaxed);
    for _ in 0..200 {
        organism.step_into(&mut frame).expect("repeat");
    }
    let live_after = LIVE.load(Ordering::Relaxed);
    assert_eq!(
        live_after, live_before,
        "memoria viva cresceu em 200 quadros"
    );
    let peak_mb = PEAK.load(Ordering::Relaxed) as f64 / (1024.0 * 1024.0);
    organism.shutdown();
    println!(
        "envelope: footprint={footprint} B (teto {BUDGET}) · perturb_allocs={perturb_allocs} · hot_allocs={hot} · peak_processo={peak_mb:.2} MB"
    );
}
