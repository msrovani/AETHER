//! Entry point do organismo AETHER.
//!
//! ```text
//! cargo run --release --bin aether-organism -- --duration 15s --plain
//! ```
//!
//! Flags:
//! * `--duration <s>`   duração da simulação (padrão: 15s)
//! * `--plain`         painel ANSI sem dependências (padrão)
//! * `--tui`           painel ratatui (feature `tui`)
//! * `--seed <u64>`    semente do RNG
//! * `--steps <n>`     passos de relaxamento por quadro (padrão: 200)
//! * `--window <n>`    amostras do buffer circular (padrão: 128)
//! * `--perturb-at <s>` momento da perturbação física (padrão: 3s)
//! * `--hz <f>`        taxa do loop (padrão: 60)
//! * `--sensor-noise <f>` ruído do sensor em rad (padrão: 0.35)
//! * `--no-perturb`    desliga a perturbação (controle)
//! * `--rg-shadow`     liga o laço-sombra T2 do RG (requer feature `agent`)
//! * `--rg-every <n>`  cadência do RG em quadros (padrão: 6)
//! * `--giso-sat <cnf>` tarefa simbólica DIMACS para o G-ISO (requer `--rg-shadow`)

use std::time::Duration;

#[cfg(feature = "agent")]
use std::path::Path;

#[cfg(feature = "agent")]
use aether_engine::agent::abstract_backtrack::LinearInvariant;
#[cfg(feature = "agent")]
use aether_engine::agent::law_pruning::invariant_verified_on;
#[cfg(feature = "agent")]
use aether_engine::core::iso_transfer::MacroSignature;
#[cfg(feature = "agent")]
use aether_engine::core::law_acceptance::LawCandidate;
#[cfg(feature = "agent")]
use aether_engine::quasi_qi::dimacs::{self, Dimacs};
#[cfg(feature = "agent")]
use aether_engine::quasi_qi::giso::TransferEpisode;
#[cfg(feature = "agent")]
use aether_engine::quasi_qi::rg_shadow::{RgGisoMonitor, RgShadow};
use aether_engine::simulation::closed_loop_organism::{ClosedLoopOrganism, OrganismConfig};
use aether_engine::simulation::panel::PanelSink;

fn print_help() {
    println!(
        "aether-organism — organismo pós-token AETHER v{}\n\
         \n\
         Uso:\n\
           aether-organism [flags]\n\
         \n\
         Flags:\n\
           --help | -h          esta mensagem (exit 0)\n\
           --duration <s>       duração (padrão: 15s); aceita sufixo s\n\
           --plain              painel ANSI (padrão)\n\
           --tui                pede Ratatui (requer --features tui; senão cai em --plain)\n\
           --seed <u64>         RNG\n\
           --steps <n>          relaxamento/quadro (padrão: 200)\n\
           --window <n>         buffer circular (padrão: 128)\n\
           --perturb-at <s>     instante da perturbação (padrão: 3s)\n\
           --hz <f>             taxa do loop (padrão: 60)\n\
           --sensor-noise <f>   ruído sensor rad (padrão: 0.35)\n\
           --no-perturb         desliga perturbação\n\
           --rg-shadow          laço-sombra T2 do RG (requer feature agent)\n\
           --rg-every <n>       cadência do RG em quadros (padrão: 6)\n\
           --giso-sat <cnf>     tarefa simbólica DIMACS p/ o G-ISO (requer --rg-shadow)\n\
         \n\
         Demo rápida: .\\scripts\\run-demo.ps1\n\
         Hub Windows: aether-dashboard --features dashboard\n\
         Non-goal: não expõe BAM/JIT/governor neste CLI.",
        env!("CARGO_PKG_VERSION")
    );
}

