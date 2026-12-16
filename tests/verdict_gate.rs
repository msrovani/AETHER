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
//!    `Propose/needs_hitl` e `effect_allowed: false`;
//! 7. o `cert_digest` precisa ser o do S0 corrente ou de um quadro recente
//!    observado pela borda (janela de 16): forjado/obsoleto vira
//!    `Abstain/stale_or_unknown_cert`, e só `Act` com efeito liberado leva
//!    `receipt_mac` (HMAC do recibo com o segredo do servidor).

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
    // O digest que o governador publica no S0; `digest` ("ab"*32) tem de
    // casar com ele — a borda rejeita certificado que ela nunca observou.
    s.cert_digest = [0xabu8; 32];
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

    // V-01: autoridade 200 no corpo não compra `Act` nem recibo sem HITL.
    // O sujeito do servidor é 120 (borda sem token); `declared_authority` é
    // apenas eco auditável.
    let declared = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(
            r#"{{"kind":"action","authority":200,"cert_digest":"{}"}}"#,
            digest.to_uppercase()
        ),
    );
    assert_eq!(field(&declared, "verdict"), "Propose");
    assert_eq!(field(&declared, "reason"), "quarantined");
    assert_eq!(field(&declared, "posture"), "Normal");
    assert_eq!(field(&declared, "cert_digest"), digest);
    assert_eq!(field(&declared, "authority_source"), "server");
    assert_eq!(
        declared.get("authority").and_then(|v| v.as_f64()),
        Some(120.0)
    );
    assert_eq!(
        declared.get("declared_authority").and_then(|v| v.as_f64()),
        Some(200.0)
    );
    assert_eq!(
        declared.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert!(matches!(declared.get("receipt_mac"), Some(Json::Null)));
    assert!(declared.get("receipt_sig").and_then(Json::as_str).is_none());

    // Só o segredo HITL do servidor eleva o sujeito a 255 e libera `Act`.
    let act = verdict_hitl(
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
    assert_eq!(
        act.get("authority").and_then(|v| v.as_f64()),
        Some(255.0),
        "sujeito derivado do segredo do servidor"
    );
    let caps = act.get("capabilities").expect("capabilities");
    assert_eq!(caps.get("wasm_write").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(caps.get("nix_write").and_then(|v| v.as_bool()), Some(true));

    // Corpo corroborado (128) sem HITL também não age: quarentena 120.
    let corroborado = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"action","authority":128,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&corroborado, "verdict"), "Propose");
    assert_eq!(field(&corroborado, "reason"), "quarantined");
    let irreversivel = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(
            r#"{{"kind":"action","authority":128,"effect":"irreversible","cert_digest":"{digest}"}}"#
        ),
    );
    assert_eq!(field(&irreversivel, "verdict"), "Propose");
    assert_eq!(field(&irreversivel, "reason"), "quarantined");
    assert_eq!(
        irreversivel.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );

    // 200 declarado não libera irreversível; só HITL fecha `Act`.
    let irreversivel_verificado = verdict(
        addr,
        "/v1/aether/verdict",
        &format!(
            r#"{{"kind":"action","authority":200,"effect":"irreversible","cert_digest":"{digest}"}}"#
        ),
    );
    assert_eq!(field(&irreversivel_verificado, "verdict"), "Propose");
    assert_eq!(field(&irreversivel_verificado, "reason"), "quarantined");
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
    let hostil = verdict_hitl(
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
// ---------------------------------------------------------------------------
// Vínculo com o S0 vivo: certificado observado, janela de frescor e recibo.
// ---------------------------------------------------------------------------

fn fresh_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aether_verdict_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture dir");
    dir
}

