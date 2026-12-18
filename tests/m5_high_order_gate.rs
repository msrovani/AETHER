//! Gate da 2ª prioridade: M5 de alta ordem (DenseAM / S-Hop) em `D=160`.
//!
//! Critérios simultâneos (GO):
//! 1. capacidade: `K ∈ {12,16,24,32}` com `recall@1 >= 0,95`;
//! 2. ruído de 25% em `K=24` (uniforme `±π/4` e corrupção total de 25% dos
//!    slots) com `recall@1 >= 0,90`, `<= 10` iterações e zero ciclo-limite;
//! 3. determinismo bit-a-bit e `0` alocações no passo de recall;
//! 4. latência `p50`/`p99 < 50 µs` para `K=24, D=160` em release.
//!
//! O artefato auditável é gravado em `target/m5_high_order_gate.json`.
//!
//! O allocador contador abaixo é o mesmo harness de `tests/alloc_invariants.rs`
//! (o `#![deny(unsafe_code)]` vale para a biblioteca, não para o binário de
//! teste); o código de recall exercitado é 100% seguro.

#![cfg(feature = "agent")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;
use std::time::Instant;

use aether_engine::quasi_qi::m5_dense::{SHopMemory, SHOP_DIM, SHOP_MAX_ITERS, SHOP_MAX_K};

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

fn count_allocs<T>(f: impl FnOnce() -> T) -> (T, usize) {
    ARMED.with(|a| a.set(true));
    ALLOCS.with(|c| c.set(0));
    let out = f();
    ARMED.with(|a| a.set(false));
    (out, ALLOCS.with(|c| c.get()))
}

const TAU: f32 = std::f32::consts::TAU;
const BETA: f32 = 32.0;

