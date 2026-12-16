//! Gate da fiação da `PolicyMemory` (B4): orçamento de sondas e limiar do sono
//! vêm da política, com precedência `env > política > default`.
//!
//! Kill switches continuam exclusivamente em ambiente (fora deste teste).

#![cfg(feature = "agent")]

use aether_engine::agent::policy::PolicyMemory;
use aether_engine::agent::sleep_cycle::SleepConfig;
use aether_engine::agent::{AetherAgent, AgentConfig, Task};

#[test]
fn politica_alimenta_orcamento_e_sono() {
    let mut policy = PolicyMemory::new();
    assert_eq!(policy.propose("abd.probe_budget", "4"), 120);
    assert_eq!(policy.propose("sleep.free_energy_threshold", "0.05"), 120);

    let mut agent = AetherAgent::new(AgentConfig {
        policy: Some(policy.clone()),
        sleep: SleepConfig {
            cooldown_turns: 0,
            ..SleepConfig::default()
        },
        ..AgentConfig::default()
    });
    assert_eq!(agent.abd().budget(), 4, "política não chegou ao AbdSession");

    // Precedência env > política > default.
    assert_eq!(policy.effective_u64("abd.probe_budget", Some(2), 16), 2);
    assert_eq!(policy.effective_u64("abd.probe_budget", None, 16), 4);
    assert_eq!(policy.effective_u64("ausente", None, 16), 16);

    // Um episódio contínuo para o ciclo de sono.
    let task = Task::Predict {
        series: (0..220).map(|i| 0.8 * (0.05 * i as f32).cos()).collect(),
        horizon: 1,
    };
    let _ = agent.run(&task);
    assert_eq!(agent.pending_episodes(), 1);

    // Limiar 0,05 vindo da política: F=0,10 não dorme; F=0,04 dorme.
    let blocked = agent.run_sleep_cycle(0.10);
    assert!(!blocked.triggered, "limiar da política não aplicado");
    assert_eq!(agent.pending_episodes(), 1);
    let slept = agent.run_sleep_cycle(0.04);
    assert!(slept.triggered);
    assert!(slept.max_authority <= 120, "autoridade acima do teto");
}
