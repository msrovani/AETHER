//! `aether-governor` — governador de hardware real (Fase 6).
//!
//! Fluxo fechado, um ciclo por quadro:
//!
//! ```text
//! HostTransducer ──► EventDrivenCore ──► OnlineKoopmanOperator
//!                           │                    │
//!                           ▼                    ▼
//!                    ActiveInference (CBF)  predict_steps (telemetria)
//!                           │
//!                           ▼
//!                  RenormalizationHierarchy
//!                           │
//!                           └──► StateBridge (32 B) ◄── KuramotoPhaseNode (LAN)
//!
//! `Governor::spawn` (`core::aether_governor`) é API de escalonamento; este
//! binário instancia o laço acima, não o spawn. Wave/BAM não entram aqui.
//! ```
//!
//! # Uso
//!
//! ```text
//! cargo run --release --bin aether-governor -- --headless --duration-secs 10
//! cargo run --release --bin aether-governor                 # interativo (m4)
//! cargo run --release --bin aether-governor -- --pin-core   # com --features affinity
//! ```
//!
//! Teclas (só o intervalo é medido; nenhum caractere é gravado):
//! `1` pulso térmico · `2` rajada de ruído · `3` gravar assinatura · `q` sair.
//!
//! O frame de 32 bytes vai para `%TEMP%\aether_state.bin` a cada 250 ms.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aether_engine::core::active_inference::{ActiveInferenceEngine, Zone};
use aether_engine::core::aether_governor::{
    EventDrivenCore, ReflexConfig, ReflexEvent, LATENT_DIM,
};
use aether_engine::core::koopman_sindy::{OnlineKoopmanOperator, KOOPMAN_D};
use aether_engine::core::kuramoto_field::KuramotoPhaseNode;
use aether_engine::core::renormalization::RenormalizationHierarchy;
use aether_engine::core::s0_snapshot::S0Snapshot;
use aether_engine::core::self_field::SelfField;
use aether_engine::core::sha256::sha256;
use aether_engine::core::silicon_entropy::SiliconEntropy;
use aether_engine::core::sindy_jit::SindyJit;
use aether_engine::platform::cadence::{CadenceStats, HybridCadence};
use aether_engine::platform::host_transducer::{HostTransducer, WAVE_CHANNELS};
use aether_engine::platform::lan;
use aether_engine::platform::s0_mmap::{SharedFrameWriter, SHARED_FRAME_NAME};
use aether_engine::platform::stage_profile::{
    StageProfiler, STAGE_INFERENCE, STAGE_KOOPMAN, STAGE_PUBLISH, STAGE_RG, STAGE_SPSC,
};
use aether_engine::platform::state_bridge::{FrameV2Bridge, GovernorState, S0Bridge, StateBridge};
/// Período nominal do ciclo (s).
const PERIOD: Duration = Duration::from_millis(10);
/// Ciclos descartados da estatística (JIT, cache frio, alocação do processo).
const WARMUP_CYCLES: u64 = 1_000;
/// Teto de amostras guardadas (60 000 × 2 × 4 B ≈ 480 KB, pré-alocado).
const MAX_SAMPLES: usize = 60_000;

/// `fsync` da publicação a cada K quadros (250 ms a 100 Hz). O `rename`
/// atômico continua por quadro; só a durabilidade é amortizada.
const PUBLISH_SYNC_EVERY: u64 = 25;
/// Alvo de `p99.9` do período ponta a ponta (um quadro de 60 Hz).
const TARGET_PERIOD_US: u32 = 16_667;
/// Canais micro da hierarquia de renormalização.
const RG_MICRO: usize = 64;

#[derive(Debug)]
struct Cli {
    headless: bool,
    duration: Option<Duration>,
    pin_core: bool,
    node_id: u32,
    state_path: Option<PathBuf>,
    metrology: Option<PathBuf>,
    no_lan: bool,
    quiet: bool,
}

fn usage() -> &'static str {
    "aether-governor [--headless] [--duration-secs N] [--pin-core] [--node-id N]\n\
     \x20               [--state-path PATH] [--metrology PATH] [--no-lan] [--quiet]"
}

