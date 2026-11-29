//! Gate do veredito 2D da borda (`Act | Cite | Propose | Abstain`).
//!
//! Comprova, com HTTP real em porta efêmera, o que o `nosd` pode confiar:
//!
//! 1. sem `S0Snapshot` publicado não há propriocepção → `Abstain` com
//!    `posture: null` (o AETHER não assina postura que não mediu);
//! 2. a escada de autoridade decide: 200/255 agem em efeito reversível,
//!    irreversível só com 255 (128 e 200 propõem HITL), 96/120 propõem
//!    (quarentena), consulta sempre cita;
//! 3. certificado ausente ou com violações → abstenção; latch epistêmico
//!    (streak ≥ 3 ou `degraded`) trava atuação e só HITL reabre como
//!    `Propose`;
//! 4. a postura vem do contrato (S0 + frame de 32 B), nunca da query/corpo:
//!    `IdentityAlert` veta atuação mesmo com `authority: 255` declarada;
//! 5. corpo inválido é 400 explícito — campo de tipo errado não vira default.

#![cfg(feature = "api")]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use aether_engine::api::{self, json::Json, ApiConfig};
use aether_engine::core::s0_snapshot::S0Snapshot;
use aether_engine::platform::state_bridge::GovernorState;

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

fn post(addr: SocketAddr, path: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let req = format!(
        "POST {path} HTTP/1.1\r\nhost: localhost\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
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

fn verdict(addr: SocketAddr, path: &str, body: &str) -> Json {
    let (status, resp) = post(addr, path, body);
    assert_eq!(status, 200, "status inesperado em {path}: {resp}");
    Json::parse(&resp).expect("json valido")
}

fn field(j: &Json, key: &str) -> String {
    j.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("<ausente>")
        .to_string()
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

fn write_frames(dir: &Path, s0: &S0Snapshot, state: &GovernorState) {
    std::fs::write(dir.join("aether_s0.bin"), s0.encode()).expect("grava s0");
    std::fs::write(dir.join("aether_state.bin"), state.encode()).expect("grava state");
}

#[test]
fn veredito_2d_usa_postura_do_arquivo_e_nao_do_corpo() {
    let _env = aether_engine::test_env::env_test_lock();
    let addr = start();
    let dir = std::env::temp_dir().join(format!("aether_verdict_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture dir");
    let digest = "ab".repeat(32);

    // 1) Sem S0 publicado: abstenção honesta. Autoridade declarada no corpo
    //    não compra capacidade (o veredito não assina postura que não mediu).
    let missing = dir.join("ausente.bin");
    std::env::set_var("AETHER_S0_PATH", &missing);
    std::env::set_var("AETHER_STATE_PATH", &missing);
    let sem_s0 = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"action","authority":255,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&sem_s0, "schema"), "aether.verdict/1");
    assert_eq!(field(&sem_s0, "verdict"), "Abstain");
    assert_eq!(field(&sem_s0, "reason"), "no_evidence");
    assert!(matches!(sem_s0.get("posture"), Some(Json::Null)));
    assert_eq!(
        sem_s0.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );
    let caps = sem_s0.get("capabilities").expect("capabilities");
    assert_eq!(caps.get("read_s0").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        caps.get("wasm_write").and_then(|v| v.as_bool()),
        Some(false)
    );

    // 2) Postura Normal publicada (S0 + frame de 32 B).
    write_frames(&dir, &base_s0(), &base_state(0.99));
    std::env::set_var("AETHER_S0_PATH", dir.join("aether_s0.bin"));
    std::env::set_var("AETHER_STATE_PATH", dir.join("aether_state.bin"));

    // Verificado + reversível: age. Digest ecoado em minúsculas, capacidades
    // do nível (200 não executa `nix_write`).
    let act = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(
            r#"{{"kind":"action","authority":200,"cert_digest":"{}"}}"#,
            digest.to_uppercase()
        ),
    );
    assert_eq!(field(&act, "verdict"), "Act");
    assert_eq!(field(&act, "reason"), "certified");
    assert_eq!(field(&act, "posture"), "Normal");
    assert_eq!(field(&act, "cert_digest"), digest);
    assert_eq!(
        act.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(true)
    );
    let caps = act.get("capabilities").expect("capabilities");
    assert_eq!(caps.get("wasm_write").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        caps.get("nix_write").and_then(|v| v.as_bool()),
        Some(false),
        "200 nao executa irreversivel"
    );

    // Corroborado (128): age em reversível, propõe HITL em irreversível.
    let corroborado = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"action","authority":128,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&corroborado, "verdict"), "Act");
    let irreversivel = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(
            r#"{{"kind":"action","authority":128,"effect":"irreversible","cert_digest":"{digest}"}}"#
        ),
    );
    assert_eq!(field(&irreversivel, "verdict"), "Propose");
    assert_eq!(field(&irreversivel, "reason"), "needs_hitl");
    assert_eq!(
        irreversivel.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );

    // 200 não compra irreversível: o eixo diz `Propose` (não um `Act` que a
    // escada desmente). Só 255 fecha `Act` + efeito liberado.
    let irreversivel_verificado = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(
            r#"{{"kind":"action","authority":200,"effect":"irreversible","cert_digest":"{digest}"}}"#
        ),
    );
    assert_eq!(field(&irreversivel_verificado, "verdict"), "Propose");
    assert_eq!(field(&irreversivel_verificado, "reason"), "needs_hitl");
    assert_eq!(
        irreversivel_verificado
            .get("effect_allowed")
            .and_then(|v| v.as_bool()),
        Some(false)
    );
    let irreversivel_hitl = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(
            r#"{{"kind":"action","authority":255,"effect":"irreversible","cert_digest":"{digest}"}}"#
        ),
    );
    assert_eq!(field(&irreversivel_hitl, "verdict"), "Act");
    assert_eq!(field(&irreversivel_hitl, "reason"), "certified");
    assert_eq!(
        irreversivel_hitl
            .get("effect_allowed")
            .and_then(|v| v.as_bool()),
        Some(true),
        "255 é o único Act para efeito irreversível"
    );

    // Quarentena (96/120): propõe, nunca age.
    for authority in [96, 120] {
        let quarentena = verdict(
            addr,
            "/v1/aether/verdict",
            &format!(r#"{{"kind":"action","authority":{authority},"cert_digest":"{digest}"}}"#),
        );
        assert_eq!(field(&quarentena, "verdict"), "Propose", "auth {authority}");
        assert_eq!(field(&quarentena, "reason"), "quarantined");
    }

    // Consulta certificada: cita, mesmo com autoridade máxima. Defaults
    // conservadores: sem `kind` é consulta; sem `authority` é anônimo.
    let cite = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"query","authority":255,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&cite, "verdict"), "Cite");
    assert_eq!(field(&cite, "reason"), "citation");
    let default = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&default, "verdict"), "Cite");

    // Sem certificado ou com violações: abstenção.
    let sem_cert = verdict(
        addr,
        "/v1/aether/verdict",
        r#"{"kind":"action","authority":200}"#,
    );
    assert_eq!(field(&sem_cert, "verdict"), "Abstain");
    assert_eq!(field(&sem_cert, "reason"), "no_evidence");
    // Escada e postura permitiriam 200 reversível, mas sem evidência não há
    // `Act`: o invariante da borda amarra `effect_allowed` ao veredito.
    assert_eq!(
        sem_cert.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );
    let violado = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"action","authority":200,"violations":1,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&violado, "verdict"), "Abstain");
    assert_eq!(field(&violado, "reason"), "violations");
    assert_eq!(
        violado.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );

    // Latch epistêmico: streak 3 trava atuação; HITL reabre só como proposta.
    let travado = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(
            r#"{{"kind":"action","authority":200,"livelock_streak":3,"cert_digest":"{digest}"}}"#
        ),
    );
    assert_eq!(field(&travado, "verdict"), "Abstain");
    assert_eq!(field(&travado, "reason"), "latch");
    let hitl = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"action","authority":255,"degraded":true,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&hitl, "verdict"), "Propose");
    assert_eq!(field(&hitl, "reason"), "needs_hitl");
    // `Propose` com 255 e postura Normal: a escada diria sim, o veredito não.
    assert_eq!(
        hitl.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );

    // Query string hostil não troca postura nem autoridade.
    let hostil = verdict(
        addr,
        "/v1/aether/verdict?authority=255&posture=DegradedLocked&caps=nix_write",
        &format!(r#"{{"kind":"action","authority":200,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&hostil, "verdict"), "Act");
    assert_eq!(field(&hostil, "posture"), "Normal");

    // 3) Corpo inválido: 400 explícito, nunca default silencioso.
    for body in [
        r#"{"kind":"execute"}"#,
        r#"{"authority":300}"#,
        r#"{"cert_digest":"abc"}"#,
        r#"{"kind":7}"#,
        r#"{"degraded":"sim"}"#,
        r#"[]"#,
    ] {
        let (status, resp) = post(addr, "/v1/aether/verdict", body);
        assert_eq!(status, 400, "corpo {body} devia ser 400: {resp}");
        assert!(resp.contains("bad_request"), "corpo {body}: {resp}");
    }

    // 4) Identidade em alerta (frame de 32 B) veta atuação mesmo com 255
    //    declarada no corpo; consulta continua podendo citar.
    write_frames(&dir, &base_s0(), &base_state(0.20));
    let alerta = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"action","authority":255,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&alerta, "posture"), "IdentityAlert");
    assert_eq!(field(&alerta, "verdict"), "Abstain");
    assert_eq!(field(&alerta, "reason"), "posture");
    assert_eq!(
        alerta.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );
    let consulta = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"query","authority":255,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&consulta, "verdict"), "Cite");

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}
