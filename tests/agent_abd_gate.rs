//! F1 / G-ABD — gate da abdução ativa e do latch de degradação.
//!
//! Três casos, na ordem do plano:
//! 1. **Vermelho → verde**: o `SelfField` abstém sem sonda; com `G-ABD` uma
//!    sonda resolvida entrega a resposta correta com `auth ≤ 120`,
//!    `violations == 0` — e a matriz 2D prescreve `Propose` (nunca `Act`).
//! 2. **Orçamento esgotado**: `epistemic_budget = 0` devolve `Abstain` limpo,
//!    sem sonda, sem loop e sem envenenar o coalescing.
//! 3. **Latch de degradação**: contradições sustentadas travam a atuação
//!    (`Act` bloqueado), resets autônomos com 120/200 são recusados e só
//!    `AUTHORITY_HITL (255)` reabre.
//!
//! O orçamento é global no processo, então os três casos rodam no **mesmo**
//! teste, em sequência: testes paralelos disputariam os mesmos atômicos.

#![cfg(feature = "agent")]

use aether_engine::agent::epistemic_budget;
use aether_engine::agent::tool::{
    AUTHORITY_CORROBORATED, AUTHORITY_HITL, AUTHORITY_QUARANTINE, AUTHORITY_VERIFIED,
};
use aether_engine::agent::{
    abd, AbdDecision, AbdReason, AbdSession, Action, AetherAgent, AgentConfig, Claim,
    DegradationMode, DegradationSignal, ProbeRequest, DEGRADATION_STRIKES,
};
use aether_engine::core::certificate::Provenance;
use aether_engine::core::self_field::{SelfField, SelfFrame};

fn warmed_self_field() -> SelfField {
    let mut sf = SelfField::new();
    for t in 0..96 {
        let x = t as f32 * 0.05;
        sf.observe(SelfFrame::new(x.sin(), 0.5 + 0.2 * x.cos(), 0.8, 0.1), 16.7);
    }
    sf
}

fn write_artifact(payload: &str) {
    let _ = std::fs::create_dir_all("target");
    let _ = std::fs::write("target/agent_abd_gate.json", payload);
}

#[test]
fn f1_g_abd_gate() {
    let mut lines: Vec<String> = Vec::new();

    // ---------------------------------------------------------------- caso 1
    let mut sf = warmed_self_field();
    let frame = SelfFrame::new(0.9, 0.1, 0.05, 0.95);
    let abstains = sf.should_abstain(0.9, frame);
    assert!(abstains, "baseline: o self-field deveria abster");
    lines.push("\"baseline_abstains\":true".into());

    epistemic_budget::set_budget(0);
    let mut blind = AbdSession::new();
    let req = ProbeRequest::new("Brasil", "capital");
    let blocked = blind.investigate(&req, |_| panic!("sonda nao pode rodar sem orcamento"));
    assert_eq!(blocked, AbdDecision::Abstain(AbdReason::BudgetExhausted));
    assert_eq!(blind.probes(), 0, "sem orcamento nao conta sonda");
    lines.push("\"budget_zero_abstains\":true".into());

    epistemic_budget::set_budget(epistemic_budget::TOOL_PROBE_BUDGET_DEFAULT);
    let mut session = AbdSession::new();
    let decision = session.investigate(&req, |r| {
        Some(abd::observed_claim(
            r.subject.as_str(),
            r.relation.as_str(),
            "Brasilia",
            0.92,
        ))
    });
    let claim: Claim = match decision {
        AbdDecision::Answer(claim) => claim,
        other => panic!("esperava resposta da sonda, veio {other:?}"),
    };
    assert_eq!(claim.value, "Brasilia", "resposta correta");
    assert_eq!(claim.provenance, Provenance::Observed);
    assert!(
        claim.authority >= AUTHORITY_QUARANTINE && claim.authority <= abd::ABD_PROBE_AUTH_CAP,
        "autoridade fora da faixa de sonda: {}",
        claim.authority
    );
    assert!(
        claim.authority < AUTHORITY_CORROBORATED,
        "sonda nao pode alcancar corroboração"
    );
    let cert = abd::probe_certificate(&claim);
    assert_eq!(cert.violations, 0, "violations deve ser 0");
    assert!(cert.gap > 0.0 && cert.is_coherent());
    // Regra dura: a sonda muda a resposta, não eleva a autoridade.
    assert_eq!(abd::probe_action(&claim), Action::Propose);
    assert_eq!(session.probes(), 1);
    lines.push(format!("\"probe_authority\":{}", claim.authority));
    lines.push(format!(
        "\"probe_decision\":\"{:?}\"",
        abd::probe_action(&claim)
    ));
    lines.push("\"case1\":\"verde\"".into());

    // ---------------------------------------------------------------- caso 2
    epistemic_budget::set_budget(0);
    let mut empty = AbdSession::new();
    let req2 = ProbeRequest::new("AETHER", "proibe");
    assert_eq!(
        empty.investigate(&req2, |_| panic!("sem orcamento")),
        AbdDecision::Abstain(AbdReason::BudgetExhausted)
    );
    assert_eq!(empty.probes(), 0, "abstencao sem loop: nenhuma sonda");
    // Reabrir o orçamento não deixa resíduo: o pedido nunca foi sondado.
    epistemic_budget::set_budget(1);
    let after = empty.investigate(&req2, |_| {
        Some(abd::observed_claim("AETHER", "proibe", "nada", 0.4))
    });
    assert!(
        matches!(after, AbdDecision::Answer(_)),
        "pedido não envenenado"
    );
    // Coalescing: o mesmo pedido não abre segunda sonda.
    assert_eq!(
        empty.investigate(&req2, |_| None),
        AbdDecision::Abstain(AbdReason::Coalesced)
    );
    lines.push("\"case2\":\"verde\"".into());

    // ---------------------------------------------------------------- caso 3
    let mut latch_agent = AetherAgent::new(AgentConfig::default());
    for _ in 0..DEGRADATION_STRIKES {
        latch_agent.observe_degradation(DegradationSignal::SustainedContradiction);
    }
    assert_eq!(
        latch_agent.degradation().mode(),
        DegradationMode::Degraded,
        "latch deveria estar travado"
    );
    assert!(!latch_agent.degradation().allows(Action::Act));
    assert_eq!(latch_agent.degradation().gate(Action::Act), Action::Cite);
    assert!(
        !latch_agent.hitl_reset(120),
        "reset autonomo (120) deve falhar"
    );
    assert!(
        !latch_agent.hitl_reset(AUTHORITY_VERIFIED),
        "nem 200 reabre"
    );
    assert_eq!(latch_agent.degradation().mode(), DegradationMode::Degraded);
    let outcome = latch_agent.ask_fact("Brasil", "capital");
    assert_ne!(outcome.action, Action::Act, "degradado nao atua");
    assert!(latch_agent.hitl_reset(AUTHORITY_HITL), "HITL 255 reabre");
    assert_eq!(latch_agent.degradation().mode(), DegradationMode::Nominal);
    lines.push(format!(
        "\"latch_trips\":{}",
        latch_agent.degradation().trips()
    ));
    lines.push("\"case3\":\"verde\"".into());

    // ---------------------------------------------------------- artefato
    let artifact = format!(
        "{{\"gate\":\"F1/G-ABD\",\"version\":{:?},\"ok\":true,\"cases\":[{}]}}\n",
        env!("CARGO_PKG_VERSION"),
        lines.join(",")
    );
    write_artifact(&artifact);
    eprintln!("G-ABD: {artifact}");
}