fn next(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

fn random_pattern(seed: &mut u64) -> [f32; SHOP_DIM] {
    std::array::from_fn(|_| next(seed) * TAU)
}

fn world(k: usize, seed: u64) -> Vec<[f32; SHOP_DIM]> {
    let mut rng = seed | 1;
    (0..k).map(|_| random_pattern(&mut rng)).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Noise {
    Clean,
    UniformQuarter,
    CorruptQuarter,
}

fn cue_with(pattern: &[f32; SHOP_DIM], noise: Noise, seed: u64) -> [f32; SHOP_DIM] {
    let mut cue = *pattern;
    let mut rng = seed | 1;
    match noise {
        Noise::Clean => {}
        Noise::UniformQuarter => {
            for phase in cue.iter_mut() {
                *phase += (next(&mut rng) - 0.5) * (std::f32::consts::FRAC_PI_2);
            }
        }
        Noise::CorruptQuarter => {
            for phase in cue.iter_mut() {
                if next(&mut rng) < 0.25 {
                    *phase = next(&mut rng) * TAU;
                }
            }
        }
    }
    cue
}

fn median(mut v: Vec<usize>) -> usize {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

/// `(recall@1, iterações medianas, algum ciclo-limite)` em `trials` sementes.
fn measure(k: usize, noise: Noise, trials: usize) -> (f64, usize, bool) {
    let mut hits = 0usize;
    let mut iters = Vec::with_capacity(trials);
    let mut cyclic = false;
    for t in 0..trials {
        let seed = 0xA37E_0000 ^ ((k as u64) << 20) ^ t as u64;
        let patterns = world(k, seed);
        let target = k / 2;
        let cue = cue_with(&patterns[target], noise, seed ^ 0x5EED);
        let mem = SHopMemory::new(&patterns, BETA).expect("memoria");
        let r = mem.recall(&cue);
        if r.best == target {
            hits += 1;
        }
        iters.push(r.iters);
        cyclic |= r.cyclic;
    }
    (hits as f64 / trials as f64, median(iters), cyclic)
}

#[test]
fn gate_m5_alta_ordem() {
    const TRIALS: usize = 20;
    assert!(SHOP_MAX_K >= 32);

    // ------------------------------------------------ capacidade
    let mut capacity = Vec::new();
    let mut capacity_go = true;
    for k in [12usize, 16, 24, 32] {
        let (rate, iters, cyclic) = measure(k, Noise::Clean, TRIALS);
        capacity_go &= rate >= 0.95 && !cyclic;
        capacity.push((k, rate, iters, cyclic));
    }

    // ------------------------------------------------ ruído (K=24)
    let (uniform_rate, uniform_iters, uniform_cyclic) = measure(24, Noise::UniformQuarter, TRIALS);
    let (corrupt_rate, corrupt_iters, corrupt_cyclic) = measure(24, Noise::CorruptQuarter, TRIALS);
    let noise_go = uniform_rate >= 0.90
        && corrupt_rate >= 0.90
        && uniform_iters <= SHOP_MAX_ITERS
        && corrupt_iters <= SHOP_MAX_ITERS
        && !uniform_cyclic
        && !corrupt_cyclic;

    // ------------------------------------------------ determinismo + 0 alloc
    let patterns = world(24, 0xD37E_1234);
    let cue = cue_with(&patterns[12], Noise::UniformQuarter, 0x99);
    let mem = SHopMemory::new(&patterns, BETA).expect("memoria");
    let first = mem.recall(&cue);
    let second = mem.recall(&cue);
    assert_eq!(first, second, "recall nao deterministico");
    let (probe, allocs) = count_allocs(|| mem.recall(&cue));
    assert_eq!(allocs, 0, "recall alocou {allocs} vezes");
    assert_eq!(probe, first);
    assert!(!first.cyclic, "ciclo-limite espurio");

    // ------------------------------------------------ latencia (K=24)
    for _ in 0..20 {
        black_box(mem.recall(&cue));
    }
    let mut samples = Vec::with_capacity(2_000);
    for _ in 0..2_000 {
        let t = Instant::now();
        black_box(mem.recall(&cue));
        samples.push(t.elapsed().as_nanos());
    }
    samples.sort_unstable();
    let p50 = samples[samples.len() / 2];
    let p99 = samples[(samples.len() - 1) * 99 / 100];
    let latency_go = p50 < 50_000 && p99 < 50_000;

    let verdict = if capacity_go && noise_go && latency_go {
        "GO"
    } else {
        "NO-GO"
    };

    // ------------------------------------------------ artefato
    let run_id = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let cap_json: Vec<String> = capacity
        .iter()
        .map(|(k, rate, iters, cyclic)| {
            format!(
                "{{\"k\":{k},\"recall_at_1\":{rate:.4},\"iters_p50\":{iters},\"cyclic\":{cyclic}}}"
            )
        })
        .collect();
    let artifact = format!(
        "{{\n  \"run_id\":\"{run_id}\",\n  \"seed\":\"0xD37E1234\",\n  \"dim\":{SHOP_DIM},\n  \"beta\":{BETA},\n  \"trials_per_point\":{TRIALS},\n  \"capacity\":[{}],\n  \"noise\":[{{\"kind\":\"uniform_pi_4\",\"k\":24,\"recall_at_1\":{uniform_rate:.4},\"iters_p50\":{uniform_iters},\"cyclic\":{uniform_cyclic}}},{{\"kind\":\"corrupt_25pct\",\"k\":24,\"recall_at_1\":{corrupt_rate:.4},\"iters_p50\":{corrupt_iters},\"cyclic\":{corrupt_cyclic}}}],\n  \"allocations_in_recall\":{allocs},\n  \"latency_us\":{{\"k\":24,\"p50\":{:.3},\"p99\":{:.3}}},\n  \"verdict\":\"{verdict}\"\n}}\n",
        cap_json.join(","),
        p50 as f64 / 1000.0,
        p99 as f64 / 1000.0
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/m5_high_order_gate.json", artifact).expect("artefato");

    // ------------------------------------------------ asserts finais
    for (k, rate, iters, cyclic) in &capacity {
        assert!(*rate >= 0.95, "K={k}: recall@1={rate} (<0,95)");
        assert!(!*cyclic, "K={k}: ciclo-limite");
        assert!(*iters <= SHOP_MAX_ITERS, "K={k}: {iters} iteracoes");
    }
    assert!(uniform_rate >= 0.90, "ruido uniforme: {uniform_rate}");
    assert!(corrupt_rate >= 0.90, "corrupcao 25%: {corrupt_rate}");
    // ADR-011: latência em debug não é evidência. O artefato registra o
    // veredito honesto; o gate de tempo vale no release.
    if cfg!(debug_assertions) {
        println!("debug: latência não ranqueia (ADR-011); veredito registrado = {verdict} p50={p50} ns p99={p99} ns");
    } else {
        assert!(latency_go, "latencia p50={p50} ns p99={p99} ns");
        assert_eq!(verdict, "GO");
    }
}
