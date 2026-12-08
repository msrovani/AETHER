//! Gate do G-ABD vertical v0 (`AbstractBacktrack`).
//!
//! Critérios:
//! 1. abstrações contraditórias nunca dão SAT conjunto;
//! 2. estouro de nós nunca vira UNSAT (soundness);
//! 3. abstração vácua é rejeitada;
//! 4. fronteira ausente vira `Propose` cirúrgico;
//! 5. autoridade 96/120/128 e nunca 255;
//! 6. orçamento (k ≤ 4) e latch;
//! 7. determinismo bit-a-bit;
//! 8. lei aceita por held-out/MDL e transplante por isomorfismo.

#![cfg(feature = "agent")]

use aether_engine::agent::{
    majority_link, Abstraction, AnswerContract, Claim, DegradationMode, Eps, ExpertId,
    JointOutcome, JointUnknown, Reconstruct, ReconstructMode, VariableKey, VerticalDecision,
    VerticalSession, Witness, MAX_ABSTRACTIONS,
};
use aether_engine::core::certificate::Provenance;
use aether_engine::core::iso_transfer::{transfer, IsoOutcome, IsoReject, MacroSignature};
use aether_engine::core::law_acceptance::{LawCandidate, LawReject};
use aether_engine::core::logic_pipeline::Clause3;

fn unit(v: usize, s: i8) -> Clause3 {
    Clause3::new2(v, s, v, s)
}

fn clause2(a: usize, sa: i8, b: usize, sb: i8) -> Clause3 {
    Clause3::new2(a, sa, b, sb)
}

/// Instância insatisfatível que exige decisão: (x∨y)(x∨¬y)(¬x∨y)(¬x∨¬y).
fn unsat_2var() -> Vec<Clause3> {
    vec![
        clause2(0, 1, 1, 1),
        clause2(0, 1, 1, -1),
        clause2(0, -1, 1, 1),
        clause2(0, -1, 1, -1),
    ]
}

#[test]
fn contra_abstracoes_nunca_dao_sat_conjunto() {
    let mut s = VerticalSession::new();
    s.push(Abstraction::new(1, vec![unit(0, 1)])).unwrap();
    s.push(Abstraction::new(1, vec![unit(0, -1)])).unwrap();
    // Cada uma sozinha é satisfatível…
    for a in s.abstractions().to_vec() {
        let mut one = VerticalSession::new();
        one.push(a).unwrap();
        assert!(matches!(one.joint(&[]), JointOutcome::Sat { .. }));
    }
    // …e juntas são UNSAT provado, com núcleo minimal.
    match s.joint(&[]) {
        JointOutcome::Unsat { core } => assert_eq!(core, vec![0, 1]),
        other => panic!("esperado Unsat, veio {other:?}"),
    }
}

#[test]
fn teto_de_nos_nunca_vira_unsat() {
    let a = Abstraction::new(1, unsat_2var());
    // Teto mínimo: a árvore não fecha -> Unknown, jamais Unsat.
    let mut tight = VerticalSession::with_node_cap(1);
    tight.push(a.clone()).unwrap();
    assert!(matches!(
        tight.joint(&[]),
        JointOutcome::Unknown(JointUnknown::NodeCap)
    ));
    // Teto suficiente: a prova existe e é Unsat.
    let mut full = VerticalSession::with_node_cap(100_000);
    full.push(a).unwrap();
    assert!(matches!(full.joint(&[]), JointOutcome::Unsat { .. }));
}

#[test]
fn abstracao_vacua_e_rejeitada() {
    let q = vec![clause2(0, 1, 1, 1)]; // x ∨ y
    let mut s = VerticalSession::new();
    s.push(Abstraction::new(1, vec![unit(0, 1)])).unwrap(); // x (implica q)
    let w = match s.joint(&q) {
        JointOutcome::Sat { witness, .. } => witness,
        other => panic!("esperado Sat, veio {other:?}"),
    };
    assert_eq!(s.reconstruct(&w, &q), Reconstruct::Vague);
    assert!(matches!(
        s.decide(&q, &[]),
        VerticalDecision::Vacuous { .. }
    ));
}

#[test]
fn fronteira_ausente_vira_propose() {
    let q = vec![clause2(0, 1, 1, 1)]; // x ∨ y
    let mut s = VerticalSession::new();
    s.push(Abstraction::new(1, vec![clause2(0, 1, 2, 1)]))
        .unwrap(); // x ∨ z
    match s.decide(&q, &[]) {
        VerticalDecision::Propose { missing, authority } => {
            assert_eq!(missing, vec!["v1".to_string()]);
            assert_eq!(authority, 96); // sem testemunha: quarentena
        }
        other => panic!("esperado Propose, veio {other:?}"),
    }
}

