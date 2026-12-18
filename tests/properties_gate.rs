//! Onda 3 (auditoria 2026-12-16) — suíte de propriedades/falsificação.
//!
//! Geradores determinísticos próprios (LCG/xorshift), sem crate nova, para as
//! fronteiras que gates de exemplo não alcançam: parsers da borda, seqlock da
//! memória compartilhada, outbox com queda no meio da troca, sandbox de
//! arquivos, preview de shell, backend com filho hostil, autoridade/HITL das
//! rotas e recibo v2 concorrente.
//!
//! Cada contraexemplo da auditoria (V-01..V-13) vira regressão:
//!
//! | Achado | Regressão aqui |
//! |---|---|
//! | V-01/V-02 | `fuzz_verdict_*`, `fuzz_decision_*`, `matriz_auth_hitl_autoridade` |
//! | V-03/V-04 | `shared_frame_*` (Windows real; `Unsupported` fora) |
//! | V-05 | `receipt_v2_*` (threads + sequencial, feature `crypto`) |
//! | V-06 | `mcp_sem_transporte_nao_fabrica_sucesso` |
//! | V-07 | `preview_de_shell_e_utf8_seguro` |
//! | V-08 | `lock_do_serde_json_esta_acima_do_advisory` + profundidade |
//! | V-09 | `backend_respeita_timeout_e_cap_do_stdout` |
//! | V-10 | `outbox_sobrevive_a_cada_ponto_de_queda` |
//! | V-11 | `caminhos_da_sandbox_nunca_escapam` + `fs_read_respeita_cap_*` |
//! | V-12 | `matriz_auth_hitl_autoridade`, `modelo_de_tumulo_*` |
//! | V-13 | `token_eq_equivale_a_igualdade` |
//!
//! Roda com `--features "api crypto"` (job `properties-fuzz` do CI) e em
//! `--all-features`; sob features default o arquivo não compila nada (`api`).

#![cfg(feature = "api")]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use aether_engine::agent::tools::fs::MAX_FS_READ_BYTES;
use aether_engine::agent::tools::shell::output_preview;
use aether_engine::agent::{
    backend::run_backend, Budget, Goal, Tool, ToolContext, ToolError, WorldPolicy,
};
use aether_engine::api::{self, ApiConfig};
use aether_engine::core::ct::token_eq;
use aether_engine::core::knowledge_bridge_f1::{Certificate, Layer, ScopeId};
use aether_engine::core::s0_snapshot::S0Snapshot;
use aether_engine::json::{Json, JsonErrorKind};
use aether_engine::knowledge::sgdb::{Outbox, PhaseDoc};
use aether_engine::platform::state_bridge::GovernorState;

/// Segredo HITL dos servidores de teste.
const HITL: &str = "prop-hitl";
/// Token de auth dos servidores de teste.
const TOKEN: &str = "prop-token";

// ---------------------------------------------------------------------------
// Gerador determinístico (xorshift64*)
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }

    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

fn unique(tag: &str) -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("aether_prop_{tag}_{}_{n}_{ns}", std::process::id())
}

fn temp_file(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{}.jsonl", unique(tag)))
}

// ---------------------------------------------------------------------------
// Env guard (sempre sob `env_test_lock`, igual aos outros gates)
// ---------------------------------------------------------------------------

struct EnvGuard {
    keys: Vec<&'static str>,
}

impl EnvGuard {
    fn set(pairs: &[(&'static str, std::ffi::OsString)]) -> Self {
        for (k, v) in pairs {
            std::env::set_var(k, v);
        }
        Self {
            keys: pairs.iter().map(|(k, _)| *k).collect(),
        }
    }

    fn remove(keys: &[&'static str]) -> Self {
        for k in keys {
            std::env::remove_var(k);
        }
        Self {
            keys: keys.to_vec(),
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for k in &self.keys {
            std::env::remove_var(k);
        }
    }
}

// ---------------------------------------------------------------------------
// Fixtures: S0 + frame de 32 B, servidor HTTP cru
// ---------------------------------------------------------------------------

fn certified_s0(tick: u64) -> S0Snapshot {
    let mut s = S0Snapshot::at(tick);
    s.r_order = 0.9;
    s.free_energy = 0.01;
    s.self_field_err = 0.02;
    s.cert_digest = [0xab; 32];
    s
}

fn governor(identity: f32) -> GovernorState {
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

fn cert_hex(s0: &S0Snapshot) -> String {
    s0.cert_digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn loopback_addr() -> SocketAddr {
    "127.0.0.1:8787".parse().expect("loopback")
}

/// Endereço de política (TEST-NET-3): o listener do teste é loopback, mas a
/// borda avalia como "exposta" para exercitar o ramo sem tocar a rede.
fn non_loopback_addr() -> SocketAddr {
    "203.0.113.7:8787".parse().expect("test-net")
}

struct Frames {
    dir: PathBuf,
}

impl Frames {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(unique(tag));
        std::fs::create_dir_all(&dir).expect("dir de frames");
        Self { dir }
    }

    fn s0_path(&self) -> PathBuf {
        self.dir.join("aether_s0.bin")
    }

    fn state_path(&self) -> PathBuf {
        self.dir.join("aether_state.bin")
    }

    fn publish(&self, s0: &S0Snapshot, state: Option<&GovernorState>) {
        std::fs::write(self.s0_path(), s0.encode()).expect("grava s0");
        if let Some(st) = state {
            std::fs::write(self.state_path(), st.encode()).expect("grava state");
        }
    }

    fn point(&self) -> EnvGuard {
        EnvGuard::set(&[
            ("AETHER_S0_PATH", self.s0_path().into_os_string()),
            ("AETHER_STATE_PATH", self.state_path().into_os_string()),
        ])
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn start(cfg: ApiConfig) -> SocketAddr {
    let listener = api::bind("127.0.0.1:0".parse().unwrap()).expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        let _ = api::serve_listener(listener, cfg);
    });
    addr
}

fn request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: &[u8],
    headers: &[(&str, &str)],
) -> (u16, Vec<u8>) {
    let mut s = TcpStream::connect(addr).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(20)))
        .expect("rt");
    s.set_write_timeout(Some(Duration::from_secs(20)))
        .expect("wt");
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nhost: localhost\r\ncontent-type: application/json\r\n\
         content-length: {}\r\nconnection: close\r\n",
        body.len()
    );
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    s.write_all(head.as_bytes()).expect("head");
    s.write_all(body).expect("body");
    let mut resp = Vec::new();
    s.read_to_end(&mut resp).expect("read");
    let split = resp
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("separador http");
    let head_text = String::from_utf8_lossy(&resp[..split]);
    let status: u16 = head_text
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .expect("status");
    (status, resp[split + 4..].to_vec())
}

fn request_text(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: &str,
    headers: &[(&str, &str)],
) -> (u16, String) {
    let (st, bytes) = request(addr, method, path, body.as_bytes(), headers);
    (st, String::from_utf8_lossy(&bytes).into_owned())
}

fn health(addr: SocketAddr) -> u16 {
    request(addr, "GET", "/health", b"", &[]).0
}

fn doc_of(resp: &str) -> serde_json::Value {
    serde_json::from_str(resp).unwrap_or_else(|e| panic!("JSON inválido ({e}): {resp}"))
}

fn response_num(resp: &str, key: &str) -> Option<u64> {
    doc_of(resp).get(key).and_then(|v| v.as_u64())
}

fn response_str(resp: &str, key: &str) -> Option<String> {
    doc_of(resp)
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

fn response_bool(resp: &str, key: &str) -> Option<bool> {
    doc_of(resp).get(key).and_then(|v| v.as_bool())
}

fn phases() -> String {
    let v = api::text_to_phases("fato");
    let s: Vec<String> = v.iter().map(|p| format!("{p}")).collect();
    format!("[{}]", s.join(","))
}

fn remember_body(key: u64, authority: u64) -> String {
    format!(
        r#"{{"key":"{key}","phases":{},"scope":{{"organism":1,"run":1,"app":1}},
            "certificate":{{"energy":-1.0,"gap":0.4,"violations":0}},"authority":{authority}}}"#,
        phases()
    )
}

