//! Gate do X2: assinatura Ed25519 in-process do recibo v2.
//!
//! Só roda com `--features "api crypto"`. Prova o round-trip assinar/verificar,
//! que mensagem adulterada não verifica e (V-05) que `receipt_v2` concorrente
//! produz nonces/canônicos/assinaturas únicos e válidos no Unix e no Windows.

#![cfg(all(feature = "api", feature = "crypto"))]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aether_engine::api::receipt::{der_to_pem, sign, verify};
use aether_engine::api::{self, json::Json, ApiConfig};
use aether_engine::core::s0_snapshot::S0Snapshot;
use aether_engine::platform::state_bridge::GovernorState;
use ed25519_dalek::pkcs8::EncodePrivateKey;
use ed25519_dalek::SigningKey;

#[test]
fn assina_e_verifica_in_process() {
    let key = SigningKey::from_bytes(&[7u8; 32]);
    let der = key.to_pkcs8_der().expect("der pkcs8");
    let pem = der_to_pem(der.as_bytes());
    let path = std::env::temp_dir().join(format!("aether_x2_key_{}.pem", std::process::id()));
    std::fs::write(&path, pem).expect("chave");
    let message = b"aether.receipt/2|42|Normal|abc|none|Act|true|120|1|2";
    let signature = sign(path.to_str().expect("utf8"), message).expect("assinatura");
    let public = key.verifying_key().to_bytes();
    assert!(verify(&public, message, &signature), "assinatura valida");
    assert!(
        !verify(&public, b"outra mensagem", &signature),
        "adulterada"
    );
    assert!(sign(path.to_str().expect("utf8"), message).is_some());
    let _ = std::fs::remove_file(&path);
}

fn post_hitl(addr: SocketAddr, path: &str, body: &str, hitl: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let req = format!(
        "POST {path} HTTP/1.1\r\nhost: localhost\r\ncontent-type: application/json\r\nx-aether-hitl: {hitl}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).expect("write");
    let mut resp = String::new();
    s.read_to_string(&mut resp).expect("read");
    let (head, payload) = resp.split_once("\r\n\r\n").expect("separador http");
    let status: u16 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .expect("status");
    (status, payload.to_string())
}

#[test]
fn receipt_v2_concorrente_nonces_e_assinaturas_unicos() {
    let _env = aether_engine::test_env::env_test_lock();
    let key = SigningKey::from_bytes(&[9u8; 32]);
    let pem = der_to_pem(key.to_pkcs8_der().expect("der").as_bytes());
    let key_path =
        std::env::temp_dir().join(format!("aether_x2_concurrent_{}.pem", std::process::id()));
    std::fs::write(&key_path, pem).expect("chave");
    std::env::set_var("AETHER_HITL_SIGNING_KEY", &key_path);

    let dir = std::env::temp_dir().join(format!("aether_x2_verdict_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let mut s0 = S0Snapshot::at(77);
    s0.r_order = 0.9;
    s0.free_energy = 0.01;
    s0.self_field_err = 0.02;
    s0.cert_digest = [0xabu8; 32];
    let state = GovernorState {
        coherence_r: 0.9,
        identity_confidence: 0.99,
        free_energy: 0.01,
        flow_regime: 0,
        niche_role: 1,
        lan_peers: 2,
        cycle_us: 900,
        period_us: 16_600,
    };
    std::fs::write(dir.join("aether_s0.bin"), s0.encode()).expect("s0");
    std::fs::write(dir.join("aether_state.bin"), state.encode()).expect("state");
    std::env::set_var("AETHER_S0_PATH", dir.join("aether_s0.bin"));
    std::env::set_var("AETHER_STATE_PATH", dir.join("aether_state.bin"));

    let listener = api::bind("127.0.0.1:0".parse().unwrap()).expect("bind");
    let addr = listener.local_addr().expect("addr");
    let cfg = ApiConfig {
        threads: 4,
        hitl_token: Some("gate-hitl-v05".into()),
        ..ApiConfig::default()
    };
    std::thread::spawn(move || {
        let _ = api::serve_listener(listener, cfg);
    });

    let body = r#"{"kind":"action","authority":255,"cert_digest":"abababababababababababababababababababababababababababababababab"}"#;
    let seen = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let mut handles = Vec::new();
    for _ in 0..12 {
        let seen = Arc::clone(&seen);
        handles.push(std::thread::spawn(move || {
            let (st, resp) = post_hitl(addr, "/v1/aether/verdict", body, "gate-hitl-v05");
            assert_eq!(st, 200, "{resp}");
            let doc = Json::parse(&resp).expect("json");
            let canonical = doc
                .get("receipt_canonical")
                .and_then(Json::as_str)
                .expect("receipt_canonical")
                .to_string();
            let sig = doc
                .get("receipt_sig")
                .and_then(Json::as_str)
                .expect("receipt_sig")
                .to_string();
            seen.lock().unwrap().push((canonical, sig));
        }));
    }
    for h in handles {
        h.join().expect("thread");
    }
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 12);
    let public = key.verifying_key().to_bytes();
    let mut canonicals = std::collections::HashSet::new();
    let mut sigs = std::collections::HashSet::new();
    for (canonical, sig) in &seen {
        assert!(
            canonical.contains("aether.receipt/2|"),
            "canonical inesperado: {canonical}"
        );
        assert!(
            verify(&public, canonical.as_bytes(), sig),
            "assinatura inválida para {canonical}"
        );
        assert!(
            canonicals.insert(canonical.clone()),
            "nonce/canônico repetido"
        );
        assert!(sigs.insert(sig.clone()), "assinatura repetida");
    }

    std::env::remove_var("AETHER_HITL_SIGNING_KEY");
    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_file(&key_path);
    let _ = std::fs::remove_dir_all(&dir);
}