#[test]
fn autoridade_96_120_128_nunca_255() {
    let q = vec![clause2(0, 1, 1, 1)]; // x ∨ y
    let mut s = VerticalSession::new();
    s.push(Abstraction::new(1, vec![clause2(0, 1, 2, 1)]))
        .unwrap(); // x ∨ z
    s.push(Abstraction::new(1, vec![clause2(1, 1, 2, 1)]))
        .unwrap(); // y ∨ z
                   // Reconstrução válida: w satisfaz q, as abstrações não implicam q e x/y foram tocados.
    let one = [Witness::probe("s", "r")];
    let two = [
        Witness::probe("s", "r"),
        Witness::inference(ExpertId::Logic, 7, "s", "r"),
    ];
    let mut auth = |ws: &[Witness]| match s.decide(&q, ws) {
        VerticalDecision::Certified { authority, .. } => authority,
        other => panic!("esperado Certified, veio {other:?}"),
    };
    assert_eq!(auth(&[]), 96);
    assert_eq!(auth(&one), 120);
    assert_eq!(auth(&two), 128);
    assert!(auth(&two) < 255);
}

#[test]
fn orcamento_e_latch() {
    let mut s = VerticalSession::new();
    for i in 0..MAX_ABSTRACTIONS {
        s.push(Abstraction::new(1, vec![unit(i, 1)])).unwrap();
    }
    assert!(s.push(Abstraction::new(1, vec![unit(9, 1)])).is_err());

    // Três contradições provadas -> latch degradado (monotônico).
    let mut c = VerticalSession::new();
    c.push(Abstraction::new(1, vec![unit(0, 1)])).unwrap();
    c.push(Abstraction::new(1, vec![unit(0, -1)])).unwrap();
    for _ in 0..3 {
        assert!(matches!(
            c.decide(&[], &[]),
            VerticalDecision::Refine { .. }
        ));
    }
    assert_eq!(c.latch().mode(), DegradationMode::Degraded);

    // Unknown não é Unsat e não trava na primeira vez.
    let mut u = VerticalSession::with_node_cap(1);
    u.push(Abstraction::new(1, unsat_2var())).unwrap();
    assert_eq!(
        u.decide(&[], &[]),
        VerticalDecision::Abstain { reason: "unknown" }
    );
}

#[test]
fn decomposicao_nao_e_vacua_em_conjunto() {
    // q = x ∨ y; A1 = x ∨ z; A2 = y ∨ ¬z. Juntas implicam q; nenhuma sozinha.
    let q = vec![clause2(0, 1, 1, 1)];
    let mut s = VerticalSession::new();
    s.push(Abstraction::new(1, vec![clause2(0, 1, 2, 1)]))
        .unwrap();
    s.push(Abstraction::new(1, vec![clause2(1, 1, 2, -1)]))
        .unwrap();
    let w = match s.joint(&q) {
        JointOutcome::Sat { witness, .. } => witness,
        other => panic!("esperado Sat, veio {other:?}"),
    };
    // Relaxação: a união implica q -> vácua.
    assert_eq!(s.reconstruct(&w, &q), Reconstruct::Vague);
    // Decomposição: nenhuma parte isolada implica q -> não vácua.
    assert_eq!(
        s.reconstruct_in(&w, &q, ReconstructMode::Decomposition),
        Reconstruct::Ok
    );
}

#[test]
fn determinismo_bit_a_bit() {
    let mut s = VerticalSession::new();
    s.push(Abstraction::new(1, vec![clause2(0, 1, 2, 1)]))
        .unwrap();
    s.push(Abstraction::new(1, vec![clause2(1, -1, 2, 1)]))
        .unwrap();
    let a = s.joint(&[]);
    let b = s.joint(&[]);
    assert_eq!(a, b);
    if let JointOutcome::Sat { digest: da, .. } = a {
        if let JointOutcome::Sat { digest: db, .. } = b {
            assert_eq!(da, db);
        }
    }
}