fn action_body(authority: u8, digest: &str) -> String {
    format!(r#"{{"kind":"action","authority":{authority},"cert_digest":"{digest}"}}"#)
}

fn cert_hex(s0: &S0Snapshot) -> String {
    s0.cert_digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn cert_digest_forjado_vira_abstencao_explicita() {
    let _env = aether_engine::test_env::env_test_lock();
    let dir = fresh_dir("stale");
    write_frames(&dir, &base_s0(), &base_state(0.99));
    std::env::set_var("AETHER_S0_PATH", dir.join("aether_s0.bin"));
    std::env::set_var("AETHER_STATE_PATH", dir.join("aether_state.bin"));
    let addr = start();

    // Digest com formato válido que o servidor nunca publicou: não é evidência.
    let forjado = verdict_hitl(
        addr,
        "/v1/aether/verdict",
        &action_body(255, &"cd".repeat(32)),
    );
    assert_eq!(field(&forjado, "verdict"), "Abstain");
    assert_eq!(field(&forjado, "reason"), "stale_or_unknown_cert");
    assert_eq!(
        field(&forjado, "posture"),
        "Normal",
        "a postura continua medida; só a evidência é recusada"
    );
    assert_eq!(
        forjado.get("effect_allowed").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert!(matches!(forjado.get("receipt_mac"), Some(Json::Null)));
    assert_eq!(
        forjado.get("tick").and_then(|v| v.as_f64()),
        Some(77.0),
        "tick do S0 corrente é ecoado"
    );

    // O certificado que o S0 realmente carrega passa.
    let ok = verdict_hitl(
        addr,
        "/v1/aether/verdict",
        &action_body(255, &"ab".repeat(32)),
    );
    assert_eq!(field(&ok, "verdict"), "Act");

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cert_digest_de_quadro_recente_entra_na_janela() {
    let _env = aether_engine::test_env::env_test_lock();
    let dir = fresh_dir("janela");
    let mut s0 = base_s0();
    write_frames(&dir, &s0, &base_state(0.99));
    std::env::set_var("AETHER_S0_PATH", dir.join("aether_s0.bin"));
    std::env::set_var("AETHER_STATE_PATH", dir.join("aether_state.bin"));
    let addr = start();

    // Quadro 77 observado e aceito.
    let primeiro = verdict_hitl(
        addr,
        "/v1/aether/verdict",
        &action_body(255, &"ab".repeat(32)),
    );
    assert_eq!(field(&primeiro, "verdict"), "Act");

    // O governador rotaciona: novo tick, novo certificado (~16 ms depois).
    s0.tick = 78;
    s0.cert_digest = [0xcdu8; 32];
    write_frames(&dir, &s0, &base_state(0.99));

    // Digest do quadro anterior continua fresco: o round-trip não vira falso
    // negativo só porque cruzou a fronteira de um quadro.
    let recente = verdict_hitl(
        addr,
        "/v1/aether/verdict",
        &action_body(255, &"ab".repeat(32)),
    );
    assert_eq!(field(&recente, "verdict"), "Act");
    assert_eq!(
        recente.get("tick").and_then(|v| v.as_f64()),
        Some(78.0),
        "o tick ecoado é o do S0 corrente"
    );

    // E o certificado do quadro novo também passa.
    let atual = verdict_hitl(
        addr,
        "/v1/aether/verdict",
        &action_body(255, &cert_hex(&s0)),
    );
    assert_eq!(field(&atual, "verdict"), "Act");

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn janela_de_certificados_expira_quadro_antigo() {
    let _env = aether_engine::test_env::env_test_lock();
    let dir = fresh_dir("expira");
    let mut s0 = base_s0();
    s0.tick = 100;
    s0.cert_digest = [0x01u8; 32];
    write_frames(&dir, &s0, &base_state(0.99));
    std::env::set_var("AETHER_S0_PATH", dir.join("aether_s0.bin"));
    std::env::set_var("AETHER_STATE_PATH", dir.join("aether_state.bin"));
    let addr = start();

    let inicial = verdict_hitl(
        addr,
        "/v1/aether/verdict",
        &action_body(255, &cert_hex(&s0)),
    );
    assert_eq!(field(&inicial, "verdict"), "Act");

    // 17 quadros depois o primeiro já saiu da janela de 16.
    for i in 1..=17u64 {
        s0.tick = 100 + i;
        s0.cert_digest = [i as u8; 32];
        write_frames(&dir, &s0, &base_state(0.99));
        let visto = verdict_hitl(
            addr,
            "/v1/aether/verdict",
            &action_body(255, &cert_hex(&s0)),
        );
        assert_eq!(field(&visto, "verdict"), "Act", "tick {}", s0.tick);
    }

    let antigo = verdict_hitl(
        addr,
        "/v1/aether/verdict",
        &action_body(255, &"01".repeat(32)),
    );
    assert_eq!(field(&antigo, "verdict"), "Abstain");
    assert_eq!(field(&antigo, "reason"), "stale_or_unknown_cert");

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recibo_autenticado_amarra_certificado_artefato_e_postura() {
    let _env = aether_engine::test_env::env_test_lock();
    let dir = fresh_dir("recibo");
    write_frames(&dir, &base_s0(), &base_state(0.99));
    std::env::set_var("AETHER_S0_PATH", dir.join("aether_s0.bin"));
    std::env::set_var("AETHER_STATE_PATH", dir.join("aether_state.bin"));
    let addr = start();
    let digest = "ab".repeat(32);
    let artifact = "ef".repeat(32);
    let body = format!(
        r#"{{"kind":"action","authority":255,"effect":"irreversible","cert_digest":"{digest}","artifact_digest":"{artifact}"}}"#
    );

    let act = verdict_hitl(addr, "/v1/aether/verdict", &body);
    assert_eq!(field(&act, "verdict"), "Act");
    assert_eq!(
        field(&act, "artifact_digest"),
        artifact,
        "artefato ecoado em minúsculas"
    );
    let mac = field(&act, "receipt_mac");
    assert_eq!(mac.len(), 64, "HMAC-SHA256 em hex: {mac}");
    let tick = act
        .get("tick")
        .and_then(|v| v.as_f64())
        .expect("tick na resposta") as u64;
    let canonical = format!("aether.receipt/1|{tick}|Normal|{digest}|{artifact}|Act|true");
    let expected =
        aether_engine::core::sha256::hmac_sha256_hex(HITL_TOKEN.as_bytes(), canonical.as_bytes());
    assert_eq!(mac, expected, "recibo confere com a string canônica");

    // Determinístico no mesmo quadro; muda quando o artefato muda.
    let repetido = verdict_hitl(addr, "/v1/aether/verdict", &body);
    assert_eq!(field(&repetido, "receipt_mac"), mac);
    let outro_artefato = format!(
        r#"{{"kind":"action","authority":255,"effect":"irreversible","cert_digest":"{digest}","artifact_digest":"{}"}}"#,
        "12".repeat(32)
    );
    let outro = verdict_hitl(addr, "/v1/aether/verdict", &outro_artefato);
    assert_ne!(field(&outro, "receipt_mac"), mac);

    // Sem efeito liberado não há o que autenticar.
    let proposta = verdict_hitl(
        addr,
        "/v1/aether/verdict",
        &format!(r#"{{"kind":"action","authority":255,"degraded":true,"cert_digest":"{digest}"}}"#),
    );
    assert_eq!(field(&proposta, "verdict"), "Propose");
    assert!(matches!(proposta.get("receipt_mac"), Some(Json::Null)));

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn artifact_digest_malformado_e_400() {
    let _env = aether_engine::test_env::env_test_lock();
    let dir = fresh_dir("artefato");
    write_frames(&dir, &base_s0(), &base_state(0.99));
    std::env::set_var("AETHER_S0_PATH", dir.join("aether_s0.bin"));
    std::env::set_var("AETHER_STATE_PATH", dir.join("aether_state.bin"));
    let addr = start();

    let body = format!(
        r#"{{"kind":"action","authority":200,"cert_digest":"{}","artifact_digest":"abc"}}"#,
        "ab".repeat(32)
    );
    let (status, resp) = post(addr, "/v1/aether/verdict", &body);
    assert_eq!(status, 400, "artefato fora do formato: {resp}");
    assert!(resp.contains("artifact_digest"), "{resp}");

    std::env::remove_var("AETHER_S0_PATH");
    std::env::remove_var("AETHER_STATE_PATH");
    let _ = std::fs::remove_dir_all(&dir);
}
