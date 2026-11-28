//! Frente 1 — `ATMS-lite`: identidade canônica, independência de auditoria e
//! retração determinística.
//!
//! 1. **Identidade**: duas descobertas da mesma crença/lei colidem no mesmo
//!    digest (dedup por conteúdo, não por ordem de chegada); ruído abaixo do
//!    quantum não cria crença nova.
//! 2. **Independência**: `≤ 120 → 128` exige **≥ 2 cadeias disjuntas**; duas
//!    sondas do mesmo pedido ou duas inferências da mesma raiz contam como
//!    **uma** testemunha. O rastro `(seed, input_digest, code_digest)` reproduz
//!    a execução.
//! 3. **Retração**: cair uma base axiomática retira transitivamente os
//!    `Inferred` dependentes, preserva `Observed` e o histórico, e **não vaza**
//!    para outro `ScopeId`.

#![cfg(feature = "agent")]

use aether_engine::agent::abd::{sanitize_probe_claim, ABD_PROBE_AUTH_CAP};
use aether_engine::agent::tool::{AUTHORITY_CORROBORATED, AUTHORITY_QUARANTINE};
use aether_engine::agent::{
    claim_digest, corroborate, group_digest, AuditTrace, Claim, ClaimIndex, ExpertId,
    RetractionLedger, Witness, MIN_INDEPENDENT_CHAINS,
};
use aether_engine::core::certificate::Provenance;
use aether_engine::core::knowledge_bridge_f1::ScopeId;
use aether_engine::core::law_acceptance::law_identity_digest;

