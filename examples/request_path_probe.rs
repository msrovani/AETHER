//! Sonda numérica do caminho de requisição (`/v1/aether/agent` + `/decision`).
//!
//! Mede, sem rede, os custos que a auditoria de 2026-12 discute:
//! * `AetherDecisionPort::decide` com 8 perguntas (p50/p99);
//!   do parse duplicado de cada pergunta;
//! * round-trip `serde_json::to_vec` + `Json::parse` da resposta (o que a borda
//!   faz hoje antes de escrever o corpo);
//! * entradas retidas no `MoERouter::selected` após seleções sem `update`
//!   (servidor HTTP nunca chama `learn`) — o vazamento lento;
//! * consumo do orçamento epistêmico quando ele já está esgotado;
//! * custo de `measure_invariant_proof_latency_us(32)` por request do agente.
//!
//! Uso: `cargo run --release --example request_path_probe --features api`

#[cfg(feature = "api")]
mod probe {
    use std::hint::black_box;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    use aether_decision::{DecisionPort, DecisionRequest};
    use aether_engine::agent::degradation::DegradationLatch;
    use aether_engine::agent::epistemic_budget;
    use aether_engine::agent::router::MoERouter;
    use aether_engine::api::AetherDecisionPort;
    use aether_engine::core::capgate::{Subject, AUTH_TETHERED};
    use aether_engine::core::supervision::measure_invariant_proof_latency_us;
    use aether_engine::core::system_posture::SystemPosture;

    fn pct(samples: &mut [u128], p: f64) -> u128 {
        samples.sort_unstable();
        let idx = ((samples.len() - 1) as f64 * p).round() as usize;
        samples[idx]
    }

    fn report(name: &str, mut samples: Vec<u128>) {
        let n = samples.len();
        let p50 = pct(&mut samples, 0.50);
        let p99 = pct(&mut samples, 0.99);
        let mean = samples.iter().sum::<u128>() / samples.len().max(1) as u128;
        println!("{name:<38} n={n:<7} p50={p50:>9} ns  p99={p99:>9} ns  mean={mean:>9} ns");
    }

    fn decision_request() -> DecisionRequest {
        let digest = "a".repeat(64);
        let mut questions = serde_json::Map::new();
        for i in 0..8u32 {
            questions.insert(
                format!("q{i}"),
                serde_json::json!({
                    "subject": format!("sujeito-{i}"),
                    "relation": "capital",
                    "intent": if i % 2 == 0 { "action" } else { "query" },
                    "authority": 120,
                    "cert_digest": digest,
                    "violations": 0,
                }),
            );
        }
        DecisionRequest {
            reset_degradation: false,
            state: "digest-de-estado".into(),
            questions: serde_json::Value::Object(questions),
        }
    }

    pub fn run() {
        // ---------------------------------------------------------- decision
        let latch = Arc::new(Mutex::new(DegradationLatch::new()));
        let port = AetherDecisionPort::new(
            Some(Subject::authenticated(AUTH_TETHERED)),
            Some(SystemPosture::Normal),
            Some(42),
            Arc::clone(&latch),
            false,
        )
        .with_fresh_certs(["a".repeat(64)]);
        let req = decision_request();
        for _ in 0..200 {
            black_box(port.decide(&req).expect("decide"));
        }
        let mut samples = Vec::with_capacity(20_000);
        for _ in 0..20_000 {
            let t = Instant::now();
            black_box(port.decide(&req).expect("decide"));
            samples.push(t.elapsed().as_nanos());
        }
        report("decision_port::decide (8 perguntas)", samples);

        // ------------------------------------------------ round-trip da borda
        let resp = port.decide(&req).expect("decide");
        let bytes = serde_json::to_vec(&resp).expect("serializa");
        let text = std::str::from_utf8(&bytes).expect("utf8");
        for _ in 0..200 {
            black_box(aether_engine::api::json::Json::parse(text).expect("parse"));
        }
        let mut samples = Vec::with_capacity(20_000);
        for _ in 0..20_000 {
            let t = Instant::now();
            black_box(aether_engine::api::json::Json::parse(text).expect("parse"));
            samples.push(t.elapsed().as_nanos());
        }
        report("Json::parse da resposta de decisão", samples);
        println!(
            "{:<38} bytes={}",
            "resposta de decisão serializada",
            bytes.len()
        );

        // ------------------------------------------------------ router/leak
        let mut router = MoERouter::new(7, None);
        let probes = [1.0f32, 0.5, 0.2, 0.0, 0.0, 0.0];
        for _ in 0..10_000 {
            black_box(router.select(&probes, 2, &[]));
        }
        // `MoERouter` deriva `Debug`; cada tuple em `selected` imprime um '('.
        let retained = format!("{router:?}").matches('(').count();
        println!("{:<38} entradas={retained}", "router.selected sem update");

        // -------------------------------------------------- orçamento epistêmico
        epistemic_budget::set_budget(1);
        let first = epistemic_budget::try_probe();
        let second = epistemic_budget::try_probe();
        println!(
            "{:<38} first={first} second={second} used={} (budget=1)",
            "try_probe duas vezes",
            epistemic_budget::used()
        );

        // ------------------------------------------------ latência de telemetria
        let mut samples = Vec::with_capacity(10_000);
        for _ in 0..10_000 {
            let t = Instant::now();
            black_box(measure_invariant_proof_latency_us(32));
            samples.push(t.elapsed().as_nanos());
        }
        report("measure_invariant_proof_latency(32)", samples);
    }
}

#[cfg(feature = "api")]
fn main() {
    probe::run();
}

#[cfg(not(feature = "api"))]
fn main() {
    eprintln!("request_path_probe exige `--features api`");
}