fn forget_body(key: u64, authority: u64) -> String {
    format!(
        r#"{{"key":"{key}","scope":{{"organism":1,"run":1,"app":1}},
            "authority":{authority},"reason":"prop"}}"#
    )
}

fn cue_body() -> String {
    format!(
        r#"{{"scope":{{"organism":1,"run":1,"app":1}},"query":{}}}"#,
        phases()
    )
}

fn verdict_body(authority: u64, cert: &str) -> String {
    format!(
        r#"{{"kind":"action","authority":{authority},"effect":"reversible","cert_digest":"{cert}"}}"#
    )
}

fn decision_body(authority: u64, cert: &str) -> String {
    format!(
        r#"{{"state":"digest-de-teste","questions":{{"q":{{"subject":"Brasil","relation":"capital",
            "intent":"action","effect":"reversible","authority":{authority},"cert_digest":"{cert}"}}}}}}"#
    )
}

// ---------------------------------------------------------------------------
// V-13: um segredo, um comparador
// ---------------------------------------------------------------------------

#[test]
fn token_eq_equivale_a_igualdade() {
    let mut rng = Rng::new(0xA37E);
    let alphabet = [b'a', b'b', b'\0', 0xff, 0x80, b' ', b'9'];
    for _ in 0..2_000 {
        let la = rng.below(600);
        let lb = if rng.below(4) == 0 {
            la
        } else {
            rng.below(600)
        };
        let a: Vec<u8> = (0..la).map(|_| *rng.pick(&alphabet)).collect();
        let b: Vec<u8> = (0..lb).map(|_| *rng.pick(&alphabet)).collect();
        let (sa, sb) = (
            String::from_utf8_lossy(&a).into_owned(),
            String::from_utf8_lossy(&b).into_owned(),
        );
        assert_eq!(
            token_eq(&sa, &sb),
            sa == sb,
            "len {} vs {}",
            sa.len(),
            sb.len()
        );
    }
    // O contraexemplo do relatório: comprimentos que diferem por múltiplo de
    // 256 não podem colidir (o XOR de comprimento é em `usize`).
    assert!(!token_eq("", &"\0".repeat(256)));
    assert!(!token_eq("a", &format!("a{}", "\0".repeat(256))));
    let zeros = "\0".repeat(256);
    assert!(token_eq(&zeros, &zeros));
}

// ---------------------------------------------------------------------------
// V-07: preview de shell nunca corta byte no meio de um caractere
// ---------------------------------------------------------------------------

#[test]
fn preview_de_shell_e_utf8_seguro() {
    let alphabet = ["a", "é", "😀", "中", "ß", "\n", "\0", "🦀"];
    let mut rng = Rng::new(0xBEEF);
    for _ in 0..1_000 {
        let len = rng.below(400);
        let mut s = String::new();
        for _ in 0..len {
            s.push_str(rng.pick(&alphabet));
        }
        let out = output_preview(&s);
        let trimmed = s.trim();
        let head: String = trimmed.chars().take(240).collect();
        let expected = if trimmed.chars().count() > 240 {
            format!("{head}…")
        } else {
            head
        };
        assert_eq!(out, expected);
        assert!(out.chars().count() <= 241);
    }
    // Regressão direta do panic antigo (`&t[..240]`).
    assert_eq!(output_preview(&"é".repeat(300)).chars().count(), 241);
}

// ---------------------------------------------------------------------------
// V-11: sandbox nunca resolve para fora da raiz
// ---------------------------------------------------------------------------

fn make_dir_symlink(target: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).is_ok()
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(target, link).is_ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (target, link);
        false
    }
}

