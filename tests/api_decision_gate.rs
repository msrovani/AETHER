//! Gate da Tomada 5: `POST /v1/aether/decision` com o port real.
//!
//! Sobe o servidor em porta efêmera, publica os **dois** contratos binários
//! (`S0Snapshot` 80 B + `aether_state.bin` 32 B) num diretório temporário e
//! conversa HTTP/1.1 cru. Cobre os quatro vereditos do eixo, o teto de efeito
//! irreversível, o veto da postura (que só existe no frame de 32 B) e o latch
//! de degradação com reset HITL.
//!
//! O ambiente (`AETHER_S0_PATH`/`AETHER_STATE_PATH`) é global no processo: os
//! testes deste binário se serializam por um `Mutex`.

#![cfg(feature = "api")]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aether_engine::api::{self, ApiConfig};
use aether_engine::core::s0_snapshot::S0Snapshot;
use aether_engine::platform::state_bridge::GovernorState;

/// Segredo HITL do servidor de teste.
const HITL: &str = "segredo-hitl-do-gate";

fn env_lock() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let lock = LOCK.get_or_init(|| Mutex::new(()));
    lock.lock().unwrap_or_else(|poison| poison.into_inner())
}

/// Diretório temporário publicado como `AETHER_S0_PATH`/`AETHER_STATE_PATH`.
struct Frames {
    dir: PathBuf,
}