fn parse_args() -> Result<Cli, String> {
    let mut cli = Cli {
        headless: false,
        duration: None,
        pin_core: false,
        node_id: std::process::id().wrapping_mul(2_654_435_761) | 1,
        state_path: None,
        metrology: None,
        no_lan: false,
        quiet: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--headless" => cli.headless = true,
            "--pin-core" => cli.pin_core = true,
            "--no-lan" => cli.no_lan = true,
            "--quiet" => cli.quiet = true,
            "--duration-secs" => {
                let raw = args.next().ok_or("--duration-secs exige um valor")?;
                let secs: f64 = raw
                    .parse()
                    .map_err(|_| format!("duracao invalida: {raw}"))?;
                if !(secs.is_finite() && secs > 0.0) {
                    return Err(format!("duracao deve ser > 0: {secs}"));
                }
                cli.duration = Some(Duration::from_secs_f64(secs));
            }
            "--node-id" => {
                let raw = args.next().ok_or("--node-id exige um valor")?;
                cli.node_id = raw
                    .parse()
                    .map_err(|_| format!("node-id invalido: {raw}"))?;
            }
            "--state-path" => {
                let raw = args.next().ok_or("--state-path exige um caminho")?;
                cli.state_path = Some(PathBuf::from(raw));
            }
            "--metrology" => {
                let raw = args.next().ok_or("--metrology exige um caminho")?;
                cli.metrology = Some(PathBuf::from(raw));
            }
            "--help" | "-h" => {
                println!("{}", usage());
                std::process::exit(0);
            }
            other => return Err(format!("argumento desconhecido: {other}\n{}", usage())),
        }
    }
    Ok(cli)
}

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e}")
}

/// Regime de fluxo derivado da camada macro (L2) da renormalização.
fn flow_regime(macro_order: f32) -> u8 {
    if macro_order >= 0.90 {
        0 // Basal: coerente e calmo
    } else if macro_order >= 0.60 {
        1 // DeepFocus
    } else if macro_order >= 0.30 {
        2 // Vigilante
    } else {
        3 // Critico
    }
}

/// Papel ecológico a partir da política dominante do reflexo.
fn niche_role(counts: [u64; 3]) -> u8 {
    let mut best = 0usize;
    for (i, v) in counts.iter().enumerate() {
        if *v > counts[best] {
            best = i;
        }
    }
    best as u8
}

