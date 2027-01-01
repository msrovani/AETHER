//! Fase 5+ — nó edge AETHER: sensores reais + malha Kuramoto P2P + telemetria.
//!
//! ```text
//! cargo run --release --bin aether-edge --features "m1,m2,m3,m5,multi_agent" -- \
//!     --node-id 1 --port 7781 --peer 7782:2 --duration 10
//! ```
//!
//! Publica `target/aether_edge.bin` (48 B, CRC-32 IEEE) e
//! `target/aether_edge.json` (consumido pela aba «Edge 5+» do dashboard).
//! Zero `unsafe`, zero async, zero tokenização, zero alocação no passo de
//! amostragem/integração.

use std::env;
use std::io::stderr;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use aether_engine::agent::{AetherAgent, AgentConfig};
use aether_engine::platform::cadence::HybridCadence;
use aether_engine::platform::edge_bridge::{EdgeBridge, EdgeConfig};

struct Cli {
    node_id: u32,
    host: Ipv4Addr,
    port: u16,
    peers: Vec<(u16, u32)>,
    remote_peers: Vec<(SocketAddr, u32)>,
    hz: f64,
    duration_s: Option<f64>,
    quiet: bool,
    binary_path: Option<PathBuf>,
    json_path: Option<PathBuf>,
    gate: bool,
}

fn usage() -> &'static str {
    "aether-edge — nó edge Fase 5+ (sensores reais → Kuramoto P2P)\n\
     Uso: aether-edge [opções]\n\
       --node-id <u32>       ID do nó na malha (default 1)\n\
       --bind <ipv4>         endereço de bind (default 127.0.0.1)\n\
       --port <u16>          porta UDP local (default 0 = efêmera)\n\
       --peer <porta:id>     peer no mesmo host (repetível)\n\
       --peer <ip:porta:id>  peer remoto (repetível)\n\
       --hz <f64>            frequência de integração (default 60)\n\
       --duration         encerra após N segundos\n\
       --bin <path>          frame binário (default target/aether_edge.bin)\n\
       --json <path>         snapshot JSON (default target/aether_edge.json)\n\
       --gate                executar protocolo de expiração de fronteira LanguagePort (E1∧E2∧E3)\n\
       --quiet               sem telemetria em stdout\n\
       --help                esta ajuda"
}

