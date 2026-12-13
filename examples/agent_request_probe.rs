//! Sonda do laço agêntico `POST /v1/aether/agent` (núcleo, sem HTTP).
//!
//! Mede `AetherAgent::run` por tipo de tarefa que a borda sabe construir:
//! `Fact` (FHRR), `Satisfy` (SAT), `Optimize` (QUBO) e `Memory` (SGDB mock).
//! Não mede a borda HTTP (parse, auth, lock) nem a rede real do SGDB.
//!
//! Uso: `cargo run --release --example agent_request_probe --features api`

#[cfg(feature = "agent")]
mod probe {
    use std::hint::black_box;
    use std::time::Instant;

    use aether_engine::agent::{AetherAgent, AgentConfig, Task};
    use aether_engine::core::logic_pipeline::Clause3;

    fn pct(samples: &mut [u128], p: f64) -> u128 {
        samples.sort_unstable();
        let idx = ((samples.len() - 1) as f64 * p).round() as usize;
        samples[idx]
    }

    fn report(name: &str, mut samples: Vec<u128>) {
        let n = samples.len();
        let p50 = pct(&mut samples, 0.50);
        let p95 = pct(&mut samples, 0.95);
        let p99 = pct(&mut samples, 0.99);
        let mean = samples.iter().sum::<u128>() / samples.len().max(1) as u128;
        println!(
            "{name:<30} n={n:<6} p50={p50:>8} ns  p95={p95:>8} ns  p99={p99:>8} ns  mean={mean:>8} ns"
        );
    }

    fn sat_task() -> Task {
        let n = 16usize;
        let clauses = (0..32)
            .map(|i| {
                Clause3::new3(
                    i % n,
                    1,
                    (i + 3) % n,
                    -1,
                    (i + 7) % n,
                    if i % 2 == 0 { 1 } else { -1 },
                )
            })
            .collect();
        Task::Satisfy { n, clauses }
    }

    fn qubo_task() -> Task {
        let n = 16usize;
        let mut x = 0xA37E_1234u64;
        let mut j = vec![0.0f64; n * n];
        for i in 0..n {
            for k in (i + 1)..n {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let v = ((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0;
                j[i * n + k] = v;
                j[k * n + i] = v;
            }
        }
        let h = (0..n).map(|i| (i as f64) / (n as f64) - 0.5).collect();
        Task::Optimize { n, j, h }
    }

    fn measure(agent: &mut AetherAgent, name: &str, task: &Task, warm: usize, n: usize) {
        for _ in 0..warm {
            black_box(agent.run(task));
        }
        let mut samples = Vec::with_capacity(n);
        let mut last = None;
        for _ in 0..n {
            let t = Instant::now();
            let out = agent.run(task);
            samples.push(t.elapsed().as_nanos());
            last = Some(out);
        }
        report(name, samples);
        if let Some(out) = last {
            let experts: Vec<&str> = out.experts_used.iter().map(|e| e.label()).collect();
            println!(
                "{:<30} action={} steps={} experts={:?} contradictions={} authority={} support={:.3} consensus={:.3}",
                "  último run",
                out.action.label(),
                out.steps,
                experts,
                out.coherence.contradictions,
                out.coherence.authority,
                out.coherence.support,
                out.coherence.consensus
            );
        }
    }

    pub fn run() {
        let mut agent = AetherAgent::new(AgentConfig {
            sgdb: Some("mock".into()),
            ..AgentConfig::default()
        });
        let fact = Task::Fact {
            subject: "Brasil".into(),
            relation: "capital".into(),
        };
        let memory = Task::Memory {
            query: "gate de alocação".into(),
            scope: aether_engine::core::knowledge_bridge_f1::ScopeId::new(1, 0, 1),
            preloaded: None,
        };
        measure(&mut agent, "Task::Fact (FHRR)", &fact, 20, 500);
        measure(&mut agent, "Task::Satisfy (SAT n=16)", &sat_task(), 10, 200);
        measure(
            &mut agent,
            "Task::Optimize (QUBO n=16)",
            &qubo_task(),
            5,
            100,
        );
        measure(&mut agent, "Task::Memory (SGDB mock)", &memory, 10, 200);
    }
}

#[cfg(feature = "agent")]
fn main() {
    probe::run();
}

#[cfg(not(feature = "agent"))]
fn main() {
    eprintln!("agent_request_probe exige `--features api` (ou `agent`)");
}
