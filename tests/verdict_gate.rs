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
//! 5. corpo inválido é 400 explícito — campo de tipo errado não vira default;
//! 6. `authority: 255` exige o segredo HITL do servidor no `x-aether-hitl`:
//!    sem ele (ou sem segredo configurado) a resposta é `403` com
//!    `Propose/needs_hitl` e `effect_allowed: false`.

#![cfg(feature = "api")]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use aether_engine::api::{self, json::Json, ApiConfig};
use aether_engine::core::s0_snapshot::S0Snapshot;
use aether_engine::platform::state_bridge::GovernorState;

/// Segredo HITL com que a borda de teste sobe (o mesmo vai no cabeçalho).
const HITL_TOKEN: &str = "gate-hitl-255";

fn start_with(hitl_token: Option<&str>) -> SocketAddr {
    let listener = api::bind("127.0.0.1:0".parse().unwrap()).expect("bind");
    let addr = listener.local_addr().expect("addr");
    let cfg = ApiConfig {
        threads: 2,
        hitl_token: hitl_token.map(str::to_string),
        ..ApiConfig::default()
    };
    std::thread::spawn(move || {
        let _ = api::serve_listener(listener, cfg);
    });
    addr
}

fn start() -> SocketAddr {
    start_with(Some(HITL_TOKEN))
}

fn post(addr: SocketAddr, path: &str, body: &str) -> (u16, String) {
    post_hitl(addr, path, body, None)
}

fn post_hitl(addr: SocketAddr, path: &str, body: &str, hitl: Option<&str>) -> (u16, String) {
    let mut s = TcpStream::connect(addr).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let header = hitl
        .map(|token| format!("x-aether-hitl: {token}\r\n"))
        .unwrap_or_default();
    let req = format!(
        "POST {path} HTTP/1.1\r\nhost: localhost\r\ncontent-type: application/json\r\n{header}content-length: {}\r\nconnection: close\r\n\r\n{body}",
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

/// Veredito de autoridade `255`: manda o segredo HITL que a borda espera.
fn verdict_hitl(addr: SocketAddr, path: &str, body: &str) -> Json {
    let (status, resp) = post_hitl(addr, path, body, Some(HITL_TOKEN));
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
    let sem_s0 = verdict_hitl(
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
    let irreversivel_hitl = verdict_hitl(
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
    let cite = verdict_hitl(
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
    let hitl = verdict_hitl(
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
    let alerta = verdict_hitl(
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
    let consulta = verdict_hitl(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"query","authority":255,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&consulta, "verdict"), "Cite");

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn autoridade_255_exige_segredo_hitl_do_servidor() {
    let _env = aether_engine::test_env::env_test_lock();
    let dir = std::env::temp_dir().join(format!("aether_verdict_hitl_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture dir");
    write_frames(&dir, &base_s0(), &base_state(0.99));
    std::env::set_var("AETHER_S0_PATH", dir.join("aether_s0.bin"));
    std::env::set_var("AETHER_STATE_PATH", dir.join("aether_state.bin"));
    let digest = "ab".repeat(32);
    let body = format!(
        r#"{{"kind":"action","authority":255,"effect":"irreversible","cert_digest":"{digest}"}}"#
    );

    // 1) Sem cabeçalho: o corpo não concede sanção humana → 403, nunca `Act`.
    let addr = start();
    let (status, resp) = post(addr, "/v1/aether/verdict", &body);
    assert_eq!(status, 403, "255 sem x-aether-hitl deve ser 403: {resp}");
    let negado = Json::parse(&resp).expect("json valido");
    assert_eq!(field(&negado, "schema"), "aether.verdict/1");
    assert_eq!(field(&negado, "verdict"), "Propose");
    assert_eq!(field(&negado, "reason"), "needs_hitl");
    assert_eq!(field(&negado, "hitl"), "required");
    assert_eq!(
        negado.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert!(matches!(negado.get("posture"), Some(Json::Null)));
    assert_eq!(
        negado
            .get("capabilities")
            .and_then(|c| c.get("nix_write"))
            .and_then(|v| v.as_bool()),
        Some(false)
    );

    // 2) Token errado também nega.
    let (status, _) = post_hitl(addr, "/v1/aether/verdict", &body, Some("palpite"));
    assert_eq!(status, 403, "segredo errado não autoriza 255");

    // 3) Com o segredo do servidor: `Act` + efeito liberado.
    let ok = verdict_hitl(addr, "/v1/aether/verdict", &body);
    assert_eq!(field(&ok, "verdict"), "Act");
    assert_eq!(field(&ok, "reason"), "certified");
    assert_eq!(
        ok.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(true)
    );

    // 4) Borda sem segredo configurado: ninguém passa em 255.
    let sem_segredo = start_with(None);
    let (status, resp) = post_hitl(sem_segredo, "/v1/aether/verdict", &body, Some(HITL_TOKEN));
    assert_eq!(
        status, 403,
        "sem AETHER_HITL_TOKEN ninguém assina 255: {resp}"
    );

    // 5) Abaixo de 255 a rota continua oráculo (sem header).
    let (status, resp) = post(
        sem_segredo,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"action","authority":200,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(status, 200, "200 reversível não exige segredo: {resp}");

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}
