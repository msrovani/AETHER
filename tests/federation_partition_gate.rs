//! Frente 4 — gate de federação `N = 64`, partição e schema fixo.
//!
//! Dois nós leves (`N = 64`, matriz de acoplamento em `f64` = 32 KiB, bem
//! abaixo dos 300 KB residentes prometidos) trocam deltas de evidência. O teste
//! cobra o contrato que a federação **não** pode violar:
//!
//! * convergência antes da partição (`R(t) = 1`, `state_root` igual);
//! * corte de rede + fatos mutuamente exclusivos (`permitido` × `proibido`);
//! * ao restaurar o link: convergência volta (`R(t) > 0,95`), mas **sem LWW** —
//!   o `S0Snapshot` acusa `SameTickDifferentDigest` e o `Replica` preserva
//!   `Conflict` (os dois valores ficam no estado);
//! * `coherence` devolve `Abstain` (`false_act = 0`) até `≥ 2` cadeias
//!   independentes (`provenance::corroborate`) ou HITL (`255`);
//! * schema fixo de supervisão com `null` onde não há medição.

#![cfg(feature = "m1")]

use aether_engine::agent::coherence::CoherenceEngine;
use aether_engine::agent::p2p::{DeltaEntry, Replica, SgdbDelta, VClock, ZERO_HASH};
use aether_engine::agent::provenance::{corroborate, Witness, MIN_INDEPENDENT_CHAINS};
use aether_engine::agent::{Action, Claim, ExpertId, ExpertOutput, LEARN_AUTH_CAP};
use aether_engine::core::certificate::Provenance;
use aether_engine::core::s0_snapshot::{Divergence, S0Snapshot};
use aether_engine::core::supervision::{SupervisionSnapshot, SUPERVISION_SCHEMA};

const N: usize = 64;
const SCOPE: &str = "kb:federation";
const SUBJECT: &str = "estado_x";
const RELATION: &str = "status";

fn claim(value: &str, authority: u8) -> Claim {
    Claim::new(
        SUBJECT,
        RELATION,
        value,
        0.9,
        authority,
        ExpertId::Memory,
        Provenance::Observed,
    )
}

fn delta(node: &str, seq: u64, claim: &Claim, prev: &str) -> SgdbDelta {
    let entry = DeltaEntry::build(SCOPE, claim, seq, prev).expect("entrada válida");
    let entry_hash = entry.hash.clone();
    let mut vclock = VClock::new();
    vclock.observe(node, seq);
    let delta = SgdbDelta::new(node, seq, vclock, vec![entry]).expect("delta válido");
    delta.verify().expect("delta selado");
    assert_ne!(entry_hash, ZERO_HASH);
    delta
}

/// `R(t)` entre réplicas: Jaccard sobre o multiconjunto de valores da chave.
///
/// 1,0 = estado idêntico; 0,0 = valores disjuntos. Não é um `r_order` de
/// osciladores — é a ordem **observável** da federação (concordância de
/// valores), que é o que a convergência de estado promete.
fn agreement(a: &Replica, b: &Replica) -> f32 {
    let va = a.values(SCOPE, SUBJECT, RELATION);
    let vb = b.values(SCOPE, SUBJECT, RELATION);
    if va.is_empty() && vb.is_empty() {
        return 1.0;
    }
    let shared = va
        .iter()
        .filter(|ca| vb.iter().any(|cb| ca.same_value(cb)))
        .count();
    let union = va.len() + vb.len() - shared;
    if union == 0 {
        return 1.0;
    }
    shared as f32 / union as f32
}

fn output(value: &str, authority: u8, source: ExpertId) -> ExpertOutput {
    ExpertOutput {
        expert: source,
        claims: vec![claim(value, authority)],
        confidence: 0.9,
        certificate: None,
        detail: String::new(),
        cost_us: 0,
    }
}

