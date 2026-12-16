//! Gate do B10: o `SelfField` decide se a abstenção merece sonda.
//!
//! A política só controla **custo** (orçamento de sonda); a autoridade da
//! sonda continua com teto 120.

#![cfg(feature = "agent")]

use aether_engine::agent::{should_probe, AetherAgent, AgentConfig, Task};

#[test]
fn politica_de_sonda_pelo_self_field() {
    // Warm-up: mantém o comportamento anterior (sonda sempre que abstém).
    assert!(should_probe(false, 99.0, 1.0));
    // Pós warm-up: novidade alta abre sonda.
    assert!(should_probe(true, 3.0, 1.0));
    // Suporte baixo abre sonda mesmo sem novidade.
    assert!(should_probe(true, 0.0, 0.10));
    // Sem novidade e com suporte alto: não gasta orçamento.
    assert!(!should_probe(true, 0.0, 0.90));
    // Novidade não finita não abre por novidade.
    assert!(!should_probe(true, f32::NAN, 0.90));
}

#[test]
fn agente_fica_pronto_apos_o_warmup() {
    let mut agent = AetherAgent::new(AgentConfig::default());
    let task = Task::Predict {
        series: (0..220)
            .map(|i| 0.8 * (0.05 * i as f32).cos())
            .collect(),
        horizon: 1,
    };
    assert!(!agent.self_field_ready(), "campo zerado não está pronto");
    for _ in 0..24 {
        let _ = agent.run(&task);
    }
    assert!(agent.self_field_ready(), "warm-up de 24 turnos");
}
