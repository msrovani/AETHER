//! Gate da custódia HITL da `PolicyMemory`: proposta `<= 120`, sanção `255`
//! só com o segredo verificado, e política sancionada imutável por proposta.

#![cfg(feature = "agent")]

use aether_engine::agent::policy::PolicyMemory;
use aether_engine::core::authority::Authority;

#[test]
fn proposta_nunca_passa_de_120() {
    let mut mem = PolicyMemory::new();
    assert_eq!(mem.propose("escopo", "sempre explicito"), 120);
    let entry = mem.get("escopo").expect("entrada");
    assert_eq!(entry.authority, 120);
    assert!(!entry.is_sanctioned());
    assert_eq!(mem.sanctioned(), 0);
}

#[test]
fn sancao_sem_token_nao_cunha_255() {
    let mut mem = PolicyMemory::new();
    assert_eq!(mem.sanction("escopo", "oficial", false), 120);
    assert_eq!(mem.max_authority(), 120);
    assert_eq!(mem.sanctioned(), 0);
}

#[test]
fn sancao_com_token_cunha_255_e_resiste_a_proposta() {
    let mut mem = PolicyMemory::new();
    assert_eq!(mem.sanction("escopo", "oficial", true), 255);
    assert_eq!(mem.sanctioned(), 1);
    assert!(mem.get("escopo").expect("entrada").is_sanctioned());
    // Proposta posterior não rebaixa nem troca o texto sancionado.
    assert_eq!(mem.propose("escopo", "rascunho"), 255);
    assert_eq!(mem.get("escopo").expect("entrada").value, "oficial");
}

#[test]
fn escada_de_autoridade_e_a_unica_fonte() {
    assert_eq!(Authority::hitl(true).raw(), 255);
    assert_eq!(Authority::hitl(false).raw(), 120);
    assert_eq!(Authority::from_untrusted_text(255).raw(), 120);
}
