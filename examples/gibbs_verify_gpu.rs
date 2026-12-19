//! R2 · amostragem block-Gibbs GPU -> verificador DPLL certificado.
//!
//! Mede certificados/ms do caminho GPU contra a base sequencial (a mesma
//! amostragem pela referência CPU). O verificador é a autoridade: só conta
//! certificado com testemunho que satisfaz a base; `unsound` tem de ser 0.
//!
//! ```text
//! cargo run --release --features "gpu agent" --example gibbs_verify_gpu
//! ```

#[cfg(feature = "gpu")]
fn main() {
    use std::time::Instant;

    use aether_engine::core::gpu::block_gibbs::{
        cpu_reference, BlockGibbsConfig, BlockGibbsGpu, GibbsFactor,
    };
    use aether_engine::core::logic_pipeline::Clause3;
    use aether_engine::quasi_qi::verify::run_guess_pipeline;

    const N: usize = 32;
    const M: usize = 60;
    const PARTICLES: usize = 2048;
    const SWEEPS: u32 = 10;
    const K: usize = 4;
    const NODE_CAP: usize = 20_000;

    // Instância plantada: o modelo `x[i] = ±1` satisfaz toda cláusula.
    let planted: Vec<i8> = (0..N).map(|i| if i % 2 == 0 { 1 } else { -1 }).collect();
    let mut rng = 0xB10Cu64;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut clauses: Vec<Clause3> = Vec::with_capacity(M);
    while clauses.len() < M {
        let a = (next() as usize) % N;
        let b = (next() as usize) % N;
        if a == b {
            continue;
        }
        // Primeiro literal verdadeiro no modelo plantado; o segundo aleatório.
        let sa = planted[a];
        let sb = if next() & 1 == 1 { 1 } else { -1 };
        clauses.push(Clause3::new2(a, sa, b, sb));
    }

    // Grafo de fatores: cada cláusula é um fator com energia 0/1.
    let factors: Vec<GibbsFactor> = clauses
        .iter()
        .map(|c| {
            let (a, sa) = c.lit(0);
            let (b, sb) = c.lit(1);
            let mut table = vec![0.0f32; 4];
            for (idx, slot) in table.iter_mut().enumerate() {
                let va = if idx & 1 == 1 { 1 } else { -1 };
                let vb = if idx & 2 == 2 { 1 } else { -1 };
                let sat = va == i32::from(sa) || vb == i32::from(sb);
                *slot = if sat { 0.0 } else { 1.0 };
            }
            GibbsFactor::new(vec![a, b], table, N).expect("fator")
        })
        .collect();
    let blocks: Vec<Vec<usize>> = (0..N / K).map(|b| (b * K..b * K + K).collect()).collect();
    let cfg = BlockGibbsConfig {
        n: N,
        particles: PARTICLES,
        sweeps: SWEEPS,
        seed: 0x51ED,
        temp: 0.5,
        blocks: &blocks,
        factors: &factors,
    };
    let vars: Vec<usize> = (0..N).collect();

    // ------------------------------------------------ caminho GPU
    let mut gpu = BlockGibbsGpu::new().expect("GPU");
    let mut gpu_states = vec![0i8; PARTICLES * N];
    let t = Instant::now();
    gpu.run(&cfg, &mut gpu_states).expect("run GPU");
    let states: Vec<Vec<i8>> = (0..PARTICLES)
        .map(|p| gpu_states[p * N..(p + 1) * N].to_vec())
        .collect();
    let gpu_verify = run_guess_pipeline(&clauses, &states, &vars, N, NODE_CAP);
    let gpu_total_ms = t.elapsed().as_secs_f64() * 1000.0;

    // ------------------------------------------------ base sequencial
    let t = Instant::now();
    let cpu_states: Vec<Vec<i8>> = (0..PARTICLES as u32)
        .map(|p| cpu_reference(&cfg, p))
        .collect();
    let cpu_sample_ms = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let cpu_verify = run_guess_pipeline(&clauses, &cpu_states, &vars, N, NODE_CAP);
    let cpu_total_ms = cpu_sample_ms + t.elapsed().as_secs_f64() * 1000.0;

    let gpu_cpm = gpu_verify.certified as f64 / gpu_total_ms.max(1e-9);
    let cpu_cpm = cpu_verify.certified as f64 / cpu_total_ms.max(1e-9);
    println!(
        "GPU : certificados {}/{} · unsound {} · {:.3} ms · {:.3} cert/ms",
        gpu_verify.certified, gpu_verify.candidates, gpu_verify.unsound, gpu_total_ms, gpu_cpm
    );
    println!(
        "CPU : certificados {}/{} · unsound {} · {:.3} ms · {:.3} cert/ms",
        cpu_verify.certified, cpu_verify.candidates, cpu_verify.unsound, cpu_total_ms, cpu_cpm
    );
    assert_eq!(gpu_verify.unsound, 0, "certificado invalido no braco GPU");
    assert_eq!(cpu_verify.unsound, 0, "certificado invalido no braco CPU");
    assert!(gpu_verify.certified > 0, "nenhum certificado no braco GPU");
    assert!(cpu_verify.certified > 0, "nenhum certificado no braco CPU");
    assert!(
        gpu_cpm >= cpu_cpm,
        "certificados/ms GPU {gpu_cpm:.3} < base {cpu_cpm:.3}"
    );

    let json = format!(
        "{{\n  \"schema\":\"aether.r2_verify/1\",\n  \"instances\":1,\n  \"particles\":{PARTICLES},\n  \"sweeps\":{SWEEPS},\n  \"block_vars\":{K},\n  \"factors\":{},\n  \"clauses\":{},\n  \"gpu\":{{\"certified\":{},\"refuted\":{},\"unknown\":{},\"unsound\":{},\"total_ms\":{gpu_total_ms:.6},\"cert_per_ms\":{gpu_cpm:.6}}},\n  \"cpu_base\":{{\"certified\":{},\"refuted\":{},\"unknown\":{},\"unsound\":{},\"total_ms\":{cpu_total_ms:.6},\"cert_per_ms\":{cpu_cpm:.6}}},\n  \"verdict\":\"GO\"\n}}\n",
        factors.len(),
        clauses.len(),
        gpu_verify.certified,
        gpu_verify.refuted,
        gpu_verify.unknown,
        gpu_verify.unsound,
        cpu_verify.certified,
        cpu_verify.refuted,
        cpu_verify.unknown,
        cpu_verify.unsound
    );
    std::fs::write("data/aether_r2_verify.json", json).expect("artefato");
    println!("artefato: data/aether_r2_verify.json");
}

#[cfg(not(feature = "gpu"))]
fn main() {
    println!("requer --features \"gpu agent\"");
}