impl Frames {
    fn dir() -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("relógio")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "aether-decision-gate-{}-{stamp}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("mkdir temp");
        dir
    }

    /// Publica os dois frames. `identity = None` deixa o frame de 32 B ausente
    /// (identidade desconhecida — que **não** é acusação).
    fn publish(s0: &S0Snapshot, identity: Option<f32>) -> Self {
        let dir = Self::dir();
        std::fs::write(dir.join("aether_s0.bin"), s0.encode()).expect("s0 80 B");
        let state_path = dir.join("aether_state.bin");
        if let Some(identity) = identity {
            let state = GovernorState {
                identity_confidence: identity,
                ..GovernorState::default()
            };
            std::fs::write(&state_path, state.encode()).expect("state 32 B");
        }
        Self::point(&dir)
    }

    /// Nenhum contrato publicado (caminhos apontam para arquivos inexistentes).
    fn absent() -> Self {
        let dir = Self::dir();
        Self::point(&dir)
    }

    fn point(dir: &std::path::Path) -> Self {
        std::env::set_var("AETHER_S0_PATH", dir.join("aether_s0.bin"));
        std::env::set_var("AETHER_STATE_PATH", dir.join("aether_state.bin"));
        Self {
            dir: dir.to_path_buf(),
        }
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        std::env::remove_var("AETHER_S0_PATH");
        std::env::remove_var("AETHER_STATE_PATH");
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn start(hitl: Option<&str>) -> SocketAddr {
    let listener = api::bind("127.0.0.1:0".parse().unwrap()).expect("bind");
    let addr = listener.local_addr().expect("addr");
    let cfg = ApiConfig {
        threads: 2,
        hitl_token: hitl.map(str::to_string),
        ..ApiConfig::default()
    };
    std::thread::spawn(move || {
        let _ = api::serve_listener(listener, cfg);
    });
    addr
}

fn request_h(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: &str,
    headers: &[(&str, &str)],
) -> (u16, String) {
    let mut s = TcpStream::connect(addr).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nhost: localhost\r\ncontent-type: application/json\r\n\
         content-length: {}\r\nconnection: close\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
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

/// S0 com o certificado `aa…` (o mesmo digest que `spec` apresenta).
fn s0_certified(tick: u64) -> S0Snapshot {
    let mut s0 = S0Snapshot::at(tick);
    s0.cert_digest = [0xaa; 32];
    s0
}

/// Spec de pergunta com certificado (o digest precisa bater com o S0).
fn spec(intent: &str, authority: u32, extra: &str) -> String {
    let digest = "a".repeat(64);
    format!(
        r#"{{"subject":"Brasil","relation":"capital","intent":"{intent}","authority":{authority},"cert_digest":"{digest}"{extra}}}"#
    )
}

fn body(spec: &str, extra: &str) -> String {
    format!(r#"{{"state":"digest-de-teste","questions":{{"q1":{spec}}}{extra}}}"#)
}

fn decide(addr: SocketAddr, spec: &str, extra: &str, hitl: Option<&str>) -> serde_json::Value {
    let headers: Vec<(&str, &str)> = hitl.map(|h| ("x-aether-hitl", h)).into_iter().collect();
    let (status, payload) = request_h(
        addr,
        "POST",
        "/v1/aether/decision",
        &body(spec, extra),
        &headers,
    );
    assert_eq!(status, 200, "corpo: {payload}");
    serde_json::from_str(&payload).expect("json da decisão")
}

fn answer(resp: &serde_json::Value) -> &serde_json::Value {
    &resp["answers"][0]
}

fn choice(resp: &serde_json::Value) -> &str {
    answer(resp)["choice"].as_str().expect("choice")
}

fn aether(resp: &serde_json::Value) -> &serde_json::Value {
    &answer(resp)["aether"]
}

#[test]
fn corpo_nao_promove_acima_do_sujeito_do_servidor() {
    let _lock = env_lock();
    let _frames = Frames::publish(&s0_certified(7), None);
    let addr = start(None);

    // V-02: body `authority: 200` e `evidence_chains: 2` não elevam o sujeito
    // (120 na borda sem token/HITL). Resultado: quarentena, nunca Act.
    let resp = decide(
        addr,
        &spec("action", 200, r#","evidence_chains":2"#),
        "",
        None,
    );
    assert_eq!(choice(&resp), "Propose");
    assert_eq!(answer(&resp)["abstain"], serde_json::json!(false));
    let bloco = aether(&resp);
    assert_eq!(bloco["reason"], "quarantined");
    assert_eq!(bloco["effective_authority"], 120);
    assert_eq!(bloco["declared_authority"], 200);
    assert_eq!(
        bloco["chains"], 1,
        "evidência vem do certificado observado pelo servidor"
    );
    assert_eq!(bloco["posture"], "Normal");
    assert_eq!(bloco["posture_code"], 0);
    assert_eq!(bloco["latched"], false);
    assert_eq!(bloco["cap_mask"].as_u64().unwrap() & (1 << 2), 0);
    let digest = bloco["cert_digest"].as_str().expect("digest");
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(resp["meta"]["engine"], "aether-gate/1");
    assert_eq!(resp["meta"]["degraded"], false);
}

#[test]
fn cite_em_consulta_certificada() {
    let _lock = env_lock();
    let _frames = Frames::publish(&s0_certified(8), None);
    let addr = start(None);

    let resp = decide(
        addr,
        &spec("query", 200, r#","evidence_chains":2"#),
        "",
        None,
    );
    assert_eq!(choice(&resp), "Cite");
    assert_eq!(aether(&resp)["reason"], "citation");
    assert_eq!(answer(&resp)["abstain"], serde_json::json!(false));
}

#[test]
fn cento_e_vinte_e_oito_com_mesma_raiz_cai_para_120() {
    let _lock = env_lock();
    let _frames = Frames::publish(&s0_certified(10), None);
    let addr = start(None);

    // Duas entradas de evidência com a mesma raiz epistêmica e fontes
    // diferentes não são duas cadeias independentes.
    let resp = decide(
        addr,
        &spec(
            "action",
            128,
            r#","evidence_chains":[{"root":7,"source":0},{"root":7,"source":2}]"#,
        ),
        "",
        None,
    );
    let bloco = aether(&resp);
    assert_eq!(bloco["chains"], 1);
    assert_eq!(bloco["effective_authority"], 120);
}

#[test]
fn propose_em_quarentena_de_120() {
    let _lock = env_lock();
    let _frames = Frames::publish(&s0_certified(9), None);
    let addr = start(None);

    let resp = decide(addr, &spec("action", 120, ""), "", None);
    assert_eq!(choice(&resp), "Propose");
    let bloco = aether(&resp);
    assert_eq!(bloco["reason"], "quarantined");
    assert_eq!(bloco["effective_authority"], 120);
    assert!(bloco["missing_evidence"]
        .as_array()
        .expect("lista")
        .iter()
        .any(|v| v == "verification"));
}

#[test]
fn irreversivel_sem_hitl_propoe_mesmo_com_255_no_corpo() {
    let _lock = env_lock();
    let _frames = Frames::publish(&s0_certified(10), None);
    let addr = start(Some(HITL));

    // Corpo pede 255 e efeito irreversível, sem o segredo do servidor.
    let resp = decide(
        addr,
        &spec(
            "action",
            255,
            r#","effect":"irreversible","evidence_chains":2"#,
        ),
        "",
        None,
    );
    assert_eq!(choice(&resp), "Propose", "255 no corpo não é sanção");
    let bloco = aether(&resp);
    assert_eq!(bloco["reason"], "quarantined");
    assert_eq!(bloco["effective_authority"], 120, "teto sem HITL");
    assert_eq!(bloco["declared_authority"], 255);
    assert!(bloco["missing_evidence"]
        .as_array()
        .expect("lista")
        .iter()
        .any(|v| v == "hitl_sanction"));
    // Capacidade vem do sujeito (120 sem HITL), nunca do corpo.
    let mask = bloco["cap_mask"].as_u64().expect("mask");
    assert_eq!(mask & (1 << 6), 0, "sem irreversible");
    assert_eq!(mask & (1 << 2), 0, "sem wasm_net");

    // Com o segredo do servidor a mesma spec vira Act.
    let sanado = decide(
        addr,
        &spec(
            "action",
            255,
            r#","effect":"irreversible","evidence_chains":2"#,
        ),
        "",
        Some(HITL),
    );
    assert_eq!(choice(&sanado), "Act");
    assert_eq!(aether(&sanado)["effective_authority"], 255);
    assert_ne!(aether(&sanado)["cap_mask"].as_u64().unwrap() & (1 << 6), 0);
}

#[test]
fn abstain_em_contradicao_aberta() {
    let _lock = env_lock();
    let _frames = Frames::publish(&s0_certified(11), None);
    let addr = start(None);

    let resp = decide(
        addr,
        &spec("action", 200, r#","evidence_chains":2,"violations":1"#),
        "",
        None,
    );
    assert_eq!(choice(&resp), "Abstain");
    assert_eq!(aether(&resp)["reason"], "violations");
    assert_eq!(answer(&resp)["abstain"], serde_json::json!(true));
    assert_eq!(answer(&resp)["abstain_reason"], "conflict");
}

#[test]
fn abstain_sem_contrato_s0_publicado() {
    let _lock = env_lock();
    let _frames = Frames::absent();
    let addr = start(None);

    let resp = decide(
        addr,
        &spec("action", 200, r#","evidence_chains":2"#),
        "",
        None,
    );
    assert_eq!(choice(&resp), "Abstain");
    let bloco = aether(&resp);
    assert_eq!(bloco["reason"], "no_evidence");
    assert!(bloco.get("posture").is_none(), "sem S0 não inventa postura");
    assert_eq!(resp["meta"]["degraded"], true);
}

/// O ponto cego do `IdentityAlert`: a confiança de identidade **só** existe no
/// frame de 32 B; o `cert_digest` e a autoridade, no de 80 B.
#[test]
fn identity_alert_vem_do_frame_de_32_bytes() {
    let _lock = env_lock();
    let _frames = Frames::publish(&s0_certified(12), Some(0.1));
    let addr = start(None);

    let resp = decide(
        addr,
        &spec("action", 200, r#","evidence_chains":2"#),
        "",
        None,
    );
    assert_eq!(choice(&resp), "Abstain");
    let bloco = aether(&resp);
    assert_eq!(bloco["reason"], "posture");
    assert_eq!(bloco["posture"], "IdentityAlert");
    assert_eq!(bloco["posture_code"], 3);

    let consulta = decide(
        addr,
        &spec("query", 200, r#","evidence_chains":2"#),
        "",
        None,
    );
    assert_eq!(choice(&consulta), "Cite", "alerta não bloqueia citar");
}

#[test]
fn latch_trava_em_tres_sinais_e_so_hitl_reabre() {
    let _lock = env_lock();
    let _frames = Frames::publish(&s0_certified(13), None);
    let addr = start(Some(HITL));
    let sinal = spec(
        "action",
        200,
        r#","evidence_chains":2,"signal":"contradiction""#,
    );

    for golpe in 1..=2 {
        let resp = decide(addr, &sinal, "", Some(HITL));
        assert_eq!(choice(&resp), "Act", "golpe {golpe} ainda nominal");
        assert_eq!(aether(&resp)["strikes"], golpe);
    }
    let travado = decide(addr, &sinal, "", None);
    assert_eq!(choice(&travado), "Abstain", "terceiro golpe trava");
    assert_eq!(aether(&travado)["reason"], "latch");
    assert_eq!(aether(&travado)["latched"], true);

    // Reset só com o segredo do servidor.
    let recusado = decide(addr, &sinal, r#","reset_degradation":true"#, None);
    assert_eq!(choice(&recusado), "Abstain", "reset sem HITL não vale");
    assert_eq!(aether(&recusado)["latched"], true);

    let aberto = decide(addr, &sinal, r#","reset_degradation":true"#, Some(HITL));
    assert_eq!(choice(&aberto), "Act", "HITL reabre o latch");
    assert_eq!(aether(&aberto)["latched"], false);
}
