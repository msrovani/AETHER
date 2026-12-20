//! Sonda de escala do SGDB como fonte (T2): insere N fatos e mede recall.
//!
//! Responde ao gap do roadmap §7.2 ("100k exige SGDB como fonte"): os números
//! existentes são da HV local; esta sonda mede o caminho SGDB real.
//!
//! ```text
//! $env:AETHER_SGDB_SERVER_BIN = "C:\...\neural-sgdb\.nsgdb\bin\mcp_server.exe"
//! cargo run --example sgdb_scale_probe            # N=10k
//! cargo run --example sgdb_scale_probe -- 100000  # N=100k
//! ```
//!
//! DB descartável em `target/sgdb-scale-<n>.db` (não toca a memória do projeto).
//! Env: `AETHER_SCALE_N` (default 10000), `AETHER_SCALE_Q` (consultas, default
//! 200), `AETHER_SCALE_AUTH` (autoridade por fato, default 0 = sem o `curate`
//! extra por escrita; 120 mede o custo real de quarentena).

use std::path::Path;
use std::time::Instant;

use aether_engine::core::knowledge_bridge_f1::ScopeId;
use aether_engine::knowledge::sgdb::{open, SgdbConfig};

fn pct(lat: &[u128], f: f64) -> u128 {
    if lat.is_empty() {
        return 0;
    }
    let i = ((lat.len() - 1) as f64 * f).round() as usize;
    lat[i]
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| env_usize("AETHER_SCALE_N", 10_000));
    assert!(n > 0, "AETHER_SCALE_N deve ser > 0");
    let q = env_usize("AETHER_SCALE_Q", 200);
    const MAX_SCALE_AUTH: u8 = 120;
    let auth: u8 = match std::env::var("AETHER_SCALE_AUTH") {
        Ok(raw) => {
            let parsed: u8 = raw
                .trim()
                .parse()
                .expect("AETHER_SCALE_AUTH invalido (esperado u8 <= 120)");
            assert!(
                parsed <= MAX_SCALE_AUTH,
                "AETHER_SCALE_AUTH ({parsed}) excede teto permitido ({MAX_SCALE_AUTH})"
            );
            parsed
        }
        Err(_) => 0,
    };
    let server = std::env::var("AETHER_SGDB_SERVER_BIN")
        .expect("defina AETHER_SGDB_SERVER_BIN apontando para o mcp_server.exe");
    assert!(
        !server.contains('"') && !server.contains('\''),
        "AETHER_SGDB_SERVER_BIN nao pode conter aspas"
    );

    let db = Path::new("target").join(format!("sgdb-scale-{n}.db"));
    let _ = std::fs::remove_file(&db);
    std::env::set_var("NEURAL_SGDB_DB", &db);

    let cfg = SgdbConfig {
        if_exists: "add".into(),
        retries: 1,
        retry_backoff_ms: 50,
        timeout_ms: 60_000,
        ..SgdbConfig::default()
    };
    let mut client = open(&format!("stdio:\"{server}\""), cfg).expect("abrir SGDB");
    let scope = ScopeId::new(1, 0, 1);

    println!("N={n} Q={q} auth={auth} db={}", db.display());
    let t0 = Instant::now();
    for i in 0..n {
        let text = format!("aether escala doc {i} token{i} classe{}", i % 97);
        client
            .remember_text(scope, &text, &[], "L3", auth, None)
            .expect("remember");
        if (i + 1) % 10_000 == 0 {
            let el = t0.elapsed().as_secs_f64();
            println!(
                "  inseridos {:>7} em {:>8.1} s ({:.3} ms/doc)",
                i + 1,
                el,
                el * 1000.0 / (i as f64 + 1.0)
            );
        }
    }
    let ins = t0.elapsed().as_secs_f64();
    println!(
        "insercao: {n} docs em {ins:.1} s ({:.3} ms/doc)",
        ins * 1000.0 / n as f64
    );

    let mut lat: Vec<u128> = Vec::with_capacity(q);
    let mut hit1 = 0usize;
    let mut hit8 = 0usize;
    let mut first = 0u128;
    for j in 0..q {
        let target = (j * 7919) % n;
        let query = format!("token{target}");
        let t = Instant::now();
        let hits = client.recall_text(scope, &query, 8).expect("recall");
        let us = t.elapsed().as_micros();
        if j == 0 {
            first = us;
        }
        lat.push(us);
        let needle = format!("doc {target} ");
        if hits
            .first()
            .map(|h| h.text.contains(&needle))
            .unwrap_or(false)
        {
            hit1 += 1;
        }
        if hits.iter().any(|h| h.text.contains(&needle)) {
            hit8 += 1;
        }
    }
    lat.sort_unstable();
    println!("primeiro recall: {first} us (inclui aquecimento do indice)");
    println!("recall@1 {hit1}/{q}  recall@8 {hit8}/{q}");
    println!(
        "latencia recall: p50 {} us · p90 {} us · p99 {} us · max {} us",
        pct(&lat, 0.50),
        pct(&lat, 0.90),
        pct(&lat, 0.99),
        lat.last().copied().unwrap_or(0)
    );
}