#[test]
fn lift_rg_compartilha_o_testemunho() {
    // macro M=3 é a maioria de (0,1,2); a pergunta exige M=1 e a=0.
    let link = majority_link(3, &[0, 1, 2]);
    // Exaustivo: as 6 cláusulas valem sse M == maioria(a,b,c).
    for bits in 0..16u8 {
        let w = [
            if bits & 1 != 0 { 1i8 } else { -1 },
            if bits & 2 != 0 { 1 } else { -1 },
            if bits & 4 != 0 { 1 } else { -1 },
            if bits & 8 != 0 { 1 } else { -1 },
        ];
        let maj = i8::from(w[0] + w[1] + w[2] > 0) * 2 - 1;
        let expected = w[3] == maj;
        let got = link.iter().all(|c| {
            (0..c.len()).any(|idx| {
                let (v, s) = c.lit(idx);
                w[v] == s
            })
        });
        assert_eq!(got, expected, "bits={bits:04b} w={w:?}");
    }

    // No laço: macro e micro no MESMO espaço de testemunho.
    let q = vec![unit(3, 1), unit(0, -1)];
    let mut s = VerticalSession::new();
    s.push(Abstraction::new(1, link)).unwrap();
    match s.joint_with_base(&q) {
        JointOutcome::Sat { witness, .. } => {
            assert_eq!(witness[3], 1, "M");
            assert_eq!(witness[0], -1, "a");
            assert_eq!(witness[1], 1, "b");
            assert_eq!(witness[2], 1, "c");
        }
        other => panic!("esperado Sat, veio {other:?}"),
    }
}

#[test]
fn contrato_de_resposta_liga_ao_testemunho() {
    let q: Vec<Clause3> = Vec::new();
    let mut s = VerticalSession::new();
    s.push(Abstraction::new(1, vec![unit(0, 1)])).unwrap();
    let key = VariableKey::new(vec![("a".into(), "b".into())]);
    let claim = |subj: &str, rel: &str, v: &str| {
        Claim::new(
            subj,
            rel,
            v,
            0.9,
            96,
            ExpertId::Memory,
            Provenance::Inferred,
        )
    };

    // Contrato satisfeito -> Certified (sem testemunha: autoridade 96).
    let c = AnswerContract::new(vec![claim("a", "b", "1")], ("z".into(), "w".into()));
    match s.decide_contract(&q, &key, &c, &Eps::discrete(), &[]) {
        VerticalDecision::Certified { authority, .. } => assert_eq!(authority, 96),
        other => panic!("esperado Certified, veio {other:?}"),
    }

    // O alvo já está no testemunho -> abstração vácua.
    let c = AnswerContract::new(vec![claim("a", "b", "1")], ("a".into(), "b".into()));
    assert!(matches!(
        s.decide_contract(&q, &key, &c, &Eps::discrete(), &[]),
        VerticalDecision::Vacuous { .. }
    ));

    // Exigência sem contraparte -> Propose cirúrgico.
    let c = AnswerContract::new(vec![claim("x", "y", "1")], ("z".into(), "w".into()));
    match s.decide_contract(&q, &key, &c, &Eps::discrete(), &[]) {
        VerticalDecision::Propose { missing, .. } => assert_eq!(missing, vec!["x|y".to_string()]),
        other => panic!("esperado Propose, veio {other:?}"),
    }

    // Valor incompatível -> Abstain.
    let c = AnswerContract::new(vec![claim("a", "b", "0")], ("z".into(), "w".into()));
    assert!(matches!(
        s.decide_contract(&q, &key, &c, &Eps::discrete(), &[]),
        VerticalDecision::Abstain {
            reason: "wrong_claim"
        }
    ));

    // Duas cadeias disjuntas -> 128.
    let ws = [
        Witness::probe("s", "r"),
        Witness::inference(ExpertId::Logic, 7, "s", "r"),
    ];
    let c = AnswerContract::new(vec![claim("a", "b", "1")], ("z".into(), "w".into()));
    match s.decide_contract(&q, &key, &c, &Eps::discrete(), &ws) {
        VerticalDecision::Certified { authority, .. } => assert_eq!(authority, 128),
        other => panic!("esperado Certified 128, veio {other:?}"),
    }
}

#[test]
fn lei_aceita_e_transplanta_por_isomorfismo() {
    let good = LawCandidate {
        held_out_err: 0.03,
        active_terms: 3,
        samples: 100,
        residual: 0.10,
    };
    assert!(good.accept().is_ok());
    assert!(good.mdl_bits() < good.raw_bits());
    let bad = LawCandidate {
        held_out_err: 0.05,
        ..good
    };
    assert_eq!(bad.accept(), Err(LawReject::HeldOut));

    let sig = MacroSignature::from_parts([1, 2, 3, 4], 0.5, 0.5);
    let terms = [(0u8, 1.0f64)];
    match transfer(&sig, &sig, &good, &terms) {
        IsoOutcome::Transplanted { authority, .. } => assert!(authority <= 120),
        other => panic!("esperado Transplanted, veio {other:?}"),
    }
    let far = MacroSignature::from_parts([u16::MAX; 4], 0.0, 0.0);
    match transfer(&sig, &far, &good, &terms) {
        IsoOutcome::Rejected { reason, .. } => assert_eq!(reason, IsoReject::DomainTooFar),
        other => panic!("esperado Rejected, veio {other:?}"),
    }
}
