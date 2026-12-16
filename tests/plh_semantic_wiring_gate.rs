//! Gate do item 2 (X4): o codebook semântico do PLH chega ao agente.
//!
//! 1. `PlhCodebook` JSON round-trip e recusa de dimensão errada;
//! 2. com fases distintas, o `PhaseExpert` recupera o objeto pelo PLH sem
//!    conceder `Act`;
//! 3. com fases **idênticas** para dois objetos, o PLH emite o primeiro índice
//!    enquanto o transplante emite o outro: a coerência entra em contradição e
//!    **abstém** — prova de que o codebook é o das fases dadas, não aleatório.

#![cfg(feature = "agent")]

use aether_engine::agent::plh::PlhCodebook;
use aether_engine::agent::{Action, AetherAgent, AgentConfig, ExpertId};
use aether_engine::core::phase_language::D;

fn phases_of(id: usize) -> [f32; D] {
    let mut x = (id as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    std::array::from_fn(|_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 40) as f32 / (1u64 << 24) as f32 * std::f32::consts::TAU
    })
}

fn facts(n: usize) -> Vec<(String, String, String)> {
    (0..n)
        .map(|i| (format!("s{i}"), "r".to_string(), format!("o{i}")))
        .collect()
}

fn write_facts(path: &std::path::Path, facts: &[(String, String, String)]) {
    let text: String = facts
        .iter()
        .map(|(s, r, o)| {
            format!("{{\"subject\":\"{s}\",\"relation\":\"{r}\",\"object\":\"{o}\"}}\n")
        })
        .collect();
    std::fs::write(path, text).expect("facts");
}

fn codebook(facts: &[(String, String, String)], collide: bool) -> PlhCodebook {
    let mut cb = PlhCodebook::new("test/probe");
    for (i, (s, _, o)) in facts.iter().enumerate() {
        cb.push_entity(s, phases_of(i));
        let o_id = if collide && i == 4 { 103 } else { 100 + i };
        cb.push_entity(o, phases_of(o_id));
    }
    cb.push_verb("r", phases_of(200));
    cb
}

fn agent(dir: &std::path::Path, cb: &PlhCodebook) -> AetherAgent {
    let facts = facts(12);
    let facts_path = dir.join("facts.jsonl");
    write_facts(&facts_path, &facts);
    let cb_path = dir.join("codebook.json");
    cb.save(&cb_path).expect("codebook");
    AetherAgent::new(AgentConfig {
        facts_path,
        plh_codebook_path: Some(cb_path),
        ..AgentConfig::default()
    })
}

#[test]
fn codebook_json_faz_roundtrip_e_recusa_dimensao_errada() {
    let cb = codebook(&facts(12), false);
    let doc = cb.to_json();
    assert_eq!(PlhCodebook::from_json(&doc), Some(cb));
    let bad = aether_engine::json::Json::obj([("dim", aether_engine::json::Json::num(99.0))]);
    assert!(PlhCodebook::from_json(&bad).is_none(), "dim errada aceita");
}

#[test]
fn agente_usa_o_codebook_semantico_sem_conceder_act() {
    let dir = std::env::temp_dir().join(format!("aether_plh_wire_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let cb = codebook(&facts(12), false);
    let mut agent = agent(&dir, &cb);
    let out = agent.ask_fact("s3", "r");
    assert!(
        out.experts_used.contains(&ExpertId::Phase),
        "PLH não consultado: {:?}",
        out.experts_used
    );
    assert_eq!(out.answer.as_ref().map(|c| c.value.as_str()), Some("o3"));
    assert_ne!(out.action, Action::Act);
    assert!(out.coherence.authority <= 120);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fases_identicas_geram_contradicao_e_abstencao() {
    let dir = std::env::temp_dir().join(format!("aether_plh_wire_c_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let cb = codebook(&facts(12), true);
    let mut agent = agent(&dir, &cb);
    let out = agent.ask_fact("s4", "r");
    // Phase emite o3 (primeiro índice) e Transplant emite o4, ambos em 120.
    assert!(out.experts_used.contains(&ExpertId::Phase));
    assert!(out.experts_used.contains(&ExpertId::Transplant));
    assert_eq!(out.action, Action::Abstain, "deveria haver contradição");
    assert!(out.coherence.contradictions >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}
