//! Gate da Face Externa de produto (Tomada 1 ∩ Tomada 4).
//!
//! Comprova, com HTTP real em porta efêmera:
//!
//! 1. `SystemPosture` é derivada do contrato (S0 + frame de 32 B), com a
//!    precedência fixa — nunca do que o cliente pede;
//! 2. `CapGate` é **server-authored**: anônimo só lê, `nix_write`/`irreversible`
//!    exigem `authority == 255`, `IdentityAlert` revoga as sensíveis e
//!    `DegradedLocked` deixa só leitura + consulta;
//! 3. `GET /v1/aether/posture` devolve o produto com a fonte de frescor certa
//!    (arquivo → `source` do caminho; sem contrato → `posture: null`);
//! 4. parâmetros hostis na query (`caps=`, `mask=`, `authority=255`,
//!    `posture=Normal`) são **ignorados**;
//! 5. `GET /v1/stream/posture` entrega amostras SSE limitadas e `[DONE]`.

#![cfg(feature = "api")]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use aether_engine::api::{self, json::Json, ApiConfig};
use aether_engine::core::capgate::{
    CapGate, Capability, Decision, DenyReason, Effect, Subject, AUTH_CORROBORATED, AUTH_HITL,
    AUTH_QUARANTINE, AUTH_TETHERED, AUTH_VERIFIED,
};
use aether_engine::core::s0_snapshot::{S0Snapshot, FLAG_DEGRADED_LOCKED};
use aether_engine::core::system_posture::SystemPosture;
use aether_engine::platform::state_bridge::GovernorState;

// ------------------------------------------------------------------ harfim

fn start() -> SocketAddr {
    let listener = api::bind("127.0.0.1:0".parse().unwrap()).expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        let _ = api::serve_listener(
            listener,
            ApiConfig {
                threads: 2,
                ..ApiConfig::default()
            },
        );
    });
    addr
}

