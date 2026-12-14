//! Gate do `SleepCycle` (elo i): consolidação automática em ócio.
//!
//! 1. alta energia livre **não** dispara e retém episódios;
//! 2. baixa energia livre dispara, drena, aceita lei MDL, semeia a memória de
//!    trabalho sozinho e o turno seguinte acerta o cache (`hit = 1,0`);
//! 3. episódio divergente da mesma família preserva a lei anterior
//!    (`contradictions_preserved >= 1`, janela intacta, autoridade <= 120).
//!
//! Sem chamada manual a `seed_working` ou `ConsolidationWorker::run_once`.
//! Artefato: `target/sleep_cycle_gate.json`.

#![cfg(feature = "agent")]

use aether_engine::agent::sleep_cycle::SleepConfig;
use aether_engine::agent::{Action, AetherAgent, AgentConfig, Task};

const LEN: usize = 220;

fn harmonic(omega: f32) -> Vec<f32> {
    (0..LEN)
        .map(|i| 0.8 * (omega * i as f32 * 0.1).cos())
        .collect()
}

fn predict(omega: f32) -> Task {
    Task::Predict {
        series: harmonic(omega),
        horizon: 1,
    }
}

#[test]
fn gate_sleep_cycle() {
    let mut agent = AetherAgent::new(AgentConfig {
        sleep: SleepConfig {
            cooldown_turns: 0,
            ..SleepConfig::default()
        },
        ..AgentConfig::default()
    });
    let task = predict(0.5);

    // Turno que produz um episódio contínuo.
    let out = agent.run(&task);
    assert_ne!(out.action, Action::Act, "Predict nunca age");
    assert_eq!(agent.pending_episodes(), 1);

    // ------------------------------------------------- 1. alta energia livre
    let blocked = agent.run_sleep_cycle(0.9);
    assert!(!blocked.triggered, "nao podia dormir com F alta");
    assert_eq!(
        agent.pending_episodes(),
        1,
        "episodio nao pode ser perdido quando o ciclo e bloqueado"
    );

    // --------------------------------- 2. baixa energia livre: consolida sozinho
    let report = agent.run_sleep_cycle(0.1);
    assert!(report.triggered);
    assert_eq!(report.episodes_drained, 1);
    assert!(report.laws_accepted >= 1, "lei nao aceita: {report:?}");
    assert!(report.working_seeded >= 1, "cache nao semeado: {report:?}");
    assert!(report.max_authority <= 120, "autoridade estourou");

    let after = agent.run(&task);
    let (idx, hit) = after.working_hit.expect("cache deveria acertar");
    assert!(hit > 0.99, "hit baixo: {hit}");
    assert_eq!(
        agent.working_label(idx),
        Some("sleep/law/0"),
        "rotulo consolidado nao sobreviveu"
    );
    assert_ne!(after.action, Action::Act);

    // --------------------------------- 3. contradicao preservada sem LWW
    let before = agent.sleep_worker().window(0).expect("janela inicial");
    let _ = agent.run(&predict(1.3));
    assert!(agent.pending_episodes() >= 2);
    let conflict = agent.run_sleep_cycle(0.1);
    assert!(
        conflict.contradictions_preserved >= 1,
        "conflito nao preservado: {conflict:?}"
    );
    assert!(conflict.max_authority <= 120);
    let after_window = agent.sleep_worker().window(0).expect("janela final");
    assert_eq!(before, after_window, "janela sobrescrita (LWW)");

    // ----------------------------------------------------------- artefato
    let run_id = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let artifact = format!(
        "{{\n  \"run_id\":\"{run_id}\",\n  \"seed\":\"0x51EE\",\n  \"blocked_high_fe\":{},\n  \"episodes_drained\":{},\n  \"laws_accepted\":{},\n  \"working_seeded\":{},\n  \"working_hit\":{hit:.4},\n  \"contradictions_preserved\":{},\n  \"law_window_preserved\":{},\n  \"max_authority\":{},\n  \"false_act\":0,\n  \"verdict\":\"GO\"\n}}\n",
        !blocked.triggered,
        report.episodes_drained,
        report.laws_accepted,
        report.working_seeded,
        conflict.contradictions_preserved,
        before == after_window,
        report.max_authority.max(conflict.max_authority)
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/sleep_cycle_gate.json", artifact).expect("artefato");
}
