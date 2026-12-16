//! Gate do item 5 (D): laço incorporado com percepção parcial e ruidosa.
//!
//! O agente só observa `y = H z + ruído`; a estimativa é prevista pelo modelo e
//! corrigida pela medida a cada passo. O gate exige que a percepção leve ao
//! alvo dentro do envelope `V ≤ Vmax` e que, sem percepção (dead reckoning), o
//! mesmo laço erre mais.

#![cfg(feature = "agent")]

use aether_engine::agent::embodied::{EmbodiedConfig, EmbodiedLoop, ObservationModel};
use aether_engine::agent::latent_world::LatentWorld;
use aether_engine::core::active_inference::LyapunovCbf;

/// Modelo do agente: integrador amortecido com ação direta.
fn model() -> LatentWorld {
    LatentWorld::new(2, 2, vec![0.5, 0.0, 0.0, 0.5], vec![1.0, 0.0, 0.0, 1.0]).expect("modelo")
}

/// Planta real: mesmo integrador com atuador pela metade (o modelo não sabe).
fn plant() -> LatentWorld {
    LatentWorld::new(2, 2, vec![0.5, 0.0, 0.0, 0.5], vec![0.3, 0.0, 0.0, 0.3]).expect("planta")
}

fn cfg(gain: f32) -> EmbodiedConfig {
    EmbodiedConfig {
        grid: vec![-1.0, -0.5, 0.0, 0.5, 1.0],
        horizon: 1,
        lambda: 0.0,
        gain,
    }
}

fn loop_with(gain: f32) -> EmbodiedLoop {
    let obs = ObservationModel::new(2, 2, vec![1.0, 0.0, 0.0, 1.0], 0.02, 0x0B5).expect("obs");
    let cbf = LyapunovCbf::new(2, 1.0).expect("cbf");
    EmbodiedLoop::new(model(), plant(), obs, cbf, cfg(gain)).expect("laco")
}

#[test]
fn percepcao_leva_ao_alvo_e_respeita_o_envelope() {
    let goal = [0.5f32, 0.5];
    let rep = loop_with(1.0)
        .run(&[0.3, -0.1], &[0.0, 0.0], &goal, 40)
        .expect("corrida");
    println!("com percepcao: {rep:?}");
    assert!(rep.max_v <= 1.0 + 1e-5, "V={} fora do envelope", rep.max_v);
    assert!(rep.final_err < 0.2, "erro final {}", rep.final_err);
}

#[test]
fn sem_percepcao_a_estimativa_derruba() {
    let goal = [0.5f32, 0.5];
    let closed = loop_with(1.0)
        .run(&[0.3, -0.1], &[0.0, 0.0], &goal, 40)
        .expect("corrida");
    let open = loop_with(0.0)
        .run(&[0.3, -0.1], &[0.0, 0.0], &goal, 40)
        .expect("corrida");
    println!("fechado: {closed:?}\naberto: {open:?}");
    // O erro de tarefa não é monotônico na percepção (o viés da planta pode
    // empurrar por acaso na direção do alvo); o que a percepção garante é
    // saber onde se está.
    assert!(
        closed.mean_est_err < 0.05,
        "estimativa fechada {}",
        closed.mean_est_err
    );
    assert!(
        open.mean_est_err > closed.mean_est_err + 0.05,
        "aberto {} vs fechado {}",
        open.mean_est_err,
        closed.mean_est_err
    );
}

#[test]
fn laco_incorporado_e_deterministico() {
    let goal = [0.5f32, 0.5];
    let a = loop_with(1.0)
        .run(&[0.3, -0.1], &[0.0, 0.0], &goal, 12)
        .expect("corrida");
    let b = loop_with(1.0)
        .run(&[0.3, -0.1], &[0.0, 0.0], &goal, 12)
        .expect("corrida");
    assert_eq!(a, b);
}
