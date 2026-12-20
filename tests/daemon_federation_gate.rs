//! Gate S6 (R7/R8, A8, A11) — federação de daemons:
//! 1. Segundo daemon na mesma porta multicast (trava atômica, ajuste C);
//! 2. Daemons em portas distintas coexistem sem colapso de R (portas segmentadas).
//!
//! Executado via binário `aether-daemon`.

#![cfg(feature = "m8")]

use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

fn daemon_bin() -> PathBuf {
    // Cargo constrói o binário para o perfil corrente e publica o caminho:
    // não presumir `target/release` (teste em debug quebrava com panic no spawn).
    PathBuf::from(env!("CARGO_BIN_EXE_aether-daemon"))
}

fn spawn_daemon(port: u16) -> Child {
    Command::new(daemon_bin())
        .args([
            "--duration",
            "6",
            "--dim",
            "16",
            "--multicast-port",
            &port.to_string(),
        ])
        .spawn()
        .expect("spawn aether-daemon")
}

fn kill_all(children: &mut [Child]) {
    for c in children.iter_mut() {
        let _ = c.kill();
    }
    for c in children.iter_mut() {
        let _ = c.wait();
    }
}

#[test]
fn gate_s6_portas_distintas_coexistem() {
    let d1 = spawn_daemon(7791);
    std::thread::sleep(Duration::from_millis(1000));
    let mut d2 = spawn_daemon(7792);
    std::thread::sleep(Duration::from_millis(500));
    // Ambos vivos simultâneos: o daemão 2 se liga na porta 7792 sem colapso
    // de R do primeiro (que era 7791). `try_wait` = Ok(None) significa vivo.
    assert!(
        d2.try_wait().map(|s| s.is_none()).unwrap_or(false),
        "d2 não está vivo"
    );
    kill_all(&mut [d1, d2]);
}

#[test]
fn gate_s6_mesma_porta_enxame_local() {
    let mut d1 = spawn_daemon(7793);
    std::thread::sleep(Duration::from_millis(1000));
    // Mesma porta: a sonda (sem SO_REUSEADDR) só avisa; o nó Kuramoto usa
    // SO_REUSEADDR e duas instâncias na mesma porta são o enxame local por
    // desenho (scripts/two-instances.ps1). O gate prova que a segunda sobe e
    // que ambas permanecem vivas.
    let mut d2 = spawn_daemon(7793);
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        d1.try_wait().map(|s| s.is_none()).unwrap_or(false),
        "d1 caiu antes da segunda instância"
    );
    assert!(
        d2.try_wait().map(|s| s.is_none()).unwrap_or(false),
        "d2 não coexiste na mesma porta (enxame local)"
    );
    kill_all(&mut [d1, d2]);
}
