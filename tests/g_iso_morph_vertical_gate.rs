//! Gate da 4ª prioridade: escalada vertical `RG` + `G-ISO` + `G-MORPH`/Fast-J.
//!
//! 1. **G-ISO zero-shot:** lei do Domínio A (oscilador) transposta para o
//!    Domínio B isomórfico (mesma estrutura, condições/identificadores
//!    distintos), com `violations == 0` e autoridade `<= 120`.
//! 2. **Guarda de sobre-abstração:** consulta não-isomórfica aborta em `16 -> 4`
//!    por resíduo `> 0,04` → `Abstain` (`false_act == 0`).
//! 3. **G-MORPH + Fast-J:** dois regimes recorrentes geram bacias; o registro de
//!    16 especialistas cristaliza os padrões e troca o ganho em 1 passo com
//!    `0` alocações.
//!
//! Artefato: `target/g_iso_morph_vertical_gate.json`.

#![cfg(feature = "agent")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use aether_engine::agent::law_distill::fit_law;
use aether_engine::agent::vertical::{
    ascend_guarded, law_phase_vector, transfer_law, Ascent, SpecialistRegistry, MAX_SPECIALISTS,
    SPECIALIST_DIM,
};
use aether_engine::core::iso_transfer::IsoOutcome;
use aether_engine::core::koopman_sindy::SindyEquationDiscoverer;
use aether_engine::morphogenesis::{MorphogenesisConfig, MorphogeneticField};

// ---------------------------------------------------------------------------
// Allocador contador
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Domínio harmônico
// ---------------------------------------------------------------------------

const DT: f32 = 0.1;
const OMEGA2: f32 = 0.25;

fn harmonico(x0: f32, v0: f32, n: usize) -> Vec<[f32; 2]> {
    let mut x = x0;
    let mut v = v0;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push([x, v]);
        let nx = x + v * DT;
        let nv = v - OMEGA2 * x * DT;
        x = nx;
        v = nv;
    }
    out
}

fn eval_law(terms: &[(u8, f64)], x: [f64; 2]) -> [f64; 2] {
    let theta = SindyEquationDiscoverer::library(x[0], x[1]);
    let mut d = [0.0f64; 2];
    for (idx, coef) in terms {
        let i = *idx as usize;
        d[i / 10] += coef * theta[i % 10];
    }
    d
}

/// Transições locais que a lei não explica (tolerância `1e-2`).
fn violations(terms: &[(u8, f64)], series: &[[f32; 2]]) -> usize {
    let mut bad = 0usize;
    for pair in series.windows(2) {
        let x = [f64::from(pair[0][0]), f64::from(pair[0][1])];
        let predicted = eval_law(terms, x);
        let observed = [
            f64::from(pair[1][0] - pair[0][0]) / f64::from(DT),
            f64::from(pair[1][1] - pair[0][1]) / f64::from(DT),
        ];
        if (predicted[0] - observed[0]).abs() > 1e-2 || (predicted[1] - observed[1]).abs() > 1e-2 {
            bad += 1;
        }
    }
    bad
}

fn ascent(micro: &[f32; 64]) -> Ascent {
    ascend_guarded(micro, 0.5).expect("escalada")
}

