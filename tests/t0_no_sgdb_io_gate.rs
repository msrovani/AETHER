//! Gate F1: hot path T0 não importa SGDB nem I/O de rede.
//!
//! Complementa `t0_envelope_gate` (0 alloc) com a checklist de
//! `docs/T0_ENVELOPE.md` § Falsificabilidade: persistência/MCP ficam em T1/T2.
//! Varredura estática do módulo do organismo — não promove gate novo de produto.

#![cfg(feature = "m4")]

const HOT_PATH_SOURCES: &[&str] = &[
    "src/simulation/closed_loop_organism.rs",
    "src/simulation/mod.rs",
];

// SGDB/MCP e sockets crus no módulo do organismo. `SocketAddrV4`/`Ipv4Addr`
// podem aparecer como config de nós Kuramoto; I/O real fica em outros módulos
// (spawn/daemon), não via cliente SGDB neste arquivo.
const FORBIDDEN: &[&str] = &[
    "knowledge::sgdb",
    "SgdbClient",
    "SgdbLedger",
    "SgdbConfig",
    "MockTransport",
    "HttpTransport",
    "StdioTransport",
    "TcpStream",
    "TcpListener",
    "UdpSocket",
    "reqwest",
    "ureq",
    "hyper::",
];

#[test]
fn t0_hot_path_forbids_sgdb_and_network_io() {
    for path in HOT_PATH_SOURCES {
        let src = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("ler {path}: {e}"));
        for needle in FORBIDDEN {
            assert!(
                !src.contains(needle),
                "{path} contém `{needle}` — I/O/SGDB no hot path T0 é proibido \
                 (use worker/outbox T1–T2; ver docs/T0_ENVELOPE.md e SGDB_INTEGRATION.md)"
            );
        }
    }
}

#[test]
fn t0_step_into_docs_still_zero_alloc_contract() {
    // Âncora documental: o gate de alocação continua sendo a prova dinâmica.
    let envelope = std::fs::read_to_string("docs/T0_ENVELOPE.md")
        .expect("docs/T0_ENVELOPE.md");
    assert!(
        envelope.contains("Falsificabilidade do hot path"),
        "checklist F1 ausente em T0_ENVELOPE.md"
    );
    assert!(
        envelope.contains("t0_envelope_gate"),
        "T0_ENVELOPE deve citar t0_envelope_gate"
    );
}
