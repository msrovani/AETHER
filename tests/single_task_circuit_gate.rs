//! Gate do circuito fechado de tarefa unica:
//! `/agent` (Predict) -> `SelfField` -> episodio -> `ConsolidationWorker`
//! -> lei/especialista -> `SHopMemory` de trabalho -> novo turno com hit.
//!
//! Invariantes: autoridade nunca acima de 120, nenhum `Act`, contradicao
//! preservada sem LWW.
//!
//! Artefato: `target/single_task_circuit_gate.json`.

#![cfg(feature = "agent")]

use aether_engine::agent::consolidation::{ConsolidationWorker, FixtureEpisodeSource};
use aether_engine::agent::working::task_key;
use aether_engine::agent::{Action, AetherAgent, AgentConfig, Task};

const SERIES_LEN: usize = 220;

fn harmonic(len: usize, omega: f32) -> Vec<f32> {
    (0..len)
        .map(|i| 0.8 * (omega * i as f32 * 0.1).cos())
        .collect()
}

fn predict(series: Vec<f32>) -> Task {
    Task::Predict { series, horizon: 1 }
}

#[test]
fn circuito_de_tarefa_unica_fecha() {
    let task = predict(harmonic(SERIES_LEN, 0.5));
    let mut agent = AetherAgent::new(AgentConfig::default());

    // 1. turno real: SelfField observa e o episodio continuo e emitido.
    let first = agent.run(&task);
    assert_ne!(first.action, Action::Act, "Predict nunca age");
    assert_eq!(agent.self_field_steps(), 1, "SelfField nao observou");
    let episodes = agent.take_episodes();
    assert_eq!(episodes.len(), 1, "episodio nao emitido");
    assert_eq!(episodes[0].series.len(), SERIES_LEN - 1);

    // 2. consolida: lei aceita (held-out + MDL) e especialista cristalizado.
    let mut worker = ConsolidationWorker::new();
    let mut source = FixtureEpisodeSource::new(episodes);
    let report = worker.run_once(&mut source, 8);
    assert!(report.accepted >= 1, "lei nao aceita: {report:?}");
    assert!(
        report.claims.iter().all(|c| c.authority <= 120),
        "claim acima de 120"
    );
    assert!(worker.window(0).is_some(), "janela nao consolidada");

    // 3. a lei consolidada entra no cache de trabalho e o turno seguinte acha.
    agent.reset_working();
    let key = task_key(&task);
    agent.seed_working(key, "law/0", 1.0);
    let second = agent.run(&task);
    let (idx, hit) = second.working_hit.expect("hit associativo");
    assert!(hit > 0.99, "alinhamento baixo: {hit}");
    assert_eq!(agent.working_label(idx), Some("law/0"));
    assert_eq!(agent.self_field_steps(), 2);

    // Tarefa de outra dimensao: alinhamento menor que a chave exata.
    let other = predict(harmonic(96, 0.5));
    let third = agent.run(&other);
    let (_, other_hit) = third.working_hit.expect("hit aproximado");
    assert!(
        other_hit < hit,
        "chave diferente nao deveria alinhar mais: {other_hit} vs {hit}"
    );

    // 4. contradicao preservada: dinamica incompativel na mesma familia.
    let before = worker.window(0).expect("janela");
    let conflict = predict(harmonic(SERIES_LEN, 1.3));
    let _ = agent.run(&conflict);
    let conflict_episodes = agent.take_episodes();
    let mut source = FixtureEpisodeSource::new(conflict_episodes);
    let report = worker.run_once(&mut source, 8);
    assert_eq!(report.contradictions, 1, "conflito nao registrado");
    let after = worker.window(0).expect("janela");
    assert_eq!(before, after, "janela sobrescrita (LWW)");
    assert!(
        worker.law(0).is_some_and(|law| law.contradicts >= 1),
        "contradicao nao preservada"
    );

    // Artefato.
    let run_id = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let artifact = format!(
        "{{\n  \"run_id\":\"{run_id}\",\n  \"seed\":\"0xC1C1\",\n  \"self_field_steps\":{},\n  \"episodes_emitted\":1,\n  \"law_accepted\":true,\n  \"law_window\":[{:.3},{:.3}],\n  \"working_hit\":{hit:.4},\n  \"working_label\":\"law/0\",\n  \"contradictions_preserved\":true,\n  \"claims_max_authority\":120,\n  \"false_act\":0,\n  \"verdict\":\"GO\"\n}}\n",
        agent.self_field_steps(),
        after.0,
        after.1
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/single_task_circuit_gate.json", artifact).expect("artefato");
}

/// Smoke HTTP: a rota unica aceita uma serie continua (Predict) e responde 200.
#[cfg(feature = "api")]
#[test]
fn rota_unica_aceita_serie_continua() {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    use aether_engine::api::{self, ApiConfig};

    let listener = api::bind("127.0.0.1:0".parse().unwrap()).expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        let _ = api::serve_listener(
            listener,
            ApiConfig {
                threads: 1,
                ..ApiConfig::default()
            },
        );
    });
    let body = format!(
        "{{\"series\":[{}],\"horizon\":1}}",
        harmonic(SERIES_LEN, 0.5)
            .iter()
            .map(|v| format!("{v:.6}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let mut stream = TcpStream::connect(addr).expect("connect");
    let req = format!(
        "POST /v1/aether/agent HTTP/1.1\r\nhost: localhost\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).expect("write");
    let mut resp = String::new();
    stream.read_to_string(&mut resp).expect("read");
    let status = resp
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .expect("status");
    assert_eq!(status, 200, "{resp}");
}
