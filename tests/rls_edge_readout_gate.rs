//! Gate da fiação RLS na memória de borda do parser (`docs/SPEC_FIACAO_RLS.md`).
//!
//! Feature `rls_edge_readout`, off por default. Sonda ≠ gate: os critérios
//! estão na spec; este arquivo prova o controle negativo (G-NEG), a aquisição
//! (G-AQ) e o determinismo.
//!
//! Rodar:
//! `cargo test --release --no-default-features --features "agent,rls_edge_readout" --test rls_edge_readout_gate -- --nocapture`

#![cfg(feature = "rls_edge_readout")]

use aether_engine::agent::language::ParserPort;

const TEXT: &str = "qual zork do brasil";

fn first_canonical(port: &ParserPort) -> Option<&'static str> {
    port.relation_candidates_for(TEXT).first().map(|(c, _)| *c)
}

/// G-NEG: feedback embaralhado (nunca `capital`) não pode promover `capital`.
#[test]
fn g_neg_feedback_embaralhado_nao_promove_capital() {
    let mut port = ParserPort::new();
    let others = ["idioma", "moeda", "populacao", "continente", "presidente"];
    for i in 0..20 {
        port.feedback("zork", others[i % others.len()]);
    }
    assert_ne!(first_canonical(&port), Some("capital"));
}

/// G-AQ: feedback consistente promove `capital` e reduz candidatos.
#[test]
fn g_aq_feedback_consistente_promove_capital() {
    let mut port = ParserPort::new();
    for _ in 0..5 {
        port.feedback("zork", "capital");
    }
    assert_eq!(first_canonical(&port), Some("capital"));
    assert!(port.relation_candidates_for(TEXT).len() <= 1);
}

/// Mesma sequência de feedback ⇒ mesmo ranking (sem HashMap/relógio).
#[test]
fn determinismo_do_ranking() {
    let mut a = ParserPort::new();
    let mut b = ParserPort::new();
    for i in 0..7 {
        let c = if i % 2 == 0 { "capital" } else { "idioma" };
        a.feedback("zork", c);
        b.feedback("zork", c);
    }
    assert_eq!(
        a.relation_candidates_for(TEXT),
        b.relation_candidates_for(TEXT)
    );
}

/// Com duas relações para o mesmo token, o RLS não inventa uma terceira.
#[test]
fn competicao_com_duas_relacoes_e_determinada() {
    let mut port = ParserPort::new();
    for _ in 0..5 {
        port.feedback("zork", "capital");
    }
    for _ in 0..3 {
        port.feedback("zork", "idioma");
    }
    let first = first_canonical(&port);
    assert!(
        first == Some("capital") || first == Some("idioma"),
        "{first:?}"
    );
}