fn run() -> Result<(), String> {
    // B8: prioridade de tempo real é best-effort; sem privilégio a chamada
    // falha e o laço segue normalmente. `AETHER_NO_PRIORITY=1` desliga para o
    // experimento A/B.
    if std::env::var("AETHER_NO_PRIORITY").is_err() {
        let _ = aether_engine::platform::priority::raise_current_thread_priority();
    }
    let cli = parse_args()?;

    // ---------------------------------------------------------------- sensores
    let mut transducer = HostTransducer::new(0xA37E_6006).map_err(err)?;
    transducer.calibrate();

    #[cfg(feature = "m4")]
    if !cli.headless {
        let shared = aether_engine::platform::host_transducer::spawn_cadence_tap().map_err(err)?;
        transducer.attach_cadence(shared);
        println!(
            "[governor] interativo: 1=pulso 2=ruido 3=gravar q=sair (apenas Δt; nenhum caractere e gravado)"
        );
    }
    #[cfg(not(feature = "m4"))]
    if !cli.headless {
        eprintln!("[governor] feature `m4` desligada: seguindo sem teclado (use --headless)");
    }

    // ---------------------------------------------------------------- pinning
    if cli.pin_core {
        #[cfg(feature = "affinity")]
        {
            let rep = aether_engine::core::affinity::pin_reflex_core(0);
            println!(
                "[governor] pinning: core={:?} pinned={} logical={} physical={}",
                rep.core, rep.pinned, rep.logical, rep.physical
            );
        }
        #[cfg(not(feature = "affinity"))]
        eprintln!("[governor] --pin-core exige --features affinity; seguindo sem pinning");
    }

    // ---------------------------------------------------------------- núcleo
    let (_jit, integrator) = SindyJit::new();
    let reflex_cfg = ReflexConfig {
        z_star: [0.0; LATENT_DIM],
        ..ReflexConfig::default()
    };
    let mut core = EventDrivenCore::new(
        reflex_cfg,
        integrator,
        SiliconEntropy::from_seed(u64::from(cli.node_id)),
    )
    .map_err(err)?;
    let mut koopman = OnlineKoopmanOperator::lifted().map_err(err)?;
    let zones = vec![
        Zone {
            mean: 0.0,
            var: 1.0,
            cost: 0.0
        };
        3
    ];
    let mut inference = ActiveInferenceEngine::new(zones, 1.0, 0.05)
        .map_err(err)?
        .with_policy_dim(LATENT_DIM);
    let mut hierarchy = RenormalizationHierarchy::new(RG_MICRO).map_err(err)?;
    // W6.10: SelfField observa a hierarquia após o RG. Pré-registro: resultado
    // negativo 2604.11011 permanece em quarentena; isto só liga o chamador.
    let mut self_field = SelfField::new();

    // ---------------------------------------------------------------- LAN
    let mut node = if cli.no_lan {
        None
    } else {
        match KuramotoPhaseNode::new(lan::node_config(cli.node_id, lan::LAN_HZ)) {
            Ok(n) => Some(n),
            Err(e) => {
                eprintln!("[governor] LAN indisponivel ({e}); seguindo local");
                None
            }
        }
    };

    // ---------------------------------------------------------------- estado
    let mut bridge = StateBridge::new(cli.state_path.clone()).map_err(err)?;
    bridge.clean_stale_tmp();
    // Onda 3A: o contrato `S0Snapshot v1` (80 B) é publicado junto ao frame
    // operacional de 32 B — o `cert_digest` do snapshot é o digest do frame
    // do mesmo tick, quem consule os dois confere que falam do mesmo quadro.
    let mut s0_bridge = S0Bridge::new(None).map_err(err)?;
    s0_bridge.clean_stale_tmp();
    // Auditoria 2026-11-30: frame v2 `AEAF` (112 B) com os dois contratos
    // num único rename. v1 continua publicado para consumidores antigos.
    let mut frame_v2 = FrameV2Bridge::new().map_err(err)?;
    frame_v2.clean_stale_tmp();
    // Publicação adaptativa: por quadro em tmpfs, a cada 50 ms (ou transição)
    // em disco persistente. O contrato de leitura atômica não muda.
    frame_v2.set_interval(aether_engine::platform::state_bridge::publish_interval());
    // Buffer compartilhado (B7): publicação por quadro sem syscall; o arquivo
    // continua no intervalo adaptativo para consumidores externos.
    let mut shared_frame = SharedFrameWriter::create(SHARED_FRAME_NAME).ok();

    let mut wave = [0.0f32; WAVE_CHANNELS];
    let mut z = [0.0f32; LATENT_DIM];
    let mut pred = [0.0f32; KOOPMAN_D];
    let mut phases = [0.0f32; RG_MICRO];
    let mut violations = 0u64;
    let mut cycles = 0u64;
    let start = Instant::now();
    let mut last_report = Instant::now();
    // `period_us` do quadro anterior (o período do quadro atual só existe depois
    // do sleep de cadência). Os buffers são pré-alocados: nenhuma alocação por
    // quadro. `work_us` = trabalho (sem cadência); `period_us` = ponta a ponta.
    let mut period_us = 0u32;
    // G-PERIOD: `thread::sleep` puro acorda tarde no Windows. A espera híbrida
    // dorme o grosso e gira os últimos `DEFAULT_SPIN_WINDOW` (2 ms) até o
    // deadline, sem `unsafe`.
    let mut cadence = HybridCadence::new();
    let mut work_samples: Vec<u32> = Vec::with_capacity(MAX_SAMPLES);
    let mut period_samples: Vec<u32> = Vec::with_capacity(MAX_SAMPLES);
    let mut profiler = StageProfiler::new(MAX_SAMPLES);

    loop {
        let cycle_start = Instant::now();
        let next_tick = cycle_start + PERIOD;
        profiler.restart();

        // 1. Sensores reais (zero alocação).
        transducer.sample_wave_into(&mut wave).map_err(err)?;
        let sample = transducer.sample();
        profiler.mark(STAGE_SPSC);

        // 2. Estado latente: onda + jitter + carga + cadência + identidade.
        z[0] = sample.wave[0].tanh();
        z[1] = sample.wave[1].tanh();
        z[2] = (sample.jitter_ns / 100_000.0).tanh();
        z[3] = sample.load;
        z[4] = (sample.dt_us / 100_000.0).tanh();
        z[5] = sample.identity;

        // 3. Reflexo com barreira de Lyapunov.
        let out = core
            .process(&ReflexEvent {
                t_ns: cycle_start.elapsed().as_nanos().min(u64::MAX as u128) as u64,
                z,
            })
            .map_err(err)?;
        if out.violated {
            violations += 1;
        }
        profiler.mark(STAGE_INFERENCE);

        // 4. Koopman on-line (aprende o par z_t → z_{t+1}).
        koopman.observe_state(&z, &out.z_next).map_err(err)?;
        let koopman_ok = koopman.predict_steps(&out.z_next, 1, &mut pred).is_ok();
        let _ = koopman_ok;
        profiler.mark(STAGE_KOOPMAN);

        // 5. Inferência ativa: energia livre esperada da política escolhida.
        inference.observe(out.policy.min(2), out.v);
        let free_energy = inference.expected_free_energy(out.policy.min(2));
        profiler.mark(STAGE_INFERENCE);

        // 6. Kuramoto LAN (multicast 239.255.42.99:7777).
        let (lan_order, peers, lan_phase) = match node.as_mut() {
            Some(n) => match n.step(PERIOD.as_secs_f64()) {
                Ok(frame) => (
                    frame.order_parameter as f32,
                    frame.peers_heard.min(u16::MAX as u32) as u16,
                    frame.phase,
                ),
                Err(_) => (0.0, 0, [0.0; 4]),
            },
            None => (0.0, 0, [0.0; 4]),
        };

        // 7. Renormalização 64 → 16 → 4 (camada macro = L2).
        for (i, phase) in phases.iter_mut().enumerate() {
            let base = lan_phase[i % 4] as f32;
            *phase = base + 0.05 * (i as f32);
        }
        if let Err(e) = hierarchy.forward(&phases) {
            eprintln!("[governor] RG indisponivel: {e}");
        }
        let rg_order = hierarchy.macro_order().clamp(0.0, 1.0);
        let _ = self_field.observe_hierarchy(&hierarchy, 0.0, 1.0 - rg_order, 0.0, 16.7);
        profiler.mark(STAGE_RG);

        // 8. Coerência: local (RG) + LAN quando há peers.
        let coherence = if peers > 0 {
            0.5 * (rg_order + lan_order.clamp(0.0, 1.0))
        } else {
            rg_order
        };

        let cycle_us = cycle_start.elapsed().as_micros().min(u64::MAX as u128) as u32;
        let state = GovernorState {
            coherence_r: coherence,
            identity_confidence: sample.identity,
            free_energy,
            flow_regime: flow_regime(rg_order),
            niche_role: niche_role(core.policy_counts()),
            lan_peers: peers,
            cycle_us,
            period_us,
        };
        if let Err(e) = bridge.maybe_write(&state) {
            if !matches!(&e, aether_engine::error::AetherError::Io(io) if aether_engine::platform::state_bridge::is_transient_sharing_error(io))
            {
                return Err(err(e));
            }
        }
        // Onda 3A: contrato `S0Snapshot v1` (80 B) do mesmo tick. Honestidade
        // dos campos: o governador não roda o `SelfField` de 16 canais, então
        // `self_field_err` é a taxa de violação do CBF (auto-predição errada
        // real do reflexo) e `contradictions` é a contagem de violações —
        // proxies medidos, não zeros que pareceriam bons.
        let frame32 = state.encode();
        let s0 = S0Snapshot {
            tick: cycles,
            r_order: state.coherence_r,
            free_energy: state.free_energy,
            self_field_err: if cycles > 0 {
                violations as f32 / cycles as f32
            } else {
                0.0
            },
            contradictions: violations.min(u32::MAX as u64) as u32,
            flow_regime: state.flow_regime,
            // Papel ecológico real do quadro (mesma fonte do frame de 32 B).
            niche_role: state.niche_role,
            flags: if std::path::Path::new("target/aether_degraded.lock").exists() {
                aether_engine::core::s0_snapshot::FLAG_DEGRADED_LOCKED
            } else {
                0
            },
            cert_digest: sha256(&frame32),
        };
        if let Err(e) = s0_bridge.maybe_write(&s0) {
            if !matches!(&e, aether_engine::error::AetherError::Io(io) if aether_engine::platform::state_bridge::is_transient_sharing_error(io))
            {
                return Err(err(e));
            }
        }
        // Buffer compartilhado: todo quadro, sem I/O (seqlock).
        if let Some(shared) = shared_frame.as_mut() {
            shared.write(&FrameV2Bridge::encode(&s0, &state));
        }
        // Um único rename publica S0 e estado da MESMA iteração (B-07).
        // UG-01: fsync amortizado (a cada 250 ms) e publicação adaptativa:
        // por quadro em tmpfs, a cada 50 ms (ou transição de regime/papel/
        // contradição/violação) em disco persistente. O S0/estado de 80/32 B
        // seguem duráveis pelos próprios bridges.
        if let Err(e) = frame_v2.write_adaptive(
            &s0,
            &state,
            violations,
            aether_engine::platform::state_bridge::sync_due(cycles, PUBLISH_SYNC_EVERY),
        ) {
            if !matches!(&e, aether_engine::error::AetherError::Io(io) if aether_engine::platform::state_bridge::is_transient_sharing_error(io))
            {
                return Err(err(e));
            }
        }
        profiler.mark(STAGE_PUBLISH);
        profiler.frame_done();
        cycles += 1;

        // 9. Telemetria viva (a cada 500 ms).
        if !cli.quiet && last_report.elapsed() >= Duration::from_millis(500) {
            last_report = Instant::now();
            println!(
                "[{:>6.2}s] r={:.3} id={:.3} F={:+.4} {} role={} peers={} work={}us period={}us koopman={:.4} jitter={:.0}ns load={:.2} sig={}",
                start.elapsed().as_secs_f64(),
                state.coherence_r,
                state.identity_confidence,
                state.free_energy,
                state.flow_label(),
                state.role_label(),
                state.lan_peers,
                state.cycle_us,
                state.period_us,
                pred[0],
                sample.jitter_ns,
                sample.load,
                sample.signatures,
            );
        }

        // 10. Encerramento gracioso (publica o último estado, mesmo em corridas curtas).
        let timed_out = cli.duration.is_some_and(|d| start.elapsed() >= d);
        if timed_out || transducer.quit_requested() {
            bridge.write_now(&state).map_err(err)?;
            break;
        }

        // 11. Cadência do ciclo (a espera não entra em `cycle_us`).
        cadence.wait_until(next_tick);
        // 12. Metrologia do período ponta a ponta (inclui a espera acima).
        //     O warm-up (JIT, cache frio, primeiro `sample_wave`) fica **fora**
        //     das estatísticas: o spike de startup não é regime estacionário.
        period_us = cycle_start.elapsed().as_micros().min(u64::MAX as u128) as u32;
        if cycles > WARMUP_CYCLES
            && period_samples.len() < MAX_SAMPLES
            && work_samples.len() < MAX_SAMPLES
        {
            period_samples.push(period_us);
            work_samples.push(cycle_us);
        }
    }

    #[cfg(feature = "m4")]
    aether_engine::platform::host_transducer::disable_raw_mode();

    if !cli.quiet {
        println!(
            "[governor] fim: {} ciclos, {} escritas, {} violacoes CBF, frame={} ({} B, crc32 ok), s0={} ({} B, {} escritas)",
            cycles,
            bridge.writes(),
            violations,
            bridge.path().display(),
            aether_engine::platform::state_bridge::STATE_BYTES,
            s0_bridge.path().display(),
            aether_engine::core::s0_snapshot::SNAPSHOT_BYTES,
            s0_bridge.writes(),
        );
    }
    // O artefato de metrologia não depende de verbosidade.
    report_metrology(
        &work_samples,
        &period_samples,
        cycles,
        cadence.stats(),
        cli.metrology.as_deref(),
    )?;
    // UG-01: breakdown por estágio (independe de --quiet).
    let profile_path = std::env::var("AETHER_GOVERNOR_PROFILE")
        .unwrap_or_else(|_| "target/governor_stage_profile.json".into());
    if let Some(parent) = std::path::Path::new(&profile_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&profile_path, profiler.json(&period_samples, violations)).map_err(err)?;
    Ok(())
}