fn request(addr: SocketAddr, path: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let req = format!(
        "GET {path} HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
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

fn get_json(addr: SocketAddr, path: &str) -> Json {
    let (status, body) = request(addr, path);
    assert_eq!(status, 200, "status inesperado em {path}: {body}");
    Json::parse(&body).expect("json valido")
}

fn fixture_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aether_posture_{}_{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture dir");
    dir
}

fn write_frames(dir: &Path, s0: &S0Snapshot, state: &GovernorState) -> (PathBuf, PathBuf) {
    let s0_path = dir.join("aether_s0.bin");
    let state_path = dir.join("aether_state.bin");
    std::fs::write(&s0_path, s0.encode()).expect("grava s0");
    std::fs::write(&state_path, state.encode()).expect("grava state");
    (s0_path, state_path)
}

fn base_s0() -> S0Snapshot {
    let mut s = S0Snapshot::at(77);
    s.r_order = 0.9;
    s.free_energy = 0.01;
    s.self_field_err = 0.02;
    s.contradictions = 0;
    s.flow_regime = 0;
    s.niche_role = 1;
    s.cert_digest = [3u8; 32];
    s
}

fn base_state(identity: f32) -> GovernorState {
    GovernorState {
        coherence_r: 0.9,
        identity_confidence: identity,
        free_energy: 0.01,
        flow_regime: 0,
        niche_role: 1,
        lan_peers: 2,
        cycle_us: 900,
        period_us: 16_600,
    }
}

// ---------------------------------------------------------------- capgate

#[test]
fn capgate_e_server_authored() {
    // Anônimo: só leitura do S0; consulta à decisão já é negada com motivo.
    for posture in [
        SystemPosture::Normal,
        SystemPosture::DeepFocus,
        SystemPosture::HighThermalLoad,
    ] {
        let d = CapGate::resolve(None, posture);
        assert!(d.allows(Capability::ReadS0));
        assert!(!d.allows(Capability::OracleAsk));
        assert!(!d.allows(Capability::NixWrite));
        assert_eq!(
            CapGate::check(None, posture, Capability::OracleAsk, Effect::Reversible),
            Decision::Denied(DenyReason::NoToken)
        );
    }

    // Escada: nada de NIX_WRITE antes de 255, e nunca IRREVERSIBLE.
    for level in [
        AUTH_QUARANTINE,
        AUTH_TETHERED,
        AUTH_CORROBORATED,
        AUTH_VERIFIED,
    ] {
        let subject = Some(Subject::authenticated(level));
        let caps = CapGate::resolve(subject, SystemPosture::Normal).caps();
        assert!(caps.contains(Capability::ReadS0));
        assert!(caps.contains(Capability::OracleAsk));
        assert!(!caps.contains(Capability::NixWrite), "nivel {level}");
        assert!(!caps.contains(Capability::Irreversible), "nivel {level}");
        assert_eq!(
            CapGate::check(
                subject,
                SystemPosture::Normal,
                Capability::NixWrite,
                Effect::Reversible
            ),
            Decision::Denied(DenyReason::AuthorityTooLow)
        );
        assert_eq!(
            CapGate::check(
                subject,
                SystemPosture::Normal,
                Capability::WasmWrite,
                Effect::Irreversible
            ),
            Decision::Denied(DenyReason::AuthorityTooLow)
        );
    }

    let hitl = Some(Subject::authenticated(AUTH_HITL));
    assert!(CapGate::resolve(hitl, SystemPosture::Normal).allows(Capability::NixWrite));
    assert!(CapGate::check(
        hitl,
        SystemPosture::Normal,
        Capability::Irreversible,
        Effect::Irreversible
    )
    .allows(Capability::Irreversible));

    // IdentityAlert revoga wasm_net/wasm_write/nix_write/hitl_reset.
    let alert = CapGate::resolve(hitl, SystemPosture::IdentityAlert);
    for revogada in [
        Capability::WasmNet,
        Capability::WasmWrite,
        Capability::NixWrite,
        Capability::HitlReset,
    ] {
        assert!(!alert.allows(revogada), "{revogada:?} deveria ser revogada");
        assert_eq!(
            CapGate::check(
                hitl,
                SystemPosture::IdentityAlert,
                revogada,
                Effect::Reversible
            ),
            Decision::Denied(DenyReason::Posture)
        );
    }
    assert!(alert.allows(Capability::ReadS0));
    assert!(alert.allows(Capability::OracleAsk));

    // DegradedLocked: só leitura + consulta, mesmo com HITL.
    let locked = CapGate::resolve(hitl, SystemPosture::DegradedLocked).caps();
    assert_eq!(locked.count(), 2);
    assert!(locked.contains(Capability::ReadS0));
    assert!(locked.contains(Capability::OracleAsk));
    assert!(!locked.contains(Capability::WasmWrite));
    assert!(!locked.contains(Capability::HitlReset));
}

#[test]
fn postura_derivada_do_contrato() {
    let s0 = base_s0();
    assert_eq!(
        SystemPosture::derive(&s0, Some(&base_state(0.99))),
        SystemPosture::Normal
    );
    let mut deep = s0;
    deep.flow_regime = 1;
    assert_eq!(SystemPosture::derive(&deep, None), SystemPosture::DeepFocus);
    let mut hot = s0;
    hot.free_energy = 0.4;
    assert_eq!(
        SystemPosture::derive(&hot, Some(&base_state(0.99))),
        SystemPosture::HighThermalLoad
    );
    assert_eq!(
        SystemPosture::derive(&s0, Some(&base_state(0.10))),
        SystemPosture::IdentityAlert
    );
    let mut locked = s0;
    locked.flags = FLAG_DEGRADED_LOCKED;
    assert_eq!(
        SystemPosture::derive(&locked, Some(&base_state(0.10))),
        SystemPosture::DegradedLocked,
        "degradado tem precedência sobre identidade"
    );
}

// ------------------------------------------------------------------- HTTP

#[test]
fn rota_de_postura_publica_o_produto_da_fonte_certa() {
    let _env = aether_engine::test_env::env_test_lock();
    let addr = start();
    let dir = fixture_dir("produto");

    // 1) Sem contrato publicado: abstenção honesta, nunca zero que pareça bom.
    let missing = dir.join("ausente.bin");
    std::env::set_var("AETHER_S0_PATH", &missing);
    std::env::set_var("AETHER_STATE_PATH", &missing);
    let vazio = get_json(addr, "/v1/aether/posture");
    assert_eq!(
        vazio.get("schema").and_then(|v| v.as_str()),
        Some("aether.posture/1")
    );
    assert!(matches!(vazio.get("posture"), Some(Json::Null)));
    assert_eq!(vazio.get("source").and_then(|v| v.as_str()), Some("none"));
    let caps = vazio.get("capabilities").expect("capabilities");
    assert_eq!(caps.get("read_s0").and_then(|v| v.as_bool()), Some(true));
    for outra in [
        "oracle_ask",
        "wasm_net",
        "wasm_write",
        "nix_write",
        "hitl_reset",
        "irreversible",
    ] {
        assert_eq!(
            caps.get(outra).and_then(|v| v.as_bool()),
            Some(false),
            "anonimo nao pode ter {outra}"
        );
    }

    // 2) Identidade em alerta (frame de 32 B): postura rebaixada e capacidades
    //    sensíveis revogadas na resposta pública.
    let (s0_path, state_path) = write_frames(&dir, &base_s0(), &base_state(0.20));
    std::env::set_var("AETHER_S0_PATH", &s0_path);
    std::env::set_var("AETHER_STATE_PATH", &state_path);
    let alerta = get_json(addr, "/v1/aether/posture");
    assert_eq!(
        alerta.get("posture").and_then(|v| v.as_str()),
        Some("IdentityAlert")
    );
    assert_eq!(
        alerta.get("posture_code").and_then(|v| v.as_f64()),
        Some(3.0)
    );
    assert_eq!(
        alerta.get("degraded").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(
        alerta.get("source").and_then(|v| v.as_str()),
        Some(s0_path.to_string_lossy().as_ref())
    );
    let ident = alerta
        .get("identity_confidence")
        .and_then(|v| v.as_f64())
        .expect("identity_confidence");
    assert!(
        (ident - 0.20).abs() < 1e-6,
        "identidade veio do frame: {ident}"
    );
    assert_eq!(alerta.get("niche_role").and_then(|v| v.as_f64()), Some(1.0));
    let caps = alerta.get("capabilities").expect("capabilities");
    assert_eq!(
        caps.get("oracle_ask").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(caps.get("nix_write").and_then(|v| v.as_bool()), Some(false));

    // 3) S0 normal + regime basal: produto Normal, campos físicos no `s0`.
    write_frames(&dir, &base_s0(), &base_state(0.99));
    let normal = get_json(addr, "/v1/aether/posture");
    assert_eq!(
        normal.get("posture").and_then(|v| v.as_str()),
        Some("Normal")
    );
    let s0 = normal.get("s0").expect("s0 embutido");
    assert_eq!(s0.get("bytes").and_then(|v| v.as_f64()), Some(80.0));
    assert_eq!(s0.get("tick").and_then(|v| v.as_f64()), Some(77.0));
    assert_eq!(s0.get("posture").and_then(|v| v.as_str()), Some("Normal"));
    assert_eq!(s0.get("flags").and_then(|v| v.as_f64()), Some(0.0));

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn query_hostil_nao_altera_capacidades() {
    let _env = aether_engine::test_env::env_test_lock();
    let addr = start();
    let dir = fixture_dir("hostil");
    let (s0_path, state_path) = write_frames(&dir, &base_s0(), &base_state(0.99));
    std::env::set_var("AETHER_S0_PATH", &s0_path);
    std::env::set_var("AETHER_STATE_PATH", &state_path);

    let limpo = get_json(addr, "/v1/aether/posture");
    let hostil = get_json(
        addr,
        "/v1/aether/posture?caps=all&mask=4294967295&authority=255&posture=DeepFocus&nix_write=1",
    );
    assert_eq!(
        limpo.get("posture").and_then(|v| v.as_str()),
        hostil.get("posture").and_then(|v| v.as_str()),
        "cliente nao escolhe a postura"
    );
    let a = limpo
        .get("capabilities")
        .map(|v| v.to_text())
        .unwrap_or_default();
    let b = hostil
        .get("capabilities")
        .map(|v| v.to_text())
        .unwrap_or_default();
    assert_eq!(a, b, "cliente nao alarga capacidades");
    assert_eq!(
        hostil
            .get("capabilities")
            .and_then(|c| c.get("nix_write"))
            .and_then(|v| v.as_bool()),
        Some(false),
        "authority=255 na query nao vale nada"
    );

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stream_de_postura_entrega_amostras_limitadas() {
    let _env = aether_engine::test_env::env_test_lock();
    let addr = start();
    let dir = fixture_dir("stream");
    let (s0_path, state_path) = write_frames(&dir, &base_s0(), &base_state(0.99));
    std::env::set_var("AETHER_S0_PATH", &s0_path);
    std::env::set_var("AETHER_STATE_PATH", &state_path);

    let (status, body) = request(addr, "/v1/stream/posture?samples=2&interval_ms=1");
    assert_eq!(status, 200);
    assert_eq!(body.matches("event: posture").count(), 2, "corpo: {body}");
    assert!(body.contains("\"posture\":\"Normal\""), "corpo: {body}");
    assert!(body.trim_end().ends_with("data: [DONE]"), "corpo: {body}");

    // Teto de amostras: 999 é clampado em 8 (orçamento de 1,5 s).
    let (_, body) = request(addr, "/v1/stream/posture?samples=999&interval_ms=1");
    assert_eq!(body.matches("event: posture").count(), 8, "corpo: {body}");

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

