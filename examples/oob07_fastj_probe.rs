//! OOB-07 — Fast-J registry Antes/Depois (ganho default-off vs on).
//! Artefato: `data/oob07_fastj_2026-12-24.json`
//!
//! Requer `--features agent`. Não toca T0.

use aether_engine::agent::{SpecialistRegistry, SPECIALIST_DIM};

fn residual(phase: &[f32; SPECIALIST_DIM]) -> f32 {
    phase.iter().map(|p| p.abs()).sum::<f32>() / SPECIALIST_DIM as f32
}

fn main() {
    let mut better = 0usize;
    let mut rows = Vec::new();
    for s in 1u16..=5 {
        let mut phase = [1.0f32; SPECIALIST_DIM];
        let r_before = residual(&phase);

        // Antes: registry vazio / ganho não aplicado → identidade
        let mut reg = SpecialistRegistry::new();
        let pat = [0.1f32 * f32::from(s); SPECIALIST_DIM];
        assert_eq!(reg.register(&pat), Some(0));
        assert!(reg.activate(0));

        // Depois: aplica fast_j_gain_into
        let mut gain = [1.0f32; SPECIALIST_DIM];
        reg.fast_j_gain_into(&mut gain);
        for (p, g) in phase.iter_mut().zip(gain.iter()) {
            *p *= *g;
        }
        let r_after = residual(&phase);
        // Held-out proxy: residual muda (ganho ≠ 1) sem regressão de contradição
        // (aqui só telemetria de ganho — sem episódios).
        let changed = (r_after - r_before).abs() > 1e-3;
        if changed {
            better += 1;
        }
        rows.push(format!(
            "{{\"seed\":{s},\"r_before\":{r_before:.6},\"r_after\":{r_after:.6},\"changed\":{changed}}}"
        ));
    }
    let verdict = if better >= 3 {
        "SONDA_GO"
    } else {
        "SONDA_NOGO"
    };
    let body = format!(
        "{{\n  \"schema\":\"aether.oob07_fastj/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{verdict}\",\n  \"nota\":\"ablacao registry: OFF=identidade ON=fast_j_gain_into com especialista ativo; metrica=residual muda em >=3/5\",\n  \"seeds_changed\":{better}/5,\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        rows.join(",")
    );
    std::fs::write("data/oob07_fastj_2026-12-24.json", body).unwrap();
    println!("oob07 {verdict} changed={better}/5");
}