fn parse_args() -> Result<(OrganismConfig, Duration, bool, bool, u32, Option<String>), String> {
    let mut cfg = OrganismConfig::default();
    let mut duration = Duration::from_secs(15);
    let mut want_tui = false;
    let mut rg_shadow = false;
    let mut rg_every = 6u32;
    let mut giso_sat: Option<String> = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].clone();
        let flag = a.clone();
        let value = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| format!("faltou valor para {flag}"))
        };
        match a.as_str() {
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            "--duration" => {
                let raw = value(&mut i)?;
                let v = raw
                    .strip_suffix('s')
                    .or_else(|| raw.strip_suffix('S'))
                    .unwrap_or(&raw);
                let secs: f64 = v.parse().map_err(|e| format!("--duration inválido: {e}"))?;
                if !secs.is_finite() || secs <= 0.0 {
                    return Err("--duration deve ser > 0 e finito".into());
                }
                duration = Duration::from_secs_f64(secs);
            }
            "--seed" => {
                let v = value(&mut i)?;
                cfg.seed = v.parse().map_err(|e| format!("--seed inválido: {e}"))?;
            }
            "--steps" => {
                let v = value(&mut i)?;
                cfg.steps = v.parse().map_err(|e| format!("--steps inválido: {e}"))?;
            }
            "--window" => {
                let v = value(&mut i)?;
                cfg.window = v.parse().map_err(|e| format!("--window inválido: {e}"))?;
            }
            "--perturb-at" => {
                let raw = value(&mut i)?;
                let v = raw
                    .strip_suffix('s')
                    .or_else(|| raw.strip_suffix('S'))
                    .unwrap_or(&raw);
                let secs: f64 = v
                    .parse()
                    .map_err(|e| format!("--perturb-at inválido: {e}"))?;
                if !secs.is_finite() || secs < 0.0 {
                    return Err("--perturb-at deve ser >= 0 e finito".into());
                }
                cfg.perturb_after = Duration::from_secs_f64(secs);
            }
            "--hz" => {
                let v = value(&mut i)?;
                cfg.hz = v.parse().map_err(|e| format!("--hz inválido: {e}"))?;
            }
            "--sensor-noise" => {
                let v = value(&mut i)?;
                let noise: f64 = v
                    .parse()
                    .map_err(|e| format!("--sensor-noise inválido: {e}"))?;
                if !noise.is_finite() || noise < 0.0 {
                    return Err(format!(
                        "--sensor-noise deve ser finito e >= 0, veio {noise}"
                    ));
                }
                cfg.sensor_noise = noise;
            }
            "--no-perturb" => {
                cfg.perturb_after = Duration::from_secs(3600);
            }
            "--rg-shadow" => {
                rg_shadow = true;
            }
            "--rg-every" => {
                let v = value(&mut i)?;
                let n: u32 = v.parse().map_err(|e| format!("--rg-every inválido: {e}"))?;
                if n == 0 {
                    return Err("--rg-every deve ser >= 1".into());
                }
                rg_every = n;
            }
            "--giso-sat" => {
                giso_sat = Some(value(&mut i)?);
            }
            "--plain" => {}
            "--tui" => {
                want_tui = true;
            }
            other => return Err(format!("flag desconhecida: {other}")),
        }
        i += 1;
    }
    cfg.perturb_after = cfg
        .perturb_after
        .max(Duration::from_secs_f64(cfg.window as f64 / cfg.hz + 0.5));
    if giso_sat.is_some() && !rg_shadow {
        return Err("--giso-sat exige --rg-shadow".into());
    }
    Ok((
        cfg,
        duration,
        want_tui,
        rg_shadow,
        rg_every,
        giso_sat,
    ))
}

/// Primeira invariante `x_v = valor` certificada na CNF (`F ∧ ¬inv` UNSAT).
///
/// O limite de 256 variáveis vem do contrato do episódio (`terms` usam `u8`).
#[cfg(feature = "agent")]
fn backbone(inst: &Dimacs, node_cap: usize) -> Option<(usize, i64)> {
    for v in 0..inst.n.min(256) {
        for value in [1i64, 0] {
            let inv = LinearInvariant {
                terms: vec![(v, 1)],
                rhs: value,
            };
            if invariant_verified_on(&inv, &inst.clauses, inst.n, node_cap) {
                return Some((v, value));
            }
        }
    }
    None
}

