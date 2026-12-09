//! E3 — self-model decide gerar/perguntar/abster com arrependimento medido.
//!
//! Simulação determinística: 5 clusters com `p` verdadeiros distintos. A
//! política guiada pela estimativa do `SelfModel` escolhe a ação de menor custo
//! esperado; a política fixa sempre tenta. O arrependimento é contra o oráculo
//! que conhece `p`. Também mede o ECE das previsões.
//!
//! Matriz de custo: tentar `1 + (1−p)·4`; perguntar `3`; abster `5`.
//!
//! ```text
//! cargo run --release --example self_model_policy_probe
//! ```

use aether_engine::agent::{Goal, SelfModel};

const CLUSTERS: usize = 5;
const ROUNDS: usize = 100;

fn cost(p: f64, action: usize) -> f64 {
    match action {
        0 => 1.0 + (1.0 - p) * 4.0, // tentar
        1 => 3.0,                  // perguntar
        _ => 5.0,                  // abster
    }
}

fn main() {
    let mut x = 0x5EED_1234_5678u64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 / (1u64 << 53) as f64
    };
    let true_p: Vec<f64> = (0..CLUSTERS).map(|i| 0.15 + 0.15 * i as f64).collect();
    let goals: Vec<Goal> = (0..CLUSTERS)
        .map(|i| Goal::fact(format!("cluster{i}"), "task"))
        .collect();
    let mut model = SelfModel::new(None);

    let mut regret_fixed = 0.0;
    let mut regret_adapt = 0.0;
    for _ in 0..ROUNDS {
        for (c, &p) in true_p.iter().enumerate() {
            let success = next() < p;
            let oracle = (0..3)
                .map(|a| cost(p, a))
                .fold(f64::INFINITY, f64::min);
            regret_fixed += cost(p, 0) - oracle;
            let p_hat = model.success("tool", &goals[c]);
            let best_adapt = (0..3)
                .min_by(|&a, &b| cost(p_hat, a).total_cmp(&cost(p_hat, b)))
                .expect("ação");
            regret_adapt += cost(p, best_adapt) - oracle;
            model.update("tool", &goals[c], success);
        }
    }
    let _ = model.fit_temperature();
    let ece = model.expected_calibration_error(10).unwrap_or(1.0);
    let go = ece <= 0.10 && regret_adapt < regret_fixed;
    println!(
        "E3: ECE={ece:.4} · arrependimento adaptativo={regret_adapt:.1} fixo={regret_fixed:.1} · {}",
        if go { "GO" } else { "NO-GO" }
    );

    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"source\": \"self_model_policy\",\n  \"ece\": {ece:.4},\n  \"regret\": {regret_adapt:.2},\n  \"regret_fixed\": {regret_fixed:.2},\n  \"go\": {go}\n}}\n"
    );
    std::fs::write("target/aether_e3_selfmodel.json", json).expect("artefato E3");
    println!("artefato: target/aether_e3_selfmodel.json");
}
