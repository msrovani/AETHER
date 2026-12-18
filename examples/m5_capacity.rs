//! R1 — capacidade da memória densa (T2 opt-in) com erro fixo.
//!
//! Varre o número de padrões e acha o maior `P` com erro angular médio
//! `<= 0,15 rad` nas posições ocultas. Grava `data/aether_m5_capacity.json`.
//! O A5 continua off: nada aqui roda no T0.
//!
//! ```text
//! cargo run --release --features agent --example m5_capacity
//! ```

use aether_engine::quasi_qi::m5_dense::{run, M5Config};

fn main() {
    let base = M5Config::default();
    let sweep = [128usize, 512, 1024, 2048, 4096, 8192, 16384];
    let mut rows = Vec::new();
    let mut max_ok = 0usize;
    for patterns in sweep {
        let cfg = M5Config { patterns, ..base };
        match run(cfg, true) {
            Some(r) => {
                if r.recalled {
                    max_ok = patterns;
                }
                rows.push(format!(
                    "{{\"patterns\":{patterns},\"mean_angular_err\":{:.6},\"recalled\":{},\"latency_ms\":{:.3},\"honeycomb_capacity\":{},\"honeycomb_basin\":{:.4}}}",
                    r.mean_angular_err, r.recalled, r.latency_ms, r.honeycomb_capacity, r.honeycomb_basin
                ));
            }
            None => rows.push(format!(
                "{{\"patterns\":{patterns},\"error\":\"config invalida\"}}"
            )),
        }
    }
    let json = format!(
        "{{\n  \"schema\":\"aether.m5_capacity/1\",\n  \"tier\":\"T2\",\n  \"a5_default\":false,\n  \"dim\":{},\n  \"lambda\":{},\n  \"iters\":{},\n  \"occlusion\":{},\n  \"seed\":{},\n  \"error_max_rad\":0.15,\n  \"sweep\":[{}],\n  \"max_patterns_recalled\":{max_ok},\n  \"rows\":[\n    {}\n  ]\n}}\n",
        base.dim,
        base.lambda,
        base.iters,
        base.occlusion,
        base.seed,
        sweep
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(","),
        rows.join(",\n    ")
    );
    std::fs::write("data/aether_m5_capacity.json", json).expect("artefato");
    println!("M5 capacidade (T2): maior P com erro <= 0,15 rad = {max_ok}");
    for row in &rows {
        println!("  {row}");
    }
}
