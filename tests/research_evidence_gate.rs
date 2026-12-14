//! Gate do sink de evidência de pesquisa:
//! quarentena (`<= 120`), TTL, anti-LWW (`contradicts`) e isolamento de escopo.
//! Com `--features api`, prova também o step HTTP `research` ponta a ponta
//! usando um script fixture (sem rede).

#![cfg(feature = "agent")]

use aether_engine::agent::research_evidence::{
    persist_evidence, ResearchEvidence, EVIDENCE_TTL_MS,
};
use aether_engine::agent::{Claim, ExpertId};
use aether_engine::core::certificate::Provenance;
use aether_engine::core::knowledge_bridge_f1::ScopeId;
use aether_engine::knowledge::sgdb::{MockTransport, SgdbClient, SgdbConfig};

fn claim(value: &str, authority: u8) -> Claim {
    Claim::new(
        "teoria das cordas",
        "research.verdict",
        value,
        0.6,
        authority,
        ExpertId::Memory,
        Provenance::Inferred,
    )
}

#[test]
fn evidencia_em_quarentena_com_ttl_e_anti_lww() {
    let scope = ScopeId::new(1, 0, 1);
    let mut client = SgdbClient::new(MockTransport::new(), SgdbConfig::default());
    client.transport_mut().set_now(1_000);

    let open = ResearchEvidence::from_claims(None, &[claim("open", 80)]).expect("ev");
    assert_eq!(open.authority, 80);
    let r1 = persist_evidence(&mut client, scope, &open, Some(500), 1).expect("persiste");
    assert_eq!(r1.stored, 1);
    assert_eq!(r1.max_authority, 80);
    assert_eq!(
        client
            .recall_text(scope, "teoria", 8)
            .expect("recall")
            .len(),
        1
    );

    // Veredito divergente coexiste e vira `contradicts`.
    let settled = ResearchEvidence::from_claims(None, &[claim("settled", 100)]).expect("ev2");
    let r2 = persist_evidence(&mut client, scope, &settled, Some(EVIDENCE_TTL_MS), 2).expect("p2");
    assert_eq!(r2.contradicts, 1, "elo contradicts nao registrado");
    assert_eq!(
        client
            .recall_text(scope, "teoria", 8)
            .expect("recall2")
            .len(),
        2,
        "anti-LWW: as duas evidencias ficam"
    );

    // Autoridade 255 vinda do texto é capada em 120.
    let high = ResearchEvidence::from_claims(None, &[claim("open", 255)]).expect("ev3");
    assert_eq!(high.authority, 120);

    // Escopo não vaza.
    assert!(client
        .recall_text(ScopeId::new(2, 0, 0), "teoria", 8)
        .expect("r3")
        .is_empty());

    // TTL: a primeira evidência (500 ms) expira; a segunda (30 dias) fica.
    client.transport_mut().set_now(2_000);
    let left = client.recall_text(scope, "teoria", 8).expect("r4");
    assert_eq!(left.len(), 1);
    assert!(
        left[0].text.contains("\"verdict\":\"settled\""),
        "sobrou a evidencia errada: {}",
        left[0].text
    );
}

#[cfg(feature = "api")]
#[test]
fn step_http_research_grava_evidencia() {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    use aether_engine::api::{self, json::Json, ApiConfig};

    let _lock = aether_engine::test_env::env_test_lock();
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/research_stub.py");
    std::env::set_var("AETHER_RESEARCH_NETWORK", "1");
    std::env::set_var("AETHER_RESEARCH_SCRIPT", &script);

    let listener = api::bind("127.0.0.1:0".parse().unwrap()).expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        let _ = api::serve_listener(
            listener,
            ApiConfig {
                threads: 1,
                sgdb: Some("mock".into()),
                ..ApiConfig::default()
            },
        );
    });
    let body = r#"{"steps":[{"kind":"research","query":"teoria das cordas"}],"budget":{"max_steps":2,"max_ms":60000,"max_tokens":0}}"#;
    let mut stream = TcpStream::connect(addr).expect("connect");
    let req = format!(
        "POST /v1/aether/agent HTTP/1.1\r\nhost: localhost\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).expect("write");
    let mut resp = String::new();
    stream.read_to_string(&mut resp).expect("read");
    std::env::remove_var("AETHER_RESEARCH_NETWORK");
    std::env::remove_var("AETHER_RESEARCH_SCRIPT");

    let (head, payload) = resp.split_once("\r\n\r\n").expect("separador");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let doc = Json::parse(payload).expect("json");
    let evidence = doc.get("research_evidence").expect("research_evidence");
    assert_eq!(
        evidence.get("stored").and_then(Json::as_u64),
        Some(1),
        "evidencia nao persistida: {payload}"
    );
    assert!(
        evidence
            .get("max_authority")
            .and_then(Json::as_u64)
            .unwrap_or(255)
            <= 120
    );
}
