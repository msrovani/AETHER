//! Gate SB-4 (L7) — Sonho SGDB -> SINDy -> Law (G-LAW):
//! 1. SINDy fits a harmonic series (`x' = v, v' = -omega^2 x`) com residual
//!    pequeno (< 0.25 — fit válido);
//! 2. LawRecord encodado com k/n_samples/residual finitos;
//! 3. `SgdbLedger::stage_law` + `commit_run` + `recall_scope` devolve o law
//!    (authority <= 120).

#![cfg(feature = "agent")]

use aether_engine::core::knowledge_bridge_f1::ScopeId;
use aether_engine::core::koopman_sindy::{SindyEquationDiscoverer, SINDY_WINDOW};
use aether_engine::knowledge::sgdb::ledger::{LawRecord, SgdbLedger, ORGANISM_LAW_AUTH};
use aether_engine::knowledge::sgdb::{MockTransport, SgdbConfig};

use aether_engine::agent::law_distill::{
    coefficient_digest, distill, fit_law, DistillDecision, DistilledLaw, ExistingLaw,
};
use aether_engine::core::law_acceptance::{law_identity_digest, LawCandidate, LawReject};

#[test]
fn gate_s4_sgdb_sindy_law() {
    const OMEGA2: f32 = 0.25;
    let scope = ScopeId::new(1, 0, 3);
    let mut ledger = SgdbLedger::new(MockTransport::new(), SgdbConfig::default(), scope);

    // Série harmônica: x' = v, v' = -OMEGA2 * x (2 estados: [x, v]).
    let mut sindy = SindyEquationDiscoverer::streaming(1.0, 0.02).expect("sindy");
    let mut x = 0.7f32;
    let mut v = 0.0f32;
    for _ in 0..(SINDY_WINDOW + 16) {
        sindy.push([x, v]);
        let (nx, nv) = (x + v, v - OMEGA2 * x);
        x = nx.clamp(-1.0, 1.0);
        v = nv;
    }
    let residual = sindy.fit_window().expect("fit");
    assert!(residual < 0.25, "fit válido esperado: residual={residual}");

    let law = LawRecord {
        k: 8,
        n_samples: (SINDY_WINDOW + 16) as u32,
        dt: 1.0,
        residual: residual as f32,
        authority: ORGANISM_LAW_AUTH,
        scope,
    };
    assert!(law.residual.is_finite() && law.k > 0 && law.n_samples > 0);

    ledger.stage_law(law);
    assert_eq!(ledger.commit_run(), 1, "lei estagiada");

    let hits = ledger
        .client_mut()
        .recall_scope(scope, 16)
        .expect("recall no scope");
    assert!(
        hits.iter().any(|h| h.authority <= ORGANISM_LAW_AUTH),
        "lei not found in scope recall (auth cap)"
    );
}

// ---------------------------------------------------------------------------
// Onda A: distill(episodios) -> LawCandidate -> Claim/Contradicts (sem LWW)
// ---------------------------------------------------------------------------

fn harmonico(n: usize, omega2: f32, dt: f32) -> Vec<[f32; 2]> {
    let mut x = 0.7f32;
    let mut v = 0.0f32;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push([x, v]);
        let nx = x + v * dt;
        let nv = v - omega2 * x * dt;
        x = nx;
        v = nv;
    }
    out
}

#[test]
fn gate_distill_aceita_lei_sem_promover_autoridade() {
    let dt = 0.1f32;
    let series = harmonico(220, 0.25, dt);
    let law = fit_law(&series[..160], &series[160..], dt).expect("lei ajustada");
    assert!(
        law.candidate.held_out_err < 0.04,
        "held-out={}",
        law.candidate.held_out_err
    );
    assert_eq!(law.candidate.accept(), Ok(()));
    match distill(law, &[]) {
        DistillDecision::Accepted { claim, .. } => {
            assert_eq!(claim.authority, 120, "lei nunca nasce acima do teto");
            assert_eq!(claim.relation, "accepted");
        }
        other => panic!("esperava accepted: {other:?}"),
    }
}

#[test]
fn gate_duplicata_nao_sobrescreve_e_conflito_contradiz() {
    let dt = 0.1f32;
    let series = harmonico(220, 0.25, dt);
    let law = fit_law(&series[..160], &series[160..], dt).expect("lei");
    let existing = ExistingLaw {
        authority: 200,
        identity: law.identity,
        structure: law.structure,
        coefficients: law.coefficients,
    };
    assert!(matches!(
        distill(law.clone(), &[existing]),
        DistillDecision::Duplicate {
            existing_authority: 200,
            ..
        }
    ));

    // Mesma estrutura, coeficiente diferente => contradicao explicita.
    let mut conflict = law.clone();
    conflict.terms[0].1 *= 1.5;
    conflict.identity = law_identity_digest(&conflict.terms, conflict.candidate.samples);
    conflict.coefficients = coefficient_digest(&conflict.terms);
    assert_eq!(conflict.structure, law.structure);
    match distill(conflict, &[existing]) {
        DistillDecision::Contradicts {
            escalate_hitl,
            claim,
            existing_authority,
            ..
        } => {
            assert!(escalate_hitl, "lei verificada (200) exige HITL");
            assert_eq!(existing_authority, 200);
            assert!(claim.authority <= 120);
            assert_eq!(claim.relation, "contradicts");
        }
        other => panic!("esperava contradicts: {other:?}"),
    }
}

#[test]
fn gate_recusa_mdl_ruim() {
    let bad = DistilledLaw {
        candidate: LawCandidate {
            held_out_err: 0.01,
            active_terms: 4,
            samples: 8,
            residual: 1.0,
        },
        identity: [0u8; 32],
        structure: [0u8; 32],
        coefficients: [0u8; 32],
        terms: vec![(1, 1.0)],
    };
    match distill(bad, &[]) {
        DistillDecision::Rejected { reason, .. } => assert_eq!(reason, LawReject::Mdl),
        other => panic!("esperava rejeicao por MDL: {other:?}"),
    }
}
