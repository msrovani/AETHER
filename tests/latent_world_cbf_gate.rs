//! Gate do fim da frente D: planejamento latente com barreira de Lyapunov.
//!
//! O `LatentWorld` propõe a ação; o `LyapunovCbf` projeta no envelope seguro
//! `V(z) = ½‖z‖² ≤ Vmax`. O laço só termina quando o alvo é alcançado **sem**
//! violar o envelope em nenhum passo.

#![cfg(feature = "agent")]

use aether_engine::agent::latent_world::LatentWorld;
use aether_engine::core::active_inference::LyapunovCbf;

#[test]
fn plano_com_cbf_mantem_seguro_e_alcanca_o_alvo() {
    // z' = tanh(u): a ação é o comando direto.
    let world = LatentWorld::new(2, 2, vec![0.0; 4], vec![1.0, 0.0, 0.0, 1.0]).expect("mundo");
    let mut cbf = LyapunovCbf::new(2, 1.0).expect("cbf");
    let goal = [0.7f32, 0.7];
    let grid = [-1.0f32, -0.5, 0.0, 0.5, 1.0];
    let mut z = [0.0f32, 0.0];
    let mut safe = [0.0f32; 2];
    let mut next = [0.0f32; 2];
    let mut max_v = 0.0f32;
    for _ in 0..20 {
        let plan = world.plan(&z, &goal, 1, &grid, 0.0).expect("plano");
        let v = cbf.project_into(&z, &plan[0], 0.2, &mut safe).expect("cbf");
        max_v = max_v.max(v);
        assert!(v <= 1.0 + 1e-5, "V={v} fora do envelope");
        world.step(&z, &safe, &mut next);
        z = next;
    }
    assert!(max_v <= 1.0 + 1e-5);
    assert!(
        (z[0] - goal[0]).abs() < 0.15 && (z[1] - goal[1]).abs() < 0.15,
        "alvo nao alcancado: z={z:?}"
    );
}

#[test]
fn acao_insegura_e_projetada_para_dentro_do_envelope() {
    let mut cbf = LyapunovCbf::new(2, 1.0).expect("cbf");
    let z = [0.9f32, 0.9];
    let mut safe = [0.0f32; 2];
    let v = cbf
        .project_into(&z, &[10.0, 10.0], 0.2, &mut safe)
        .expect("cbf");
    assert!(v <= 1.0 + 1e-5, "V={v}");
    assert!(
        safe[0] < 10.0 && safe[1] < 10.0,
        "ação não foi projetada: {safe:?}"
    );
}
