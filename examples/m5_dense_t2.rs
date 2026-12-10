//! I6.2 — M5 denso no caminho T2 opt-in.
//!
//! Default **off**. Para medir:
//!
//! ```text
//! AETHER_M5_DENSE=1 cargo run --release --example m5_dense_t2
//! ```
//!
//! Grava `data/aether_m5_dense_t2.json` nos dois estados (off/on). O A5 continua
//! off; o flip do default é decisão separada.

use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::quasi_qi::m5_dense::{enabled_from_env, run, M5Config, M5_ENV};

fn main() {
    let cfg = M5Config::default();
    let enabled = enabled_from_env();
    let report = run(cfg, enabled);

    let mut h = CanonicalHasher::new();
    h.feed_str("aether-m5-dense-t2/1");
    h.feed_u64(u64::from(enabled));
    h.feed_u64(cfg.patterns as u64);
    h.feed_u64(cfg.dim as u64);
    if let Some(r) = report {
        h.feed_u64(r.honeycomb_capacity as u64);
        h.feed_u64((r.honeycomb_basin * 1e6) as u64);
    }
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());

    let report_json = match report {
        Some(r) => format!(
            "{{\"patterns\": {}, \"dim\": {}, \"mean_angular_err\": {:.6}, \"recalled\": {}, \"latency_ms\": {:.3}, \"honeycomb_capacity\": {}, \"honeycomb_basin\": {:.4}}}",
            r.patterns,
            r.dim,
            r.mean_angular_err,
            r.recalled,
            r.latency_ms,
            r.honeycomb_capacity,
            r.honeycomb_basin
        ),
        None => "null".to_string(),
    };
    let json = format!(
        "{{\n  \"schema\": \"aether.m5_dense_t2/1\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"env\": \"{M5_ENV}\",\n  \"enabled\": {enabled},\n  \"tier\": \"T2\",\n  \"a5_default\": false,\n  \"config\": {{\"patterns\": {}, \"dim\": {}, \"lambda\": {}, \"iters\": {}, \"occlusion\": {}, \"seed\": {}}},\n  \"report\": {report_json},\n  \"note\": \"opt-in T2; A5 permanece off; nada aqui roda no T0.\"\n}}\n",
        cfg.patterns, cfg.dim, cfg.lambda, cfg.iters, cfg.occlusion, cfg.seed
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write("data/aether_m5_dense_t2.json", json).expect("artefato");
    match report {
        Some(r) => println!(
            "M5 denso (T2, opt-in): {} padrões · D={} · erro {:.4} rad · recall {} · latência {:.2} ms · honeycomb {} (bacia {:.2})",
            r.patterns, r.dim, r.mean_angular_err, r.recalled, r.latency_ms, r.honeycomb_capacity, r.honeycomb_basin
        ),
        None => println!("M5 denso: off (default). Ligue com {M5_ENV}=1."),
    }
    println!("artefato: data/aether_m5_dense_t2.json (run {run_id})");
}