/// `q`-ésimo percentil de uma série já não ordenada (cópia local ordenada).
fn percentile(values: &[u32], q: f64) -> u32 {
    if values.is_empty() {
        return 0;
    }
    let mut v = values.to_vec();
    v.sort_unstable();
    let idx = ((v.len() as f64 * q) as usize).min(v.len() - 1);
    v[idx]
}

/// Publica `work_us`/`period_us` do **regime estacionário** e, se pedido, o JSON.
fn report_metrology(
    work: &[u32],
    period: &[u32],
    cycles: u64,
    cadence: CadenceStats,
    path: Option<&std::path::Path>,
) -> Result<(), String> {
    if period.len() < 100 {
        println!(
            "[governor] metrologia: amostras insuficientes (n={}, warm-up={WARMUP_CYCLES})",
            period.len()
        );
        return Ok(());
    }
    let (w50, w99, w999) = (
        percentile(work, 0.50),
        percentile(work, 0.99),
        percentile(work, 0.999),
    );
    let (p50, p99, p999) = (
        percentile(period, 0.50),
        percentile(period, 0.99),
        percentile(period, 0.999),
    );
    let wmax = *work.iter().max().unwrap_or(&0);
    let pmax = *period.iter().max().unwrap_or(&0);
    // Atribuição do tail: `period − work` é a espera real da cadência. Se o
    // tail mora aqui, o gargalo é o timer do SO, não o motor.
    let sleep: Vec<u32> = period
        .iter()
        .zip(work.iter())
        .map(|(p, w)| p.saturating_sub(*w))
        .collect();
    let (s50, s99, s999) = (
        percentile(&sleep, 0.50),
        percentile(&sleep, 0.99),
        percentile(&sleep, 0.999),
    );
    let smax = *sleep.iter().max().unwrap_or(&0);
    let over_target = period.iter().filter(|p| **p >= TARGET_PERIOD_US).count();
    let ok = p999 < TARGET_PERIOD_US;
    println!(
        "[governor] steady-state n={} work_us p50={w50} p99={w99} p99.9={w999} max={wmax}",
        period.len()
    );
    println!(
        "[governor] steady-state n={} period_us p50={p50} p99={p99} p99.9={p999} max={pmax} (alvo p99.9 < {TARGET_PERIOD_US} us)",
        period.len()
    );
    println!(
        "[governor] steady-state n={} sleep_us p50={s50} p99={s99} p99.9={s999} max={smax}; {} quadros acima do alvo",
        sleep.len(),
        over_target
    );
    if let Some(path) = path {
        let json = format!(
            "{{\"gate\":\"G-PERIOD\",\"version\":{:?},\"cycles\":{cycles},\"warmup\":{WARMUP_CYCLES},\"n\":{},\"work_us\":{{\"p50\":{w50},\"p99\":{w99},\"p99.9\":{w999},\"max\":{wmax}}},\"period_us\":{{\"p50\":{p50},\"p99\":{p99},\"p99.9\":{p999},\"max\":{pmax}}},\"sleep_us\":{{\"p50\":{s50},\"p99\":{s99},\"p99.9\":{s999},\"max\":{smax}}},\"frames_over_target\":{over_target},\"period_nominal_us\":{},\"target_period_us\":{TARGET_PERIOD_US},\"cadence\":{{\"sleeps\":{cs},\"spins\":{cn},\"late\":{cl}}},\"steady_state\":true,\"ok\":{ok}}}\n",
            env!("CARGO_PKG_VERSION"),
            period.len(),
            PERIOD.as_micros(),
            cs = cadence.sleeps,
            cn = cadence.spins,
            cl = cadence.late,
        );
        std::fs::write(path, json).map_err(|e| format!("metrologia {}: {e}", path.display()))?;
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("aether-governor: {e}");
        std::process::exit(1);
    }
}