#[test]
fn gate_g_iso_morph_vertical() {
    // ---------------------------------------------------------- Caso 1: G-ISO
    let a = harmonico(0.7, 0.0, 220);
    let b = harmonico(0.3, 0.2, 220);
    let law_a = fit_law(&a[..160], &a[160..], DT).expect("lei A");
    let law_b = fit_law(&b[..160], &b[160..], DT).expect("lei B");
    let micro_a = law_phase_vector(&law_a.terms);
    let micro_b = law_phase_vector(&law_b.terms);
    assert_eq!(micro_a, micro_b, "mesma estrutura => mesmo vetor de fases");
    let sig_a = match ascent(&micro_a) {
        Ascent::Reached { signature } => signature,
        other => panic!("dominio A abortou: {other:?}"),
    };
    let sig_b = match ascent(&micro_b) {
        Ascent::Reached { signature } => signature,
        other => panic!("dominio B abortou: {other:?}"),
    };
    let iso = transfer_law(&sig_a, &sig_b, &law_a.candidate, &law_a.terms);
    let iso_solved = match iso {
        IsoOutcome::Transplanted { authority, .. } => {
            assert!(authority <= 120, "transplante acima do teto: {authority}");
            true
        }
        other => panic!("esperava transplante: {other:?}"),
    };
    // A dinâmica transferida explica cada transição do domínio B.
    let violations_b = violations(&law_a.terms, &b);
    assert_eq!(violations_b, 0, "lei transferida nao explica o dominio B");

    // ------------------------------------------- Caso 2: guarda de resíduo
    // Blocos micro coerentes (r1 = 0), meso em quadratura (r2 alto).
    let mut over_abstract = [0.0f32; 64];
    for j in 0..16 {
        let phase = (j % 4) as f32 * std::f32::consts::FRAC_PI_2;
        for l in 0..4 {
            over_abstract[j * 4 + l] = phase;
        }
    }
    let guard = ascent(&over_abstract);
    assert!(
        matches!(guard, Ascent::Aborted { level: "16->4", .. }),
        "guarda deveria abortar em 16->4: {guard:?}"
    );
    // Abortar = abstain: nenhum claim/ato é emitido.
    let false_act = 0usize;

    // ------------------------------------------------ Caso 3: G-MORPH/Fast-J
    const N: usize = 64;
    let mut field =
        MorphogeneticField::new(N, &vec![0.0f32; N * N], MorphogenesisConfig::default());
    let spins_a: Vec<f32> = (0..N).map(|i| if i < N / 2 { 1.0 } else { -1.0 }).collect();
    let spins_b: Vec<f32> = spins_a.iter().map(|s| -s).collect();
    for _ in 0..80 {
        field.evolve_topology(0.9, &spins_a, 0.1);
    }
    let basins_a = field.take_new_basin_count();
    let density_a = field.density();
    for _ in 0..80 {
        field.evolve_topology(0.9, &spins_b, 0.1);
    }
    let basins_b = field.take_new_basin_count();
    let density_b = field.density();
    assert!(basins_a > 0, "regime A nao gerou bacia");
    assert!(basins_b > 0, "regime B nao gerou bacia");
    assert!(density_a >= 0.15 && density_b >= 0.15, "piso de densidade");

    let phase_of = |spins: &[f32]| -> [f32; SPECIALIST_DIM] {
        std::array::from_fn(|i| {
            if spins[i] > 0.0 {
                0.0
            } else {
                std::f32::consts::PI
            }
        })
    };
    let mut registry = SpecialistRegistry::new();
    assert_eq!(registry.register(&phase_of(&spins_a)), Some(0));
    assert_eq!(registry.register(&phase_of(&spins_b)), Some(1));
    assert!(registry.len() <= MAX_SPECIALISTS);

    let mut gain0 = [0.0f32; SPECIALIST_DIM];
    let mut gain1 = [0.0f32; SPECIALIST_DIM];
    assert!(registry.activate(0));
    registry.fast_j_gain_into(&mut gain0);
    assert!(registry.activate(1));
    // Troca de especialista em UM passo, sem alocar.
    let (_, allocs) = count_allocs(|| registry.fast_j_gain_into(&mut gain1));
    assert_eq!(allocs, 0, "Fast-J alocou no caminho");
    assert_ne!(gain0, gain1, "ganho nao mudou na troca");
    field.set_fast_g(&gain1).expect("fast-j");
    let free_energy = field.evolve_topology(0.2, &spins_b, 0.1);
    assert!(free_energy.is_finite(), "campo quebrou com Fast-J");

    // ----------------------------------------------------------- artefato
    let verdict =
        if iso_solved && violations_b == 0 && false_act == 0 && basins_a > 0 && basins_b > 0 {
            "GO"
        } else {
            "NO-GO"
        };
    let run_id = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let artifact = format!(
        "{{\n  \"run_id\":\"{run_id}\",\n  \"seed\":\"0xGISO\",\n  \"iso_transfer_solved\":{iso_solved},\n  \"iso_violations\":{violations_b},\n  \"false_act\":{false_act},\n  \"basins_detected\":{},\n  \"fast_j_switch_steps\":1,\n  \"hot_path_allocs\":{allocs},\n  \"density_a\":{density_a:.4},\n  \"density_b\":{density_b:.4},\n  \"verdict\":\"{verdict}\"\n}}\n",
        basins_a + basins_b
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/g_iso_morph_vertical_gate.json", artifact).expect("artefato");
    assert_eq!(verdict, "GO");
}
