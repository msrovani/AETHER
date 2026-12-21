//! I4.1/I4.3 — Langevin na GPU e candidatos → verificador certificado.
//!
//! ```text
//! cargo run --release --features gpu --example langevin_gpu
//! ```
//!
//! Grava `data/aether_langevin_gpu.json`. A comparação GPU×CPU usa uma corrida
//! curta (5 passos): em 200 passos o sistema é caótico e as trajetórias
//! divergem por f32, o que não invalida o kernel — só impede igualdade ponto a
//! ponto. O tempo é medido na corrida longa.

#[cfg(feature = "gpu")]
fn main() {
    use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
    use aether_engine::core::gpu::langevin::{cpu_reference, LangevinGpu};
    use aether_engine::core::logic_pipeline::Clause3;
    use aether_engine::quasi_qi::verify::run_guess_pipeline;

    let n = 64usize;
    let particles = 64usize;
    let steps_match = 5u32;
    let steps_time = 200u32;
    let (seed, dt, temp, a0, gamma) = (3u32, 0.05f32, 0.4f32, 1.0f32, 0.35f32);

    let mut x = 0x7777u64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 40) as f32 / (1u64 << 24) as f32 - 0.5
    };
    let mut j = vec![0.0f32; n * n];
    for i in 0..n {
        for k in (i + 1)..n {
            let v = next() * 2.0 / (n as f32).sqrt();
            j[i * n + k] = v;
            j[k * n + i] = v;
        }
    }
    let h = vec![0.0f32; n];

    let mut gpu = LangevinGpu::new().expect("adaptador GPU");
    let adapter = gpu.adapter().to_string();

    // --- Igualdade GPU×CPU em corrida curta ---
    let mut short = vec![0.0f32; particles * n];
    gpu.run(
        &j,
        &h,
        n,
        particles,
        steps_match,
        seed,
        dt,
        temp,
        a0,
        gamma,
        &mut short,
    )
    .expect("curta");
    let mut max_diff = 0.0f32;
    for p in 0..particles as u32 {
        let cpu = cpu_reference(&j, &h, n, p, steps_match, seed, dt, temp, a0, gamma);
        for i in 0..n {
            max_diff = max_diff.max((short[p as usize * n + i] - cpu[i]).abs());
        }
    }
    let matches = max_diff < 1e-2;

    // --- Tempo em corrida longa ---
    let mut states = vec![0.0f32; particles * n];
    gpu.run(
        &j,
        &h,
        n,
        particles,
        steps_time,
        seed,
        dt,
        temp,
        a0,
        gamma,
        &mut states,
    )
    .expect("aquece");
    let t = std::time::Instant::now();
    gpu.run(
        &j,
        &h,
        n,
        particles,
        steps_time,
        seed,
        dt,
        temp,
        a0,
        gamma,
        &mut states,
    )
    .expect("gpu");
    let gpu_ms = t.elapsed().as_secs_f64() * 1000.0;

    let t = std::time::Instant::now();
    for p in 0..particles as u32 {
        let _ = cpu_reference(&j, &h, n, p, steps_time, seed, dt, temp, a0, gamma);
    }
    let cpu_ms = t.elapsed().as_secs_f64() * 1000.0;
    let speedup = cpu_ms / gpu_ms.max(1e-9);

    // --- Candidatos GPU → verificador ---
    let base = [
        Clause3::new2(0, 1, 1, 1),
        Clause3::new2(1, 1, 2, -1),
        Clause3::new2(2, 1, 3, 1),
        Clause3::new2(3, -1, 4, 1),
    ];
    let guesses: Vec<Vec<i8>> = (0..particles)
        .map(|p| {
            (0..n)
                .map(|i| if states[p * n + i] >= 0.0 { 1 } else { -1 })
                .collect()
        })
        .collect();
    let vars: Vec<usize> = (0..n).collect();
    let vrep = run_guess_pipeline(&base, &guesses, &vars, n, 20_000);

    let mut hsh = CanonicalHasher::new();
    hsh.feed_str("aether-langevin-gpu/1");
    hsh.feed_u64(particles as u64);
    hsh.feed_u64(steps_time as u64);
    hsh.feed_u64(vrep.certified as u64);
    hsh.feed_u64((speedup * 1000.0) as u64);
    let run_id = digest_hex(&hsh.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());
    let vram_bytes = 32 + n * n * 4 + n * 4 + particles * n * 4 + particles * n * 4;

    let json = format!(
        "{{\n  \"schema\": \"aether.langevin_gpu/1\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"adapter\": \"{adapter}\",\n  \"tier\": \"T2\",\n  \"config\": {{\"n\": {n}, \"particles\": {particles}, \"steps_match\": {steps_match}, \"steps_time\": {steps_time}, \"seed\": {seed}, \"dt\": {dt}, \"temp\": {temp}, \"a0\": {a0}, \"gamma\": {gamma}}},\n  \"gpu_vs_cpu\": {{\"max_abs_diff\": {max_diff:.8}, \"tolerance\": 0.01, \"matches\": {matches}}},\n  \"timing\": {{\"gpu_ms\": {gpu_ms:.4}, \"cpu_ms\": {cpu_ms:.4}, \"speedup\": {speedup:.3}}},\n  \"verifier\": {{\"candidates\": {}, \"certified\": {}, \"refuted\": {}, \"unknown\": {}, \"unsound\": {}, \"solver_nodes\": {}}},\n  \"buffers_bytes\": {vram_bytes},\n  \"verdict\": \"{}\"\n}}\n",
        vrep.candidates,
        vrep.certified,
        vrep.refuted,
        vrep.unknown,
        vrep.unsound,
        vrep.solver_nodes,
        if matches && speedup >= 2.0 && vrep.unsound == 0 {
            "GO"
        } else {
            "NO-GO"
        }
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write("data/aether_langevin_gpu.json", json).expect("artefato");
    println!(
        "Langevin GPU ({adapter}): diff {max_diff:.2e} · GPU {gpu_ms:.3} ms vs CPU {cpu_ms:.3} ms = {speedup:.1}×"
    );
    println!(
        "verificador: {} candidatos · {} certificados · {} refutados · {} unknown · unsound {}",
        vrep.candidates, vrep.certified, vrep.refuted, vrep.unknown, vrep.unsound
    );
    println!("artefato: data/aether_langevin_gpu.json (run {run_id})");
}

#[cfg(not(feature = "gpu"))]
fn main() {
    println!("feature gpu desligada: rode com --features gpu");
}