/// Episódio de transferência com a CNF de destino e a assinatura do RG.
#[cfg(feature = "agent")]
fn giso_episode(inst: &Dimacs, var: usize, value: i64, sig: [u16; 4]) -> TransferEpisode {
    TransferEpisode {
        source: MacroSignature::from_parts(sig, 0.90, 0.50),
        target: MacroSignature::from_parts(sig, 0.88, 0.52),
        law: LawCandidate {
            held_out_err: 0.0,
            active_terms: 1,
            samples: 128,
            residual: 0.0,
        },
        terms: vec![(var as u8, 1.0)],
        rhs: value,
        target_clauses: inst.clauses.clone(),
        n: inst.n,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut cfg, duration, want_tui, rg_shadow, rg_every, giso_sat) = match parse_args() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("erro de uso: {e}");
            eprintln!("dica: aether-organism --help");
            std::process::exit(2);
        }
    };
    cfg.decision_dim = 64;

    println!(
        "AETHER — organismo pós-token v{}",
        env!("CARGO_PKG_VERSION")
    );
    println!(
        "nós=3 canais={} janela={} passos={} hz={} ruído_sensor={} perturb_em={:?}",
        cfg.sensor_channels, cfg.window, cfg.steps, cfg.hz, cfg.sensor_noise, cfg.perturb_after
    );

    let mut organism = ClosedLoopOrganism::new(cfg)?;

    #[cfg(feature = "tui")]
    if want_tui {
        if rg_shadow {
            eprintln!("aviso: --rg-shadow só no painel --plain; seguindo sem sombra.");
        }
        let mut tui = aether_engine::simulation::panel::RatatuiPanel::new()?;
        let run = organism.run(Some(duration), &mut tui);
        let _ = tui.teardown();
        run?;
        println!("\nsimulação encerrada.");
        return Ok(());
    }

    if want_tui {
        eprintln!(
            "aviso: --tui pediu Ratatui, mas o binário foi compilado sem --features tui; usando --plain.\n\
             rebuild: cargo build --release --bin aether-organism --features tui"
        );
    }
    let mut plain = aether_engine::simulation::panel::PlainPanel::new();
    #[cfg(feature = "agent")]
    if rg_shadow {
        const GISO_NODE_CAP: usize = 200_000;
        let mut shadow = RgShadow::new(rg_every)?;
        let mut giso = RgGisoMonitor::new();
        // Tarefa simbólica opcional: CNF real + invariante certificada.
        let mut symbolic: Option<(Dimacs, usize, i64)> = None;
        if let Some(path) = giso_sat.as_deref() {
            match dimacs::parse_file(Path::new(path)) {
                Ok(inst) => match backbone(&inst, GISO_NODE_CAP) {
                    Some((var, value)) => {
                        println!("giso-sat: {path} backbone certificado {var} = {value}");
                        symbolic = Some((inst, var, value));
                    }
                    None => {
                        println!("giso-sat: {path} sem backbone certificado; G-ISO abstem");
                    }
                },
                Err(e) => {
                    eprintln!("giso-sat: erro ao ler {path}: {e:?}");
                    std::process::exit(2);
                }
            }
        }
        let mut frame_no = 0u64;
        organism.run_with(Some(duration), &mut plain, |frame| {
            frame_no += 1;
            if let Some(obs) = shadow.observe(frame_no, &frame.states) {
                let episode = symbolic
                    .as_ref()
                    .map(|(inst, var, value)| giso_episode(inst, *var, *value, obs.signature));
                let _ = giso.observe_episode(&obs, episode.as_ref(), GISO_NODE_CAP);
            }
        })?;
        let _ = plain.teardown();
        println!("\n{}", shadow.summary());
        println!("{}", giso.summary());
        println!("simulação encerrada.");
        return Ok(());
    }
    #[cfg(not(feature = "agent"))]
    if rg_shadow {
        let _ = rg_every;
        let _ = &giso_sat;
        eprintln!("aviso: --rg-shadow exige a feature agent; seguindo sem sombra.");
    }
    organism.run(Some(duration), &mut plain)?;
    let _ = plain.teardown();
    println!("\nsimulação encerrada.");
    Ok(())
}
