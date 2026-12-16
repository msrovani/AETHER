//! Gate da frente D (semente): world model latente + planejamento.

#![cfg(feature = "agent")]

use aether_engine::agent::latent_world::LatentWorld;

fn integrator() -> LatentWorld {
    // z' = tanh(z + u), 2 estados, 2 ações.
    LatentWorld::new(2, 2, vec![1.0, 0.0, 0.0, 1.0], vec![1.0, 0.0, 0.0, 1.0]).expect("mundo")
}

fn squared_error(z: &[f32], goal: &[f32]) -> f32 {
    z.iter().zip(goal).map(|(a, b)| (a - b) * (a - b)).sum()
}

#[test]
fn planeja_melhor_que_a_acao_nula() {
    let world = integrator();
    let z0 = [0.0f32, 0.0];
    let goal = [0.8f32, 0.8];
    let grid = [-1.0f32, -0.5, 0.0, 0.5, 1.0];
    let plan = world.plan(&z0, &goal, 2, &grid, 0.0001).expect("plano");
    let end = world.rollout(&z0, &plan);
    let zero = world.rollout(&z0, &[vec![0.0, 0.0], vec![0.0, 0.0]]);
    assert!(
        squared_error(&end, &goal) < squared_error(&zero, &goal),
        "plano {end:?} vs nulo {zero:?}"
    );
    assert!(squared_error(&end, &goal) < 0.05, "erro {end:?}");
    // Determinismo.
    assert_eq!(plan, world.plan(&z0, &goal, 2, &grid, 0.0001).unwrap());
}

#[test]
fn orcamento_recusa_horizonte_grande() {
    let world = integrator();
    assert!(world
        .plan(&[0.0; 2], &[0.0; 2], 20, &[-1.0, 0.0, 1.0], 0.0)
        .is_none());
}