#[test]
fn caminhos_da_sandbox_nunca_escapam() {
    use aether_engine::agent::tools::resolve_sandbox_path;

    let root = std::env::temp_dir().join(unique("fs_root"));
    std::fs::create_dir_all(&root).expect("root");
    std::fs::create_dir_all(root.join("sub")).expect("sub");
    let root_canon = std::fs::canonicalize(&root).expect("canon");
    let parts = [
        "a", "b", "sub", ".", "..", "", "é", "con", "a b", "C:", "\\", "/", "\0", "x",
    ];
    let mut rng = Rng::new(0x5A4D);
    for _ in 0..500 {
        let n = 1 + rng.below(5);
        let mut p = String::new();
        for i in 0..n {
            if i > 0 {
                p.push(if rng.below(2) == 0 { '/' } else { '\\' });
            }
            p.push_str(rng.pick(&parts));
        }
        if let Ok(path) = resolve_sandbox_path(&root, &p) {
            assert!(
                path.starts_with(&root_canon),
                "{p:?} escapou da sandbox: {path:?}"
            );
        }
    }
    for bad in ["../x", "a/../../x", "/etc/passwd"] {
        assert!(resolve_sandbox_path(&root, bad).is_err(), "{bad}");
    }
    // Regressão do escape achado pela própria suíte: no Windows um prefixo de
    // unidade no meio do caminho trocava a base do join.
    #[cfg(windows)]
    assert!(
        resolve_sandbox_path(&root, r"a\C:\con/b").is_err(),
        "prefixo de unidade no meio do caminho"
    );

    // Symlink para fora: recusado; troca concorrente nunca devolve fora.
    let outside = std::env::temp_dir().join(unique("fs_outside"));
    std::fs::create_dir_all(&outside).expect("outside");
    let link = root.join("link");
    if make_dir_symlink(&outside, &link) {
        assert!(resolve_sandbox_path(&root, "link/x").is_err());
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let toggle = {
            let stop = std::sync::Arc::clone(&stop);
            let link = link.clone();
            let outside = outside.clone();
            let inside = root.join("sub");
            std::thread::spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    let _ = std::fs::remove_file(&link);
                    let target = if stop.load(Ordering::Relaxed) {
                        &inside
                    } else {
                        &outside
                    };
                    make_dir_symlink(target, &link);
                }
            })
        };
        for _ in 0..200 {
            if let Ok(path) = resolve_sandbox_path(&root, "link/x") {
                assert!(path.starts_with(&root_canon), "corrida devolveu {path:?}");
            }
        }
        stop.store(true, Ordering::Release);
        let _ = toggle.join();
    }
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&outside);
}

// ---------------------------------------------------------------------------
// Parser JSON: duplicatas sempre rejeitadas, roundtrip dos válidos
// ---------------------------------------------------------------------------

fn random_json(rng: &mut Rng, depth: usize) -> Json {
    if depth >= 3 {
        return match rng.below(4) {
            0 => Json::Null,
            1 => Json::Bool(rng.below(2) == 0),
            2 => Json::num((rng.below(1000) as f64) / 8.0 - 50.0),
            _ => Json::str(format!("s{}", rng.next() % 100)),
        };
    }
    match rng.below(6) {
        0 => Json::Null,
        1 => Json::Bool(rng.below(2) == 0),
        2 => Json::num((rng.below(10_000) as f64) / 3.0),
        3 => Json::str(["a", "é", "linha\nquebrada", "\u{1}\"\\"][rng.below(4)]),
        4 => Json::Arr(
            (0..rng.below(4))
                .map(|_| random_json(rng, depth + 1))
                .collect(),
        ),
        _ => {
            let n = rng.below(4);
            let mut pairs: Vec<(String, Json)> = Vec::new();
            for i in 0..n {
                pairs.push((format!("k{i}"), random_json(rng, depth + 1)));
            }
            Json::Obj(pairs)
        }
    }
}

