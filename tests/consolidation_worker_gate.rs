//! Gate do worker de consolidacao (`G-LAW -> G-ISO -> G-MORPH`).
//!
//! Curriculo de 50 episodios em 5 familias: leis aceitas por held-out + MDL
//! reduzem os candidatos por tarefa entre o 1o e o 5o quintil, sem podar a
//! resposta certa (`unsound = 0`), sem `Act` e sem LWW em conflito.
//!
//! Artefato: `target/consolidation_worker_gate.json`.

#![cfg(all(feature = "agent", feature = "m1"))]

use aether_engine::agent::consolidation::{
    ConsolidationWorker, Episode, EpisodeSource, FixtureEpisodeSource, SgdbEpisodeSource,
};
use aether_engine::core::knowledge_bridge_f1::ScopeId;
use aether_engine::knowledge::sgdb::{MockTransport, SgdbClient, SgdbConfig};

const DT: f32 = 0.1;
const FAMILIES: usize = 5;
const ROUNDS: usize = 10;
const TASKS: usize = FAMILIES * ROUNDS;
const GRID_N: usize = 86;
const CONTRADICTION_AT: usize = 25;

fn omega2_of(family: usize) -> f32 {
    0.20 + 0.07 * family as f32
}

fn damping_of(family: usize) -> f32 {
    // A familia 4 e amortecida: estrutura de lei diferente => assinatura e
    // especialista distintos dos isomorficos.
    if family == 4 {
        0.30
    } else {
        0.0
    }
}

fn grid() -> Vec<f32> {
    (0..GRID_N).map(|i| 0.10 + 0.01 * i as f32).collect()
}

fn trajectory(omega2: f32, damping: f32, n: usize) -> Vec<[f32; 2]> {
    let (mut x, mut v) = (0.7f32, 0.0f32);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push([x, v]);
        let nx = x + v * DT;
        let nv = v - omega2 * x * DT - damping * v * DT;
        x = nx;
        v = nv;
    }
    out
}

fn fits(omega2: f32, damping: f32, observed: &[[f32; 2]]) -> bool {
    let (mut x, mut v) = (observed[0][0], observed[0][1]);
    for sample in &observed[1..] {
        let nx = x + v * DT;
        let nv = v - omega2 * x * DT - damping * v * DT;
        x = nx;
        v = nv;
        if (x - sample[0]).abs() > 1e-3 || (v - sample[1]).abs() > 1e-3 {
            return false;
        }
    }
    true
}

/// `(candidatos tentados, achou a verdade)` para uma tarefa nova da familia.
fn candidates_for(worker: &ConsolidationWorker, family: usize, grid: &[f32]) -> (usize, bool) {
    let observed = trajectory(omega2_of(family), damping_of(family), 220);
    let (lo, hi) = worker
        .window(family as u16)
        .unwrap_or((f32::NEG_INFINITY, f32::INFINITY));
    let mut tried = 0usize;
    for c in grid.iter().filter(|c| **c >= lo && **c <= hi) {
        tried += 1;
        if fits(*c, damping_of(family), &observed) {
            return (tried, true);
        }
    }
    (tried.max(1), false)
}

fn mean(v: &[usize]) -> f64 {
    v.iter().sum::<usize>() as f64 / v.len().max(1) as f64
}

#[test]
fn gate_consolidation_worker() {
    let grid = grid();
    let mut worker = ConsolidationWorker::new();
    let mut candidates = Vec::with_capacity(TASKS);
    let mut unsound = 0usize;
    let mut max_claim_auth = 0u8;
    let mut claims = 0usize;

    for i in 0..TASKS {
        let family = i % FAMILIES;
        let (tried, found) = candidates_for(&worker, family, &grid);
        candidates.push(tried);
        if !found {
            unsound += 1;
        }
        // Injeta um episodio conflitante em familia ja consolidada.
        let (omega2, damping) = if i == CONTRADICTION_AT {
            (0.60, 0.0)
        } else {
            (omega2_of(family), damping_of(family))
        };
        let episode = Episode {
            family: family as u16,
            series: trajectory(omega2, damping, 220),
            surprise: 0.9,
            origin_key: None,
        };
        let mut source = FixtureEpisodeSource::new(vec![episode]);
        let report = worker.run_once(&mut source, 1);
        for claim in &report.claims {
            claims += 1;
            max_claim_auth = max_claim_auth.max(claim.authority);
        }
    }

    let q1 = mean(&candidates[..FAMILIES]);
    let q5 = mean(&candidates[TASKS - FAMILIES..]);
    let reduction = (q1 - q5) / q1.max(1e-9) * 100.0;

    assert_eq!(unsound, 0, "lei podou a resposta certa");
    assert!(reduction >= 30.0, "reducao {reduction:.1}% < 30%");
    assert!(
        max_claim_auth <= 120,
        "claim acima do teto: {max_claim_auth}"
    );
    let contradiction = worker.law(0).is_some_and(|law| law.contradicts >= 1);
    assert!(contradiction, "conflito nao registrado em contradicts");
    let specialists = worker.specialists();
    assert!(
        specialists >= 2,
        "esperava >= 2 especialistas, veio {specialists}"
    );
    assert!(specialists <= 16, "registro estourou: {specialists}");
    assert!(claims > 0);

    // Fonte SGDB: o mesmo contrato via texto do neural-sgdb (mock).
    let scope = ScopeId::new(1, 0, 1);
    let mut client = SgdbClient::new(MockTransport::new(), SgdbConfig::default());
    for i in 0..3 {
        let text = format!(r#"{{"family":{i},"surprise":0.5,"series":[[0.1,0.2],[0.3,0.4]]}}"#);
        client
            .remember_text(scope, &text, &[], "L3", 96, None)
            .expect("grava episodio");
    }
    let mut source = SgdbEpisodeSource::new(client, scope, "series", 8);
    let mut drained = Vec::new();
    let n_sgdb = source.drain(8, &mut drained);
    assert_eq!(n_sgdb, 3, "fonte SGDB nao drenou os 3 episodios");

    let run_id = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let artifact = format!(
        "{{\n  \"run_id\":\"{run_id}\",\n  \"seed\":\"0xC050\",\n  \"episodes\":{TASKS},\n  \"candidates_q1\":{q1:.3},\n  \"candidates_q5\":{q5:.3},\n  \"reduction_pct\":{reduction:.3},\n  \"unsound\":{unsound},\n  \"claims\":{claims},\n  \"claims_max_authority\":{max_claim_auth},\n  \"contradictions_preserved\":{contradiction},\n  \"specialists\":{specialists},\n  \"sgdb_source_episodes\":{n_sgdb},\n  \"verdict\":\"GO\"\n}}\n"
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/consolidation_worker_gate.json", artifact).expect("artefato");
}
