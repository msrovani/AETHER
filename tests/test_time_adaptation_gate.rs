//! Gate P1: adaptação test-time da borda em forma fechada.
//!
//! Mede o mecanismo (memória não-paramétrica de correções do host), não a
//! qualidade de um LLM: o token desconhecido deixa de ser OOV depois das
//! correções, o rank do candidato certo cai, o OOD continua abstendo e a
//! memória é capada e determinística. T0 intocado (tudo em `agent`/T2).
#![cfg(feature = "agent")]

use aether_engine::agent::language::EDGE_MEMORY_CAP;
use aether_engine::agent::{GoalSchema, ParserPort};

const TEXT: &str = "qual zork do brasil";
/// Teto declarado de tentativas quando não há candidato.
const COLD_ATTEMPTS: usize = 8;

fn rank_of(port: &ParserPort, canonical: &str) -> Option<usize> {
    port.relation_candidates_for(TEXT)
        .iter()
        .position(|(c, _)| *c == canonical)
        .map(|i| i + 1)
}

#[test]
fn gate_p1_adaptacao_test_time_reduz_candidatos() {
    let mut port = ParserPort::new();

    // Frio: token fora do léxico => nenhum candidato.
    assert!(
        port.relation_candidates_for(TEXT).is_empty(),
        "frio não deve ter candidato"
    );

    // O host corrige cinco vezes: "zork" significa "capital".
    for _ in 0..5 {
        port.feedback("zork", "capital");
    }
    let warm_attempts = rank_of(&port, "capital").expect("candidato adaptado");
    assert_eq!(warm_attempts, 1, "adaptado deve ranquear primeiro");

    // GO: ≥30% menos tentativas (8 -> 1).
    assert!(
        warm_attempts as f64 <= 0.7 * COLD_ATTEMPTS as f64,
        "tentativas {COLD_ATTEMPTS} -> {warm_attempts}"
    );

    // Precisão: quando resolve, a relação é a corrigida pelo host.
    let report = port.analyze(TEXT, &GoalSchema::agent_default());
    let goal = report.goal.expect("goal adaptado");
    assert_eq!(goal.relation.as_deref(), Some("capital"));
    assert_eq!(goal.subject.as_deref(), Some("brasil"));

    // OOD: token nunca corrigido continua sem candidato (abstem).
    let mut ood = ParserPort::new();
    ood.feedback("zork", "capital");
    assert!(ood
        .relation_candidates_for("qual blip do brasil")
        .is_empty());

    // Determinismo: mesma sequência de correções => mesmo ranking.
    let mut other = ParserPort::new();
    for _ in 0..5 {
        other.feedback("zork", "capital");
    }
    assert_eq!(
        other.relation_candidates_for(TEXT),
        port.relation_candidates_for(TEXT)
    );

    // Cap: a memória não cresce sem limite.
    let mut capped = ParserPort::new();
    for i in 0..(EDGE_MEMORY_CAP + 10) {
        capped.feedback(&format!("tok{i}"), "capital");
    }
    assert_eq!(capped.memory().len(), EDGE_MEMORY_CAP);

    // Evicção é determinística (a menos usada sai).
    let mut a = ParserPort::new();
    let mut b = ParserPort::new();
    for i in 0..(EDGE_MEMORY_CAP + 10) {
        let tok = format!("tok{i}");
        a.feedback(&tok, "capital");
        b.feedback(&tok, "capital");
    }
    assert_eq!(a.memory().len(), b.memory().len());
    assert_eq!(
        a.memory().count("tok0", "capital"),
        b.memory().count("tok0", "capital")
    );
}