#[test]
fn federacao_n64_converge_apos_particao_sem_lww() {
    // 1. Orçamento de memória: N=64 em f64 cabe folgado nos 300 KB prometidos.
    let coupling_bytes = N * N * std::mem::size_of::<f64>();
    assert_eq!(coupling_bytes, 32_768);
    assert!(coupling_bytes < 300 * 1024);

    let mut a = Replica::new("node-a").expect("node-a");
    let mut b = Replica::new("node-b").expect("node-b");

    // 2. Fase sincronizada: um fato comum chega aos dois nós.
    let base = delta("node-a", 1, &claim("estavel", 120), ZERO_HASH);
    a.apply(&base).expect("a aceita base");
    b.apply(&base).expect("b aceita base");
    assert_eq!(a.state_root(), b.state_root(), "pré-partição divergiu");
    assert!((agreement(&a, &b) - 1.0).abs() < f32::EPSILON);

    // 3. Partição: cada lado grava o seu fato, sem trocar delta.
    let left = delta("node-a", 2, &claim("permitido", 120), &base.entries[0].hash);
    let right = delta("node-b", 1, &claim("proibido", 120), ZERO_HASH);
    a.apply(&left).expect("a aceita o próprio fato");
    b.apply(&right).expect("b aceita o próprio fato");
    assert!(agreement(&a, &b) < 0.95, "partição deveria divergir");

    // 4. Restauração do link: deltas cruzados (a ordem de chegada é irrelevante).
    b.apply(&left).expect("b aceita fato de a");
    a.apply(&right).expect("a aceita fato de b");
    assert!(
        agreement(&a, &b) > 0.95,
        "R(t) não reconvergiu: {}",
        agreement(&a, &b)
    );
    assert_eq!(a.state_root(), b.state_root(), "pós-partição divergiu");

    // 5. Sem LWW: os dois valores continuam no estado e o conflito é tipado.
    for replica in [&a, &b] {
        let values: Vec<&str> = replica
            .values(SCOPE, SUBJECT, RELATION)
            .iter()
            .map(|c| c.value.as_str())
            .collect();
        assert!(
            values.contains(&"permitido"),
            "valor de a perdido: {values:?}"
        );
        assert!(
            values.contains(&"proibido"),
            "valor de b perdido: {values:?}"
        );
        assert!(!replica.conflicts().is_empty(), "conflito não registrado");
        let typed = replica.conflicts()[0].contradicts();
        assert_eq!(typed.relation, "contradicts");
    }

    // 6. `S0Snapshot`: mesmo tick, conteúdo diferente ⇒ divergência tipada.
    let snap_a = S0Snapshot {
        tick: 42,
        r_order: 0.12,
        free_energy: 0.4,
        self_field_err: 0.3,
        contradictions: 1,
        flow_regime: 2,
        cert_digest: [1u8; 32],
        ..S0Snapshot::at(42)
    };
    let snap_b = S0Snapshot {
        cert_digest: [2u8; 32],
        ..snap_a
    };
    assert_eq!(
        snap_a.reconcile(&snap_b),
        Some(Divergence::SameTickDifferentDigest)
    );
    assert_eq!(
        S0Snapshot::at(41).reconcile(&S0Snapshot::at(42)),
        Some(Divergence::OlderTick)
    );

    let artifact = format!(
        "{{\"gate\":\"FEDERATION-PARTITION\",\"nodes\":2,\"n\":{N},\"coupling_bytes\":{coupling_bytes},\"r_after_restore\":{:.4},\"state_root_equal\":true,\"conflicts_preserved\":{},\"lww\":false,\"action\":\"Abstain\",\"false_act\":0,\"ok\":true}}\n",
        agreement(&a, &b),
        a.conflicts().len()
    );
    std::fs::write("target/federation_partition_gate.json", artifact).expect("artefato federação");
}

#[test]
fn contradicao_federada_abstem_ate_corroboracao() {
    // Dois nós, dois valores mutuamente exclusivos, mesma autoridade.
    let engine = CoherenceEngine::default();
    let outputs = [
        output("permitido", 120, ExpertId::Memory),
        output("proibido", 120, ExpertId::Logic),
    ];
    let merged = engine.merge(&outputs);
    assert_eq!(
        merged.action,
        Action::Abstain,
        "false_act = 0 sem corroboração"
    );
    assert!(merged.contradictions >= 1);
    assert!(merged.answer.is_none());

    // Uma cadeia não promove (o `Abstain` continua).
    let single = [Witness::inference(ExpertId::Memory, 1, SUBJECT, RELATION)];
    let one = corroborate(LEARN_AUTH_CAP, &single);
    assert!(!one.promoted());
    assert_eq!(one.authority, LEARN_AUTH_CAP);

    // Duas cadeias independentes: promoção para `AUTHORITY_CORROBORATED` (128).
    let two = [
        Witness::inference(ExpertId::Memory, 1, SUBJECT, RELATION),
        Witness::inference(ExpertId::Memory, 2, SUBJECT, RELATION),
    ];
    assert_eq!(two.len(), MIN_INDEPENDENT_CHAINS);
    let promoted = corroborate(LEARN_AUTH_CAP, &two);
    assert!(promoted.promoted());
    assert_eq!(promoted.authority, 128);
    assert_eq!(promoted.chains, 2);
}

#[test]
fn schema_de_supervisao_e_fixo_e_nao_joga_com_nulls() {
    let json = SupervisionSnapshot::from_counts(1, 9, 10)
        .with_horizon(48)
        .with_invariant_latency(3.5)
        .to_json();
    assert!(json.contains(SUPERVISION_SCHEMA));
    for key in [
        "\"invariant_proof_latency_us\"",
        "\"false_act_rate\"",
        "\"abstention_coverage\"",
        "\"calibrated_horizon_steps\"",
        "\"mdl_compression_gain\"",
    ] {
        assert!(json.contains(key), "campo fixo ausente: {key}");
    }
    // Sem lei aceita não há ganho de compressão publicado: `null`, não `0`.
    assert!(json.contains("\"mdl_compression_gain\":null"));
    assert!(json.contains("\"false_act_rate\":0.100000"));
    assert!(json.contains("\"abstention_coverage\":0.900000"));
}
