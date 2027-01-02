//! Invariantes públicos do caminho do organismo com a feature `arena`
//! (gate em `docs/ARENA_PLANNER_GATE.md`).
//!
//! Determinismo bit-a-bit owned vs arena é provado no teste unitário
//! `golden_quadros_deterministico` do módulo (compara hash cross-cfg);
//! aqui só o contrato público: quadros rodam, formas se mantêm e forma
//! errada retorna erro limpo — nas duas configurações.

#![cfg(all(feature = "m4", feature = "agent"))]

use std::time::Duration;

use aether_engine::simulation::closed_loop_organism::{
    ClosedLoopOrganism, OrganismConfig, OrganismFrame,
};

#[test]
fn organismo_roda_quadros_e_mantem_formas() {
    let cfg = OrganismConfig {
        decision_dim: 16,
        steps: 40,
        perturb_after: Duration::from_secs(3600),
        ..Default::default()
    };
    let mut org = ClosedLoopOrganism::new(cfg).unwrap();
    org.shutdown();

    let mut frame = OrganismFrame::with_capacity(org.config().steps, org.config().decision_dim);
    for _ in 0..3 {
        org.step_into(&mut frame).unwrap();
        assert_eq!(frame.energy_trace.len(), org.config().steps + 1);
        assert_eq!(frame.states.len(), org.config().decision_dim);
        assert_eq!(frame.continuous_action.len(), org.config().decision_dim);
        assert!(frame.states.iter().all(|s| *s == 1 || *s == -1));
    }
}

#[test]
fn organismo_forma_errada_retorna_erro_limpo() {
    let cfg = OrganismConfig {
        decision_dim: 16,
        steps: 40,
        perturb_after: Duration::from_secs(3600),
        ..Default::default()
    };
    let mut org = ClosedLoopOrganism::new(cfg).unwrap();
    org.shutdown();

    let mut frame = OrganismFrame::with_capacity(org.config().steps + 1, org.config().decision_dim);
    assert!(org.step_into(&mut frame).is_err());
}
