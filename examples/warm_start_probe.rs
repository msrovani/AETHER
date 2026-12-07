//! Warm × cold start do solver no organismo (A/B de ganho, go/no-go).
//!
//! ```text
//! cargo run --release --example warm_start_probe
//! ```
//!
//! GO: custo médio do quadro ≥ 15% menor no warm **e** energia média ≤ 1% pior.
//! Artefato: `target/aether_warm_start_probe.json`.

use std::time::Duration;

use aether_engine::simulation::closed_loop_organism::{ClosedLoopOrganism, OrganismConfig};

struct Measure {
    energy_mean: f64,
    energy_last: f64,
    cost_mean_us: f64,
    drops: u32,
}

fn run(reset: bool, frames: usize) -> Measure {
    let cfg = OrganismConfig {
        // Sem perturbação no horizonte: mede o regime.
        perturb_after: Duration::from_secs(3600),
        reset_each_frame: reset,
        ..Default::default()
    };
    let mut o = ClosedLoopOrganism::new(cfg).expect("organismo");
    let mut energy = 0.0;
    let mut cost = 0.0;
    let mut drops = 0;
    let mut last = 0.0;
    for _ in 0..frames {
        let f = o.step().expect("step");
        energy += f.energy;
        cost += f.frame_cost_us as f64;
        last = f.energy;
        drops = f.dropped_frames;
    }
    o.shutdown();
    Measure {
        energy_mean: energy / frames as f64,
        energy_last: last,
        cost_mean_us: cost / frames as f64,
        drops,
    }
}

fn main() {
    let frames = 600usize;
    let cold = run(true, frames);
    let warm = run(false, frames);
    let cost_gain = (cold.cost_mean_us - warm.cost_mean_us) / cold.cost_mean_us * 100.0;
    let energy_delta =
        (warm.energy_mean - cold.energy_mean) / cold.energy_mean.abs().max(1e-12) * 100.0;
    let go = cost_gain >= 15.0 && energy_delta <= 1.0;

    println!("warm x cold no organismo ({frames} quadros)");
    println!(
        "  custo médio : cold {:.1} us -> warm {:.1} us  ({cost_gain:+.1}%)",
        cold.cost_mean_us, warm.cost_mean_us
    );
    println!(
        "  energia méd.: cold {:.4} -> warm {:.4}  ({energy_delta:+.1}%)",
        cold.energy_mean, warm.energy_mean
    );
    println!(
        "  energia final: cold {:.4} -> warm {:.4}",
        cold.energy_last, warm.energy_last
    );
    println!(
        "  drops        : cold {} -> warm {}",
        cold.drops, warm.drops
    );
    println!("  veredito     : {}", if go { "GO" } else { "NO-GO" });

    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"frames\": {frames},\n  \"cold_cost_us\": {:.3},\n  \"warm_cost_us\": {:.3},\n  \"cost_gain_pct\": {cost_gain:.2},\n  \"cold_energy_mean\": {:.6},\n  \"warm_energy_mean\": {:.6},\n  \"energy_delta_pct\": {energy_delta:.2},\n  \"go\": {go}\n}}\n",
        cold.cost_mean_us, warm.cost_mean_us, cold.energy_mean, warm.energy_mean
    );
    std::fs::write("target/aether_warm_start_probe.json", json).expect("artefato");
    println!("artefato: target/aether_warm_start_probe.json");
}