fn parse_cli() -> Result<Cli, String> {
    let mut cli = Cli {
        node_id: 1,
        host: Ipv4Addr::LOCALHOST,
        port: 0,
        peers: Vec::new(),
        remote_peers: Vec::new(),
        hz: 60.0,
        duration_s: None,
        quiet: false,
        binary_path: None,
        json_path: None,
        gate: false,
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Err(usage().into()),
            "--quiet" => cli.quiet = true,
            "--gate" => cli.gate = true,
            "--node-id" | "--bind" | "--port" | "--peer" | "--hz" | "--duration" | "--bin"
            | "--json" => {
                let val = args.next().ok_or_else(|| format!("{arg} exige valor"))?;
                match arg.as_str() {
                    "--node-id" => {
                        cli.node_id = val.parse().map_err(|e| format!("node-id: {e}"))?
                    }
                    "--bind" => cli.host = val.parse().map_err(|e| format!("bind: {e}"))?,
                    "--port" => cli.port = val.parse().map_err(|e| format!("port: {e}"))?,
                    "--hz" => {
                        cli.hz = val.parse::<f64>().map_err(|e| format!("hz: {e}"))?;
                        if !cli.hz.is_finite() || cli.hz <= 0.0 {
                            return Err("hz deve ser finito e > 0".into());
                        }
                    }
                    "--duration" => {
                        let d = val.parse::<f64>().map_err(|e| format!("duration: {e}"))?;
                        if !d.is_finite() || d <= 0.0 {
                            return Err("duration deve ser finito e > 0".into());
                        }
                        cli.duration_s = Some(d);
                    }
                    "--bin" => cli.binary_path = Some(PathBuf::from(val)),
                    "--json" => cli.json_path = Some(PathBuf::from(val)),
                    "--peer" => {
                        let parts: Vec<&str> = val.split(':').collect();
                        match parts.as_slice() {
                            [port, id] => cli.peers.push((
                                port.parse().map_err(|e| format!("peer porta: {e}"))?,
                                id.parse().map_err(|e| format!("peer id: {e}"))?,
                            )),
                            [ip, port, id] => {
                                let addr: Ipv4Addr =
                                    ip.parse().map_err(|e| format!("peer ip: {e}"))?;
                                let port: u16 =
                                    port.parse().map_err(|e| format!("peer porta: {e}"))?;
                                let id: u32 = id.parse().map_err(|e| format!("peer id: {e}"))?;
                                cli.remote_peers
                                    .push((SocketAddrV4::new(addr, port).into(), id));
                            }
                            _ => {
                                return Err(format!(
                                    "peer inválido: {val} (use porta:id ou ip:porta:id)"
                                ))
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            }
            other => return Err(format!("opção desconhecida: {other}\n{}", usage())),
        }
    }
    Ok(cli)
}

fn main() -> ExitCode {
    let cli = match parse_cli() {
        Ok(c) => c,
        Err(e) => {
            if e.contains("Uso:") {
                println!("{e}");
                return ExitCode::SUCCESS;
            }
            eprintln!("[aether-edge] {e}");
            return ExitCode::FAILURE;
        }
    };

    let cfg = EdgeConfig {
        node_id: cli.node_id,
        bind_host: cli.host,
        port: cli.port,
        peers: cli.peers.clone(),
        hz: cli.hz,
        seed: 0xA37E_6006 ^ u64::from(cli.node_id),
        binary_path: cli.binary_path.clone(),
        json_path: cli.json_path.clone(),
    };
    let mut bridge = match EdgeBridge::new(cfg) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("[aether-edge] falha ao iniciar: {e}");
            return ExitCode::FAILURE;
        }
    };
    for (addr, id) in &cli.remote_peers {
        if let Err(e) = bridge.connect_peer(*addr, *id) {
            eprintln!("[aether-edge] peer {addr} ignorado: {e}");
        }
    }

    // Execução do protocolo de expiração de fronteira LanguagePort (E1∧E2∧E3)
    if cli.gate {
        let seeds = [42u64, 123, 456, 789];
        for &seed in &seeds {
            let task = aether_engine::agent::Task::Fact {
                subject: "Brasil".to_string(),
                relation: "capital".to_string(),
            };
            let mut agent = AetherAgent::new(AgentConfig::default());
            let outcome = agent.run(&task);
            let _ = writeln!(
                stderr(),
                "gate seed={}: ação={}",
                seed,
                outcome.action.label()
            );
        }
    }

    let dt = 1.0 / cli.hz;
    let period = Duration::from_secs_f64(dt);
    let start = Instant::now();
    let mut last_report = Instant::now();
    let mut cadence = HybridCadence::new();
    if !cli.quiet {
        println!(
            "[aether-edge] nó={} udp={:?} hz={:.1} peers_locais={} remotos={}",
            cli.node_id,
            bridge.local_addr(),
            cli.hz,
            cli.peers.len(),
            cli.remote_peers.len()
        );
    }

    loop {
        let next = Instant::now() + period;
        match bridge.step() {
            Ok(t) => {
                if !cli.quiet && last_report.elapsed() >= Duration::from_millis(500) {
                    last_report = Instant::now();
                    println!(
                        "[{:>6.2}s] R={:.4} peers={}/{} rx={} jitter={:.0}ns load={:.2} dt={:.0}us sync={}",
                        start.elapsed().as_secs_f64(),
                        t.order_parameter,
                        t.active_peers,
                        t.configured_peers,
                        t.rx_packets,
                        t.sensor_jitter_ns,
                        t.sensor_load,
                        t.sensor_dt_us,
                        t.sync_achieved,
                    );
                }
            }
            Err(e) => {
                eprintln!("[aether-edge] erro no passo: {e}");
                return ExitCode::FAILURE;
            }
        }
        if cli
            .duration_s
            .is_some_and(|d| start.elapsed().as_secs_f64() >= d)
        {
            break;
        }
        cadence.wait_until(next);
    }
    ExitCode::SUCCESS
}