fn claim(value: &str, authority: u8) -> Claim {
    Claim::new(
        "Brasil",
        "capital",
        value,
        0.9,
        authority,
        ExpertId::Memory,
        Provenance::Observed,
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn frente1_identidade_independencia_e_retracao() {
    let mut report: Vec<String> = Vec::new();

    // ------------------------------------------------------- 1. identidade
    let mut index = ClaimIndex::new();
    assert!(index.insert(&claim("Brasília", 96)));
    // "Dois nós descobrem a mesma coisa": mesma forma canônica, espaços e
    // ruído de f32 diferentes.
    let mut same = claim(" Brasília ", 96);
    same.confidence = 0.9 + 1e-9;
    assert!(!index.insert(&same), "mesma crença = uma linha só");
    assert_eq!(index.len(), 1);
    assert_eq!(index.duplicates(), 1);
    // Autoridade diferente é crença diferente (hipótese ≠ fato corroborado).
    assert!(index.insert(&claim("Brasília", AUTHORITY_CORROBORATED)));
    assert_eq!(index.len(), 2);
    assert_ne!(
        claim_digest(&claim("Brasília", 96)),
        claim_digest(&claim("Rio", 96))
    );
    assert_ne!(
        group_digest("Brasil", "capital"),
        group_digest("Brasil", "moeda")
    );
    report.push(format!(
        "\"claim_digest\":\"{}\"",
        hex(&claim_digest(&claim("Brasília", 96)))
    ));

    // Lei: mesmo digest quando dois nós reportam a mesma equação.
    let law_a = law_identity_digest(&[(2, 0.999_81), (1, -0.249_63)], 128);
    let law_b = law_identity_digest(&[(2, 0.999_84), (1, -0.249_61)], 128);
    assert_eq!(law_a, law_b, "dedup de lei entre nós");
    assert_ne!(law_a, law_identity_digest(&[(2, 0.5)], 128));
    report.push(format!("\"law_digest\":\"{}\"", hex(&law_a)));

    // --------------------------------------------------- 2. independência
    // Sonda: nunca passa de 120, mesmo se o tool devolver 200.
    let mut probe_claim = claim("Brasília", 200);
    assert!(sanitize_probe_claim(&mut probe_claim, ABD_PROBE_AUTH_CAP));
    assert_eq!(probe_claim.authority, ABD_PROBE_AUTH_CAP);
    assert!(probe_claim.authority < AUTHORITY_CORROBORATED);

    // Uma cadeia só: continua hipótese.
    let single = [Witness::probe("Brasil", "capital")];
    assert_eq!(corroborate(probe_claim.authority, &single).authority, 120);

    // Duas sondas do mesmo pedido = mesma testemunha (coalescing).
    let two_probes = [
        Witness::probe("Brasil", "capital"),
        Witness::probe("Brasil", "capital"),
    ];
    let c = corroborate(120, &two_probes);
    assert_eq!(c.chains, 1);
    assert_eq!(c.authority, 120, "duas sondas do mesmo pedido não promovem");

    // Duas inferências da mesma raiz = mesma testemunha.
    let same_root = [
        Witness::inference(ExpertId::Transplant, 7, "Brasil", "capital"),
        Witness::inference(ExpertId::Transplant, 7, "Brasil", "capital"),
    ];
    assert_eq!(corroborate(120, &same_root).authority, 120);

    // Duas cadeias disjuntas: promove a 128.
    let disjoint = [
        Witness::inference(ExpertId::Transplant, 1, "Brasil", "capital"),
        Witness::inference(ExpertId::Logic, 2, "Brasil", "capital"),
        Witness::probe("Brasil", "capital"),
    ];
    let promoted = corroborate(120, &disjoint);
    assert_eq!(promoted.chains, 3);
    assert_eq!(promoted.authority, AUTHORITY_CORROBORATED);
    assert_eq!(MIN_INDEPENDENT_CHAINS, 2);
    // Nunca promove acima de 128 nem rebaixa 200.
    assert_eq!(corroborate(200, &disjoint).authority, 200);
    assert_eq!(corroborate(96, &single).authority, AUTHORITY_QUARANTINE);
    report.push(format!("\"promoted_chains\":{}", promoted.chains));

    // Rastro auditável de execução estocástica.
    let t1 = AuditTrace::new(0xA37E, b"task:fact(Brasil,capital)", b"v0.6.5+abd");
    let t2 = AuditTrace::new(0xA37E, b"task:fact(Brasil,capital)", b"v0.6.5+abd");
    let t3 = AuditTrace::new(0xA37F, b"task:fact(Brasil,capital)", b"v0.6.5+abd");
    assert!(t1.reproduces(&t2), "mesma semente+entrada+código reproduz");
    assert!(!t1.reproduces(&t3), "semente diferente não reproduz");
    report.push(format!("\"replay_key\":\"{}\"", hex(&t1.replay_key())));

    // ------------------------------------------------ 3. retração + escopo
    let scope_a = ScopeId::new(1, 0, 1);
    let scope_b = ScopeId::new(2, 0, 1);
    let d = |b: u8| [b; 32];
    let mut ledger = RetractionLedger::new();
    assert!(ledger.insert(d(1), scope_a, Provenance::Axiomatic, 200, vec![]));
    assert!(ledger.insert(d(2), scope_a, Provenance::Inferred, 120, vec![d(1)]));
    assert!(ledger.insert(d(3), scope_a, Provenance::Inferred, 120, vec![d(2)]));
    assert!(ledger.insert(d(4), scope_a, Provenance::Observed, 96, vec![d(1)]));
    assert!(ledger.insert(d(1), scope_b, Provenance::Axiomatic, 200, vec![]));
    assert!(ledger.insert(d(5), scope_b, Provenance::Inferred, 120, vec![d(1)]));
    let before = ledger.len();

    let r = ledger.retract(scope_a, &d(1));
    assert_eq!(r.retracted, 3, "axioma + inferidos transitivos");
    assert!(!ledger.is_active(scope_a, &d(1)));
    assert!(!ledger.is_active(scope_a, &d(2)));
    assert!(!ledger.is_active(scope_a, &d(3)));
    assert!(
        ledger.is_active(scope_a, &d(4)),
        "observação não é retratada"
    );
    assert_eq!(ledger.len(), before, "histórico append-only não encolhe");
    assert!(ledger.is_active(scope_b, &d(5)), "escopo B intacto");
    assert!(ledger.is_active(scope_b, &d(1)));
    // Reinserir crença retratada não reescreve história.
    assert!(!ledger.insert(d(2), scope_a, Provenance::Inferred, 120, vec![d(1)]));
    assert!(ledger.retract(scope_a, &d(1)).already_inactive);
    report.push(format!(
        "\"retracted\":{},\"active_scope_a\":{},\"history\":{}",
        r.retracted,
        ledger.active_in_scope(scope_a),
        ledger.len()
    ));

    let artifact = format!(
        "{{\"gate\":\"FRENTE1/ATMS-lite\",\"version\":{:?},\"ok\":true,{}}}\n",
        env!("CARGO_PKG_VERSION"),
        report.join(",")
    );
    let _ = std::fs::create_dir_all("target");
    std::fs::write("target/atms_lite_gate.json", &artifact).expect("artefato");
    eprintln!("ATMS-lite: {artifact}");
}