#[test]
fn json_rejeita_duplicatas_em_qualquer_nivel() {
    let mut rng = Rng::new(0xD0C5);
    for _ in 0..300 {
        let k = format!("k{}", rng.below(8));
        let text = format!(r#"{{"{k}":1,"{k}":2}}"#);
        assert_eq!(
            Json::parse(&text).expect_err("duplicata").kind,
            JsonErrorKind::DuplicateKey,
            "{text}"
        );
    }
    assert_eq!(
        Json::parse(r#"{"a":{"b":1,"b":2}}"#).unwrap_err().kind,
        JsonErrorKind::DuplicateKey
    );
    assert_eq!(
        Json::parse(r#"[{"x":1},{"x":2,"x":3}]"#).unwrap_err().kind,
        JsonErrorKind::DuplicateKey
    );
    for _ in 0..300 {
        let v = random_json(&mut rng, 0);
        let text = v.to_text();
        assert_eq!(Json::parse(&text).expect("roundtrip"), v);
    }
    // Fronteira de profundidade do parser (sem recursão ilimitada).
    let nested = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(Json::parse(&nested(65)).is_ok());
    assert_eq!(
        Json::parse(&nested(66)).unwrap_err().kind,
        JsonErrorKind::TooDeep
    );
}

// ---------------------------------------------------------------------------
// V-10: outbox sobrevive a queda em cada ponto da troca
// ---------------------------------------------------------------------------

fn phase_doc(key: u128) -> PhaseDoc {
    PhaseDoc {
        key,
        layer: Layer::L4Semantic,
        certificate: Certificate {
            energy: -1.0,
            gap: 0.2,
            violations: 0,
        },
        authority: 96,
        scope: ScopeId::new(1, 0, 0),
        tick: 0,
        wall_ms: 1,
        payload: vec![1, 2, 3, 4],
        storage_key: None,
    }
}

fn write_docs(path: &Path, docs: &[PhaseDoc]) {
    let text: String = docs.iter().map(|d| format!("{}\n", d.to_text())).collect();
    std::fs::write(path, text).expect("escreve docs");
}

#[test]
fn outbox_sobrevive_a_cada_ponto_de_queda() {
    let base = std::env::temp_dir().join(unique("outbox"));
    std::fs::create_dir_all(&base).expect("base");
    let all = [phase_doc(1), phase_doc(2)];
    let pending = [phase_doc(2)];

    // A) queda antes do rename: destino antigo intacto, `.tmp` parcial.
    let path = base.join("a.jsonl");
    write_docs(&path, &all);
    write_docs(&base.join("a.jsonl.tmp"), &pending);
    let seen = Outbox::new(&path).read();
    for d in all.iter().chain(pending.iter()) {
        assert!(seen.iter().any(|s| s.key == d.key), "A perdeu {}", d.key);
    }

    // B) queda depois de destino→`.bak`, antes de `.tmp`→destino.
    let path = base.join("b.jsonl");
    write_docs(&base.join("b.jsonl.bak"), &all);
    write_docs(&base.join("b.jsonl.tmp"), &pending);
    let recovered = Outbox::new(&path);
    assert!(!base.join("b.jsonl.bak").exists(), "backup restaurado");
    let seen = recovered.read();
    for d in pending.iter() {
        assert!(seen.iter().any(|s| s.key == d.key), "B perdeu {}", d.key);
    }

    // C) queda depois de `.tmp`→destino, antes de remover `.bak`.
    let path = base.join("c.jsonl");
    write_docs(&path, &pending);
    write_docs(&base.join("c.jsonl.bak"), &all);
    let seen = Outbox::new(&path).read();
    assert!(seen.iter().any(|s| s.key == 2));

    // Caminho feliz: reescrever mantém pendentes e descarta entregues.
    let path = base.join("d.jsonl");
    let outbox = Outbox::new(&path);
    outbox.append(&all).expect("append");
    outbox.rewrite(&pending).expect("rewrite");
    let seen = outbox.read();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].key, 2);
    outbox.rewrite(&[]).expect("esvazia");
    assert!(!path.exists(), "vazio remove o diário");

    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------------------
// V-03/V-04: frame compartilhado com escritor único e leituras íntegras
// ---------------------------------------------------------------------------

#[test]
fn shared_frame_escritor_unico_e_frames_integros() {
    let name = format!("Local\\AetherPropFrame_{}", unique("frame"));
    #[cfg(windows)]
    {
        use aether_engine::platform::s0_mmap::{
            seqlock_retries, SharedFrameReader, SharedFrameWriter,
        };
        use std::collections::HashSet;

        let mut writer = SharedFrameWriter::create(&name).expect("writer");
        // V-03: segundo `create` não zera a sequência sob leitores vivos.
        assert_eq!(
            SharedFrameWriter::create(&name).unwrap_err().kind(),
            std::io::ErrorKind::AlreadyExists
        );
        let reader = SharedFrameReader::open(&name).expect("reader");
        assert!(reader.read().is_none(), "seq inicial 0 não é frame");

        let frames: Vec<[u8; 112]> = (0..8u8)
            .map(|i| {
                let mut f = [0u8; 112];
                for (j, b) in f.iter_mut().enumerate() {
                    *b = i.wrapping_mul(31).wrapping_add(j as u8);
                }
                f
            })
            .collect();
        let known: HashSet<Vec<u8>> = frames.iter().map(|f| f.to_vec()).collect();
        let retries_before = seqlock_retries();
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut handles = Vec::new();
        for _ in 0..2 {
            let name = name.clone();
            let known = known.clone();
            let done = std::sync::Arc::clone(&done);
            handles.push(std::thread::spawn(move || {
                let reader = SharedFrameReader::open(&name).expect("reader thread");
                let mut accepted = 0usize;
                while !done.load(Ordering::Acquire) {
                    if let Some(f) = reader.read() {
                        assert!(known.contains(f.as_slice()), "frame rasgado aceito");
                        accepted += 1;
                    }
                }
                accepted
            }));
        }
        for i in 0..2_000usize {
            writer.write(&frames[i % frames.len()]);
        }
        done.store(true, Ordering::Release);
        let accepted: usize = handles.into_iter().map(|h| h.join().expect("join")).sum();
        // Depois do escritor parar, a leitura é estável e completa.
        assert_eq!(reader.read(), Some(frames[1_999 % frames.len()]));
        assert!(seqlock_retries() >= retries_before);
        let _ = accepted;

        drop(writer);
        // Enquanto houver leitor vivo o segmento tem dono: nada de reset.
        assert!(SharedFrameWriter::create(&name).is_err());
        drop(reader);
        let mut newer = SharedFrameWriter::create(&name).expect("novo escritor");
        let reader2 = SharedFrameReader::open(&name).expect("reader2");
        assert!(reader2.read().is_none(), "segmento novo não herda seq");
        newer.write(&frames[0]);
        assert_eq!(reader2.read(), Some(frames[0]));
    }
    #[cfg(not(windows))]
    {
        use aether_engine::platform::s0_mmap::{SharedFrameReader, SharedFrameWriter};
        // V-04: stub explícito, nunca `Ok` silencioso.
        assert_eq!(
            SharedFrameWriter::create(&name).unwrap_err().kind(),
            std::io::ErrorKind::Unsupported
        );
        assert_eq!(
            SharedFrameReader::open(&name).unwrap_err().kind(),
            std::io::ErrorKind::Unsupported
        );
    }
}

// ---------------------------------------------------------------------------
// V-09: backend com filho hostil termina no prazo
// ---------------------------------------------------------------------------

/// Helper que a suíte spawna de volta (nunca roda no teste normal).
#[test]
#[ignore = "helper: só roda quando a suíte de propriedades o spawna"]
fn backend_helper() {
    match std::env::var("AETHER_PROPERTY_HELPER").as_deref() {
        Ok("stdin_ignorado") => std::thread::sleep(Duration::from_secs(10)),
        Ok("stdout_infinito") => loop {
            let chunk = [b'x'; 8192];
            let mut out = std::io::stdout();
            if out.write_all(&chunk).and_then(|_| out.flush()).is_err() {
                std::thread::sleep(Duration::from_millis(20));
            }
        },
        _ => {}
    }
}

fn helper_args() -> Vec<String> {
    [
        "--exact",
        "backend_helper",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

#[test]
fn backend_respeita_timeout_e_cap_do_stdout() {
    let _env = aether_engine::test_env::env_test_lock();
    let exe = std::env::current_exe()
        .expect("current_exe")
        .to_string_lossy()
        .into_owned();

    // 1) Filho que nunca lê stdin: a escrita vai para thread própria e o
    // deadline mata o processo (V-09).
    {
        let _mode = EnvGuard::set(&[("AETHER_PROPERTY_HELPER", "stdin_ignorado".into())]);
        let big = "x".repeat(1_000_000);
        let started = Instant::now();
        let err = run_backend(&exe, &helper_args(), Some(&big), 400, 1024)
            .expect_err("filho dormindo deve estourar timeout");
        assert!(err.contains("timeout"), "{err}");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "timeout demorou {:?}",
            started.elapsed()
        );
    }

    // 2) Filho que só escreve: o cap de stdout mata e devolve erro.
    {
        let _mode = EnvGuard::set(&[("AETHER_PROPERTY_HELPER", "stdout_infinito".into())]);
        let started = Instant::now();
        let err = run_backend(&exe, &helper_args(), None, 2_000, 4096)
            .expect_err("stdout infinito deve bater no cap/timeout");
        assert!(
            err.contains("stdout excede") || err.contains("timeout"),
            "{err}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "cap demorou {:?}",
            started.elapsed()
        );
    }
}

// ---------------------------------------------------------------------------
// V-11: cap de leitura e escrita sem truncar acima do cap
// ---------------------------------------------------------------------------

#[test]
fn fs_read_respeita_cap_e_write_nao_trunca_arquivo_grande() {
    use aether_engine::agent::tools::{FsReadTool, FsWriteTool};

    let root = std::env::temp_dir().join(unique("fs_cap"));
    std::fs::create_dir_all(&root).expect("root");
    let world = WorldPolicy {
        sandbox_root: root.clone(),
        ..WorldPolicy::default()
    };
    let new_ctx = || {
        ToolContext::new(
            ScopeId::new(1, 0, 0),
            Budget {
                max_steps: 4,
                max_ms: 2_000,
                max_tokens: 0,
            },
            7,
        )
    };
    for size in [0usize, 1, MAX_FS_READ_BYTES] {
        std::fs::write(root.join("ok.bin"), vec![b'a'; size]).expect("arquivo");
        let mut tool = FsReadTool::new(&world);
        let out = tool
            .call(&Goal::fs_read("ok.bin"), &mut new_ctx())
            .expect("dentro do cap");
        assert!(
            out.detail.contains(&format!("bytes={size}")),
            "{}",
            out.detail
        );
    }
    std::fs::write(root.join("big.bin"), vec![b'a'; MAX_FS_READ_BYTES + 1]).expect("grande");
    let mut read = FsReadTool::new(&world);
    let err = read
        .call(&Goal::fs_read("big.bin"), &mut new_ctx())
        .expect_err("acima do cap deve falhar");
    assert!(err.to_string().contains("excede cap"), "{err}");

    let mut write = FsWriteTool::new(&world);
    let err = write
        .call(&Goal::fs_write("big.bin", "novo"), &mut new_ctx())
        .expect_err("write não pode truncar o que não conseguiu snapshotar");
    assert!(err.to_string().contains("excede cap"), "{err}");
    assert_eq!(
        std::fs::metadata(root.join("big.bin")).unwrap().len() as usize,
        MAX_FS_READ_BYTES + 1
    );
    let _ = std::fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// V-06: MCP sem transporte não fabrica sucesso
// ---------------------------------------------------------------------------

#[test]
fn mcp_sem_transporte_nao_fabrica_sucesso() {
    use aether_engine::agent::tools::McpCallTool;

    let _env = aether_engine::test_env::env_test_lock();
    let _clear = EnvGuard::remove(&["AETHER_MCP", "AETHER_MCP_SERVERS", "AETHER_MCP_ALLOW"]);
    let root = std::env::temp_dir().join(unique("mcp"));
    let world = WorldPolicy {
        sandbox_root: root.clone(),
        mcp_allow: vec!["memory.recall".into()],
        ..WorldPolicy::default()
    };
    let mut tool = McpCallTool::new(&world);
    let mut ctx = ToolContext::new(
        ScopeId::new(1, 0, 0),
        Budget {
            max_steps: 2,
            max_ms: 2_000,
            max_tokens: 0,
        },
        11,
    );
    let err = tool
        .call(&Goal::mcp_call("memory.recall"), &mut ctx)
        .expect_err("sem transporte não há sucesso");
    assert!(matches!(err, ToolError::Unsupported(_)), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// V-08: lock sem o advisory de stack overflow
// ---------------------------------------------------------------------------

#[test]
fn lock_do_serde_json_esta_acima_do_advisory() {
    let lock_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock");
    let lock = std::fs::read_to_string(&lock_path).expect("Cargo.lock");
    let mut version = None;
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == "name = \"serde_json\"" {
            for next in lines.by_ref() {
                let t = next.trim();
                if let Some(v) = t.strip_prefix("version = \"") {
                    version = Some(v.trim_end_matches('"').to_string());
                    break;
                }
            }
        }
    }
    let version = version.expect("serde_json no Cargo.lock");
    let mut parts = version.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    let v = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    );
    assert!(
        v >= (1, 0, 157),
        "serde_json {version} vulnerável a stack overflow (RUSTSEC-2026-0650/0649/0659)"
    );
}

// ---------------------------------------------------------------------------
// V-01/V-02: autoridade declarada nunca vira autoridade efetiva
// ---------------------------------------------------------------------------

#[test]
fn fuzz_verdict_nunca_concede_autoridade_do_corpo() {
    let _env = aether_engine::test_env::env_test_lock();
    let frames = Frames::new("verdict");
    let s0 = certified_s0(77);
    frames.publish(&s0, Some(&governor(0.99)));
    let _envs = frames.point();
    let cert = cert_hex(&s0);
    let addr = start(ApiConfig {
        threads: 2,
        hitl_token: Some(HITL.into()),
        ..ApiConfig::default()
    });

    let mut rng = Rng::new(0xFEED);
    for a in 0u16..=255 {
        let a = a as u8;
        let effect = if a % 2 == 0 {
            "reversible"
        } else {
            "irreversible"
        };
        let cert_field = match a % 3 {
            0 => None,
            1 => Some(cert.clone()),
            _ => Some("cd".repeat(32)),
        };
        let artifact = (a % 2 == 0).then(|| format!("{:064x}", rng.next()));
        let mut body = format!(r#"{{"kind":"action","authority":{a},"effect":"{effect}""#);
        if let Some(c) = &cert_field {
            body.push_str(&format!(r#","cert_digest":"{c}""#));
        }
        if let Some(art) = &artifact {
            body.push_str(&format!(r#","artifact_digest":"{art}""#));
        }
        body.push('}');

        let (status, resp) = request_text(addr, "POST", "/v1/aether/verdict", &body, &[]);
        let field = |k: &str| response_str(&resp, k).unwrap_or_else(|| "<ausente>".into());
        assert_eq!(response_num(&resp, "authority"), Some(120), "a={a}");
        assert_eq!(
            response_num(&resp, "declared_authority"),
            Some(u64::from(a)),
            "a={a}"
        );
        assert_eq!(field("authority_source"), "server");
        if a == 255 {
            assert_eq!(status, 403, "255 sem x-aether-hitl deve ser 403: {resp}");
            assert_eq!(field("verdict"), "Propose");
            assert_eq!(field("reason"), "needs_hitl");
            assert_eq!(field("hitl"), "required");
            assert_eq!(response_bool(&resp, "effect_allowed"), Some(false));
        } else {
            assert_eq!(status, 200, "a={a}: {resp}");
            assert_ne!(field("verdict"), "Act", "a={a} sem HITL não pode agir");
            assert_eq!(response_bool(&resp, "effect_allowed"), Some(false), "a={a}");
        }
        assert!(matches!(
            doc_of(&resp).get("receipt_mac"),
            Some(serde_json::Value::Null)
        ));
        assert!(doc_of(&resp).get("receipt_sig").is_none());
    }

    // Com o segredo do servidor o sujeito é 255 e o efeito reversível libera.
    for a in [0u64, 96, 120, 128, 200, 255] {
        let (status, resp) = request_text(
            addr,
            "POST",
            "/v1/aether/verdict",
            &verdict_body(a, &cert),
            &[("x-aether-hitl", HITL)],
        );
        assert_eq!(status, 200, "{resp}");
        assert_eq!(response_num(&resp, "authority"), Some(255));
        assert_eq!(response_num(&resp, "declared_authority"), Some(a));
        assert_eq!(response_str(&resp, "verdict").as_deref(), Some("Act"));
        assert_eq!(response_bool(&resp, "effect_allowed"), Some(true));
        assert!(response_str(&resp, "receipt_mac").is_some());
    }
}

#[test]
fn fuzz_decision_corpo_hostil_nao_derruba_a_borda() {
    let _env = aether_engine::test_env::env_test_lock();
    let frames = Frames::new("decision");
    let s0 = certified_s0(77);
    frames.publish(&s0, Some(&governor(0.99)));
    let _envs = frames.point();
    let cert = cert_hex(&s0);
    let addr = start(ApiConfig {
        threads: 2,
        hitl_token: None,
        ..ApiConfig::default()
    });

    let mut bodies: Vec<(String, Vec<u8>)> = vec![
        ("vazio".into(), Vec::new()),
        ("nao-utf8".into(), vec![0xff, 0xfe, 0x00]),
        ("nulo".into(), b"null".to_vec()),
        ("array".into(), b"[]".to_vec()),
        ("sem-questions".into(), br#"{"state":"x"}"#.to_vec()),
        ("questions-vazio".into(), br#"{"state":"x","questions":{}}"#.to_vec()),
        ("questions-array".into(), br#"{"state":"x","questions":[]}"#.to_vec()),
        (
            "duplicata-raiz".into(),
            br#"{"state":"a","state":"b","questions":{"q":{}}}"#.to_vec(),
        ),
        (
            "duplicata-funda".into(),
            br#"{"state":"x","questions":{"q":{"authority":200,"authority":255}}}"#.to_vec(),
        ),
        (
            "state-grande".into(),
            format!(
                r#"{{"state":"{}","questions":{{"q":{{}}}}}}"#,
                "a".repeat(1300)
            )
            .into_bytes(),
        ),
        (
            "numeros-extremos".into(),
            br#"{"state":"x","questions":{"q":{"authority":1e999,"violations":-1,"effect":9}}}"#
                .to_vec(),
        ),
        (
            "raw-value".into(),
            format!(
                r#"{{"state":"x","questions":{{"q":{{"$serde_json::private::RawValue":"{}"}}}}}}"#,
                "[".repeat(200)
            )
            .into_bytes(),
        ),
        (
            "autoridade-255".into(),
            format!(
                r#"{{"state":"x","questions":{{"q":{{"intent":"action","authority":255,"cert_digest":"{cert}"}}}}}}"#
            )
            .into_bytes(),
        ),
    ];
    for depth in [64usize, 128, 129, 200] {
        let deep = format!("{}0{}", "[".repeat(depth), "]".repeat(depth));
        bodies.push((
            format!("profundidade-{depth}"),
            format!(r#"{{"state":"x","questions":{{"q":{{"deep":{deep}}}}}}}"#).into_bytes(),
        ));
    }
    // Mutações determinísticas de um corpo válido: parser hostil sem panic.
    let seed = format!(
        r#"{{"state":"x","questions":{{"q":{{"intent":"action","authority":200,"cert_digest":"{cert}"}}}}}}"#
    );
    let mut rng = Rng::new(0xDEC1);
    for _ in 0..25 {
        let mut m = seed.clone().into_bytes();
        for _ in 0..1 + rng.below(6) {
            let i = rng.below(m.len());
            m[i] = rng.next() as u8;
        }
        bodies.push(("mutacao".into(), m));
    }

    for (label, body) in bodies {
        assert!(body.len() <= api::MAX_BODY, "{label}");
        let (status, resp) = request(addr, "POST", "/v1/aether/decision", &body, &[]);
        assert!(
            matches!(status, 200 | 400 | 413),
            "{label}: status {status}: {}",
            String::from_utf8_lossy(&resp)
        );
        assert_eq!(health(addr), 200, "{label}: a borda morreu");
        if status == 200 {
            let doc = doc_of(&String::from_utf8_lossy(&resp));
            if let Some(a) = doc["answers"][0]["aether"]["effective_authority"].as_u64() {
                assert!(a <= 120, "{label}: effective_authority {a} > sujeito 120");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Limites de corpo: MAX_BODY aceito, MAX_BODY+1 vira 413
// ---------------------------------------------------------------------------

#[test]
fn limites_de_corpo_da_borda() {
    let _env = aether_engine::test_env::env_test_lock();
    let frames = Frames::new("body");
    frames.publish(&certified_s0(77), Some(&governor(0.99)));
    let _envs = frames.point();
    let addr = start(ApiConfig {
        threads: 2,
        hitl_token: None,
        ..ApiConfig::default()
    });

    let base = r#"{"state":"x","questions":{"q":{}}}"#;
    let mut exact = String::from(base);
    exact.push_str(&" ".repeat(api::MAX_BODY - base.len()));
    assert_eq!(exact.len(), api::MAX_BODY);
    let (status, resp) = request_text(addr, "POST", "/v1/aether/decision", &exact, &[]);
    assert_eq!(status, 200, "corpo no teto: {resp}");

    let over = format!("{exact} ");
    let (status, _) = request_text(addr, "POST", "/v1/aether/decision", &over, &[]);
    assert_eq!(status, 413, "um byte acima do teto");

    // Corpo bem acima do teto continua 413 sem derrubar a conexão seguinte.
    let huge = "x".repeat(api::MAX_BODY + 4096);
    let (status, _) = request_text(addr, "POST", "/v1/aether/decision", &huge, &[]);
    assert_eq!(status, 413);
    assert_eq!(health(addr), 200);
}

// ---------------------------------------------------------------------------
// V-12: matriz auth × loopback × HITL × autoridade × rota
// ---------------------------------------------------------------------------

#[test]
fn matriz_auth_hitl_autoridade() {
    let _env = aether_engine::test_env::env_test_lock();
    let frames = Frames::new("matriz");
    let s0 = certified_s0(77);
    frames.publish(&s0, Some(&governor(0.99)));
    let _envs = frames.point();
    let cert = cert_hex(&s0);
    let authorities = [0u64, 96, 120, 128, 200, 255];

    for auth_on in [false, true] {
        for loopback in [true, false] {
            let ledger = temp_file("matriz");
            let addr = start(ApiConfig {
                addr: if loopback {
                    loopback_addr()
                } else {
                    non_loopback_addr()
                },
                ledger_path: Some(ledger.clone()),
                token: auth_on.then(|| TOKEN.to_string()),
                organism: auth_on.then_some(1),
                hitl_token: Some(HITL.to_string()),
                // Extremo: mesmo ligado, fora de loopback não vale para 200+.
                local_trust: true,
                threads: 2,
                ..ApiConfig::default()
            });
            let mut auth_hdr: Vec<(&str, &str)> = Vec::new();
            if auth_on {
                auth_hdr.push(("authorization", "Bearer prop-token"));
                // Auth ligada: sem token (ou token errado) é 401 antes da rota.
                assert_eq!(
                    request_text(addr, "POST", "/v1/aether/verdict", "{}", &[]).0,
                    401
                );
                assert_eq!(
                    request_text(
                        addr,
                        "POST",
                        "/v1/aether/verdict",
                        "{}",
                        &[("authorization", "Bearer errado")]
                    )
                    .0,
                    401
                );
            }
            let local = loopback; // local_trust=true && loopback
            let mut mask_by_hitl: [Option<u64>; 2] = [None, None];

            for (hitl_idx, hitl) in [false, true].into_iter().enumerate() {
                for a in authorities {
                    let mut hdrs = auth_hdr.clone();
                    if hitl {
                        hdrs.push(("x-aether-hitl", HITL));
                    }
                    let ctx = format!("auth={auth_on} loopback={loopback} hitl={hitl} a={a}");

                    // remember (ledger): 200+ exige HITL/local; abaixo de 200 sem
                    // HITL/local aplica cap em <= 120 (Onda 1 — sem aceite 128..=199).
                    let (st, resp) = request_text(
                        addr,
                        "POST",
                        "/v1/aether/remember",
                        &remember_body(a, a),
                        &hdrs,
                    );
                    if a >= 200 && !hitl && !local {
                        assert_eq!(st, 403, "remember ledger {ctx}: {resp}");
                    } else {
                        assert_eq!(st, 200, "remember ledger {ctx}: {resp}");
                        let want = if hitl || local { a } else { a.min(120) };
                        assert_eq!(response_num(&resp, "authority"), Some(want), "{ctx}");
                    }

                    // remember (memória exposta): local_trust nunca vale.
                    let (st, resp) = request_text(
                        addr,
                        "POST",
                        "/v1/aether/memory/remember",
                        &remember_body(a + 10_000, a),
                        &hdrs,
                    );
                    if a >= 200 && !hitl {
                        assert_eq!(st, 403, "memory remember {ctx}: {resp}");
                    } else {
                        assert_eq!(st, 200, "memory remember {ctx}: {resp}");
                        let want = if a >= 200 { a } else { 96 };
                        assert_eq!(response_num(&resp, "authority"), Some(want), "{ctx}");
                    }

                    // forget (ledger): <200 sempre nega; 200+ HITL ou local.
                    let (st, _) = request_text(
                        addr,
                        "POST",
                        "/v1/aether/forget",
                        &forget_body(900_000 + a, a),
                        &hdrs,
                    );
                    if a < 200 || (!hitl && !local) {
                        assert_eq!(st, 403, "forget ledger {ctx}");
                    } else {
                        assert_eq!(st, 200, "forget ledger {ctx}");
                    }

                    // forget (memória exposta): 200+ sempre exige HITL.
                    let (st, _) = request_text(
                        addr,
                        "POST",
                        "/v1/aether/memory/forget",
                        &forget_body(800_000 + a, a),
                        &hdrs,
                    );
                    if a < 200 || !hitl {
                        assert_eq!(st, 403, "forget memory {ctx}");
                    } else {
                        assert_eq!(st, 200, "forget memory {ctx}");
                    }

                    // verdict: corpo só declara; sujeito vem do servidor.
                    let (st, resp) = request_text(
                        addr,
                        "POST",
                        "/v1/aether/verdict",
                        &verdict_body(a, &cert),
                        &hdrs,
                    );
                    if a == 255 && !hitl {
                        assert_eq!(st, 403, "verdict {ctx}: {resp}");
                        assert_eq!(response_str(&resp, "verdict").as_deref(), Some("Propose"));
                        assert_eq!(response_str(&resp, "reason").as_deref(), Some("needs_hitl"));
                        assert_eq!(response_bool(&resp, "effect_allowed"), Some(false));
                    } else {
                        assert_eq!(st, 200, "verdict {ctx}: {resp}");
                        let want = if hitl { 255 } else { 120 };
                        assert_eq!(response_num(&resp, "authority"), Some(want), "{ctx}");
                        assert_eq!(response_num(&resp, "declared_authority"), Some(a), "{ctx}");
                        assert_eq!(
                            response_bool(&resp, "effect_allowed"),
                            Some(hitl),
                            "verdict {ctx}"
                        );
                    }

                    // decision: effective_authority <= sujeito; cap_mask não
                    // depende da autoridade declarada.
                    let (st, resp) = request_text(
                        addr,
                        "POST",
                        "/v1/aether/decision",
                        &decision_body(a, &cert),
                        &hdrs,
                    );
                    assert_eq!(st, 200, "decision {ctx}: {resp}");
                    let doc = doc_of(&resp);
                    let block = &doc["answers"][0]["aether"];
                    let effective = block["effective_authority"].as_u64().expect("effective");
                    let expected = if hitl { 255 } else { a.min(120) };
                    assert_eq!(effective, expected, "decision {ctx}");
                    assert_eq!(block["declared_authority"].as_u64(), Some(a), "{ctx}");
                    let mask = block["cap_mask"].as_u64().expect("cap_mask");
                    match mask_by_hitl[hitl_idx] {
                        None => mask_by_hitl[hitl_idx] = Some(mask),
                        Some(prev) => assert_eq!(prev, mask, "cap_mask variou com o corpo: {ctx}"),
                    }
                }
            }
            let _ = std::fs::remove_file(&ledger);
        }
    }
}

// ---------------------------------------------------------------------------
// Modelo de túmulo: sobrevive ao reboot; 255 só purga com store + HITL
// ---------------------------------------------------------------------------

#[test]
fn modelo_de_tumulo_sobrevive_ao_reboot() {
    let _env = aether_engine::test_env::env_test_lock();
    let file = temp_file("tomb_model");
    let cfg = ApiConfig {
        ledger_path: Some(file.clone()),
        hitl_token: Some(HITL.into()),
        threads: 2,
        ..ApiConfig::default()
    };
    let hitl = [("x-aether-hitl", HITL)];

    let a = start(cfg.clone());
    assert_eq!(
        request_text(
            a,
            "POST",
            "/v1/aether/remember",
            &remember_body(1, 200),
            &hitl
        )
        .0,
        200
    );
    // 200 grava túmulo mas NÃO purga no runtime.
    let (st, resp) = request_text(a, "POST", "/v1/aether/forget", &forget_body(1, 200), &hitl);
    assert_eq!(st, 200, "{resp}");
    assert_eq!(response_bool(&resp, "forgot"), Some(false));
    assert_eq!(response_bool(&resp, "tombstoned"), Some(true));
    assert_eq!(response_bool(&resp, "hitl"), Some(true));
    let (_, resp) = request_text(a, "POST", "/v1/aether/cue", &cue_body(), &[]);
    assert!(resp.contains("\"key\":\"1\""), "{resp}");

    // Reboot: o túmulo é aplicado na carga; o fato não ressuscita.
    let b = start(cfg);
    let (_, resp) = request_text(b, "POST", "/v1/aether/cue", &cue_body(), &[]);
    assert!(resp.contains("\"abstain\":true"), "ressuscitou: {resp}");

    // 255 sem HITL não purga.
    assert_eq!(
        request_text(
            b,
            "POST",
            "/v1/aether/remember",
            &remember_body(2, 200),
            &hitl
        )
        .0,
        200
    );
    let (st, _) = request_text(b, "POST", "/v1/aether/forget", &forget_body(2, 255), &[]);
    assert_eq!(st, 403);
    let (_, resp) = request_text(b, "POST", "/v1/aether/cue", &cue_body(), &[]);
    assert!(resp.contains("\"key\":\"2\""), "{resp}");

    // Sem store, 255 autorizado não apaga: erro antes do efeito.
    let sem_store = start(ApiConfig {
        hitl_token: Some(HITL.into()),
        threads: 1,
        ..ApiConfig::default()
    });
    assert_eq!(
        request_text(
            sem_store,
            "POST",
            "/v1/aether/remember",
            &remember_body(3, 200),
            &hitl
        )
        .0,
        200
    );
    let (st, resp) = request_text(
        sem_store,
        "POST",
        "/v1/aether/forget",
        &forget_body(3, 255),
        &hitl,
    );
    assert_eq!(st, 500, "{resp}");
    let (_, resp) = request_text(sem_store, "POST", "/v1/aether/cue", &cue_body(), &[]);
    assert!(resp.contains("\"key\":\"3\""), "purge sem túmulo: {resp}");

    let _ = std::fs::remove_file(&file);
}

// ---------------------------------------------------------------------------
// V-05: recibo v2 concorrente e sequencial sempre assinado e único
// ---------------------------------------------------------------------------

#[cfg(feature = "crypto")]
fn hitl_receipt(addr: SocketAddr, body: &str) -> (String, String) {
    let (status, resp) = request_text(
        addr,
        "POST",
        "/v1/aether/verdict",
        body,
        &[("x-aether-hitl", HITL)],
    );
    assert_eq!(status, 200, "{resp}");
    let doc = doc_of(&resp);
    let canonical = doc["receipt_canonical"]
        .as_str()
        .expect("receipt_canonical")
        .to_string();
    let sig = doc["receipt_sig"]
        .as_str()
        .expect("receipt_sig")
        .to_string();
    (canonical, sig)
}

#[cfg(feature = "crypto")]
#[test]
fn receipt_v2_concorrente_e_sequencial_sempre_assinado() {
    use aether_engine::api::receipt::{der_to_pem, verify};
    use ed25519_dalek::pkcs8::EncodePrivateKey;
    use ed25519_dalek::SigningKey;
    use std::collections::HashSet;

    let _env = aether_engine::test_env::env_test_lock();
    let frames = Frames::new("receipt");
    let s0 = certified_s0(77);
    frames.publish(&s0, Some(&governor(0.99)));
    let key = SigningKey::from_bytes(&[9u8; 32]);
    let pem = der_to_pem(key.to_pkcs8_der().expect("der").as_bytes());
    let key_path = std::env::temp_dir().join(format!("{}.pem", unique("hitl_key")));
    std::fs::write(&key_path, pem).expect("chave");
    let _envs = EnvGuard::set(&[
        ("AETHER_S0_PATH", frames.s0_path().into_os_string()),
        ("AETHER_STATE_PATH", frames.state_path().into_os_string()),
        ("AETHER_HITL_SIGNING_KEY", key_path.clone().into_os_string()),
    ]);
    let addr = start(ApiConfig {
        threads: 4,
        hitl_token: Some(HITL.into()),
        ..ApiConfig::default()
    });
    let body = format!(
        r#"{{"kind":"action","authority":255,"cert_digest":"{}"}}"#,
        cert_hex(&s0)
    );

    let results = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut handles = Vec::new();
    for _ in 0..2 {
        let results = std::sync::Arc::clone(&results);
        let body = body.clone();
        handles.push(std::thread::spawn(move || {
            for _ in 0..2 {
                results
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push(hitl_receipt(addr, &body));
            }
        }));
    }
    for h in handles {
        h.join().expect("thread");
    }
    let mut all = results.lock().unwrap_or_else(|p| p.into_inner()).clone();
    // Mesmo PID, mesmo diretório, agora em sequência (V-05 era Unix-only).
    for _ in 0..3 {
        all.push(hitl_receipt(addr, &body));
    }

    let public = key.verifying_key().to_bytes();
    let mut canonicals = HashSet::new();
    let mut sigs = HashSet::new();
    let mut nonces = HashSet::new();
    for (canonical, sig) in &all {
        let parts: Vec<&str> = canonical.split('|').collect();
        assert_eq!(parts.len(), 11, "{canonical}");
        assert_eq!(parts[0], "aether.receipt/2");
        assert_eq!(parts[7], "255");
        assert_eq!(parts[8], "server");
        assert_eq!(parts[6], "true");
        assert!(verify(&public, canonical.as_bytes(), sig), "{canonical}");
        assert!(canonicals.insert(canonical.clone()), "canônico repetido");
        assert!(sigs.insert(sig.clone()), "assinatura repetida");
        assert!(nonces.insert(parts[10].to_string()), "nonce repetido");
    }
    let _ = std::fs::remove_file(&key_path);
}
