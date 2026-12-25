//! Borda externa **HTTP/JSON** (T2): como um app de IA (llama.cpp, Ollama,
//! SDK da OpenAI) consome o AETHER.
//!
//! # O que este módulo é — e o que não é
//!
//! O motor não gera texto: ele **recupera fase**, **resolve lógica** e devolve
//! **certificado de factibilidade**. Esta borda expõe exatamente isso em JSON,
//! compatível com o dialeto da OpenAI (`/v1/chat/completions`, inclusive SSE) e
//! com o do llama.cpp (`/completion`), para que um app externo possa apontar
//! para cá.
//!
//! A conversão texto → fase é um **hash determinístico e lossy** (documentado
//! no cabeçalho `X-Aether-Edge`): não é embedding semântico. Por isso a
//! resposta traz `verdict` e pode ser **abstenção** — que é uma resposta
//! válida, não um erro HTTP.
//!
//! # Invariantes preservados
//!
//! * Nenhuma dependência nova: HTTP/1.1 mínimo sobre `std::net`.
//! * O núcleo não conhece este módulo; `String` e I/O vivem só aqui (T2).
//! * Zero chamada ao ledger no caminho quente: `record` é do F1, e aqui só se
//!   **lê** o que já foi drenado.
//!
//! ```text
//! app (llama/agent) ──HTTP──► api ──► ScopeLedger (F1, T1/T2)
//!                              └───► roof_dual + solver + Certificate
//!                              └───► ledger.jsonl (persistência, T2)
//! ```

// O JSON mínimo vive no crate (sem features) porque o `sgdb` também precisa
// dele; aqui ele continua exposto no mesmo caminho público `api::json`.
pub use crate::json;

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// O port real da Tomada 5 (`POST /v1/aether/decision`).
mod decision_port;
pub use decision_port::{AetherDecisionPort, DIGEST_RECIPE, ENGINE_ID};

/// Assinatura Ed25519 do recibo v2 (opt-in `crypto`).
pub mod receipt;

use aether_decision::{Answer, DecisionMeta, DecisionPort, DecisionRequest, DecisionResponse};
use ndarray::{Array2, Array3};

use crate::agent::degradation::DegradationLatch;
use crate::agent::research_evidence::{persist_evidence, ResearchEvidence, EVIDENCE_TTL_MS};
use crate::agent::{
    observed_claim, probe_action, should_probe, Action, AetherAgent, AgentConfig, Budget, Claim,
    DecTomadaStatus, Goal, GoalKind, Risk, SgdbUndoBackend, SuccessCriteria, Task, ToolAgent,
    AUTHORITY_QUARANTINE,
};
use crate::core::capgate::{CapGate, Capability, Effect, Subject, AUTH_HITL, AUTH_TETHERED};
use crate::core::certificate::{self, Decision, Provenance};
use crate::core::knowledge_bridge_f1::{
    BridgeError, Certificate as BridgeCertificate, DraftRecord, Layer, ScopeId, ScopeLedger,
};
use crate::core::logic_pipeline::Clause3;
use crate::core::presolve::{roof_dual_qumo, ROOF_MAX_N};
use crate::core::s0_snapshot::S0Snapshot;
use crate::core::supervision::{measure_invariant_proof_latency_us, SupervisionSnapshot};
use crate::core::system_posture::SystemPosture;
use crate::core::telemetry_bus::{TelemetryBus, TelemetrySnapshot, TomadaStatusLite};
use crate::core::thermodynamic_solver::{IsingLandscape, ThermodynamicIsingSolver};
use crate::core::verdict::{
    derive as verdict_derive, effect_allowed, Intent as VerdictIntent, Verdict as VerdictKind,
    VerdictInput, VerdictReason,
};
use crate::error::AetherError;
use crate::knowledge::sgdb::{open, SgdbClient, SgdbConfig, TextHit, Transport};
use crate::platform::state_bridge::GovernorState;

use json::Json;

/// Dimensão de fase exposta pela borda (**fasores**).
pub const PHASE_DIMS: usize = 160;

/// Floats no payload: cada fasor é `(re, im)` ⇒ `2 × PHASE_DIMS = 320`
/// (1280 bytes, exatamente `MAX_PHASE_BYTES` do F1).
pub const PHASE_FLOATS: usize = 2 * PHASE_DIMS;

/// Corpo máximo aceito (1 MiB) - acima disso a conexão é fechada com 413.
pub const MAX_BODY: usize = 1 << 20;

/// Teto de fatos vivos no ledger em memória (uma entrada ~1,3 KB no pior caso).
/// Ao atingir, novas escritas recebem 503 em vez de crescer até o OOM.
pub const MAX_LEDGER_ENTRIES: usize = 200_000;

/// Deadline **total** de um request (todas as leituras do cabeçalho + corpo).
/// Acima disso a conexão é fechada sem resposta (R2 — anti slow-loris).
pub const REQUEST_DEADLINE: Duration = Duration::from_secs(30);

/// Tamanho máximo de uma única linha de cabeçalho (R2).
pub const MAX_HEADER_LINE: usize = 8 * 1024;

/// Número máximo de cabeçalhos por request (R2).
pub const MAX_HEADERS: usize = 64;

/// Score mínimo de correlação para responder em vez de abster.
///
/// Duas fases aleatórias dão correlação ~0; o mesmo vetor dá 1. Abaixo de 0,5
/// o fato não é "parecido" — é ruído, e responder seria inventar.
pub const MIN_SCORE: f32 = 0.5;

/// Autoridade a partir da qual `forget` só grava túmulo e escala para HITL
/// (ADR-014/MSG 0306).
pub const AUTHORITY_HITL: u8 = 200;

/// Autoridade aprovada por humano: único valor que purga de fato, e só com
/// confirmação explícita (`confirm: true`).
pub const AUTHORITY_HUMAN: u8 = 255;

/// Modelo sintético anunciado em `/v1/models`.
pub const MODEL_ID: &str = "aether-phase-160";

/// Alias estável consumido pelo OpenJarvis (`AetherEngine._MODEL_ID`).
///
/// A borda aceita os dois nomes: o canônico ([`MODEL_ID`], com a versão
/// explícita) e o alias contratual (`aether-local`). Antes desta unificação o
/// engine do OJ anunciava `aether-local` enquanto a borda só conhecia
/// `aether-phase-160` — qualquer cliente que validasse `model` recusava.
pub const MODEL_ALIAS: &str = "aether-local";

/// Todos os ids anunciados e aceitos (canônico primeiro).
pub const MODEL_IDS: &[&str] = &[MODEL_ID, MODEL_ALIAS];

/// `true` se `model` é um id conhecido (case-insensitive, sem espaços).
pub fn model_known(model: &str) -> bool {
    let m = model.trim();
    MODEL_IDS.iter().any(|id| id.eq_ignore_ascii_case(m))
}

/// Versão do crate (anunciada em `/health` e `/props`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Configuração da borda.
#[derive(Clone, Debug)]
pub struct ApiConfig {
    /// Endereço de escuta.
    pub addr: SocketAddr,
    /// Arquivo JSONL do ledger (append-only). `None` = só memória.
    pub ledger_path: Option<PathBuf>,
    /// Token exigido (`Authorization: Bearer …` ou `X-Aether-Token`). `None` = aberto.
    pub token: Option<String>,
    /// Organismo permitido para o token. Requisições com outro escopo recebem 403.
    pub organism: Option<u64>,
    /// Teto do arquivo JSONL em bytes (`0` = sem compactação).
    pub max_ledger_bytes: u64,
    /// Workers de conexão (mínimo 1).
    pub threads: usize,
    /// Especificação do `neural-sgdb` (`mock`, `http://…/mcp`, `stdio:…`).
    ///
    /// `None` = a borda usa só o ledger local. Com SGDB, cada `remember` é
    /// replicado (best-effort) e o `cue` recupera de lá quando o cache local
    /// não tem o padrão.
    pub sgdb: Option<String>,
    /// Diário local de replay do SGDB.
    pub sgdb_outbox: Option<PathBuf>,
    /// Token `Bearer` do SGDB (ou `AETHER_SGDB_TOKEN`).
    pub sgdb_token: Option<String>,
    /// Segredo **servidor-side** que autoriza escrita/purga de fatos em
    /// autoridade `>= 200` (HITL). Populado de `AETHER_HITL_TOKEN`.
    ///
    /// Vale para as rotas de memória expostas ao cliente
    /// (`/v1/aether/memory/remember`, `/v1/aether/memory/forget`): nelas o
    /// corpo nunca concede poder. Nas rotas de ledger (`/v1/aether/remember`,
    /// `/v1/aether/forget`) `authority >= 200` também exige HITL, salvo quando
    /// o operador liga explicitamente [`ApiConfig::local_trust`] em loopback.
    pub hitl_token: Option<String>,
    /// Confiança local explícita (default `false`): permite que as rotas de
    /// ledger aceitem `authority >= 200` sem `x-aether-hitl` **somente** em
    /// loopback. Ignorada fora de loopback. As rotas de memória nunca usam
    /// esse atalho.
    pub local_trust: bool,
    /// Tamanho da fila de conexões entre o accept-loop e os workers.
    ///
    /// Fila cheia → o accept responde `503` e fecha (backpressure real; antes
    /// era `mpsc::channel` ilimitado — memória crescia sem teto).
    pub queue_limit: usize,
    /// Teto de conexões simultâneas aceitas (defesa de exaustão de fds).
    pub max_conns: usize,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            addr: "127.0.0.1:8787".parse().expect("addr padrão"),
            ledger_path: None,
            token: None,
            organism: None,
            max_ledger_bytes: 0,
            threads: 4,
            sgdb: None,
            sgdb_outbox: None,
            sgdb_token: None,
            hitl_token: std::env::var("AETHER_HITL_TOKEN")
                .ok()
                .filter(|token| !token.trim().is_empty()),
            local_trust: false,
            queue_limit: 128,
            max_conns: 256,
        }
    }
}

/// Política de token + escopo.
#[derive(Clone, Debug)]
struct AuthPolicy {
    token: String,
    organism: Option<u64>,
}

/// Ledger em disco: uma linha JSON por operação, append-only.
///
/// `op=remember` grava o fato; `op=forget` grava o **túmulo**. Ao carregar, os
/// túmulos são aplicados em ordem, então um fato esquecido não ressuscita com
/// o reinício. Com `max_bytes > 0`, o arquivo é **compactado** (só vivos)
/// quando passa do teto.
#[derive(Clone, Debug)]
pub struct LedgerStore {
    path: PathBuf,
    max_bytes: u64,
    size: u64,
}

impl LedgerStore {
    /// Abre (ou cria) o arquivo do ledger. `max_bytes = 0` desliga a compactação.
    pub fn new(path: PathBuf, max_bytes: u64) -> std::io::Result<Self> {
        let f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        let size = f.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(Self {
            path,
            max_bytes,
            size,
        })
    }

    /// Caminho do arquivo.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Tamanho corrente (bytes).
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Teto configurado (`0` = sem teto).
    pub fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    /// `true` se o arquivo passou do teto e precisa de compactação.
    pub fn should_compact(&self) -> bool {
        self.max_bytes > 0 && self.size >= self.max_bytes
    }

    /// Grava um fato (`op=remember`).
    pub fn append(&mut self, record: &DraftRecord) -> std::io::Result<()> {
        self.append_line(&record_to_json(record))
    }

    /// Grava o túmulo de `key` no escopo (o fato deixa de ser citável no boot).
    pub fn tombstone(
        &mut self,
        scope: ScopeId,
        key: u128,
        reason: &str,
        wall_ms: u64,
    ) -> std::io::Result<()> {
        let line = Json::obj([
            ("op", Json::str("forget")),
            ("key", Json::str(key.to_string())),
            ("scope", scope_json(scope)),
            ("reason", Json::str(reason)),
            ("wall_ms", Json::num(wall_ms as f64)),
        ]);
        self.append_line(&line)
    }

    fn append_line(&mut self, line: &Json) -> std::io::Result<()> {
        let text = line.to_text();
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        f.write_all(text.as_bytes())?;
        f.write_all(b"\n")?;
        f.flush()?;
        // O túmulo precisa sobreviver a queda de energia ANTES do purge em
        // memória (o `flush` sozinho só chega ao page cache do SO).
        f.sync_data()?;
        self.size += text.len() as u64 + 1;
        Ok(())
    }

    /// Lê o arquivo inteiro, aplicando túmulos em ordem.
    pub fn load(&self) -> std::io::Result<(Vec<DraftRecord>, usize)> {
        let f = match std::fs::File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Vec::new(), 0)),
            Err(e) => return Err(e),
        };
        let mut alive: Vec<DraftRecord> = Vec::new();
        let mut bad = 0usize;
        for line in BufReader::new(f).lines() {
            let line = line?;
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let Some(doc) = Json::parse(t).ok() else {
                bad += 1;
                continue;
            };
            match doc.get("op").and_then(Json::as_str) {
                Some("forget") => {
                    let scope = scope_from(doc.get("scope"));
                    let key = key_from(doc.get("key"));
                    match (scope, key) {
                        (Some(s), Some(k)) => alive.retain(|r| !(r.scope == s && r.key == k)),
                        _ => bad += 1,
                    }
                }
                Some("remember") | None => match record_from_json(&doc) {
                    Some(r) => alive.push(r),
                    None => bad += 1,
                },
                Some(_) => bad += 1,
            }
        }
        Ok((alive, bad))
    }

    /// Reescreve o arquivo só com os vivos (atômico: tmp + rename).
    pub fn compact(&mut self, records: &[DraftRecord]) -> std::io::Result<()> {
        let tmp = self.path.with_extension("jsonl.tmp");
        {
            let mut f = std::fs::File::create(&tmp)?;
            for r in records {
                f.write_all(record_to_json(r).to_text().as_bytes())?;
                f.write_all(b"\n")?;
            }
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)?;
        self.size = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        Ok(())
    }
}

/// Estado da borda: ledger, política de auth, store e contadores.
///
/// R9 (sharding): o cliente SGDB **não** mora mais aqui — vive em
/// [`SgdbEdge`] sob o próprio `Mutex`, e o I/O de rede acontece **fora** do
/// lock global (que cobre ledger/agent/contadores, todos compute-local).
#[derive(Debug)]
pub struct ApiState {
    ledger: ScopeLedger,
    store: Option<LedgerStore>,
    auth: Option<AuthPolicy>,
    /// Segredo servidor-side para escrever/purgar em autoridade `>= 200`.
    hitl: Option<String>,
    /// Política durável opcional (`AETHER_POLICY_PATH`); `None` = só env.
    policy: Option<crate::agent::policy::PolicyMemory>,
    requests: u64,
    bad_lines: usize,
    /// Onda 3A: barramento de telemetria back↔front (leitura sem lock no
    /// caminho cognitivo; produtores publicam com `try_publish`).
    pub bus: Arc<TelemetryBus>,
    /// Latch epistêmico do processo (Tomada 5). Vive fora do guard do
    /// `ApiState` porque o port da decisão é `&self` e o reset chega por
    /// request — um `Mutex` próprio evita segurar o lock global.
    pub degradation: Arc<Mutex<DegradationLatch>>,
    /// Janela curta de certificados **observados** pela borda: `(tick, digest)`
    /// em hex. O governador rotaciona o `cert_digest` a cada quadro (~16 ms),
    /// então exigir igualdade só com o S0 do instante do POST rejeitaria um
    /// certificado genuíno sempre que o round-trip cruzasse um quadro.
    cert_window: VecDeque<(u64, String)>,
    /// Quantas vezes a telemetria rodou nesta borda (amostragem UB-05).
    telemetry_calls: u64,
    /// Última latência medida da prova de invariantes (reusada entre amostras).
    invariant_latency_us: Option<f64>,
    /// Cache da postura por `tick` do S0 (UB-04): evita 2 locks + I/O quando o
    /// quadro não mudou.
    posture_cache: Option<(u64, PostureView)>,
    /// Diário de undo compartilhado (UB-06): replay uma vez no `load`, depois
    /// cada request só anexa. O `ToolAgent` do pipeline usa este `Arc`.
    undo_backend: Arc<SgdbUndoBackend>,
    /// A borda está ligada em endereço de loopback? (UA-04: fora disso, 200+
    /// no corpo das rotas de ledger exige o segredo HITL.)
    loopback: bool,
    /// Atalho explícito de confiança local (só vale em loopback).
    local_trust: bool,
    /// Bytes reaplicados do diário de undo no startup.
    undo_recovered_bytes: usize,
    /// Observabilidade: falhas de auth (401), negacoes HITL (403), recibos
    /// v2 nulos com efeito liberado, e erros de accept.
    auth_failures: u64,
    hitl_denials: u64,
    receipt_nulls: u64,
    accept_errors: u64,
}

/// Quantos quadros recentes a borda aceita na janela de frescor do
/// `cert_digest` (~16 × 16 ms ≈ 250 ms).
const CERT_WINDOW: usize = 16;

/// A cada quantos requests a latência da prova de invariantes é remedida
/// (UB-05). Entre amostras o último valor medido é reutilizado.
const TELEMETRY_SAMPLE_EVERY: u64 = 64;

impl Default for ApiState {
    fn default() -> Self {
        Self {
            ledger: ScopeLedger::default(),
            store: None,
            auth: None,
            hitl: None,
            policy: None,
            requests: 0,
            bad_lines: 0,
            bus: Arc::new(TelemetryBus::new()),
            degradation: Arc::new(Mutex::new(DegradationLatch::new())),
            cert_window: VecDeque::with_capacity(CERT_WINDOW),
            telemetry_calls: 0,
            invariant_latency_us: None,
            posture_cache: None,
            undo_backend: Arc::new(SgdbUndoBackend::open_append_only(undo_journal_path())),
            // O default conservador é loopback (testes e CLI embutida).
            loopback: true,
            local_trust: false,
            undo_recovered_bytes: 0,
            auth_failures: 0,
            hitl_denials: 0,
            receipt_nulls: 0,
            accept_errors: 0,
        }
    }
}

impl ApiState {
    /// Estado vazio, sem auth nem persistência.
    pub fn new() -> Self {
        Self::default()
    }

    /// Estado a partir da configuração (carrega o ledger, se houver).
    pub fn load(cfg: &ApiConfig) -> std::io::Result<Self> {
        let mut state = Self {
            loopback: cfg.addr.ip().is_loopback(),
            local_trust: cfg.local_trust && cfg.addr.ip().is_loopback(),
            ..Self::default()
        };
        if let Some(path) = &cfg.ledger_path {
            let mut store = LedgerStore::new(path.clone(), cfg.max_ledger_bytes)?;
            let (records, bad) = store.load()?;
            for r in records {
                state.ledger.append(r);
            }
            state.bad_lines = bad;
            if store.should_compact() {
                let all: Vec<DraftRecord> = state.ledger.records().cloned().collect();
                store.compact(&all)?;
            }
            state.store = Some(store);
        }
        state.auth = cfg.token.clone().map(|token| AuthPolicy {
            token,
            organism: cfg.organism,
        });
        state.hitl = cfg
            .hitl_token
            .clone()
            .filter(|token| !token.trim().is_empty());
        state.policy = crate::agent::policy::load_from_env();
        // UB-06: reconstrói o diário de undo UMA vez no startup; cada request
        // depois só anexa (o backend é compartilhado pelo Arc). A reaplicação é
        // infalível (linhas truncadas são ignoradas), mas o contador fica
        // observável em `/health`.
        state.undo_recovered_bytes = state.undo_backend.recover();
        Ok(state)
    }

    /// Registros no ledger (todos os escopos).
    pub fn ledger_len(&self) -> usize {
        self.ledger.len()
    }

    /// Requisições atendidas.
    pub fn requests(&self) -> u64 {
        self.requests
    }

    /// Linhas inválidas encontradas ao carregar o arquivo.
    pub fn bad_lines(&self) -> usize {
        self.bad_lines
    }
}

/// Constrói o agente da borda a partir da config (T5: shard próprio).
///
/// `policy` é a [`PolicyMemory`] já carregada em [`ApiState`] (`AETHER_POLICY_PATH`).
/// Sem ela, `/v1/aether/agent` ignorava a política durável mesmo com JSON presente.
fn agent_from_cfg(
    cfg: &ApiConfig,
    policy: Option<crate::agent::policy::PolicyMemory>,
) -> AetherAgent {
    let mut agent_cfg = AgentConfig::default();
    if let Some(spec) = &cfg.sgdb {
        // Especialista de MEMÓRIA quando `--sgdb` está presente (JARBAS I3).
        // O MemoryExpert abre o próprio cliente em modo leitura; o transporte
        // é o único escritor do arquivo.
        agent_cfg.sgdb = Some(spec.clone());
    }
    agent_cfg.policy = policy;
    // W5.2: política EXP3 persistida, auth ≤ 120, sem LWW.
    agent_cfg.policy_path = Some(std::path::PathBuf::from(
        "target/aether_api_moe_policy.json",
    ));
    AetherAgent::new(agent_cfg)
}

/// Shard do SGDB (R9): cliente + último erro, sob o **próprio** Mutex — o I/O
/// de rede nunca é feito segurando o lock do [`ApiState`] (head-of-line
/// blocking de 1500 ms congelava a borda inteira).
///
/// O **status** é lido sem lock (`AtomicBool`): `/health`/`/props` não podem
/// esperar o mutex do edge, senão o I/O do SGDB volta a bloqueá-los.
#[derive(Debug, Default)]
pub struct SgdbEdge {
    client: Option<SgdbClient<Box<dyn Transport>>>,
    had_error: std::sync::atomic::AtomicBool,
    /// Spec canônica do servidor (W4.4: chat reusa, não reabre outro URL).
    spec: Option<String>,
}

impl SgdbEdge {
    /// Abre o cliente a partir da config (best-effort; offline → erro honesto).
    fn load(cfg: &ApiConfig) -> Self {
        let Some(spec) = &cfg.sgdb else {
            return Self::default();
        };
        let mut sgdb_cfg = SgdbConfig::from_env();
        if let Some(path) = &cfg.sgdb_outbox {
            sgdb_cfg.outbox = Some(path.clone());
        }
        if let Some(token) = &cfg.sgdb_token {
            sgdb_cfg.token = Some(token.clone());
        }
        sgdb_cfg.recall_k = sgdb_cfg.recall_k.max(32);
        match open(spec, sgdb_cfg) {
            Ok(client) => Self {
                client: Some(client),
                had_error: std::sync::atomic::AtomicBool::new(false),
                spec: Some(spec.clone()),
            },
            Err(e) => {
                eprintln!(
                    "aviso: neural-sgdb não abriu ({e}) — a borda segue só com o ledger local"
                );
                Self {
                    client: None,
                    had_error: std::sync::atomic::AtomicBool::new(true),
                    spec: Some(spec.clone()),
                }
            }
        }
    }

    /// Status do SGDB (`off`/`on`/`error`) — **sem lock** (atomics).
    pub fn status(&self) -> &'static str {
        if self.had_error.load(std::sync::atomic::Ordering::Relaxed) {
            return "error";
        }
        match &self.client {
            Some(_) => "on",
            None => "off",
        }
    }

    /// Spec do writer único deste processo (W4.4).
    pub fn spec(&self) -> Option<&str> {
        self.spec.as_deref()
    }
}

/// Liga o servidor em `addr` (porta `0` = efêmera).
pub fn bind(addr: SocketAddr) -> std::io::Result<TcpListener> {
    TcpListener::bind(addr)
}

/// Atende conexões em série (compatibilidade e testes simples).
pub fn serve(listener: TcpListener) -> std::io::Result<()> {
    serve_listener(listener, ApiConfig::default())
}

/// Atende conexões com `cfg.threads` workers e estado compartilhado.
pub fn serve_config(cfg: ApiConfig) -> std::io::Result<()> {
    let listener = bind(cfg.addr)?;
    serve_listener(listener, cfg)
}

/// Drena o que o cliente enviou e fecha (usado nas respostas de overload).
///
/// No Windows, fechar um socket com dados recebidos não lidos envia RST e o
/// cliente perde a resposta escrita (10054). Drenar antes do drop garante que
/// o `503` chegue. Cap de `4 * MAX_BODY` para não virar um amplificador.
fn drain_and_close(mut s: TcpStream) {
    let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
    let mut scratch = [0u8; 8192];
    let mut total = 0usize;
    loop {
        match s.read(&mut scratch) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                total += n;
                if total > 4 * MAX_BODY {
                    break;
                }
            }
        }
    }
    drop(s);
}

/// Atende um `TcpListener` já ligado.
pub fn serve_listener(listener: TcpListener, cfg: ApiConfig) -> std::io::Result<()> {
    #[cfg(panic = "abort")]
    eprintln!(
        "aviso: aether-api compilado com panic=abort — catch_unwind inativo; use --profile release-unwind"
    );
    let loaded = ApiState::load(&cfg)?;
    let policy = loaded.policy.clone();
    let state = Arc::new(Mutex::new(loaded));
    // R9 (sharding): o SGDB tem o próprio lock — rede nunca sob o lock global.
    let sgdb = Arc::new(Mutex::new(SgdbEdge::load(&cfg)));
    // T5 (sharding): o agente tem o próprio lock — `agent.run` (que pode
    // falar rede via MemoryExpert) nunca segura o lock do estado.
    let agent: Arc<Mutex<Option<AetherAgent>>> =
        Arc::new(Mutex::new(Some(agent_from_cfg(&cfg, policy))));
    let (tx, rx) = mpsc::sync_channel::<TcpStream>(cfg.queue_limit.max(1));
    let rx = Arc::new(Mutex::new(rx));
    let workers = cfg.threads.max(1);
    // Backpressure (R2): contador de conexões vivas; acima de `max_conns` o
    // accept responde 503 e fecha, em vez de acumular streams na fila.
    let conns = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let max_conns = cfg.max_conns.max(workers);

    let mut handles = Vec::with_capacity(workers);
    for _ in 0..workers {
        let rx = Arc::clone(&rx);
        let state = Arc::clone(&state);
        let sgdb = Arc::clone(&sgdb);
        let agent = Arc::clone(&agent);
        let conns = Arc::clone(&conns);
        handles.push(std::thread::spawn(move || loop {
            let next = {
                let guard = match rx.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };
                guard.recv()
            };
            match next {
                Ok(mut stream) => {
                    // Um panic dentro de `handle` (payload hostil que estoura
                    // índice no núcleo) não pode derrubar o worker nem envenenar
                    // o estado: o guard é recuperado com `into_inner` e a
                    // conexão recebe 500 — a borda continua atendendo.
                    //
                    // CONTRATO DE PERFIL: `catch_unwind` só captura panics que
                    // fazem *unwind*. Este guard é REAL quando a borda é
                    // construída com `--profile release-unwind`
                    // ([profile.release-unwind] no Cargo.toml, `panic =
                    // "unwind"`). Com `panic = "abort"` ([profile.release]) o
                    // runtime aborta o processo e este ramo é dead-code —
                    // política de abort vale para os demais binários. Tests
                    // rodam com unwind (Cargo ignora `panic` em perfis de
                    // test), então este ramo é exercitado pela suíte.
                    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        handle(&state, &sgdb, &agent, &mut stream)
                    }));
                    if outcome.is_err() {
                        // Best-effort: se o cabeçalho da resposta ainda não
                        // saiu, o cliente lê um 500 em vez de reset.
                        let _ = write_response(
                            &mut stream,
                            500,
                            &error_json("internal", "panic ao atender a requisição"),
                        );
                    }
                    drop(stream);
                    // A conexão deixou de estar "em serviço": libera o teto.
                    conns.fetch_sub(1, std::sync::atomic::Ordering::Release);
                }
                Err(_) => break,
            }
        }));
    }

    let mut accept_backoff = Duration::from_millis(10);
    for stream in listener.incoming() {
        match stream {
            Ok(mut s) => {
                accept_backoff = Duration::from_millis(10);
                // Reserva de slot sem lost update: CAS sobre o teto de conexões.
                let mut reserved = false;
                let mut cur = conns.load(std::sync::atomic::Ordering::Acquire);
                loop {
                    if cur >= max_conns {
                        break;
                    }
                    match conns.compare_exchange_weak(
                        cur,
                        cur + 1,
                        std::sync::atomic::Ordering::AcqRel,
                        std::sync::atomic::Ordering::Acquire,
                    ) {
                        Ok(_) => {
                            reserved = true;
                            break;
                        }
                        Err(actual) => cur = actual,
                    }
                }
                if !reserved {
                    // Sobrecarga explícita: 503 e fecha (o cliente pode tentar
                    // de novo) em vez de crescer a fila sem teto.
                    let _ = write_response(&mut s, 503, &error_json("overload", "fila cheia"));
                    drain_and_close(s);
                    continue;
                }
                match tx.try_send(s) {
                    Ok(()) => {}
                    Err(std::sync::mpsc::TrySendError::Full(mut s)) => {
                        conns.fetch_sub(1, std::sync::atomic::Ordering::Release);
                        let _ = write_response(&mut s, 503, &error_json("overload", "fila cheia"));
                        drain_and_close(s);
                    }
                    Err(std::sync::mpsc::TrySendError::Disconnected(s)) => {
                        conns.fetch_sub(1, std::sync::atomic::Ordering::Release);
                        drop(s);
                        break;
                    }
                }
            }
            Err(e) => {
                // A4-3: erro de accept não pode virar busy-loop (CPU 100%) nem
                // ser engolido sem log. Backoff exponencial limitado a 1 s.
                {
                    let mut st = lock_state(&state);
                    st.accept_errors += 1;
                }
                crate::log::event("api", &format!("accept error: {e}"));
                std::thread::sleep(accept_backoff);
                accept_backoff = (accept_backoff * 2).min(Duration::from_secs(1));
                continue;
            }
        }
    }
    drop(tx);
    for h in handles {
        let _ = h.join();
    }
    Ok(())
}

/// Atende **uma** conexão (útil em teste e em servidor embutido).
///
/// R9: recebe os dois shards por `Mutex` — o lock global do estado é tomado
/// **somente** nas seções que tocam ledger/agent/contadores; o I/O de rede do
/// SGDB acontece fora dele (ver `remember`/`cue`/`evidence_for`).
pub fn handle(
    state: &Mutex<ApiState>,
    sgdb: &Mutex<SgdbEdge>,
    agent: &Mutex<Option<AetherAgent>>,
    stream: &mut TcpStream,
) -> std::io::Result<()> {
    let Some(req) = read_request(stream)? else {
        return Ok(());
    };
    let started = std::time::Instant::now();
    if api_poisoned() {
        return write_reply(
            stream,
            Reply::Json(503, error_json("poisoned", "mutex envenenado: fail-closed")),
        );
    }
    // Contador de requests é atomicamente consistente com a fila de conexões.
    {
        let mut st = lock_state(state);
        st.requests += 1;
    }
    let reply = route(state, sgdb, agent, &req);
    // T14 (mitigado): telemetria por request — off por default (AETHER_LOG).
    crate::log::event(
        "api",
        &format!("{} {} {:?}", req.method, req.path, started.elapsed()),
    );
    write_reply(stream, reply)
}

struct Request {
    method: String,
    path: String,
    /// Query string crua (sem o `?`), lida só por sondas baratas e de leitura.
    /// Parâmetros desconhecidos (`caps`, `mask`, `authority`…) são ignorados
    /// de propósito: capacidade não vem do cliente.
    query: String,
    body: Vec<u8>,
    token: Option<String>,
    /// Cabeçalho `x-aether-hitl` (segredo HITL; nunca vem do corpo).
    hitl: Option<String>,
    host: Option<String>,
    origin: Option<String>,
    content_type: Option<String>,
    too_large: bool,
}

enum Reply {
    Json(u16, Json),
    /// Corpo JSON já serializado: evita `serialize → parse → serialize` na
    /// borda quando o payload nasce de um contrato `serde` (ex.: decisão).
    JsonBytes(u16, Vec<u8>),
    Sse(Vec<String>),
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<Request>> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    // Deadline **total** do request: o timeout de socket é por leitura; sem
    // isso um cliente que goteja bytes segura o worker indefinidamente.
    let deadline = Instant::now() + REQUEST_DEADLINE;
    let mut reader = BufReader::new(stream.try_clone()?);

    // Cabeçalho inteiro com teto global: lemos em blocos e paramos no
    // `\r\n\r\n`. Nenhuma linha cresce sem limite (o parser manual permitia).
    const MAX_HEAD: usize = 64 * 1024;
    let mut head: Vec<u8> = Vec::with_capacity(1024);
    let mut pending: Vec<u8> = Vec::new();
    let mut scan_from = 0usize;
    loop {
        if let Some(pos) = head[scan_from..].windows(4).position(|w| w == b"\r\n\r\n") {
            let end = scan_from + pos + 4;
            pending.extend_from_slice(&head[end..]);
            head.truncate(end);
            break;
        }
        scan_from = head.len().saturating_sub(3);
        if head.len() >= MAX_HEAD {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "cabeçalho acima do limite",
            ));
        }
        if Instant::now() > deadline {
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "deadline do request estourado",
            ));
        }
        let mut buf = [0u8; 4096];
        match reader.read(&mut buf) {
            Ok(0) => return Ok(None),
            Ok(n) => head.extend_from_slice(&buf[..n]),
            Err(e) => return Err(e),
        }
    }

    // Parser HTTP/1.1 auditado (httparse): request-line + headers.
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut parsed = httparse::Request::new(&mut headers);
    match parsed.parse(&head) {
        Ok(httparse::Status::Complete(_)) => {}
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "request HTTP inválida",
            ))
        }
    }
    let method = parsed.method.unwrap_or_default().to_string();
    let target = parsed.path.unwrap_or("/").to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target, String::new()),
    };

    let mut content_length = 0usize;
    let mut token: Option<String> = None;
    let mut hitl: Option<String> = None;
    let mut host: Option<String> = None;
    let mut origin: Option<String> = None;
    let mut content_type: Option<String> = None;
    for h in parsed.headers.iter() {
        if h.name.is_empty() {
            break;
        }
        let value = String::from_utf8_lossy(h.value);
        let v = value.trim();
        if h.name.eq_ignore_ascii_case("content-length") {
            content_length = v.parse().unwrap_or(0);
        } else if h.name.eq_ignore_ascii_case("authorization") {
            let low = v.to_ascii_lowercase();
            token = Some(if let Some(rest) = low.strip_prefix("bearer ") {
                v[v.len() - rest.len()..].to_string()
            } else {
                v.to_string()
            });
        } else if h.name.eq_ignore_ascii_case("x-aether-token") {
            token = Some(v.to_string());
        } else if h.name.eq_ignore_ascii_case("x-aether-hitl") {
            hitl = Some(v.to_string());
        } else if h.name.eq_ignore_ascii_case("host") {
            host = Some(v.to_string());
        } else if h.name.eq_ignore_ascii_case("origin") {
            origin = Some(v.to_string());
        } else if h.name.eq_ignore_ascii_case("content-type") {
            content_type = Some(v.to_string());
        }
    }

    let too_large = content_length > MAX_BODY;
    let mut body = Vec::new();
    if too_large {
        // Drena até 4× o limite para o 413 chegar antes do RST; com deadline.
        let mut scratch = [0u8; 8192];
        let mut left = content_length.min(MAX_BODY * 4);
        while left > 0 && Instant::now() <= deadline {
            let want = left.min(scratch.len());
            match reader.read(&mut scratch[..want]) {
                Ok(0) => break,
                Ok(n) => left -= n,
                Err(_) => break,
            }
        }
    } else if content_length > 0 {
        // O corpo pode ter chegado junto do cabeçalho no primeiro read.
        let from_pending = pending.len().min(content_length);
        body.extend_from_slice(&pending[..from_pending]);
        let mut left = content_length - from_pending;
        let mut scratch = [0u8; 8192];
        while left > 0 {
            if Instant::now() > deadline {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "deadline do request estourado",
                ));
            }
            let want = left.min(scratch.len());
            match reader.read(&mut scratch[..want]) {
                Ok(0) => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "corpo HTTP truncado",
                    ))
                }
                Ok(n) => {
                    body.extend_from_slice(&scratch[..n]);
                    left -= n;
                }
                Err(e) => return Err(e),
            }
        }
    }
    Ok(Some(Request {
        method,
        path,
        query,
        body,
        token,
        hitl,
        host,
        origin,
        content_type,
        too_large,
    }))
}

fn write_reply(stream: &mut TcpStream, reply: Reply) -> std::io::Result<()> {
    match reply {
        Reply::Json(status, body) => write_response(stream, status, &body),
        Reply::JsonBytes(status, body) => write_response_raw(stream, status, &body),
        Reply::Sse(chunks) => {
            write!(
                stream,
                "HTTP/1.1 200 OK\r\n\
                 content-type: text/event-stream; charset=utf-8\r\n\
                 cache-control: no-cache\r\n\
                 connection: close\r\n\
                 x-aether-version: {VERSION}\r\n\
                 x-aether-edge: text-phase-hash-lossy\r\n\
                 \r\n"
            )?;
            for c in chunks {
                stream.write_all(c.as_bytes())?;
                stream.flush()?;
            }
            Ok(())
        }
    }
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "OK",
    }
}

/// Cabeçalho comum (a única diferença entre as respostas é o corpo).
fn write_head(stream: &mut TcpStream, status: u16, content_length: usize) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status} {}\r\n\
         content-type: application/json; charset=utf-8\r\n\
         content-length: {content_length}\r\n\
         connection: close\r\n\
         x-aether-version: {VERSION}\r\n\
         x-aether-edge: text-phase-hash-lossy\r\n\
         \r\n",
        reason_phrase(status)
    )
}

fn write_response(stream: &mut TcpStream, status: u16, body: &Json) -> std::io::Result<()> {
    let text = body.to_text();
    write_head(stream, status, text.len())?;
    stream.write_all(text.as_bytes())?;
    stream.flush()
}

/// Igual a [`write_response`], mas o corpo já é JSON válido em bytes.
fn write_response_raw(stream: &mut TcpStream, status: u16, body: &[u8]) -> std::io::Result<()> {
    write_head(stream, status, body.len())?;
    stream.write_all(body)?;
    stream.flush()
}

static API_POISONED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn mark_poisoned() {
    API_POISONED.store(true, std::sync::atomic::Ordering::SeqCst);
}

fn api_poisoned() -> bool {
    API_POISONED.load(std::sync::atomic::Ordering::SeqCst)
}

/// Lock fail-closed: poison marca o processo e o próximo request recusa 503.
fn lock_state(state: &Mutex<ApiState>) -> std::sync::MutexGuard<'_, ApiState> {
    match state.lock() {
        Ok(guard) => guard,
        Err(poison) => {
            mark_poisoned();
            poison.into_inner()
        }
    }
}

/// Lock do shard do agente (T5). Poison = fail-closed.
fn lock_state_agent(
    agent: &Mutex<Option<AetherAgent>>,
) -> std::sync::MutexGuard<'_, Option<AetherAgent>> {
    match agent.lock() {
        Ok(guard) => guard,
        Err(poison) => {
            mark_poisoned();
            poison.into_inner()
        }
    }
}

/// Lock do shard SGDB. Poison = fail-closed.
fn lock_edge(sgdb: &Mutex<SgdbEdge>) -> std::sync::MutexGuard<'_, SgdbEdge> {
    match sgdb.lock() {
        Ok(guard) => guard,
        Err(poison) => {
            mark_poisoned();
            poison.into_inner()
        }
    }
}

fn host_is_loopback(raw: &str) -> bool {
    let h = raw.trim();
    if h.is_empty() {
        return false;
    }
    let host_only = if let Some(rest) = h.strip_prefix('[') {
        match rest.split_once(']') {
            Some((inner, after)) => {
                if !after.is_empty() && !after.starts_with(':') {
                    return false;
                }
                inner
            }
            None => return false,
        }
    } else {
        h.split(':').next().unwrap_or("")
    };
    host_only.eq_ignore_ascii_case("localhost") || host_only == "127.0.0.1" || host_only == "::1"
}

fn origin_is_local(raw: &str) -> bool {
    let o = raw.trim();
    let rest = o
        .strip_prefix("http://")
        .or_else(|| o.strip_prefix("https://"));
    let Some(authority) = rest else {
        return false;
    };
    if authority.contains('/') || authority.contains('@') {
        return false;
    }
    host_is_loopback(authority)
}

fn content_type_is_json(raw: Option<&str>) -> bool {
    let Some(ct) = raw else {
        return false;
    };
    ct.split(';')
        .next()
        .map(|m| m.trim().eq_ignore_ascii_case("application/json"))
        .unwrap_or(false)
}

fn route(
    state: &Mutex<ApiState>,
    sgdb: &Mutex<SgdbEdge>,
    agent: &Mutex<Option<AetherAgent>>,
    req: &Request,
) -> Reply {
    if req.too_large {
        return Reply::Json(413, error_json("payload_too_large", "corpo acima de 1 MiB"));
    }

    // Anti-DNS-rebinding: quando a borda escuta em loopback, rejeita Host não-local.
    let loopback = lock_state(state).loopback;
    if loopback {
        if let Some(h) = req.host.as_deref() {
            if !host_is_loopback(h) {
                return Reply::Json(
                    403,
                    error_json("forbidden_host", "cabeçalho Host não-loopback recusado"),
                );
            }
        }
    }
    // Anti-CSRF cross-origin: se Origin estiver presente, só aceita origens locais.
    if let Some(o) = req.origin.as_deref() {
        if !origin_is_local(o) {
            return Reply::Json(
                403,
                error_json("forbidden_origin", "cabeçalho Origin não-local recusado"),
            );
        }
    }
    // POSTs mutantes exigem Content-Type: application/json (evita simple-request CSRF).
    let is_mutating_post = matches!(
        (req.method.as_str(), req.path.as_str()),
        (
            "POST",
            "/v1/aether/remember"
                | "/v1/aether/memory/remember"
                | "/v1/aether/forget"
                | "/v1/aether/memory/forget"
                | "/v1/aether/agent"
                | "/v1/aether/decision"
                | "/v1/aether/verdict"
                | "/v1/chat/completions"
                | "/completion"
        )
    );
    if is_mutating_post && !content_type_is_json(req.content_type.as_deref()) {
        return Reply::Json(
            415,
            error_json(
                "unsupported_media_type",
                "POST mutante exige Content-Type: application/json",
            ),
        );
    }

    // Saúde e catálogo são públicos (probe); o resto exige token quando há auth.
    // Com `memory.write` no ToolAgent, o pipeline HTTP também exige token
    // quando a borda está configurada com auth (sem token, check_auth libera).
    let needs_auth = matches!(
        (req.method.as_str(), req.path.as_str()),
        (
            "POST",
            "/v1/aether/remember"
                | "/v1/aether/memory/remember"
                | "/v1/aether/cue"
                | "/v1/aether/solve"
                | "/v1/aether/agent"
                | "/v1/aether/decision"
                | "/v1/aether/verdict"
                | "/v1/aether/forget"
                | "/v1/aether/memory/forget"
                | "/v1/chat/completions"
                | "/completion"
        )
    );
    let bound = if needs_auth {
        match check_auth(state, req) {
            Ok(b) => b,
            Err(r) => return r,
        }
    } else {
        None
    };

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/health") => Reply::Json(200, health(state, sgdb, agent)),
        ("GET", "/props") => Reply::Json(200, props(state, sgdb, agent)),
        ("GET", "/v1/models") => Reply::Json(200, models()),
        // Onda 3A: contrato `S0Snapshot v1` como probe público (mesma classe
        // de /props: telemetria, não mutação).
        ("GET", "/v1/aether/s0-snapshot") => Reply::Json(200, s0_snapshot_route(state)),
        // Tomada 1: produto de propriocepção (`SystemPosture`) — a app externa
        // recebe postura de sistema, não os campos físicos do núcleo.
        ("GET", "/v1/aether/posture") => Reply::Json(200, posture_route(state)),
        ("GET", "/v1/stream/posture") => Reply::Sse(posture_stream(state, &req.query)),
        ("POST", "/v1/aether/remember") => remember(state, sgdb, req, bound, false),
        ("POST", "/v1/aether/memory/remember") => remember(state, sgdb, req, bound, true),
        ("POST", "/v1/aether/cue") => cue(state, sgdb, &req.body, bound),
        ("POST", "/v1/aether/solve") => solve(&req.body),
        ("POST", "/v1/aether/agent") => agent_route(state, sgdb, agent, &req.body, bound),
        ("POST", "/v1/aether/decision") => decision_route(state, req, bound),
        // Tomada 4: veredito 2D (`Act | Cite | Propose | Abstain`) — a borda
        // do nosd consulta antes de disparar skill/ação. Aditivo ao
        // `decision/1` (vegaml AND gate), que segue intacto.
        ("POST", "/v1/aether/verdict") => verdict_route(state, req, bound),
        ("POST", "/v1/aether/forget") => forget(state, req, bound, false),
        ("POST", "/v1/aether/memory/forget") => forget(state, req, bound, true),
        ("POST", "/v1/chat/completions") => chat(state, sgdb, &req.body, bound),
        ("POST", "/completion") => completion(state, sgdb, &req.body, bound),
        ("OPTIONS", _) => Reply::Json(204, Json::Null),
        _ => Reply::Json(
            404,
            error_json("not_found", "rota inexistente (ver docs/EXTERNAL_API.md)"),
        ),
    }
}

fn check_auth(state: &Mutex<ApiState>, req: &Request) -> Result<Option<u64>, Reply> {
    let st = lock_state(state);
    let Some(policy) = &st.auth else {
        return Ok(None);
    };
    match &req.token {
        Some(t) if token_eq(t, &policy.token) => Ok(policy.organism),
        _ => Err(Reply::Json(
            401,
            error_json("unauthorized", "token ausente ou inválido"),
        )),
    }
}

use crate::core::ct::token_eq;

/// Autoriza operação em autoridade `>= 200` (HITL).
///
/// O segredo é **do servidor** (`ApiConfig.hitl_token` / `AETHER_HITL_TOKEN`) e
/// chega em `x-aether-hitl` (ou em `Authorization`/`X-Aether-Token`, quando é o
/// mesmo segredo). O corpo (`authority`, `confirm`) nunca conta. Sem segredo
/// configurado não existe canal humano: 200/255 ficam indisponíveis.
fn hitl_authorized(state: &ApiState, req: &Request) -> bool {
    let Some(expected) = state.hitl.as_deref() else {
        return false;
    };
    if expected.trim().is_empty() {
        return false;
    }
    [req.hitl.as_deref(), req.token.as_deref()]
        .into_iter()
        .flatten()
        .any(|presented| token_eq(presented.trim(), expected))
}

fn note_hitl_denied(state: &Mutex<ApiState>, reason: &str) {
    {
        let mut st = lock_state(state);
        st.hitl_denials += 1;
    }
    crate::log::event("api", &format!("hitl denied: {reason}"));
}

fn scope_or_bound(value: Option<&Json>, bound: Option<u64>) -> Option<ScopeId> {
    match value {
        Some(v) => scope_from(Some(v)),
        None => bound.map(|organism| ScopeId::new(organism, 0, 0)),
    }
}

fn scope_allowed(scope: ScopeId, bound: Option<u64>) -> bool {
    match bound {
        Some(org) => scope.organism_id == org,
        None => true,
    }
}

fn health(
    state: &Mutex<ApiState>,
    sgdb: &Mutex<SgdbEdge>,
    agent: &Mutex<Option<AetherAgent>>,
) -> Json {
    let st = lock_state(state);
    // R9: /health NÃO espera o mutex do edge (I/O do SGDB em curso) — try_lock:
    // se ocupado, há cliente configurado e ativo → "on".
    let sgdb_status = match sgdb.try_lock() {
        Ok(edge) => edge.status(),
        Err(_) => "on",
    };
    // T5: idem para o agente — try_lock; ocupado = agente em solve → "on".
    let agent_on = match agent.try_lock() {
        Ok(a) => a.is_some(),
        Err(_) => true,
    };
    Json::obj([
        ("status", Json::str("ok")),
        ("engine", Json::str("aether")),
        ("version", Json::str(VERSION)),
        (
            "invariants",
            Json::obj([
                ("tokens", Json::num(0.0)),
                ("backprop", Json::num(0.0)),
                ("t0_ledger_calls", Json::num(0.0)),
            ]),
        ),
        ("requests", Json::num(st.requests as f64)),
        ("ledger_entries", Json::num(st.ledger_len() as f64)),
        ("persisted", Json::Bool(st.store.is_some())),
        (
            "ledger_bytes",
            Json::num(st.store.as_ref().map_or(0, LedgerStore::size) as f64),
        ),
        (
            "ledger_max_bytes",
            Json::num(st.store.as_ref().map_or(0, LedgerStore::max_bytes) as f64),
        ),
        ("auth", Json::Bool(st.auth.is_some())),
        ("bad_lines", Json::num(st.bad_lines as f64)),
        (
            "observability",
            Json::obj([
                ("auth_failures", Json::num(st.auth_failures as f64)),
                ("hitl_denials", Json::num(st.hitl_denials as f64)),
                ("receipt_nulls", Json::num(st.receipt_nulls as f64)),
                ("accept_errors", Json::num(st.accept_errors as f64)),
                (
                    "seqlock_retries",
                    Json::num(crate::platform::s0_mmap::seqlock_retries() as f64),
                ),
            ]),
        ),
        ("sgdb", Json::str(sgdb_status)),
        ("agent", Json::Bool(agent_on)),
    ])
}

fn props(
    state: &Mutex<ApiState>,
    sgdb: &Mutex<SgdbEdge>,
    _agent: &Mutex<Option<AetherAgent>>,
) -> Json {
    // Frame operacional de 32 B (identidade/regime) para a postura derivada:
    // lido **antes** do lock do estado da borda, e nunca do lock do agente.
    let (_, state_path) = frame_paths();
    let gov_frame = crate::platform::state_bridge::read_shared(&state_path)
        .ok()
        .and_then(|raw| crate::platform::state_bridge::decode_state(&raw));
    let st = lock_state(state);
    // R9: idem /health — o edge nunca bloqueia os probes.
    let sgdb_status = match sgdb.try_lock() {
        Ok(edge) => edge.status(),
        Err(_) => "on",
    };
    // Onda 3A (Fio 1): supervisão + S0 + tomadas do barramento — leitura via
    // `Arc` clone (nanosegundos), **sem** adquirir o lock do agente.
    let snapshot = st.bus.latest();
    let supervision = snapshot
        .as_ref()
        .map(|s| parse_json(s.supervision.to_json().as_bytes()).unwrap_or(Json::Null))
        .unwrap_or(Json::Null);
    let s0_json = snapshot
        .as_ref()
        .map(|s| s0_json_fields(&s.s0, gov_frame.as_ref()))
        .unwrap_or(Json::Null);
    let tomadas: Vec<Json> = snapshot
        .as_ref()
        .map(|s| {
            s.tomadas[..s.tomadas_len.min(crate::core::telemetry_bus::TOMADA_CAP)]
                .iter()
                .map(DecTomadaStatus::from_lite)
                .map(|t| t.to_json())
                .collect()
        })
        .unwrap_or_default();
    let bus_stats = Json::obj([
        ("published", Json::num(st.bus.published() as f64)),
        ("dropped", Json::num(st.bus.dropped() as f64)),
    ]);
    Json::obj([
        ("model_path", Json::str(MODEL_ID)),
        ("n_ctx", Json::num(PHASE_DIMS as f64)),
        ("total_slots", Json::num(1.0)),
        (
            "aether",
            Json::obj([
                ("version", Json::str(VERSION)),
                ("phase_dims", Json::num(PHASE_DIMS as f64)),
                ("ledger_entries", Json::num(st.ledger_len() as f64)),
                ("persisted", Json::Bool(st.store.is_some())),
                ("sgdb", Json::str(sgdb_status)),
                ("edge", Json::str("text-phase-hash-lossy")),
                // Freeze v0.1 — docs/V01_DELIVERY_PLAN.md
                (
                    "frontier",
                    Json::str(
                        "AETHER: computacao pos-token em sinal continuo; o nucleo nao tokeniza",
                    ),
                ),
                ("actions", Json::str("act|cite|propose|abstain")),
                // Onda 3A: telemetria real (não-gameável) do barramento.
                ("supervision", supervision),
                ("s0", s0_json),
                ("tomadas", Json::Arr(tomadas)),
                ("telemetry_bus", bus_stats),
                // Leitor de status T-MOE-HIER (default-off): sem lock do agente;
                // `may_enable`/roteamento MoE inalterado até artefato A5.
                (
                    "hier_moe",
                    crate::agent::HierMoeStatus::from_env_with(st.policy.as_ref()).to_json(),
                ),
            ]),
        ),
    ])
}

/// Quadro de estado resolvido para a borda: contrato S0 + frame de 32 B.
///
/// É a **borda interna** da Tomada 1: o consumidor externo nunca vê esses
/// campos crus, só o produto [`SystemPosture`] derivado deles.
#[derive(Clone, Debug)]
struct PostureView {
    /// Contrato `S0Snapshot` corrente, quando existe.
    s0: Option<S0Snapshot>,
    /// Frame operacional de 32 B (identidade/regime/papel), quando existe.
    state: Option<GovernorState>,
    /// Origem do S0: `telemetry_bus`, caminho do arquivo ou `none`.
    source: String,
}

/// Caminhos dos dois contratos publicados (`AETHER_S0_PATH`/`AETHER_STATE_PATH`).
fn frame_paths() -> (PathBuf, PathBuf) {
    let s0 = std::env::var("AETHER_S0_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| crate::platform::state_bridge::default_s0_path());
    let st = std::env::var("AETHER_STATE_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| crate::platform::state_bridge::default_state_path());
    (s0, st)
}

/// Resolve o quadro corrente em ordem de frescor: barramento (produção
/// em-processo) → arquivos canônicos → nenhum. Nunca inventa zero.
fn posture_view(state: &Mutex<ApiState>) -> PostureView {
    let (s0_path, state_path) = frame_paths();
    // UB-04: um lock lê barramento + cache. No hit não há segundo lock nem
    // leitura de arquivo. A chave é o `tick` do S0 (o frame é publicado junto).
    let (bus_s0, cached_hit) = {
        let st = lock_state(state);
        let bus = st.bus.latest().map(|snap| snap.s0);
        let hit = match (bus, &st.posture_cache) {
            (Some(s0), Some((tick, view))) if *tick == s0.tick => Some(view.clone()),
            _ => None,
        };
        (bus, hit)
    };
    if let Some(view) = cached_hit {
        return view;
    }
    // B7: no Windows consome o frame v2 publicado em mem?ria compartilhada
    // pelo governador (seqlock), antes de cair no arquivo.
    #[cfg(windows)]
    if bus_s0.is_none() {
        let shared = crate::platform::s0_mmap::SharedFrameReader::open(
            crate::platform::s0_mmap::SHARED_FRAME_NAME,
        )
        .ok()
        .and_then(|reader| reader.read())
        .and_then(|raw| crate::platform::state_bridge::FrameV2Bridge::decode(&raw));
        if let Some((s0, state_frame)) = shared {
            let view = PostureView {
                s0: Some(s0),
                state: Some(state_frame),
                source: "shared_memory".to_string(),
            };
            let mut st = lock_state(state);
            observe_cert_locked(&mut st, &s0);
            st.posture_cache = Some((s0.tick, view.clone()));
            return view;
        }
    }
    let frame = crate::platform::state_bridge::read_shared(&state_path)
        .ok()
        .and_then(|raw| crate::platform::state_bridge::decode_state(&raw));
    let view = if let Some(s0) = bus_s0 {
        PostureView {
            s0: Some(s0),
            state: frame,
            source: "telemetry_bus".to_string(),
        }
    } else {
        match crate::platform::state_bridge::read_shared(&s0_path)
            .ok()
            .and_then(|raw| S0Snapshot::decode(&raw))
        {
            Some(s0) => PostureView {
                s0: Some(s0),
                state: frame,
                source: s0_path.display().to_string(),
            },
            None => PostureView {
                s0: None,
                state: None,
                source: "none".to_string(),
            },
        }
    };
    // Toda leitura de postura é um quadro observado: alimenta a janela de
    // frescor do `cert_digest` e o cache por tick no MESMO lock.
    if let Some(s0) = view.s0 {
        let mut st = lock_state(state);
        observe_cert_locked(&mut st, &s0);
        st.posture_cache = Some((s0.tick, view.clone()));
    }
    view
}

/// Campos do contrato `S0Snapshot v1` em JSON (com frame hex e digest).
///
/// Inclui o produto derivado `posture`/`posture_code` — aditivo, os campos
/// físicos continuam disponíveis para diagnóstico.
fn s0_json_fields(s0: &S0Snapshot, state: Option<&GovernorState>) -> Json {
    let frame = s0.encode();
    let hex: String = frame.iter().map(|b| format!("{b:02x}")).collect();
    let digest: String = s0
        .content_digest()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let cert: String = s0.cert_digest.iter().map(|b| format!("{b:02x}")).collect();
    let posture = SystemPosture::derive(s0, state);
    Json::obj([
        ("schema", Json::str("AES0")),
        ("version", Json::num(f64::from(1u16))),
        ("bytes", Json::num(f64::from(80u16))),
        ("tick", Json::num(s0.tick as f64)),
        ("r_order", Json::num(f64::from(s0.r_order))),
        ("free_energy", Json::num(f64::from(s0.free_energy))),
        ("self_field_err", Json::num(f64::from(s0.self_field_err))),
        ("contradictions", Json::num(f64::from(s0.contradictions))),
        ("flow_regime", Json::num(f64::from(s0.flow_regime))),
        ("niche_role", Json::num(f64::from(s0.niche_role))),
        ("flags", Json::num(f64::from(s0.flags))),
        ("posture", Json::str(posture.as_str())),
        ("posture_code", Json::num(f64::from(posture.code()))),
        ("frame_hex", Json::str(hex)),
        ("content_digest", Json::str(digest)),
        // O que o veredito confere: o certificado que sustenta o quadro.
        // Digest zerado = o governador não publicou certificado.
        ("cert_digest", Json::str(cert)),
    ])
}

/// Capacidades que a borda pública anuncia para a postura corrente.
///
/// Resolvidas por [`CapGate`] a partir de um sujeito **anônimo**: é o piso
/// garantido a qualquer cliente. Parâmetros de query (`caps`, `mask`,
/// `authority`) não entram na conta — capacidade não vem do cliente.
fn capabilities_json(posture: SystemPosture) -> Json {
    capabilities_json_for(None, posture)
}

/// Capacidades resolvidas para um sujeito concreto (ou anônimo).
/// `CapGate` olha a postura: a mesma autoridade vale menos em alerta.
fn capabilities_json_for(subject: Option<Subject>, posture: SystemPosture) -> Json {
    let caps = CapGate::resolve(subject, posture).caps();
    let mut pairs: Vec<(String, Json)> = Vec::with_capacity(Capability::ALL.len());
    for cap in Capability::ALL {
        pairs.push((cap.name().to_string(), Json::Bool(caps.contains(cap))));
    }
    Json::Obj(pairs)
}

/// Produto externo da Tomada 1 (`aether.posture/1`).
fn posture_json(view: &PostureView) -> Json {
    let Some(s0) = view.s0.as_ref() else {
        return Json::obj([
            ("schema", Json::str("aether.posture/1")),
            ("posture", Json::Null),
            ("posture_code", Json::Null),
            ("source", Json::str("none")),
            ("identity_confidence", Json::Null),
            ("niche_role", Json::Null),
            ("degraded", Json::Bool(false)),
            ("capabilities", capabilities_json(SystemPosture::Normal)),
            ("s0", Json::Null),
        ]);
    };
    let posture = SystemPosture::derive(s0, view.state.as_ref());
    let identity = view.state.as_ref().map_or(Json::Null, |st| {
        Json::num(f64::from(st.identity_confidence))
    });
    Json::obj([
        ("schema", Json::str("aether.posture/1")),
        ("posture", Json::str(posture.as_str())),
        ("posture_code", Json::num(f64::from(posture.code()))),
        ("source", Json::str(view.source.as_str())),
        ("identity_confidence", identity),
        ("niche_role", Json::num(f64::from(s0.niche_role))),
        (
            "degraded",
            Json::Bool(posture == SystemPosture::DegradedLocked),
        ),
        ("capabilities", capabilities_json(posture)),
        ("s0", s0_json_fields(s0, view.state.as_ref())),
    ])
}

/// Rota `/v1/aether/s0-snapshot` (Onda 3A, Fio 2).
///
/// Fonte em ordem de frescor: (1) snapshot do barramento (produção em-processo,
/// `T2` publica); (2) arquivo canônico do governador (`<shared_dir>/aether_s0.bin`,
/// override `AETHER_S0_PATH`), validando magic/CRC/versão; (3) honesto `null`
/// com `source: "none"` — nunca zero que pareceria bom.
fn s0_snapshot_route(state: &Mutex<ApiState>) -> Json {
    let view = posture_view(state);
    let Some(s0) = view.s0.as_ref() else {
        return Json::obj([
            ("schema", Json::str("AES0")),
            ("s0", Json::Null),
            ("source", Json::str("none")),
        ]);
    };
    let mut fields = match s0_json_fields(s0, view.state.as_ref()) {
        Json::Obj(fields) => fields,
        _ => Vec::new(),
    };
    fields.push(("source".into(), Json::str(view.source.as_str())));
    Json::Obj(fields)
}

/// Rota `/v1/aether/posture` — produto de propriocepção (Tomada 1).
fn posture_route(state: &Mutex<ApiState>) -> Json {
    posture_json(&posture_view(state))
}

/// Orçamento total de uma resposta SSE de postura (nunca segura o worker
/// mais do que isso, mesmo com cliente pedindo o máximo).
const POSTURE_STREAM_BUDGET_MS: usize = 1500;

/// Lê um inteiro da query string, com clamp em `1..=max` e default.
fn query_num(query: &str, key: &str, default: usize, max: usize) -> usize {
    query
        .split('&')
        .find_map(|kv| match kv.split_once('=') {
            Some((k, v)) if k == key => v.parse::<usize>().ok(),
            _ => None,
        })
        .map_or(default, |v| v.clamp(1, max))
}

/// Rota `/v1/stream/posture` — a mesma postura em SSE, com amostras limitadas.
///
/// `samples` ≤ 8 (default 4) e `interval_ms` ≤ 250 (default 100), com orçamento
/// total de [`POSTURE_STREAM_BUDGET_MS`]. Sem contrato publicado, as amostras
/// saem com `posture: null` e `source: "none"` — abstenção honesta, não zero.
fn posture_stream(state: &Mutex<ApiState>, query: &str) -> Vec<String> {
    let interval_ms = query_num(query, "interval_ms", 100, 250);
    let samples = query_num(query, "samples", 4, 8).min(1 + POSTURE_STREAM_BUDGET_MS / interval_ms);
    let mut out = Vec::with_capacity(samples + 1);
    for i in 0..samples {
        let view = posture_view(state);
        out.push(format!(
            "event: posture\ndata: {}\n\n",
            posture_json(&view).to_text()
        ));
        if i + 1 < samples {
            std::thread::sleep(Duration::from_millis(interval_ms as u64));
        }
    }
    out.push("data: [DONE]\n\n".to_string());
    out
}

/// Onda 3A (Fio 1): publica o snapshot de telemetria na borda `T2`.
///
/// Supervisão derivada dos **contadores reais** do agente (não-gameável:
/// `false_act_rate` e `abstention_coverage` são um par obrigatório), latência
/// de prova medida de verdade, `S0` do contrato publicado (arquivo) e o
/// inventário honesto das tomadas. Publicação com `try_lock`: em contenção a
/// telemetria é descartada e o turno segue — nada bloqueia o agente.
fn publish_telemetry(state: &Mutex<ApiState>, metrics: crate::agent::AgentMetrics) {
    let mut snap = TelemetrySnapshot::empty();
    // UB-05: medir a prova custa ~1,8 µs; amostrar a cada K requests mantém o
    // valor publicado sem pagar a medição em 100% dos pedidos.
    let (latency, dec, hier_moe) = {
        let mut st = lock_state(state);
        st.telemetry_calls = st.telemetry_calls.wrapping_add(1);
        if st.telemetry_calls == 1 || st.telemetry_calls % TELEMETRY_SAMPLE_EVERY == 0 {
            st.invariant_latency_us = measure_invariant_proof_latency_us(32);
        }
        (
            st.invariant_latency_us,
            DecTomadaStatus::from_env_with(st.policy.as_ref()).lite(),
            crate::agent::HierMoeStatus::from_env_with(st.policy.as_ref()).as_tomada_lite(),
        )
    };
    snap.supervision =
        SupervisionSnapshot::from_counts(metrics.acts, metrics.abstentions, metrics.runs)
            .with_invariant_latency(latency.unwrap_or(0.0));
    // Fio 2: `S0Snapshot` do arquivo canônico (governador/daemon), se houver.
    let s0_path = std::env::var("AETHER_S0_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| crate::platform::state_bridge::default_s0_path());
    if let Ok(raw) = crate::platform::state_bridge::read_shared(&s0_path) {
        if let Some(s0) = S0Snapshot::decode(&raw) {
            snap.s0 = s0;
        }
    }
    // Inventário honesto das tomadas (Classe A/B/C na auditoria Onda 3).
    snap.push_tomada(dec); // T-DEC (Classe C)
    snap.push_tomada(crate::agent::graph::tomada_status().lite()); // T-GRAPH (Classe B)
    let mut moe = TomadaStatusLite::new("T-MOE", "exp3").with_reason("moe_router");
    moe.enabled = cfg!(feature = "agent");
    moe.degraded = false;
    snap.push_tomada(moe); // T-MOE (Classe B)
                           // T-MOE-HIER: status default-off; enabled == may_enable (exige medida A5).
    snap.push_tomada(hier_moe);
    let mut xp = TomadaStatusLite::new("T-XP", "ising").with_reason("solver_t1");
    xp.enabled = true;
    xp.degraded = false;
    snap.push_tomada(xp); // T-XP (Classe B)
    snap.push_tomada(TomadaStatusLite::new("T-SENSOR", "stub").with_reason("feature_off")); // Classe A off na borda
    if let Ok(st) = state.try_lock() {
        st.bus.try_publish(snap);
    }
}

/// `/v1/models` — canônico **e** alias (o engine do OJ consome o alias).
///
/// `root` marca o id canônico; `alias_of` marca o apelido estável. Clientes
/// antigos que só comparam `id` continuam funcionando nos dois sentidos.
fn models() -> Json {
    let entries = MODEL_IDS
        .iter()
        .map(|id| {
            let mut pairs: Vec<(String, Json)> = vec![
                ("id".into(), Json::str(*id)),
                ("object".into(), Json::str("model")),
                ("owned_by".into(), Json::str("aether")),
                ("created".into(), Json::num(0.0)),
                ("root".into(), Json::str(MODEL_ID)),
            ];
            if *id != MODEL_ID {
                pairs.push(("alias_of".into(), Json::str(MODEL_ID)));
            }
            Json::Obj(pairs)
        })
        .collect();
    Json::obj([("object", Json::str("list")), ("data", Json::Arr(entries))])
}

/// Grava um fato no ledger (F1).
///
/// Dois contratos explícitos, por rota:
///
/// * `/v1/aether/remember` — **ledger local confiável** (organismo/chat e
///   avaliação): a `authority` do corpo é o mandato e é preservada (0..=255).
///   É a rota que a documentação usa para semear fatos com 255.
/// * `/v1/aether/memory/remember` — **memória exposta ao cliente**: ignora a
///   autoridade do corpo. Fato novo entra em [`AUTHORITY_QUARANTINE`] (96), e
///   200/255 só com o segredo HITL do servidor no cabeçalho (promoção
///   server-side). A resposta informa `authority` efetiva e, quando o pedido
///   foi rebaixado, `authority_requested`.
fn remember(
    state: &Mutex<ApiState>,
    sgdb: &Mutex<SgdbEdge>,
    req: &Request,
    bound: Option<u64>,
    memory: bool,
) -> Reply {
    let doc = match parse_json(&req.body) {
        Ok(v) => v,
        Err(e) => return Reply::Json(e.0, e.1),
    };
    let Some(scope) = scope_or_bound(doc.get("scope"), bound) else {
        return bad("scope ausente: use {organism,run,app}");
    };
    if !scope_allowed(scope, bound) {
        return forbidden(scope, bound);
    }
    let Some(phases) = phases_from(doc.get("phases"), PHASE_FLOATS) else {
        return bad("phases ausente, ímpar ou com mais de 320 floats");
    };
    let key = match key_from(doc.get("key")) {
        Some(k) => k,
        None => return bad("key ausente (número ou string decimal)"),
    };
    let certificate = cert_from(doc.get("certificate"));
    let requested = doc
        .get("authority")
        .and_then(Json::as_u64)
        .unwrap_or(0)
        .min(255) as u8;
    let layer = match doc.get("layer").and_then(Json::as_u64).unwrap_or(4) {
        2 => Layer::L2Episodic,
        6 => Layer::L6Graph,
        _ => Layer::L4Semantic,
    };
    let tick = doc.get("tick").and_then(Json::as_u64).unwrap_or(0);
    let wall_ms = doc
        .get("wall_ms")
        .and_then(Json::as_u64)
        .unwrap_or_else(now_ms);

    // --- Fase A (lock curto do estado): HITL + append + compactação ---------
    // R9: nada de rede aqui — a chamada SGDB de 1500 ms antes congelava a
    // borda inteira (head-of-line blocking sob o lock global).
    let authority;
    let demoted;
    let persisted;
    let mut compacted = false;
    let mut compact_error: Option<String> = None;
    let scope_key;
    let total;
    let record;
    {
        let mut st = lock_state(state);
        // Teto antes de qualquer escrita (disco e memória ficam coerentes).
        if st.ledger.len() >= MAX_LEDGER_ENTRIES {
            return Reply::Json(
                503,
                error_json(
                    "ledger_full",
                    "ledger atingiu o teto; reinicie ou compacte antes de gravar",
                ),
            );
        }
        // V-12/I3: `authority >= 200` exige HITL em TODA configuração. A única
        // exceção é confiança local explícita (`ApiConfig::local_trust`) nas
        // rotas de ledger em loopback; memória exposta nunca usa o atalho.
        let hitl_ok = hitl_authorized(&st, req);
        let local_mandate = !memory && requested >= AUTHORITY_HITL && st.local_trust && st.loopback;
        if requested >= AUTHORITY_HITL && !hitl_ok && !local_mandate {
            st.hitl_denials += 1;
            crate::log::event("api", "hitl denied: remember authority >= 200");
            return Reply::Json(
                403,
                error_json(
                    "hitl_required",
                    "authority >= 200 exige x-aether-hitl (ou local_trust em loopback para ledger)",
                ),
            );
        }
        // Rota de memória: o cliente não promove abaixo de 200; em 200+ só o
        // segredo HITL do servidor promove. Rota de ledger (`/v1/aether/remember`):
        // sem `x-aether-hitl` (e sem `local_trust` em loopback), cap em `<= 120`
        // (remove aceite de 128..=199 sem HITL).
        const REMEMBER_NO_HITL_CAP: u8 = 120;
        let ledger_trusted = !memory && (hitl_ok || (st.local_trust && st.loopback));
        authority = if ledger_trusted || (requested >= AUTHORITY_HITL && hitl_ok) {
            requested
        } else if !memory {
            requested.min(REMEMBER_NO_HITL_CAP)
        } else {
            AUTHORITY_QUARANTINE
        };
        demoted = requested > authority;
        record = DraftRecord {
            key,
            layer,
            certificate,
            authority,
            scope,
            tick,
            wall_ms,
            payload: phases_to_payload(&phases),
        };
        scope_key = record.scope_key();
        let mut p = false;
        if let Some(store) = st.store.as_mut() {
            match store.append(&record) {
                Ok(()) => p = true,
                Err(e) => {
                    return Reply::Json(
                        500,
                        error_json("ledger_io", &format!("falha ao gravar: {e}")),
                    )
                }
            }
        }
        persisted = p;
        st.ledger.append(record.clone());
        // W4.5: remember pode alimentar JSONL — invalida cache de fatos.
        crate::agent::experts::invalidate_facts_cache();

        // Compactação: reescreve só os vivos quando o arquivo passa do teto.
        if st.store.as_ref().map(LedgerStore::should_compact) == Some(true) {
            let all: Vec<DraftRecord> = st.ledger.records().cloned().collect();
            if let Some(store) = st.store.as_mut() {
                match store.compact(&all) {
                    Ok(()) => compacted = true,
                    Err(e) => compact_error = Some(e.to_string()),
                }
            }
        }
        total = st.ledger.len();
    }

    // --- Fase B (SEM lock): rede SGDB ---------------------------------------
    // O contrato do SGDB é fase complexa (`re, im`); a borda HTTP fala fases
    // puras. Converte na fronteira para um único formato durável.
    let durable = DraftRecord {
        payload: phases_to_complex(&record.payload),
        ..record.clone()
    };
    let sgdb_state;
    {
        let mut edge = lock_edge(sgdb);
        let result = edge
            .client
            .as_mut()
            .map(|client| client.remember_records(std::slice::from_ref(&durable)));
        match result {
            Some(Ok(1)) => {
                sgdb_state = "stored";
                edge.had_error
                    .store(false, std::sync::atomic::Ordering::Relaxed);
            }
            Some(Ok(_)) => {
                sgdb_state = "empty";
                edge.had_error
                    .store(false, std::sync::atomic::Ordering::Relaxed);
            }
            Some(Err(e)) => {
                sgdb_state = "offline";
                edge.had_error
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                let _ = e;
            }
            None => sgdb_state = "off",
        }
    }

    let mut fields: Vec<(String, Json)> = vec![
        ("stored".into(), Json::Bool(true)),
        ("persisted".into(), Json::Bool(persisted)),
        ("compacted".into(), Json::Bool(compacted)),
        // Autoridade **efetiva** (servidor): o corpo não promove.
        ("authority".into(), Json::num(f64::from(authority))),
        ("scope".into(), scope_json(scope)),
        ("scope_key".into(), Json::str(scope_key)),
        ("total".into(), Json::num(total as f64)),
        ("sgdb".into(), Json::str(sgdb_state)),
    ];
    if demoted {
        fields.push((
            "authority_requested".into(),
            Json::num(f64::from(requested)),
        ));
    }
    if let Some(e) = compact_error {
        fields.push(("compact_error".into(), Json::str(e)));
    }
    Reply::Json(200, Json::Obj(fields))
}

/// Remove um fato do escopo e grava o túmulo (para não ressuscitar no boot).
///
/// Dois contratos explícitos, por rota:
///
/// * `/v1/aether/forget` — **ledger local confiável**: a `authority` do corpo é
///   o mandato (como em `remember`). `< 200` → `403 authority_required`;
///   `200..=254` grava túmulo e **não** purga (`forgot:false`, HITL pendente);
///   `255` purga **somente** com store (túmulo antes do purge); sem store →
///   `500 ledger_io` (MSG 0413/0415 — sem purge silencioso).
/// * `/v1/aether/memory/forget` — memória exposta ao cliente: o corpo não
///   concede poder. `200/255` exigem o **segredo HITL do servidor** no
///   cabeçalho `x-aether-hitl` (ou `Authorization`/`X-Aether-Token`, quando for
///   o mesmo segredo); sem ele, `403 hitl_required`. Para 255 exige ledger
///   persistente (túmulo durável antes do purge), senão `500 ledger_io`.
///
/// Em ambas, o túmulo é gravado **antes** da remoção: se o disco falhar (ou não
/// houver store), o fato continua citável e o cliente vê `500`, em vez de
/// perder o registro sem rastro.
fn forget(state: &Mutex<ApiState>, req: &Request, bound: Option<u64>, memory: bool) -> Reply {
    let doc = match parse_json(&req.body) {
        Ok(v) => v,
        Err(e) => return Reply::Json(e.0, e.1),
    };
    let Some(scope) = scope_or_bound(doc.get("scope"), bound) else {
        return bad("scope ausente: use {organism,run,app}");
    };
    if !scope_allowed(scope, bound) {
        return forbidden(scope, bound);
    }
    let Some(key) = key_from(doc.get("key")) else {
        return bad("key ausente (número ou string decimal)");
    };
    let authority = doc
        .get("authority")
        .and_then(Json::as_u64)
        .unwrap_or(0)
        .min(255) as u8;
    if authority < AUTHORITY_HITL {
        return Reply::Json(
            403,
            error_json(
                "authority_required",
                "forget exige authority >= 200 (túmulo + HITL)",
            ),
        );
    }
    // V-12/I3: rota de memória sempre exige o segredo do servidor; rota de
    // ledger também, salvo confiança local explícita em loopback.
    let (hitl_ok, local_mandate) = {
        let st = lock_state(state);
        let local = !memory && st.local_trust && st.loopback;
        (hitl_authorized(&st, req), local)
    };
    if !hitl_ok && !local_mandate {
        note_hitl_denied(state, "forget 200/255 sem segredo HITL");
        return Reply::Json(
            403,
            error_json(
                "hitl_required",
                "forget 200/255 exige o segredo HITL do servidor (x-aether-hitl)",
            ),
        );
    }
    let reason = doc.get("reason").and_then(Json::as_str).unwrap_or("manual");

    // Tudo abaixo é compute-local (ledger/store): lock único do estado.
    let mut st = lock_state(state);
    // Só grava túmulo de chave existente: um `forget` de chave ausente não pode
    // matar uma escrita futura com a mesma chave no próximo boot.
    let exists = st.ledger.scoped(scope).any(|r| r.key == key);
    // Túmulo ANTES da remoção (ADR-014: intenção antes do efeito).
    let mut tombstoned = false;
    if exists {
        if let Some(store) = st.store.as_mut() {
            if let Err(e) = store.tombstone(scope, key, reason, now_ms()) {
                return Reply::Json(
                    500,
                    error_json("ledger_io", &format!("falha ao gravar túmulo: {e}")),
                );
            }
            tombstoned = true;
        } else if authority == AUTHORITY_HUMAN {
            // Sem store não há túmulo durável: purgar apagaria o fato e ele
            // ressuscitaria no próximo boot (MSG 0413/0415 — ledger e memory).
            return Reply::Json(
                500,
                error_json("ledger_io", "sem store para gravar o túmulo antes do purge"),
            );
        }
    }
    // 200..=254 é HITL: marca, mas não purga (o purge é o 255 autorizado).
    let hitl = authority < AUTHORITY_HUMAN;
    let removed = if hitl {
        false
    } else {
        st.ledger.forget(scope, key)
    };
    let mut fields: Vec<(String, Json)> = vec![
        ("forgot".into(), Json::Bool(removed)),
        ("tombstoned".into(), Json::Bool(tombstoned)),
        ("key".into(), Json::str(key.to_string())),
        ("scope".into(), scope_json(scope)),
        ("remaining".into(), Json::num(st.ledger.len() as f64)),
    ];
    // Campo só no ramo novo: a resposta do purge 255 autorizado mantém o shape
    // antigo (`forgot`/`tombstoned`/`key`/`scope`/`remaining`).
    if hitl {
        fields.insert(2, ("hitl".into(), Json::Bool(true)));
    }
    Reply::Json(200, Json::Obj(fields))
}

fn cue(state: &Mutex<ApiState>, sgdb: &Mutex<SgdbEdge>, body: &[u8], bound: Option<u64>) -> Reply {
    let doc = match parse_json(body) {
        Ok(v) => v,
        Err(e) => return Reply::Json(e.0, e.1),
    };
    let Some(scope) = scope_or_bound(doc.get("scope"), bound) else {
        return bad("scope ausente: use {organism,run,app}");
    };
    if !scope_allowed(scope, bound) {
        return forbidden(scope, bound);
    }
    let Some(query) = phases_from(doc.get("query"), PHASE_FLOATS) else {
        return bad("query ausente, ímpar ou com mais de 320 floats");
    };
    // Fase A (lock curto): score local. O guard morre ANTES da rede.
    let mut out = vec![0.0f32; query.len()];
    let mut result;
    let mut source = "local";
    let needs_remote;
    {
        let mut st = lock_state(state);
        result = st.ledger.cue_scored(scope, &query, &mut out);
        needs_remote = !matches!(&result, Ok((_, score)) if *score >= MIN_SCORE);
    }
    if needs_remote {
        // Fase B (sem lock do estado): rede SGDB. Sem hit local (ex.:
        // processo reiniciou): reacende do SGDB e tenta de novo. O ledger
        // textual não substitui a fase — ele a reacende.
        // NUNCA tomar `lock_state` aqui: o Mutex não é reentrante.
        let hydrated = hydrate_from_sgdb(sgdb, scope);
        if !hydrated.is_empty() {
            let mut st = lock_state(state);
            let mut added = 0usize;
            for record in hydrated {
                if st.ledger.len() >= MAX_LEDGER_ENTRIES {
                    break;
                }
                if !st.ledger.has_key(scope, record.key) {
                    st.ledger.append(record);
                    added += 1;
                }
            }
            if added > 0 {
                result = st.ledger.cue_scored(scope, &query, &mut out);
                source = "sgdb";
            }
        }
    }
    let cross = {
        let st = lock_state(state);
        (
            st.ledger.cross_scope_hits(),
            st.ledger.cross_scope_skipped(),
        )
    };
    match result {
        Ok((hit, score)) if score >= MIN_SCORE => Reply::Json(
            200,
            Json::obj([
                ("abstain", Json::Bool(false)),
                ("hits", Json::num(hit.hits as f64)),
                ("key", Json::str(hit.key.to_string())),
                ("authority", Json::num(f64::from(hit.authority))),
                ("score", Json::num(f64::from(score))),
                ("source", Json::str(source)),
                (
                    "phases",
                    Json::Arr(out.iter().map(|p| Json::num(f64::from(*p))).collect()),
                ),
                (
                    "isolation",
                    Json::obj([
                        ("cross_scope_hits", Json::num(cross.0 as f64)),
                        ("cross_scope_skipped", Json::num(cross.1 as f64)),
                    ]),
                ),
            ]),
        ),
        Ok((_, score)) => Reply::Json(200, abstain_scored("low_similarity", score)),
        Err(BridgeError::EmptyScope) => Reply::Json(200, abstain("empty_scope")),
        Err(e) => Reply::Json(400, error_json("cue_failed", &e.to_string())),
    }
}

/// Reacende o cache local com os documentos de fase do escopo no SGDB.
///
/// Devolve quantos registros entraram. Falha de rede não derruba o `cue`:
/// apenas registra o erro no shard SGDB (`/health` mostra `sgdb: error`).
/// R9: o I/O acontece fora do lock do estado; os hits são re-anexados sob
/// lock curto no fim.
fn hydrate_from_sgdb(sgdb: &Mutex<SgdbEdge>, scope: ScopeId) -> Vec<DraftRecord> {
    let mut edge = lock_edge(sgdb);
    let Some(client) = edge.client.as_mut() else {
        return Vec::new();
    };
    match client.recall_scope(scope, 32) {
        Ok(hits) => hits
            .into_iter()
            .map(|hit| DraftRecord {
                key: hit.doc.key,
                layer: hit.doc.layer,
                certificate: hit.doc.certificate,
                authority: hit.authority,
                scope: hit.doc.scope,
                tick: hit.doc.tick,
                wall_ms: hit.doc.wall_ms,
                payload: complex_to_phases(&hit.doc.payload),
            })
            .collect(),
        Err(_) => {
            edge.had_error
                .store(true, std::sync::atomic::Ordering::Relaxed);
            Vec::new()
        }
    }
}

/// Pré-carrega hits de memória no shard SGDB (UB-01), sem o lock do agente.
///
/// Erro de rede não derruba o pedido: devolve `Some(vazio)` e marca o shard
/// como offline (o agente abstém em vez de tentar a rede de novo).
fn preload_memory(sgdb: &Mutex<SgdbEdge>, scope: ScopeId, query: &str) -> Option<Vec<TextHit>> {
    let mut edge = lock_edge(sgdb);
    let client = edge.client.as_mut()?;
    match client.recall_text(scope, query, 8) {
        Ok(hits) => Some(hits),
        Err(_) => {
            edge.had_error
                .store(true, std::sync::atomic::Ordering::Relaxed);
            Some(Vec::new())
        }
    }
}

/// Claim de sonda a partir do SGDB, já fora do lock do agente (UD-03).
fn prefetch_probe_claim(sgdb: &Mutex<SgdbEdge>, task: &Task, bound: Option<u64>) -> Option<Claim> {
    let (subject, relation, query, scope) = match task {
        Task::Fact { subject, relation } => (
            subject.clone(),
            relation.clone(),
            format!("{subject} {relation}"),
            bound
                .map(|o| ScopeId::new(o, 0, 0))
                .unwrap_or_else(|| ScopeId::new(1, 0, 1)),
        ),
        Task::Memory { query, scope, .. } => (
            "memory".to_string(),
            "recall".to_string(),
            query.clone(),
            *scope,
        ),
        _ => return None,
    };
    let mut edge = lock_edge(sgdb);
    let client = edge.client.as_mut()?;
    let hits = match client.recall_text(scope, &query, 8) {
        Ok(hits) => hits,
        Err(_) => {
            edge.had_error
                .store(true, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
    };
    let hit = hits
        .iter()
        .find(|h| probe_hit_matches_fact(&h.text, &subject, &relation))?;
    // Hit escopado é evidência mínima (piso 0,5 do certificado de sonda); a
    // autoridade continua 96 e `probe_action` nunca deixa virar Act.
    Some(observed_claim(
        subject,
        relation,
        hit.text.chars().take(160).collect::<String>(),
        hit.score.clamp(0.5, 0.99),
    ))
}

/// W2.3: hit da sonda só vale com sujeito **e** relação do pedido.
fn probe_hit_matches_fact(text: &str, subject: &str, relation: &str) -> bool {
    if subject == "memory" && relation == "recall" {
        return true;
    }
    let hay = crate::agent::experts::fold_label(text);
    let sub = crate::agent::experts::fold_label(subject);
    let rel = crate::agent::experts::fold_label(relation);
    !sub.is_empty() && !rel.is_empty() && hay.contains(&sub) && hay.contains(&rel)
}

/// Rota do agente: fato, SAT, QUBO, memória **ou** pipeline `steps[]`.
fn agent_route(
    state: &Mutex<ApiState>,
    sgdb: &Mutex<SgdbEdge>,
    agent_mux: &Mutex<Option<AetherAgent>>,
    body: &[u8],
    bound: Option<u64>,
) -> Reply {
    let doc = match parse_json(body) {
        Ok(v) => v,
        Err(e) => return Reply::Json(e.0, e.1),
    };
    // Workflow multi-passo (MSG 0287/0319): não toca `/v1/chat/completions`.
    // `pipeline`/`steps` só desviam a rota quando são **array** (`null` num
    // corpo de tarefa única continua sendo tarefa única).
    match pipeline_requested(&doc) {
        Ok(true) => return agent_pipeline_route(state, sgdb, &doc, bound),
        Ok(false) => {}
        Err(e) => return bad(&e),
    }
    let mut task = if let (Some(subject), Some(relation)) = (
        doc.get("subject").and_then(|v| v.as_str()),
        doc.get("relation").and_then(|v| v.as_str()),
    ) {
        Task::Fact {
            subject: subject.to_string(),
            relation: relation.to_string(),
        }
    } else if let Some(clauses_json) = doc.get("clauses").filter(|v| **v != Json::Null) {
        let raw = match raw_clauses(Some(clauses_json)) {
            Ok(v) => v,
            Err(e) => return bad(&e),
        };
        let n = match doc.get("n").and_then(|v| v.as_u64()).map(|v| v as usize) {
            Some(n) => n,
            // Sem `n`: a maior variável citada manda (1-based).
            None => raw
                .iter()
                .flatten()
                .map(|v| v.unsigned_abs() as usize)
                .max()
                .unwrap_or(0),
        };
        if n == 0 || n > AGENT_MAX_N {
            return bad(&format!("sat n fora de 1..={AGENT_MAX_N}"));
        }
        let clauses = match clauses_from_raw(&raw, n) {
            Ok(v) => v,
            Err(e) => return bad(&e),
        };
        Task::Satisfy { n, clauses }
    } else if let Some(n) = doc.get("n").and_then(|v| v.as_u64()).map(|v| v as usize) {
        // Teto **antes** de qualquer alocação: `flat_matrix` reserva n² floats.
        if n == 0 || n > AGENT_MAX_N {
            return bad(&format!("qubo n fora de 1..={AGENT_MAX_N}"));
        }
        let Some(j) = flat_matrix(doc.get("j"), n, n) else {
            return bad(&format!("j deve ter {} elementos (n×n)", n * n));
        };
        let h = match doc.get("h") {
            None | Some(Json::Null) => vec![0.0; n],
            Some(_) => match flat_matrix(doc.get("h"), n, 1) {
                Some(v) => v,
                None => return bad(&format!("h deve ter {n} elementos")),
            },
        };
        Task::Optimize { n, j, h }
    } else if let Some(query) = doc.get("query").and_then(|v| v.as_str()) {
        // UA-03: o escopo da memória vem do token (ou do corpo validado),
        // nunca de um default fixo. Sem escopo explícito, preserva o legado.
        let scope = match doc.get("scope") {
            Some(_) => match scope_or_bound(doc.get("scope"), bound) {
                Some(s) if scope_allowed(s, bound) => s,
                Some(s) => return forbidden(s, bound),
                None => return bad("scope inválido: use {organism,run,app}"),
            },
            None => bound
                .map(|o| ScopeId::new(o, 0, 0))
                .unwrap_or_else(|| ScopeId::new(1, 0, 1)),
        };
        Task::Memory {
            query: query.to_string(),
            scope,
            preloaded: None,
        }
    } else if let Some(series) = doc.get("series").and_then(|v| v.as_arr()) {
        // Série contínua (T-PRED): habilita o caminho de episódios do agente.
        let values: Vec<f32> = series
            .iter()
            .map(|v| v.as_f64().map(|x| x as f32))
            .collect::<Option<Vec<f32>>>()
            .unwrap_or_default();
        if values.len() < 8 || values.len() > 4096 {
            return bad("series deve ter 8..=4096 amostras numericas");
        }
        let horizon = doc
            .get("horizon")
            .and_then(|v| v.as_u64())
            .unwrap_or(1)
            .clamp(1, 5) as usize;
        Task::Predict {
            series: values,
            horizon,
        }
    } else {
        return bad(
            "use {subject,relation}, {clauses,n}, {n,j,h}, {query}, {series,horizon} ou {steps|pipeline}",
        );
    };
    // UB-01: a consulta ao SGDB acontece no shard próprio (SgdbEdge), FORA do
    // lock do agente. O especialista recebe os hits prontos.
    if let Task::Memory {
        query,
        scope,
        preloaded,
    } = &mut task
    {
        *preloaded = preload_memory(sgdb, *scope, query);
    }
    // T5: o agente tem o PRÓPRIO lock — `agent.run` (que pode falar rede via
    // MemoryExpert) nunca segura o lock do estado; solve do agente serializa
    // apenas consigo mesmo. O guard morre neste bloco: telemetria e montagem
    // da resposta não podem segurar o único shard do agente.
    let (mut outcome, agent_metrics) = {
        let mut agent_shard = lock_state_agent(agent_mux);
        let Some(agent) = agent_shard.as_mut() else {
            return Reply::Json(503, error_json("agent_off", "agente indisponível"));
        };
        let outcome = agent.run_owned(task);
        (outcome, agent.metrics())
    };
    // UD-03: abstenção → uma sonda epistêmica. A consulta ao SGDB acontece
    // ANTES de retomar o lock do agente (UB-01); a closure só entrega o claim.
    let mut probe_status = "none";
    if outcome.action == Action::Abstain {
        let probe_claim = prefetch_probe_claim(sgdb, &outcome.task, bound);
        let mut agent_shard = lock_state_agent(agent_mux);
        if let Some(agent) = agent_shard.as_mut() {
            // B10: o SelfField decide se a abstenção merece sonda; no warm-up
            // mantém o comportamento anterior.
            let wants_probe = should_probe(
                agent.self_field_ready(),
                agent.self_field_novelty(),
                outcome.coherence.support,
            );
            probe_status = if !wants_probe {
                "policy_skip"
            } else if probe_claim.is_some() {
                "hit"
            } else {
                "miss"
            };
            if wants_probe {
                let pre = probe_claim;
                if let Some(claim) = agent.investigate_abstention(&outcome, move |_| pre.clone()) {
                    // `probe_action` nunca devolve Act (teto 120 em `abd.rs`).
                    let action = probe_action(&claim);
                    if action != Action::Abstain {
                        outcome.action = action;
                        outcome.coherence.action = action;
                        outcome.coherence.authority = claim.authority;
                        outcome.coherence.support = claim.confidence;
                        outcome.coherence.rationale = format!(
                            "sonda epistêmica (auth {}): {}",
                            claim.authority,
                            claim.value.chars().take(120).collect::<String>()
                        );
                        outcome.answer = Some(claim);
                    }
                }
            }
        }
    }
    // W5.1: learn só com feedback observado no corpo. Sem recompensa inventada.
    if let Some(correct) = doc.get("feedback").and_then(Json::as_bool) {
        let mut agent_shard = lock_state_agent(agent_mux);
        if let Some(agent) = agent_shard.as_mut() {
            agent.learn(
                &outcome,
                &crate::agent::Feedback {
                    correct: Some(correct),
                    expected: None,
                },
            );
        }
    }
    // W6.2: latch degradado (API **ou** agente) publica o bit lido pelos S0.
    {
        let agent_degraded = {
            let shard = lock_state_agent(agent_mux);
            shard
                .as_ref()
                .map(|a| {
                    matches!(
                        a.degradation().mode(),
                        crate::agent::degradation::Mode::Degraded
                    )
                })
                .unwrap_or(false)
        };
        let st = lock_state(state);
        let api_degraded = st
            .degradation
            .lock()
            .map(|g| matches!(g.mode(), crate::agent::degradation::Mode::Degraded))
            .unwrap_or(true);
        if agent_degraded || api_degraded {
            let _ = std::fs::write("target/aether_degraded.lock", b"1");
        }
    }
    // Onda 3A (Fio 1): publica telemetria real na borda `T2` — supervisão
    // derivada dos contadores do agente + S0 do arquivo + tomadas.
    publish_telemetry(state, agent_metrics);
    // UA-07: todos os certificados dos experts; `"certificate"` continua sendo
    // o primeiro, para compatibilidade.
    let certificates: Vec<Json> = outcome
        .outputs
        .iter()
        .filter_map(|o| o.certificate.as_ref())
        .map(|cert| {
            Json::obj([
                ("energy", Json::num(cert.energy)),
                ("gap", Json::num(cert.gap)),
                ("violations", Json::num(f64::from(cert.violations))),
                ("consensus", Json::num(cert.consensus)),
            ])
        })
        .collect();
    let certificate = certificates.first().cloned();
    let mut fields: Vec<(String, Json)> = vec![
        ("action".into(), Json::str(outcome.action.label())),
        (
            "answer".into(),
            outcome
                .answer
                .as_ref()
                .map(|claim| Json::str(claim.value.clone()))
                .unwrap_or(Json::Null),
        ),
        (
            "confidence".into(),
            Json::num(f64::from(
                outcome.answer.as_ref().map_or(0.0, |c| c.confidence),
            )),
        ),
        (
            "support".into(),
            Json::num(f64::from(outcome.coherence.support)),
        ),
        (
            "consensus".into(),
            Json::num(f64::from(outcome.coherence.consensus)),
        ),
        (
            "authority".into(),
            Json::num(f64::from(outcome.coherence.authority)),
        ),
        (
            "contradictions".into(),
            Json::num(outcome.coherence.contradictions as f64),
        ),
        (
            "contested_groups".into(),
            Json::num(outcome.coherence.contested_groups as f64),
        ),
        ("probe".into(), Json::str(probe_status)),
        ("steps".into(), Json::num(outcome.steps as f64)),
        (
            "experts".into(),
            Json::Arr(
                outcome
                    .experts_used
                    .iter()
                    .map(|e| Json::str(e.label()))
                    .collect(),
            ),
        ),
        (
            "rationale".into(),
            Json::str(outcome.coherence.rationale.clone()),
        ),
        (
            "detail".into(),
            Json::str(
                outcome
                    .outputs
                    .first()
                    .map(|o| o.detail.clone())
                    .unwrap_or_default(),
            ),
        ),
        (
            "cost_us".into(),
            Json::num(outcome.outputs.iter().map(|o| o.cost_us).sum::<u64>() as f64),
        ),
        (
            "contradiction_details".into(),
            Json::Arr(
                outcome
                    .coherence
                    .contradiction_details
                    .iter()
                    .map(|d| {
                        Json::obj([
                            ("subject", Json::str(d.subject.clone())),
                            ("relation", Json::str(d.relation.clone())),
                            (
                                "values",
                                Json::Arr(d.values.iter().cloned().map(Json::str).collect()),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "working_hit".into(),
            match outcome.working_hit {
                Some((idx, score)) => Json::Obj(vec![
                    ("index".into(), Json::num(idx as f64)),
                    ("score".into(), Json::num(f64::from(score))),
                ]),
                None => Json::Null,
            },
        ),
    ];
    if let Some(cert) = certificate {
        fields.push(("certificate".into(), cert));
    }
    fields.push(("certificates".into(), Json::Arr(certificates)));
    // UD-07: digest aditivo do corpo canônico (calculado antes de entrar no
    // próprio objeto, para não ser recursivo). Ordem de campos preservada.
    let canonical = Json::Obj(fields.clone()).to_text();
    fields.push((
        "digest".into(),
        Json::str(crate::core::sha256::sha256_hex(canonical.as_bytes())),
    ));
    Reply::Json(200, Json::Obj(fields))
}

/// Pipeline HTTP: espelha o schema da CLI (`steps`/`pipeline` + budget/risk).
///
/// O agente recebe o journal de undo durável ([`undo_journal_path`]) para que
/// `memory.write` funcione pela borda e o rollback do workflow seja real:
/// `SgdbUndoBackend::new` nunca panica em erro de I/O, então a rota não tem
/// caminho de falha por causa do arquivo.
fn agent_pipeline_route(
    state: &Mutex<ApiState>,
    sgdb: &Mutex<SgdbEdge>,
    doc: &Json,
    bound: Option<u64>,
) -> Reply {
    let scope = if doc.get("scope").is_some() {
        let Some(scope) = scope_or_bound(doc.get("scope"), bound) else {
            return bad("scope ausente: use {organism,run,app}");
        };
        if !scope_allowed(scope, bound) {
            return forbidden(scope, bound);
        }
        Some(scope)
    } else {
        None
    };
    let workflow = match pipeline_goal_from_json(doc) {
        Ok(goal) => goal,
        Err(e) => return bad(&e),
    };
    // UB-06: reusa o diário já recuperado no startup em vez de reaplicá-lo
    // inteiro a cada request.
    let (undo, policy) = {
        let st = lock_state(state);
        (Arc::clone(&st.undo_backend), st.policy.clone())
    };
    let mut agent =
        ToolAgent::new(&agent_pipeline_config(bound, scope, policy)).with_undo_backend(undo);
    let mut outcome = agent.solve(&workflow);
    // W1.1: mesma escada do chat/CLI — auth < 128 nunca vira Act.
    let max_auth = outcome
        .claims
        .iter()
        .map(|c| c.authority)
        .max()
        .or_else(|| {
            outcome
                .outcome
                .as_ref()
                .and_then(|o| o.claims.iter().map(|c| c.authority).max())
        })
        .unwrap_or(0);
    if matches!(outcome.action, Action::Act) && max_auth < 128 {
        outcome.action = Action::Propose;
        outcome.rationale = format!(
            "{} [escada: auth {max_auth} < 128 ⇒ propose]",
            outcome.rationale
        );
    }
    // Evidência de pesquisa em quarentena: grava com TTL e anti-LWW no shard
    // SGDB (fora de qualquer lock do agente). Autoridade nunca acima de 120.
    let mut evidence_report = (0usize, 0usize, 0u8);
    if let Some(evidence) = ResearchEvidence::from_claims(None, &outcome.claims) {
        let scope_for_evidence = scope.unwrap_or_else(|| {
            bound
                .map(|o| ScopeId::new(o, 0, 0))
                .unwrap_or_else(|| ScopeId::new(1, 0, 1))
        });
        let mut edge = lock_edge(sgdb);
        if let Some(client) = edge.client.as_mut() {
            match persist_evidence(
                client,
                scope_for_evidence,
                &evidence,
                Some(EVIDENCE_TTL_MS),
                now_ms() / 1000,
            ) {
                Ok(report) => {
                    evidence_report = (report.stored, report.contradicts, report.max_authority)
                }
                Err(_) => {
                    edge.had_error
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
    }
    let answer = outcome
        .outcome
        .as_ref()
        .and_then(|o| o.first_claim())
        .map(|c| Json::str(c.value.clone()))
        .unwrap_or(Json::Null);
    Reply::Json(
        200,
        Json::obj([
            ("pipeline", Json::Bool(true)),
            ("success", Json::Bool(outcome.success)),
            ("action", Json::str(outcome.action.label())),
            ("rationale", Json::str(outcome.rationale.clone())),
            ("answer", answer),
            ("step_count", Json::num(outcome.steps.len() as f64)),
            (
                "research_evidence",
                Json::obj([
                    ("stored", Json::num(evidence_report.0 as f64)),
                    ("contradicts", Json::num(evidence_report.1 as f64)),
                    ("max_authority", Json::num(f64::from(evidence_report.2))),
                ]),
            ),
            ("trace", outcome.trace.to_json()),
        ]),
    )
}

/// Teto de passos no workflow HTTP (MSG 0340).
const PIPELINE_MAX_STEPS: usize = 8;

/// Config do `ToolAgent` usado pela borda.
///
/// Sem `scope` no corpo, o token liga o pipeline a `(organism, 0, 0)`, o mesmo
/// mapeamento de `remember`/`cue`. Com `scope` explícito, `run` e `app` entram
/// — desde que o organismo seja o do token.
fn agent_pipeline_config(
    bound: Option<u64>,
    scope: Option<ScopeId>,
    policy: Option<crate::agent::policy::PolicyMemory>,
) -> AgentConfig {
    let mut cfg = AgentConfig::default();
    if let Some(scope) = scope {
        cfg.scope = scope;
    } else if let Some(organism) = bound {
        cfg.scope = ScopeId::new(organism, 0, 0);
    }
    cfg.policy = policy;
    cfg
}

/// Journal de undo da borda HTTP.
///
/// `AETHER_UNDO_JOURNAL` tem precedência (é o mesmo nome usado pela CLI);
/// sem ele, cai num arquivo **por processo** no diretório temporário para que
/// dois servidores não compartilhem *stage*/expectativa de undo.
fn undo_journal_path() -> PathBuf {
    match std::env::var("AETHER_UNDO_JOURNAL") {
        Ok(path) if !path.trim().is_empty() => PathBuf::from(path.trim()),
        _ => std::env::temp_dir().join(format!("aether_undo_http_{}.jsonl", std::process::id())),
    }
}

/// Teto de `n` em sat/qubo na rota do agente — pipeline **e** tarefa única.
///
/// Herdado do `PIPELINE_MAX_N` (MSG 0340) e mantido em 64: o expert SAT de
/// default aceita até 96, mas a borda HTTP resolve de forma **síncrona** com o
/// mutex de estado na mão; 64 é o maior `n` cujo custo cabe no orçamento da
/// rota e mantém `n×n` (QUBO) em 4096 floats — nada de alocação abusiva vinda
/// de `{"n":1000000}`.
const AGENT_MAX_N: usize = 64;

/// `true` se o corpo pede workflow multi-passo.
///
/// `pipeline`/`steps` só contam quando são array: exigir o tipo aqui evita que
/// `"pipeline": null` (ou lixo) num corpo de tarefa única caia na rota errada.
fn pipeline_requested(doc: &Json) -> Result<bool, String> {
    let mut found = false;
    for key in ["pipeline", "steps"] {
        match doc.get(key) {
            None | Some(Json::Null) => {}
            Some(v) if v.as_arr().is_some() => found = true,
            Some(_) => return Err(format!("`{key}` deve ser array de steps")),
        }
    }
    Ok(found)
}

fn pipeline_goal_from_json(doc: &Json) -> Result<Goal, String> {
    let steps = doc
        .get("pipeline")
        .and_then(|v| v.as_arr())
        .or_else(|| doc.get("steps").and_then(|v| v.as_arr()))
        .ok_or_else(|| "pipeline exige `steps` ou `pipeline` array".to_string())?;
    if steps.len() > PIPELINE_MAX_STEPS {
        return Err(format!(
            "pipeline acima de {PIPELINE_MAX_STEPS} steps (recebeu {})",
            steps.len()
        ));
    }
    let mut goals = Vec::new();
    for step in steps {
        goals.push(pipeline_step_from_json(step)?);
    }
    if goals.is_empty() {
        return Err("pipeline sem steps".into());
    }
    let mut workflow = Goal::pipeline(goals);
    if let Some(budget) = doc.get("budget") {
        workflow.budget = pipeline_parse_budget(budget)?;
    }
    if let Some(risk) = doc.get("risk_ceiling").and_then(|v| v.as_str()) {
        workflow.risk_ceiling = pipeline_parse_risk(risk)?;
    }
    Ok(workflow)
}

fn pipeline_step_from_json(json: &Json) -> Result<Goal, String> {
    let kind = json
        .get("kind")
        .and_then(|v| v.as_str())
        .ok_or("step sem kind")?;
    let mut goal = match kind {
        "fact" | "answer" => {
            let subject = json
                .get("subject")
                .and_then(|v| v.as_str())
                .ok_or("fact sem subject")?;
            let relation = json
                .get("relation")
                .and_then(|v| v.as_str())
                .ok_or("fact sem relation")?;
            let mut goal = Goal::fact(subject, relation);
            if let Some(value) = json.get("value").and_then(|v| v.as_str()) {
                goal.success = SuccessCriteria::Claim {
                    subject: subject.to_string(),
                    relation: relation.to_string(),
                    value: Some(value.to_string()),
                };
            }
            goal
        }
        // `act` grava na memória com before-image (`memory.write`): é o passo
        // que exercita o undo real do pipeline HTTP.
        "act" | "write" => {
            let subject = json
                .get("subject")
                .and_then(|v| v.as_str())
                .ok_or("act sem subject")?;
            let relation = json
                .get("relation")
                .and_then(|v| v.as_str())
                .ok_or("act sem relation")?;
            let value = json
                .get("query")
                .and_then(|v| v.as_str())
                .ok_or("act sem query")?;
            let mut goal = Goal::fact(subject, relation);
            goal.kind = GoalKind::Act;
            goal.query = Some(value.to_string());
            goal.success = SuccessCriteria::Claim {
                subject: subject.to_string(),
                relation: relation.to_string(),
                value: Some(value.to_string()),
            };
            // `memory.write` é risco Medium: sem teto Medium a pré-condição
            // nunca passa e o passo não teria efeito para desfazer.
            goal.risk_ceiling = Risk::Medium;
            goal
        }
        "research" | "research.query" => {
            // Evidência externa (T-NET): a tool `research.query` exige
            // `relation = research.query` e `query` não vazia.
            let query = json
                .get("query")
                .and_then(|v| v.as_str())
                .ok_or("research sem query")?;
            let mut goal = Goal::fact("research", "query");
            goal.kind = GoalKind::Retrieve;
            goal.relation = Some("research.query".into());
            goal.query = Some(query.to_string());
            goal.risk_ceiling = Risk::Medium;
            // Qualquer claim de pesquisa satisfaz o passo (o veredito pode ser
            // `open`); a qualidade é da evidência, não do critério.
            goal.success = SuccessCriteria::Any;
            goal
        }
        "sat" => {
            let n = json.get("n").and_then(|v| v.as_u64()).ok_or("sat sem n")? as usize;
            if n == 0 || n > AGENT_MAX_N {
                return Err(format!("sat n fora de 1..={AGENT_MAX_N}"));
            }
            let raw = raw_clauses(json.get("clauses"))?;
            let clauses = clauses_from_raw(&raw, n)?;
            Goal::satisfy(n, clauses)
        }
        "qubo" | "optimize" => {
            let n = json.get("n").and_then(|v| v.as_u64()).ok_or("qubo sem n")? as usize;
            if n == 0 || n > AGENT_MAX_N {
                return Err(format!("qubo n fora de 1..={AGENT_MAX_N}"));
            }
            let j = json
                .get("j")
                .and_then(|v| v.as_arr())
                .map(|arr| arr.iter().filter_map(|v| v.as_f64()).collect::<Vec<_>>())
                .ok_or("qubo sem j")?;
            if j.len() != n * n {
                return Err(format!(
                    "qubo j deve ter {} elementos (n×n, recebeu {})",
                    n * n,
                    j.len()
                ));
            }
            let h = match json.get("h") {
                None | Some(Json::Null) => vec![0.0; n],
                Some(v) => {
                    let arr = v.as_arr().ok_or("qubo h deve ser array")?;
                    let h: Vec<f64> = arr.iter().filter_map(|v| v.as_f64()).collect();
                    if h.len() != n {
                        return Err(format!("qubo h deve ter {n} elementos"));
                    }
                    h
                }
            };
            Goal::optimize(n, j, h)
        }
        "memory" | "retrieve" => {
            let query = json
                .get("query")
                .and_then(|v| v.as_str())
                .ok_or("memory sem query")?;
            Goal::memory(query)
        }
        other => return Err(format!("kind desconhecido: {other}")),
    };
    if let Some(budget) = json.get("budget") {
        goal.budget = pipeline_parse_budget(budget)?;
    }
    if let Some(risk) = json.get("risk_ceiling").and_then(|v| v.as_str()) {
        goal.risk_ceiling = pipeline_parse_risk(risk)?;
    }
    Ok(goal)
}

fn pipeline_parse_budget(json: &Json) -> Result<Budget, String> {
    let max_steps = json.get("max_steps").and_then(|v| v.as_u64()).unwrap_or(4) as usize;
    Ok(Budget {
        max_steps: max_steps.clamp(1, PIPELINE_MAX_STEPS),
        max_ms: json.get("max_ms").and_then(|v| v.as_u64()).unwrap_or(2_000),
        max_tokens: json.get("max_tokens").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
    })
}

fn pipeline_parse_risk(raw: &str) -> Result<Risk, String> {
    match raw {
        "low" => Ok(Risk::Low),
        "medium" => Ok(Risk::Medium),
        "high" => Ok(Risk::High),
        other => Err(format!("risco inválido: {other}")),
    }
}

/// Literais crus de `clauses` (`[[1,2],[-3]]`), ainda sem padding.
///
/// Valida o shape **antes** de qualquer alocação derivada de `n`: um corpo
/// hostil não deve conseguir reservar memória só por declarar um `n`.
fn raw_clauses(value: Option<&Json>) -> Result<Vec<Vec<i64>>, String> {
    let arr = value
        .and_then(|v| v.as_arr())
        .ok_or("clauses deve ser array de arrays de literais")?;
    if arr.is_empty() {
        return Err("clauses vazio (nenhuma cláusula para resolver)".into());
    }
    let mut out = Vec::with_capacity(arr.len());
    for clause in arr {
        let items = clause
            .as_arr()
            .ok_or("cada clause deve ser array de literais")?;
        let ints: Vec<i64> = items
            .iter()
            .filter_map(|v| v.as_i64())
            .filter(|v| *v != 0)
            .collect();
        if ints.is_empty() || ints.len() > 3 {
            return Err("cada clause deve ter 1..=3 literais não nulos".into());
        }
        out.push(ints);
    }
    Ok(out)
}

/// Converte literais 1-based em [`Clause3`] exigindo `1..=n`.
///
/// O núcleo indexa `s[lit - 1]` em `Clause3::satisfied`; literal fora do
/// intervalo panicava (e envenenava o mutex do servidor), então a validação
/// acontece aqui, na borda, e vira 400.
fn clause_from_literals(ints: &[i64], n: usize) -> Result<Clause3, String> {
    let mut lits: Vec<(usize, i8)> = Vec::with_capacity(3);
    for v in ints {
        let idx = v.unsigned_abs() as usize;
        if idx == 0 || idx > n {
            return Err(format!("literal {v} fora de 1..={n} (n={n})"));
        }
        lits.push((idx - 1, if *v > 0 { 1 } else { -1 }));
    }
    let pad = *lits.last().ok_or("clause sem literais")?;
    while lits.len() < 3 {
        lits.push(pad);
    }
    Ok(Clause3::new3(
        lits[0].0, lits[0].1, lits[1].0, lits[1].1, lits[2].0, lits[2].1,
    ))
}

fn clauses_from_raw(raw: &[Vec<i64>], n: usize) -> Result<Vec<Clause3>, String> {
    raw.iter()
        .map(|ints| clause_from_literals(ints, n))
        .collect()
}

/// Pedido do veredito 2D (`aether.verdict/1`).
///
/// Só o que o chamador sabe declarar: intenção, autoridade da evidência que
/// ele consultou, violações do certificado, efeito pretendido e o estado
/// epistêmico do ciclo dele. Postura e capacidades **nunca** vêm do corpo.
///
/// Parse pelo `Json` interno (sem dep de `serde` derive): campo ausente vale
/// default, campo de tipo errado é 400 — nunca "vira" silenciosamente.
#[derive(Default)]
struct VerdictRequest {
    kind: Option<String>,
    authority: Option<u8>,
    violations: Option<u32>,
    effect: Option<String>,
    cert_digest: Option<String>,
    artifact_digest: Option<String>,
    degraded: Option<bool>,
    livelock_streak: Option<u32>,
}

fn u32_from(v: &Json, field: &str) -> Result<Option<u32>, String> {
    match v.get(field) {
        None => Ok(None),
        Some(j) => match j.as_f64() {
            Some(n) if n >= 0.0 && n.fract() == 0.0 && n <= f64::from(u32::MAX) => {
                Ok(Some(n as u32))
            }
            _ => Err(format!("{field} deve ser inteiro não negativo")),
        },
    }
}

fn parse_verdict_request(body: &[u8]) -> Result<VerdictRequest, String> {
    let text = std::str::from_utf8(body).map_err(|_| "corpo não é UTF-8".to_string())?;
    let doc = Json::parse(text).map_err(|e| format!("verdict request inválido: {e}"))?;
    if !matches!(doc, Json::Obj(_)) {
        return Err("verdict request precisa ser objeto JSON".to_string());
    }
    let string_of = |field: &str| -> Result<Option<String>, String> {
        match doc.get(field) {
            None | Some(Json::Null) => Ok(None),
            Some(j) => j
                .as_str()
                .map(|s| Some(s.to_string()))
                .ok_or_else(|| format!("{field} deve ser string")),
        }
    };
    let authority = match u32_from(&doc, "authority")? {
        None => None,
        Some(n) if n <= u32::from(u8::MAX) => Some(n as u8),
        Some(_) => return Err("authority deve estar em 0..=255".to_string()),
    };
    let degraded = match doc.get("degraded") {
        None | Some(Json::Null) => None,
        Some(j) => Some(
            j.as_bool()
                .ok_or_else(|| "degraded deve ser booleano".to_string())?,
        ),
    };
    Ok(VerdictRequest {
        kind: string_of("kind")?,
        authority,
        violations: u32_from(&doc, "violations")?,
        effect: string_of("effect")?,
        cert_digest: string_of("cert_digest")?,
        artifact_digest: string_of("artifact_digest")?,
        degraded,
        livelock_streak: u32_from(&doc, "livelock_streak")?,
    })
}

/// Normaliza um digest sha256 hex de 64 caracteres (minúsculas).
///
/// Campo de formato errado é `400` explícito — nem `cert_digest` nem
/// `artifact_digest` aceitam valor "quase certo".
fn hex64(value: &str, field: &str) -> Result<String, String> {
    if value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(value.to_ascii_lowercase())
    } else {
        Err(format!("{field} deve ser sha256 hex de 64 caracteres"))
    }
}

/// `cert_digest` que o S0 publicado carrega, em hex.
///
/// Digest todo zerado conta como **sem certificado**: o governador só preenche
/// o campo quando existe certificado que sustenta o quadro.
fn signed_cert(s0: &S0Snapshot) -> Option<String> {
    if s0.cert_digest.iter().all(|b| *b == 0) {
        return None;
    }
    Some(s0.cert_digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// Versão com lock já tomado (usada por `posture_view`, UB-04).
fn observe_cert_locked(st: &mut ApiState, s0: &S0Snapshot) {
    let Some(digest) = signed_cert(s0) else {
        return;
    };
    if st
        .cert_window
        .back()
        .map(|(tick, seen)| *tick == s0.tick && seen == &digest)
        .unwrap_or(false)
    {
        return;
    }
    st.cert_window.push_back((s0.tick, digest));
    while st.cert_window.len() > CERT_WINDOW {
        st.cert_window.pop_front();
    }
}

/// O certificado apresentado é o do S0 corrente ou de um quadro recente?
///
/// O governador rotaciona o `cert_digest` a cada quadro (`sha256(frame32)`).
/// Aceitar só o digest do instante do POST geraria falso-negativo sempre que o
/// round-trip entre a leitura do `aether_s0.bin` e a requisição cruzasse a
/// fronteira de um quadro; por isso a borda guarda os últimos [`CERT_WINDOW`]
/// quadros que ela mesma observou. Digest desconhecido — forjado ou de quadro
/// que a borda nunca viu — não passa.
fn cert_is_fresh(state: &Mutex<ApiState>, s0: &S0Snapshot, presented: &str) -> bool {
    let Some(current) = signed_cert(s0) else {
        return false;
    };
    let mut st = lock_state(state);
    let fresh = presented == current || st.cert_window.iter().any(|(_, seen)| seen == presented);
    let recorded = st
        .cert_window
        .back()
        .map(|(tick, seen)| *tick == s0.tick && seen == &current)
        .unwrap_or(false);
    if !recorded {
        st.cert_window.push_back((s0.tick, current));
        while st.cert_window.len() > CERT_WINDOW {
            st.cert_window.pop_front();
        }
    }
    fresh
}

/// Receipt autenticado do veredito (`receipt_mac`), com o segredo do servidor.
///
/// String canônica (o cliente reproduz para conferir):
///
/// ```text
/// aether.receipt/1|<tick>|<posture>|<cert_digest>|<artifact_digest|none>|<verdict>|<effect_allowed>
/// ```
///
/// Sem segredo configurado (`AETHER_HITL_TOKEN`) não há chave: a resposta sai
/// com `receipt_mac: null`, nunca com um HMAC de chave vazia.
fn receipt_mac(
    state: &Mutex<ApiState>,
    tick: u64,
    posture: SystemPosture,
    cert_digest: &str,
    artifact_digest: Option<&str>,
    verdict: VerdictKind,
    effect_allowed: bool,
) -> Option<String> {
    let secret = lock_state(state).hitl.clone()?;
    let canonical = format!(
        "aether.receipt/1|{tick}|{}|{cert_digest}|{}|{}|{effect_allowed}",
        posture.as_str(),
        artifact_digest.unwrap_or("none"),
        verdict.as_str()
    );
    Some(crate::core::sha256::hmac_sha256_hex(
        secret.as_bytes(),
        canonical.as_bytes(),
    ))
}

// ---------------------------------------------------------------------------
// Auditoria 2026-11-30 — recibo v2 com assinatura humana (item 1 do plano)
//
// `aether.receipt/1` é HMAC com segredo compartilhado: quem tem o token pode
// auto-sancionar. O v2 acrescenta `authority`, `ts` e `nonce` ao canônico e
// uma assinatura Ed25519 feita com chave privada **separada** do agente,
// configurada por `AETHER_HITL_SIGNING_KEY` (PEM). O v1 continua sendo
// emitido (`receipt_mac`) para consumidores antigos — compatibilidade.
// ---------------------------------------------------------------------------

fn bytes_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(std::char::from_digit((b >> 4) as u32, 16).unwrap_or('0'));
        out.push(std::char::from_digit((b & 0x0f) as u32, 16).unwrap_or('0'));
    }
    out
}

fn receipt_nonce() -> String {
    use rand::RngCore;
    let mut buf = [0u8; 16];
    if rand::rngs::OsRng.try_fill_bytes(&mut buf).is_ok() {
        return bytes_hex(&buf);
    }
    // Fallback apenas se o gerador do SO falhar (não deve ocorrer em
    // Windows/Linux suportados); mistura tempo + contador monotônico.
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let counter = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:016x}{counter:016x}")
}

fn receipt_unix_ts() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Canônico v2 (10 campos) e assinatura Ed25519 (hex), quando há chave.
fn receipt_v2(
    tick: u64,
    posture: SystemPosture,
    cert_digest: &str,
    artifact_digest: Option<&str>,
    verdict: VerdictKind,
    effect_allowed: bool,
    authority: u8,
) -> Option<(String, String)> {
    let key_path = std::env::var("AETHER_HITL_SIGNING_KEY").ok()?;
    if key_path.trim().is_empty() {
        return None;
    }
    let canonical = format!(
        "aether.receipt/2|{tick}|{}|{cert_digest}|{}|{}|{effect_allowed}|{authority}|server|{}|{}",
        posture.as_str(),
        artifact_digest.unwrap_or("none"),
        verdict.as_str(),
        receipt_unix_ts(),
        receipt_nonce(),
    );
    // X2 (UB-08): assinatura in-process quando a feature `crypto` está ligada.
    if let Some(signature) = receipt::sign(key_path.trim(), canonical.as_bytes()) {
        return Some((canonical, signature));
    }
    // O texto canônico NUNCA vai para `/proc/<pid>/cmdline`: apenas o
    // caminho de um arquivo 0700/0600 único por chamada é passado ao openssl.
    // (Tentativa de stdin documentada: o WSL desta máquina recusa
    // `/proc/self/fd/0`.) V-05: diretório idempotente + nome único por
    // chamada para não corromper requests concorrentes.
    static FILE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = FILE_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("aether-hitl-{}", std::process::id()));
    if std::fs::create_dir_all(&dir).is_err() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    let data_path = dir.join(format!("canonical-{seq}.bin"));
    {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&data_path)
            .ok()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&data_path, std::fs::Permissions::from_mode(0o600));
        }
        if file.write_all(canonical.as_bytes()).is_err() {
            let _ = std::fs::remove_file(&data_path);
            return None;
        }
    }
    let openssl = std::env::var("AETHER_OPENSSL_BIN").unwrap_or_else(|_| "openssl".into());
    let output = std::process::Command::new(openssl.trim())
        .args([
            "pkeyutl",
            "-sign",
            "-rawin",
            "-inkey",
            key_path.trim(),
            "-in",
        ])
        .arg(&data_path)
        .output()
        .ok();
    let _ = std::fs::remove_file(&data_path);
    let output = output?;
    if !output.status.success() {
        return None;
    }
    Some((canonical, bytes_hex(&output.stdout)))
}

/// Anexa os campos do recibo v2 sem mudar a assinatura de `verdict_json`.
fn attach_receipt_v2(json: Json, canonical: Option<&str>, sig: Option<&str>) -> Json {
    let mut json = json;
    if let Json::Obj(ref mut fields) = json {
        if let Some(canonical) = canonical {
            fields.push(("receipt_schema".to_string(), Json::str("aether.receipt/2")));
            fields.push(("receipt_canonical".to_string(), Json::str(canonical)));
            fields.push((
                "receipt_sig".to_string(),
                sig.map(Json::str).unwrap_or(Json::Null),
            ));
        }
    }
    json
}

/// Corpo do `aether.verdict/1`.
///
/// Um construtor só para as três saídas (HITL ausente, abstenção e veredito):
/// `effect_allowed`, `posture` e `receipt_mac` não podem divergir entre elas.
#[allow(clippy::too_many_arguments)]
fn verdict_json(
    verdict: VerdictKind,
    reason: &str,
    intent: VerdictIntent,
    authority: u8,
    declared_authority: Option<u8>,
    effect: Effect,
    cert_digest: Option<&str>,
    posture: Option<SystemPosture>,
    effect_allowed: bool,
    capabilities: Json,
    source: &str,
    tick: Option<u64>,
    artifact_digest: Option<&str>,
    receipt_mac: Option<&str>,
    hitl: Option<&str>,
) -> Json {
    let effect_name = match effect {
        Effect::Reversible => "reversible",
        Effect::Irreversible => "irreversible",
    };
    let opt_str = |v: Option<&str>| v.map(Json::str).unwrap_or(Json::Null);
    let mut fields: Vec<(String, Json)> = vec![
        ("schema".to_string(), Json::str("aether.verdict/1")),
        ("verdict".to_string(), Json::str(verdict.as_str())),
        (
            "verdict_code".to_string(),
            Json::num(f64::from(verdict.code())),
        ),
        ("reason".to_string(), Json::str(reason)),
        ("kind".to_string(), Json::str(intent.as_str())),
        // V-01: `authority` é a autoridade do sujeito derivada pelo servidor.
        ("authority".to_string(), Json::num(f64::from(authority))),
        ("authority_source".to_string(), Json::str("server")),
        (
            "declared_authority".to_string(),
            declared_authority
                .map(|a| Json::num(f64::from(a)))
                .unwrap_or(Json::Null),
        ),
        ("effect".to_string(), Json::str(effect_name)),
        ("cert_digest".to_string(), opt_str(cert_digest)),
        (
            "posture".to_string(),
            posture.map(|p| Json::str(p.as_str())).unwrap_or(Json::Null),
        ),
        (
            "posture_code".to_string(),
            posture
                .map(|p| Json::num(f64::from(p.code())))
                .unwrap_or(Json::Null),
        ),
        ("effect_allowed".to_string(), Json::Bool(effect_allowed)),
        ("capabilities".to_string(), capabilities),
        ("source".to_string(), Json::str(source)),
        (
            "tick".to_string(),
            tick.map(|t| Json::num(t as f64)).unwrap_or(Json::Null),
        ),
        ("artifact_digest".to_string(), opt_str(artifact_digest)),
        (
            "artifact_digest_source".to_string(),
            artifact_digest
                .map(|_| Json::str("declared"))
                .unwrap_or(Json::Null),
        ),
        ("receipt_mac".to_string(), opt_str(receipt_mac)),
    ];
    if let Some(hitl) = hitl {
        fields.push(("hitl".to_string(), Json::str(hitl)));
    }
    Json::Obj(fields)
}

/// Tomada 4 — veredito `Act | Cite | Propose | Abstain` para o `nosd`.
///
/// Regra: nenhuma hipótese do cliente vira ação por conta de confiança
/// declarada. Sem S0 publicado não há propriocepção, então a resposta é
/// `Abstain` com `posture: null` — o AETHER não assina postura que não mediu.
///
/// **Autoridade (V-01/I1/I2):** `authority` do corpo é apenas declaração
/// auditável (`declared_authority`); nunca concede veredito, capacidade nem
/// recibo. A autoridade efetiva vem do sujeito autenticado no servidor:
/// token válido (ou borda sem auth) → teto `120`; segredo do servidor
/// (`x-aether-hitl`) → `255`; anônimo → `0`. `255` declarado sem o segredo
/// responde `403` com `Propose/needs_hitl`. Assim o corpo não obtém `Act`
/// nem `effect_allowed: true` em ação reversível/irreversível.
///
/// Vínculo com a propriocepção (fecha o furo do formato-only): o
/// `cert_digest` recebido precisa ser o do S0 corrente **ou** de um dos últimos
/// [`CERT_WINDOW`] quadros observados pela borda. Digest forjado ou de quadro
/// obsoleto ⇒ `Abstain / stale_or_unknown_cert`, nunca `Act`. Quando o efeito é
/// liberado, a resposta leva `receipt_mac` (HMAC do recibo com o segredo HITL)
/// sobre `(tick, posture, cert_digest, artifact_digest, verdict)`.
fn verdict_route(state: &Mutex<ApiState>, http_req: &Request, bound: Option<u64>) -> Reply {
    let req: VerdictRequest = match parse_verdict_request(&http_req.body) {
        Ok(v) => v,
        Err(e) => return bad(&e),
    };
    let intent = match req.kind.as_deref() {
        None => VerdictIntent::Query,
        Some(k) => match VerdictIntent::from_name(k) {
            Some(i) => i,
            None => return bad("kind deve ser \"query\" ou \"action\""),
        },
    };
    let effect = match req.effect.as_deref() {
        None | Some("reversible") => Effect::Reversible,
        Some("irreversible") => Effect::Irreversible,
        Some(_) => return bad("effect deve ser \"reversible\" ou \"irreversible\""),
    };
    let cert_digest = match req.cert_digest.as_deref() {
        None => None,
        Some(d) => match hex64(d, "cert_digest") {
            Ok(d) => Some(d),
            Err(e) => return bad(&e),
        },
    };
    let artifact_digest = match req.artifact_digest.as_deref() {
        None => None,
        Some(d) => match hex64(d, "artifact_digest") {
            Ok(d) => Some(d),
            Err(e) => return bad(&e),
        },
    };
    let declared_authority = req.authority;
    let (auth_on, hitl_ok) = {
        let st = lock_state(state);
        (st.auth.is_some(), hitl_authorized(&st, http_req))
    };
    // O sujeito é derivado no servidor; o corpo só é ecoado como declarado.
    let authority = if hitl_ok {
        AUTH_HITL
    } else if bound.is_some() || !auth_on {
        AUTH_TETHERED
    } else {
        0
    };

    // `255` (sanção humana) exige o segredo server-side: o corpo nunca concede
    // HITL. Sem segredo configurado, ninguém passa; com segredo e sem o
    // cabeçalho correto, a resposta é `403` + `Propose/needs_hitl`.
    if declared_authority == Some(AUTH_HITL) && !hitl_ok {
        note_hitl_denied(state, "verdict authority 255 sem HITL");
        return Reply::Json(
            403,
            verdict_json(
                VerdictKind::Propose,
                VerdictReason::NeedsHitl.as_str(),
                intent,
                authority,
                declared_authority,
                effect,
                cert_digest.as_deref(),
                None,
                false,
                capabilities_json_for(None, SystemPosture::DegradedLocked),
                "none",
                None,
                artifact_digest.as_deref(),
                None,
                Some("required"),
            ),
        );
    }
    let view = posture_view(state);

    let Some(s0) = view.s0.as_ref() else {
        return Reply::Json(
            200,
            verdict_json(
                VerdictKind::Abstain,
                VerdictReason::NoEvidence.as_str(),
                intent,
                authority,
                declared_authority,
                effect,
                cert_digest.as_deref(),
                None,
                false,
                capabilities_json_for(None, SystemPosture::DegradedLocked),
                "none",
                None,
                artifact_digest.as_deref(),
                None,
                None,
            ),
        );
    };

    let posture = SystemPosture::derive(s0, view.state.as_ref());
    // Frescor do certificado: o cliente manda o digest que leu do S0, a borda
    // aceita o quadro corrente ou a janela recente que ela observou.
    let cert_fresh = match cert_digest.as_deref() {
        Some(presented) => cert_is_fresh(state, s0, presented),
        None => true,
    };
    // Auditoria 2026-11-30 (F17/B-08): `degraded`/`livelock_streak` do corpo
    // são apenas *piso* de cautela. O latch monotônico do servidor manda:
    // cliente pode pedir mais restrição, nunca reabrir o latch.
    let server_latched = {
        let st = lock_state(state);
        let guard = st
            .degradation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        matches!(guard.mode(), crate::agent::degradation::Mode::Degraded)
    };
    let (verdict, reason) = if !cert_fresh {
        (VerdictKind::Abstain, "stale_or_unknown_cert")
    } else {
        let input = VerdictInput {
            intent,
            authority,
            effect,
            violations: req.violations.unwrap_or(0),
            has_certificate: cert_digest.is_some(),
            livelock_streak: if server_latched {
                3
            } else {
                req.livelock_streak.unwrap_or(0)
            },
            latch_tripped: server_latched || req.degraded.unwrap_or(false),
            posture,
        };
        let (v, r) = verdict_derive(&input);
        (v, r.as_str())
    };
    let subject = if authority == 0 {
        None
    } else {
        Some(Subject::authenticated(authority))
    };
    let effect_ok = verdict == VerdictKind::Act && effect_allowed(authority, effect, posture);
    // O recibo só existe onde há efeito liberado: `Abstain`/`Propose`/`Cite`
    // saem com `receipt_mac: null` (não há o que autenticar).
    let receipt = if effect_ok {
        cert_digest.as_deref().and_then(|cert| {
            receipt_mac(
                state,
                s0.tick,
                posture,
                cert,
                artifact_digest.as_deref(),
                verdict,
                effect_ok,
            )
        })
    } else {
        None
    };
    // v2: assinatura Ed25519 com chave humana separada; v1 (HMAC) permanece.
    let signed = if effect_ok {
        cert_digest.as_deref().and_then(|cert| {
            receipt_v2(
                s0.tick,
                posture,
                cert,
                artifact_digest.as_deref(),
                verdict,
                effect_ok,
                authority,
            )
        })
    } else {
        None
    };
    if effect_ok && signed.is_none() {
        {
            let mut st = lock_state(state);
            st.receipt_nulls += 1;
        }
        crate::log::event("api", "receipt_v2 nulo com efeito liberado");
    }
    let reply = verdict_json(
        verdict,
        reason,
        intent,
        authority,
        declared_authority,
        effect,
        cert_digest.as_deref(),
        Some(posture),
        effect_ok,
        capabilities_json_for(subject, posture),
        &view.source,
        Some(s0.tick),
        artifact_digest.as_deref(),
        receipt.as_deref(),
        None,
    );
    let reply = attach_receipt_v2(
        reply,
        signed.as_ref().map(|(canonical, _)| canonical.as_str()),
        signed.as_ref().map(|(_, sig)| sig.as_str()),
    );
    Reply::Json(200, reply)
}

/// F5 T4 — rota de decisão do híbrido, agora com o port real.
///
/// O port é evidência e degradação honesta, NUNCA um segundo decisor: ele
/// compõe `core::verdict::derive` (eixo), [`SystemPosture`] (propriocepção),
/// `DegradationLatch` (teto), `provenance` (crivo de 128) e [`CapGate`]
/// (capacidade). Nenhuma chamada externa e nenhum atalho para o Python.
///
/// A autoridade do **sujeito** vem do servidor (token → `120`; segredo HITL →
/// `255`); a `authority` do corpo é a da **evidência** e nunca concede
/// capacidade. `reset_degradation: true` só reabre o latch com HITL.
fn decision_route(state: &Mutex<ApiState>, req: &Request, bound: Option<u64>) -> Reply {
    let body = &req.body;
    // Parser único da borda (fail-closed): chave duplicada em QUALQUER nível
    // é `400`. O `serde_json::Value` de `questions` aceitaria last-wins
    // silencioso; a pré-validação com `Json` fecha essa divergência.
    let valid_text = match std::str::from_utf8(body) {
        Ok(t) => t,
        Err(_) => return bad("decision request inválido: corpo não é UTF-8"),
    };
    if let Err(e) = Json::parse(valid_text) {
        return bad(&format!("decision request inválido: {e}"));
    }
    let request: DecisionRequest = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => return bad(&format!("decision request inválido: {e}")),
    };
    // Eixo B: o estado é digest de certificado (≤320 tokens), nunca payload
    // bruto. A borda impõe o teto antes de passar ao port.
    if request.state.len() > 320 * 4 {
        return bad("state acima do orçamento de 320 tokens");
    }
    if !request.questions.is_object() || request.questions.as_object().is_some_and(|o| o.is_empty())
    {
        return bad("questions deve ser um objeto não vazio");
    }

    // Propriocepção: os DOIS contratos (S0 80 B + frame 32 B) resolvem a
    // postura; sem S0 o port não assina veredito que não mediu (abstem).
    let view = posture_view(state);
    let posture = view
        .s0
        .as_ref()
        .map(|s0| SystemPosture::derive(s0, view.state.as_ref()));
    let tick = view.s0.map(|s0| s0.tick);
    let (latch, hitl, auth_on) = {
        let st = lock_state(state);
        (
            Arc::clone(&st.degradation),
            hitl_authorized(&st, req),
            st.auth.is_some(),
        )
    };
    // Token válido (ou borda sem auth) = sujeito autenticado em `120`; o
    // segredo do servidor é a única via para `255`. O corpo nunca concede.
    let authority = if hitl {
        AUTH_HITL
    } else if bound.is_some() || !auth_on {
        AUTH_TETHERED
    } else {
        0
    };
    // Só o certificado que ESTA borda observou no S0 conta como evidência.
    let fresh_certs: Vec<String> = {
        let st = lock_state(state);
        st.cert_window.iter().map(|(_, d)| d.clone()).collect()
    };
    let port = AetherDecisionPort::new(
        Some(Subject::authenticated(authority)),
        posture,
        tick,
        Arc::clone(&latch),
        hitl,
    )
    .with_fresh_certs(fresh_certs);
    if hitl && request.reset_degradation {
        port.reset_degradation();
    }

    let resp = match port.decide(&request) {
        Ok(r) => r,
        Err(err) => {
            let answers: Vec<Answer> = request
                .questions
                .as_object()
                .map(|o| {
                    o.keys()
                        .map(|k| err.clone().into_abstain(k))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            DecisionResponse {
                answers,
                conformal_set: None,
                meta: DecisionMeta {
                    latency_ms: 0.0,
                    engine: ENGINE_ID.into(),
                    degraded: true,
                    vram_used_mb: None,
                },
            }
        }
    };

    let bytes = match serde_json::to_vec(&resp) {
        Ok(v) => v,
        Err(e) => return bad(&format!("serialização da resposta: {e}")),
    };
    // O corpo já é o JSON do contrato: não há motivo para parsear e
    // re-serializar de novo antes de escrever o socket.
    Reply::JsonBytes(200, bytes)
}

fn solve(body: &[u8]) -> Reply {
    let doc = match parse_json(body) {
        Ok(v) => v,
        Err(e) => return Reply::Json(e.0, e.1),
    };
    let Some(n) = doc.get("n").and_then(Json::as_u64).map(|v| v as usize) else {
        return bad("n ausente");
    };
    if n == 0 || n > 256 {
        return bad("n fora de 1..=256");
    }
    let Some(j) = flat_matrix(doc.get("j"), n, n) else {
        return bad("j deve ser n×n (array de arrays ou plano)");
    };
    let Some(h) = flat_matrix(doc.get("h"), 1, n) else {
        return bad("h deve ter n elementos");
    };
    let steps = doc
        .get("steps")
        .and_then(Json::as_u64)
        .unwrap_or(80)
        .clamp(1, 4096) as usize;
    let restarts = doc
        .get("restarts")
        .and_then(Json::as_u64)
        .unwrap_or(4)
        .clamp(1, 32) as usize;
    let seed = doc.get("seed").and_then(Json::as_u64).unwrap_or(0xAE71);
    let authority = doc
        .get("authority")
        .and_then(Json::as_u64)
        .unwrap_or(0)
        .min(255) as u8;

    let pre = roof_dual_qumo(n, &j, &h);

    let j3 = match Array3::from_shape_vec((1, n, n), j.clone()) {
        Ok(a) => a,
        Err(e) => return Reply::Json(400, error_json("bad_shape", &e.to_string())),
    };
    let h2 = match Array2::from_shape_vec((1, n), h.clone()) {
        Ok(a) => a,
        Err(e) => return Reply::Json(400, error_json("bad_shape", &e.to_string())),
    };

    let mut solver = ThermodynamicIsingSolver::new(1, n, steps, 0.05);
    let mut best = f64::INFINITY;
    let mut best_s: Vec<i8> = vec![-1; n];
    let mut same = 0usize;
    for r in 0..restarts {
        solver.reset(seed.wrapping_add(r as u64));
        let out = match solver.relax(IsingLandscape::new(j3.view(), h2.view())) {
            Ok(o) => o,
            Err(e) => return Reply::Json(500, error_json("solve_failed", &e.to_string())),
        };
        let e = out.best_energy[0];
        if e < best - 1e-9 {
            best = e;
            best_s = out.states.row(0).to_vec();
            same = 1;
        } else if (e - best).abs() <= 1e-9 {
            same += 1;
        }
    }
    let energy = certificate::energy(&j, &h, n, &best_s);
    let gap = certificate::local_gap(&j, &h, n, &best_s);
    let consensus = same as f64 / restarts as f64;
    let cert = certificate::Certificate::new(energy, gap, 0, consensus, Provenance::Inferred);
    let decision = cert.decide(authority, 0.05);

    Reply::Json(
        200,
        Json::obj([
            ("energy", Json::num(energy)),
            ("gap", Json::num(gap)),
            ("violations", Json::num(0.0)),
            ("consensus", Json::num(consensus)),
            ("coherent", Json::Bool(cert.is_coherent())),
            ("decision", Json::str(decision_name(decision))),
            (
                "states",
                Json::Arr(best_s.iter().map(|s| Json::num(f64::from(*s))).collect()),
            ),
            ("provenance", Json::str("inferred")),
            (
                "persistency",
                Json::obj([
                    // O roof dual tem buffers fixos (ROOF_MAX_N): acima disso ele
                    // NÃO roda, e `fixed` reflete só a dominância. Sem este campo
                    // o cliente leria "0 fixas" como informação, quando é ausência.
                    ("applicable", Json::Bool(n <= ROOF_MAX_N)),
                    ("cap", Json::num(ROOF_MAX_N as f64)),
                    ("fixed", Json::num(pre.fixed_count() as f64)),
                    ("residual", Json::num(pre.residual.len() as f64)),
                    ("rounds", Json::num(pre.rounds as f64)),
                ]),
            ),
        ]),
    )
}

fn chat(state: &Mutex<ApiState>, sgdb: &Mutex<SgdbEdge>, body: &[u8], bound: Option<u64>) -> Reply {
    let doc = match parse_json(body) {
        Ok(v) => v,
        Err(e) => return Reply::Json(e.0, e.1),
    };
    if let Some(model) = doc.get("model").and_then(Json::as_str) {
        if !model_known(model) {
            return Reply::Json(
                404,
                error_json(
                    "model_not_found",
                    &format!(
                        "model `{model}` desconhecido; use {} ou {}",
                        MODEL_ID, MODEL_ALIAS
                    ),
                ),
            );
        }
    }
    let Some(text) = last_user_text(&doc) else {
        return bad("messages ausente ou sem mensagem de usuário");
    };
    let scope = match doc.get("aether").and_then(|a| a.get("scope")) {
        Some(s) => match scope_from(Some(s)) {
            Some(v) => v,
            None => return bad("aether.scope inválido"),
        },
        None => bound.map(|o| ScopeId::new(o, 0, 0)).unwrap_or_default(),
    };
    if !scope_allowed(scope, bound) {
        return forbidden(scope, bound);
    }
    // R9: o trio (T-NL-IN/T-HITL/T-NL-OUT) abre o próprio cliente SGDB a
    // partir do env — o I/O dele NÃO pode acontecer sob o lock do estado.
    let id = {
        let st = lock_state(state);
        format!("chatcmpl-aether-{}", st.requests)
    };
    let ctx = chat_context(&doc);
    let mut evidence = evidence_for(state, sgdb, scope, &text, &ctx);
    // T1: OOV do trio não pode esconder o ledger local — recall por fases do
    // texto: fases idênticas (texto exato) → cita; variação → abstém (a borda
    // é hash, não embedding). O corpo do cliente nunca promove autoridade.
    if evidence.get("abstain").and_then(Json::as_bool) == Some(true) {
        if let Some(cite) = ledger_cite(state, scope, &text) {
            evidence = cite;
        }
    }
    let abstained = evidence
        .get("abstain")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let stream = doc.get("stream").and_then(Json::as_bool).unwrap_or(false);
    let content = evidence_content(&evidence);
    // F0a: contrato estável para engines (OJ): action/authority/support/
    // certificate/sources/tomadas — sem remapeamento no cliente.
    let evidence = attach_contract(evidence);
    // F0a: abstenção calibrada é resposta normal (`stop`), não filtro de
    // conteúdo. `aether.legacy_finish=true` devolve o comportamento antigo.
    let finish = finish_reason(abstained, &doc);

    if stream {
        return Reply::Sse(chat_chunks(&id, &content, finish));
    }

    Reply::Json(
        200,
        Json::obj([
            ("id", Json::str(id)),
            ("object", Json::str("chat.completion")),
            ("created", Json::num((now_ms() / 1000) as f64)),
            ("model", Json::str(MODEL_ID)),
            (
                "choices",
                Json::Arr(vec![Json::obj([
                    ("index", Json::num(0.0)),
                    (
                        "message",
                        Json::obj([
                            ("role", Json::str("assistant")),
                            ("content", Json::str(content)),
                        ]),
                    ),
                    ("finish_reason", Json::str(finish)),
                ])]),
            ),
            (
                "usage",
                Json::obj([
                    ("prompt_tokens", Json::num(0.0)),
                    ("completion_tokens", Json::num(0.0)),
                    ("total_tokens", Json::num(0.0)),
                ]),
            ),
            ("x_aether", evidence),
        ]),
    )
}

/// `finish_reason` do chat: `stop` por padrão — a abstenção é uma resposta
/// calibrada ("não sei"), não um bloqueio. `aether.legacy_finish=true`
/// restaura `content_filter` para clientes que dependiam do sinal antigo.
fn finish_reason(abstained: bool, doc: &Json) -> &'static str {
    let legacy = doc
        .get("aether")
        .and_then(|a| a.get("legacy_finish"))
        .and_then(Json::as_bool)
        .unwrap_or(false);
    if abstained && legacy {
        "content_filter"
    } else {
        "stop"
    }
}

/// Contexto do turno: `system`/`developer` + turnos anteriores.
///
/// O trio decide pelo **texto do usuário** (`last_user_text`); o contexto só
/// alimenta a borda de linguagem (T-LLM) — nunca o parser nem a autoridade.
/// `MAX_TURNS`/`MAX_CHARS` limitam memória e custo do sidecar.
pub fn chat_context(doc: &Json) -> (Option<String>, Vec<(String, String)>) {
    const MAX_TURNS: usize = 12;
    const MAX_CHARS: usize = 1200;
    let Some(msgs) = doc.get("messages").and_then(|m| m.as_arr()) else {
        return (None, Vec::new());
    };
    let last_user = msgs
        .iter()
        .rposition(|m| m.get("role").and_then(Json::as_str) == Some("user"));
    let mut system: Option<String> = None;
    let mut history: Vec<(String, String)> = Vec::new();
    for (i, m) in msgs.iter().enumerate() {
        let role = m.get("role").and_then(Json::as_str).unwrap_or("");
        let content = message_text(m).unwrap_or_default();
        if content.trim().is_empty() {
            continue;
        }
        match role {
            "system" | "developer" => system = Some(clip_chars(&content, MAX_CHARS)),
            "user" | "assistant" => {
                // A última mensagem de usuário é o gatilho, não histórico.
                if Some(i) == last_user {
                    continue;
                }
                history.push((role.to_string(), clip_chars(&content, MAX_CHARS)));
            }
            _ => {}
        }
    }
    if history.len() > MAX_TURNS {
        history.drain(..history.len() - MAX_TURNS);
    }
    (system, history)
}

/// Trunca por caracteres (nunca corta no meio de um byte UTF-8).
fn clip_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    s.chars().take(max).collect()
}

/// Contrato `x_aether.contract` (v1) — o que o engine do OpenJarvis lê.
///
/// Copia do que foi **medido**, sem fabricar: `action`/`authority`/`support`
/// vêm do `certified` (P2) ou dos campos de coerência do agente. Sem
/// `certificate` de motor, deriva um certificado honesto da borda
/// (`source=t-nl-out/p2`, `verified` = P2 aceitou, `gap = 1 - judge_conf`).
fn contract_of(evidence: &Json) -> Json {
    let certified = evidence.get("certified");
    let num = |j: Option<&Json>, k: &str| j.and_then(|v| v.get(k)).and_then(Json::as_f64);
    let action = certified
        .and_then(|c| c.get("action"))
        .and_then(Json::as_str)
        .or_else(|| evidence.get("action").and_then(Json::as_str))
        .map(str::to_string)
        .unwrap_or_else(|| {
            if evidence.get("abstain").and_then(Json::as_bool) == Some(true) {
                "abstain".into()
            } else {
                "cite".into()
            }
        });
    let authority = num(certified, "auth")
        .or_else(|| num(Some(evidence), "authority"))
        .unwrap_or(0.0);
    let judge = num(certified, "judge_conf");
    let support = num(Some(evidence), "support").or(judge).unwrap_or(0.0);
    let certificate = match evidence.get("certificate") {
        Some(c) if c != &Json::Null => c.clone(),
        _ => match (certified, judge) {
            (Some(_), Some(j)) => Json::obj([
                ("source", Json::str("t-nl-out/p2")),
                ("verified", Json::Bool(true)),
                ("gap", Json::num((1.0 - j).clamp(0.0, 1.0))),
                ("judge_conf", Json::num(j)),
            ]),
            _ => Json::Null,
        },
    };
    let sources = certified
        .and_then(|c| c.get("sources"))
        .and_then(|s| s.as_arr())
        .map(|a| Json::Arr(a.to_vec()))
        .unwrap_or_else(|| Json::Arr(Vec::new()));
    let mut tomadas = vec!["T-NL-IN", "T-MOE", "T-NL-OUT"];
    if evidence.get("nl_out_backend").and_then(Json::as_str) == Some("llm_sidecar") {
        tomadas.push("T-LLM");
    }
    if evidence.get("hitl_enqueued").and_then(Json::as_bool) == Some(true) {
        tomadas.push("T-HITL");
    }
    Json::obj([
        ("schema", Json::str("aether.contract/1")),
        ("action", Json::str(action)),
        ("authority", Json::num(authority)),
        ("support", Json::num(support)),
        ("certificate", certificate),
        ("sources", sources),
        (
            "tomadas",
            Json::Arr(tomadas.into_iter().map(Json::str).collect()),
        ),
        (
            "abstain",
            Json::Bool(evidence.get("abstain").and_then(Json::as_bool) == Some(true)),
        ),
    ])
}

/// Anexa o contrato ao payload `x_aether` (sem tocar nos campos medidos).
fn attach_contract(evidence: Json) -> Json {
    let contract = contract_of(&evidence);
    match evidence {
        Json::Obj(mut pairs) => {
            pairs.push(("contract".into(), contract));
            Json::Obj(pairs)
        }
        other => other,
    }
}

/// Chunks SSE do chat (`stream:true`). `finish` vem de [`finish_reason`].
fn chat_chunks(id: &str, content: &str, finish: &'static str) -> Vec<String> {
    let base = |delta: Json, finish: Json| {
        format!(
            "data: {}\n\n",
            Json::obj([
                ("id", Json::str(id)),
                ("object", Json::str("chat.completion.chunk")),
                ("model", Json::str(MODEL_ID)),
                (
                    "choices",
                    Json::Arr(vec![Json::obj([
                        ("index", Json::num(0.0)),
                        ("delta", delta),
                        ("finish_reason", finish),
                    ])]),
                ),
            ])
            .to_text()
        )
    };
    vec![
        base(Json::obj([("role", Json::str("assistant"))]), Json::Null),
        base(Json::obj([("content", Json::str(content))]), Json::Null),
        base(Json::Obj(Vec::new()), Json::str(finish)),
        "data: [DONE]\n\n".to_string(),
    ]
}

fn completion(
    state: &Mutex<ApiState>,
    sgdb: &Mutex<SgdbEdge>,
    body: &[u8],
    bound: Option<u64>,
) -> Reply {
    let doc = match parse_json(body) {
        Ok(v) => v,
        Err(e) => return Reply::Json(e.0, e.1),
    };
    let text = doc
        .get("prompt")
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_string();
    let scope = match doc.get("aether").and_then(|a| a.get("scope")) {
        Some(s) => match scope_from(Some(s)) {
            Some(v) => v,
            None => return bad("aether.scope inválido"),
        },
        None => bound.map(|o| ScopeId::new(o, 0, 0)).unwrap_or_default(),
    };
    if !scope_allowed(scope, bound) {
        return forbidden(scope, bound);
    }
    let ctx = chat_context(&doc);
    let mut evidence = evidence_for(state, sgdb, scope, &text, &ctx);
    // T1: OOV do trio não pode esconder o ledger local — recall por fases do
    // texto: fases idênticas (texto exato) → cita; variação → abstém (a borda
    // é hash, não embedding). O corpo do cliente nunca promove autoridade.
    if evidence.get("abstain").and_then(Json::as_bool) == Some(true) {
        if let Some(cite) = ledger_cite(state, scope, &text) {
            evidence = cite;
        }
    }
    let abstained = evidence
        .get("abstain")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let evidence = attach_contract(evidence);
    Reply::Json(
        200,
        Json::obj([
            ("content", Json::str(evidence_content(&evidence))),
            ("stop", Json::Bool(true)),
            ("tokens_predicted", Json::num(0.0)),
            (
                "stopping_word",
                Json::str(if abstained { "<abstain>" } else { "" }),
            ),
            ("x_aether", evidence),
        ]),
    )
}

/// `AETHER_SGDB_STDIO` no `.env` é comando solto; o cliente só aceita
/// `mock` | `http://…` | `stdio:cmd` (mesma regra do agente / MSG 1056).
fn normalize_sgdb_spec(spec: &str) -> String {
    let s = spec.trim();
    if s.is_empty() {
        return s.to_string();
    }
    if s == "mock"
        || s.starts_with("http://")
        || s.starts_with("https://")
        || s.starts_with("stdio:")
    {
        return s.to_string();
    }
    format!("stdio:{s}")
}

/// Evidência no fio comum T-NL-IN → MoE/coh → T-NL-OUT (P2) + learn/HITL.
///
/// Recicla `run_trio_turn` (parser + CertifiedUtterance + n-sgdb). O ledger de
/// fase continua disponível em rotas `/v1/aether/*`; o chat usa o barramento.
fn evidence_for(
    state: &Mutex<ApiState>,
    sgdb: &Mutex<SgdbEdge>,
    scope: ScopeId,
    text: &str,
    ctx: &(Option<String>, Vec<(String, String)>),
) -> Json {
    use crate::agent::{run_trio_turn, TrioOpts};

    // R9/T5/W4.4: o trio roda SEM o lock do estado. Spec preferida = a do
    // SgdbEdge do servidor (mesmo writer); env só como fallback.
    let raw = sgdb
        .try_lock()
        .ok()
        .and_then(|edge| edge.spec().map(str::to_string))
        .or_else(|| std::env::var("AETHER_SGDB_STDIO").ok())
        .or_else(|| std::env::var("AETHER_SGDB_URL").ok());
    let sgdb = raw
        .filter(|s| !s.trim().is_empty())
        .map(|s| normalize_sgdb_spec(&s));

    let policy = lock_state(state).policy.clone();
    let agent_cfg = policy.map(|p| AgentConfig {
        policy: Some(p),
        ..AgentConfig::default()
    });

    let opts = TrioOpts {
        sgdb,
        agent_cfg,
        learn: true,
        system: ctx.0.clone(),
        history: ctx.1.clone(),
        scope: Some(scope),
    };
    let turn = run_trio_turn(text, &opts);
    // Anexa escopo + content espelhado para a bolha / Console.
    match turn.evidence {
        Json::Obj(mut pairs) => {
            pairs.push(("scope".into(), scope_json(scope)));
            pairs.push(("content".into(), Json::str(&turn.content)));
            pairs.push(("edge".into(), Json::str("trio-bus")));
            // Compat: content da mensagem = prosa certificada ou “não sei”.
            // O chat usa evidence.to_text() — sobrescrevemos com content.
            Json::Obj(pairs)
        }
        other => other,
    }
}

/// Evidência do **ledger local** para OOV do trio (T1): converte o texto em
/// fases e faz `cue_scored` no escopo. Fases idênticas ⇒ score alto ⇒ cita a
/// `key`; variação de texto gera outras fases ⇒ abaixo de `MIN_SCORE` ⇒ `None`
/// (o trio abstém como antes). Autoridade da citação caps em quarentena — o
/// corpo do cliente nunca promove.
fn ledger_cite(state: &Mutex<ApiState>, scope: ScopeId, text: &str) -> Option<Json> {
    // W2.6: hash do intent canônico (sujeito+relação), não do texto cru.
    let canonical = {
        let mut parser = crate::agent::language::ParserPort::new();
        let report = parser.analyze(text, &crate::agent::language::GoalSchema::agent_default());
        match report.goal {
            Some(g) => match (g.subject, g.relation) {
                (Some(s), Some(r)) => format!(
                    "{}|{}",
                    crate::agent::experts::fold_label(&s),
                    crate::agent::experts::fold_label(&r)
                ),
                _ => text.to_string(),
            },
            None => text.to_string(),
        }
    };
    let query = text_to_phases(&canonical);
    let mut out = vec![0.0f32; query.len()];
    let mut st = lock_state(state);
    let (hit, score) = st.ledger.cue_scored(scope, &query, &mut out).ok()?;
    if score < MIN_SCORE {
        return None;
    }
    let auth = hit.authority.min(AUTHORITY_QUARANTINE);
    Some(Json::obj([
        ("abstain", Json::Bool(false)),
        ("verdict", Json::str("cite")),
        ("reason", Json::str("ledger_exact_phases")),
        (
            "memory_citations",
            Json::Arr(vec![Json::obj([
                ("key", Json::str(hit.key.to_string())),
                ("score", Json::num(f64::from(score))),
                ("authority", Json::num(f64::from(auth))),
            ])]),
        ),
        ("certified", Json::Null),
        ("parse_oov", Json::Bool(true)),
        ("scope", scope_json(scope)),
        (
            "content",
            Json::str(format!(
                "citado do ledger local: key={} (score {:.2}, auth {auth})",
                hit.key, score
            )),
        ),
        ("edge", Json::str("ledger-cite")),
    ]))
}

/// Conteúdo legível da evidência trio (prosa) — prefer `content` se presente.
fn evidence_content(evidence: &Json) -> String {
    if let Some(c) = evidence.get("content").and_then(Json::as_str) {
        return c.to_string();
    }
    evidence.to_text()
}

fn abstain(reason: &str) -> Json {
    Json::obj([
        ("abstain", Json::Bool(true)),
        ("reason", Json::str(reason)),
        ("edge", Json::str("text-phase-hash-lossy")),
    ])
}

fn abstain_scored(reason: &str, score: f32) -> Json {
    Json::obj([
        ("abstain", Json::Bool(true)),
        ("reason", Json::str(reason)),
        ("score", Json::num(f64::from(score))),
        ("min_score", Json::num(f64::from(MIN_SCORE))),
        ("edge", Json::str("text-phase-hash-lossy")),
    ])
}

fn decision_name(d: Decision) -> &'static str {
    match d {
        Decision::Act => "act",
        Decision::Cite => "cite",
        Decision::Propose => "propose",
        Decision::Abstain => "abstain",
    }
}

/// Texto → fasores: hash FNV-1a + xorshift **determinístico**.
///
/// Devolve `2 × PHASE_DIMS` floats — pares `(re, im)` de **fasores unitários**
/// (`cos φ, sin φ`), que é o que o F1 espera. A correlação complexa entre dois
/// conjuntos aleatórios é ~0; entre o mesmo texto, é 1.
///
/// Não é embedding: é a borda lossy documentada. Dois textos diferentes geram
/// fases diferentes; o mesmo texto gera sempre as mesmas fases.
pub fn text_to_phases(text: &str) -> Vec<f32> {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut st = h | 1;
    let mut out = Vec::with_capacity(PHASE_FLOATS);
    for _ in 0..PHASE_DIMS {
        st ^= st << 13;
        st ^= st >> 7;
        st ^= st << 17;
        let phi = (st as f64 / u64::MAX as f64) as f32 * std::f32::consts::TAU;
        out.push(phi.cos());
        out.push(phi.sin());
    }
    out
}

fn phases_to_payload(phases: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(phases.len() * 4);
    for p in phases {
        out.extend_from_slice(&p.to_le_bytes());
    }
    out
}

/// Fases puras (`f32`) → fase complexa (`re, im`) para o SGDB.
fn phases_to_complex(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() * 2);
    for chunk in payload.chunks_exact(4) {
        let phase = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        out.extend_from_slice(&phase.cos().to_le_bytes());
        out.extend_from_slice(&phase.sin().to_le_bytes());
    }
    out
}

/// Fase complexa (`re, im`) → fases puras (`atan2`), inverso do anterior.
fn complex_to_phases(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() / 2);
    for chunk in payload.chunks_exact(8) {
        let re = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let im = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        out.extend_from_slice(&im.atan2(re).to_le_bytes());
    }
    out
}

fn payload_to_phases(payload: &[u8]) -> Vec<f32> {
    payload
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn record_to_json(r: &DraftRecord) -> Json {
    Json::obj([
        ("op", Json::str("remember")),
        ("key", Json::str(r.key.to_string())),
        ("layer", Json::num(f64::from(r.layer.code()))),
        (
            "certificate",
            Json::obj([
                ("energy", Json::num(f64::from(r.certificate.energy))),
                ("gap", Json::num(f64::from(r.certificate.gap))),
                ("violations", Json::num(f64::from(r.certificate.violations))),
            ]),
        ),
        ("authority", Json::num(f64::from(r.authority))),
        ("scope", scope_json(r.scope)),
        ("tick", Json::num(r.tick as f64)),
        ("wall_ms", Json::num(r.wall_ms as f64)),
        (
            "phases",
            Json::Arr(
                payload_to_phases(&r.payload)
                    .iter()
                    .map(|p| Json::num(f64::from(*p)))
                    .collect(),
            ),
        ),
    ])
}

fn record_from_json(v: &Json) -> Option<DraftRecord> {
    let key = key_from(v.get("key"))?;
    let scope = scope_from(v.get("scope"))?;
    let phases = phases_from(v.get("phases"), PHASE_FLOATS)?;
    let layer = match v.get("layer").and_then(Json::as_u64).unwrap_or(4) {
        2 => Layer::L2Episodic,
        6 => Layer::L6Graph,
        _ => Layer::L4Semantic,
    };
    Some(DraftRecord {
        key,
        layer,
        certificate: cert_from(v.get("certificate")),
        authority: v
            .get("authority")
            .and_then(Json::as_u64)
            .unwrap_or(0)
            .min(255) as u8,
        scope,
        tick: v.get("tick").and_then(Json::as_u64).unwrap_or(0),
        wall_ms: v.get("wall_ms").and_then(Json::as_u64).unwrap_or(0),
        payload: phases_to_payload(&phases),
    })
}

fn phases_from(value: Option<&Json>, max: usize) -> Option<Vec<f32>> {
    let arr = value?.as_arr()?;
    // Fasores vêm em pares (re, im): comprimento ímpar é erro de borda.
    if arr.is_empty() || arr.len() > max || arr.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        let x = v.as_f64()?;
        if !x.is_finite() {
            return None;
        }
        out.push(x as f32);
    }
    Some(out)
}

fn flat_matrix(value: Option<&Json>, rows: usize, cols: usize) -> Option<Vec<f64>> {
    let v = value?;
    let check = |x: f64| -> Option<f64> {
        if x.is_finite() {
            Some(x)
        } else {
            None
        }
    };
    if let Some(outer) = v.as_arr() {
        if outer.len() == rows && outer.iter().all(|r| r.as_arr().is_some()) {
            let mut out = Vec::with_capacity(rows * cols);
            for row in outer {
                let r = row.as_arr()?;
                if r.len() != cols {
                    return None;
                }
                for x in r {
                    out.push(check(x.as_f64()?)?);
                }
            }
            return Some(out);
        }
        // Forma plana: conferir o tamanho **antes** de reservar `rows × cols`
        // (um `n` enorme não deve virar alocação só porque o campo é array).
        if outer.len() != rows * cols {
            return None;
        }
        let mut out = Vec::with_capacity(rows * cols);
        for x in outer {
            out.push(check(x.as_f64()?)?);
        }
        return Some(out);
    }
    None
}

fn scope_from(value: Option<&Json>) -> Option<ScopeId> {
    let v = value?;
    let organism = v.get("organism").and_then(Json::as_u64).unwrap_or(0);
    let run = v.get("run").and_then(Json::as_u64).unwrap_or(0);
    let app = v.get("app").and_then(Json::as_u64).unwrap_or(0) as u32;
    Some(ScopeId::new(organism, run, app))
}

fn scope_json(scope: ScopeId) -> Json {
    Json::obj([
        ("organism", Json::num(scope.organism_id as f64)),
        ("run", Json::num(scope.run_id as f64)),
        ("app", Json::num(f64::from(scope.app_tag))),
    ])
}

fn key_from(value: Option<&Json>) -> Option<u128> {
    let v = value?;
    match v {
        Json::Str(s) => s.parse().ok(),
        _ => v.as_f64().map(|n| n as u128),
    }
}

fn cert_from(value: Option<&Json>) -> BridgeCertificate {
    let Some(v) = value else {
        return BridgeCertificate::default();
    };
    let finite = |x: f64| if x.is_finite() { x } else { 0.0 };
    BridgeCertificate {
        energy: finite(v.get("energy").and_then(Json::as_f64).unwrap_or(0.0)) as f32,
        gap: finite(v.get("gap").and_then(Json::as_f64).unwrap_or(0.0)) as f32,
        violations: v.get("violations").and_then(Json::as_u64).unwrap_or(0) as u32,
    }
}

fn last_user_text(doc: &Json) -> Option<String> {
    let msgs = doc.get("messages")?.as_arr()?;
    msgs.iter()
        .rev()
        .find(|m| m.get("role").and_then(Json::as_str) == Some("user"))
        .and_then(message_text)
}

/// Texto de uma mensagem (`content` string ou array de partes `{text}`).
fn message_text(m: &Json) -> Option<String> {
    m.get("content").and_then(|c| match c {
        Json::Str(s) => Some(s.clone()),
        Json::Arr(parts) => {
            let mut s = String::new();
            for p in parts {
                if let Some(t) = p.get("text").and_then(Json::as_str) {
                    s.push_str(t);
                }
            }
            Some(s)
        }
        _ => None,
    })
}

fn parse_json(body: &[u8]) -> std::result::Result<Json, (u16, Json)> {
    let text = match std::str::from_utf8(body) {
        Ok(t) => t,
        Err(_) => return Err(bad_pair("corpo não é UTF-8")),
    };
    // Clientes Windows (PowerShell `Set-Content`) mandam BOM: aceitar e remover.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.trim().is_empty() {
        return Ok(Json::Obj(Vec::new()));
    }
    Json::parse(text).map_err(|e| (400, error_json("bad_json", &e.to_string())))
}

fn bad(msg: &str) -> Reply {
    Reply::Json(400, error_json("bad_request", msg))
}

fn bad_pair(msg: &str) -> (u16, Json) {
    (400, error_json("bad_request", msg))
}

fn forbidden(scope: ScopeId, bound: Option<u64>) -> Reply {
    Reply::Json(
        403,
        Json::obj([(
            "error",
            Json::obj([
                ("type", Json::str("forbidden_scope")),
                (
                    "message",
                    Json::str(format!(
                        "escopo {:?} não permitido para este token (organismo {:?})",
                        scope.organism_id, bound
                    )),
                ),
            ]),
        )]),
    )
}

fn error_json(kind: &str, msg: &str) -> Json {
    Json::obj([(
        "error",
        Json::obj([("type", Json::str(kind)), ("message", Json::str(msg))]),
    )])
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Erro de borda (não vaza para o núcleo).
pub type ApiResult<T> = std::result::Result<T, AetherError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fases_sao_deterministicas_e_distintas() {
        let a = text_to_phases("gato");
        let b = text_to_phases("gato");
        let c = text_to_phases("gata");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.len(), PHASE_FLOATS);
        // fasores unitários: |re|,|im| <= 1 e o par tem norma ~1
        assert!(a.iter().all(|p| p.is_finite() && p.abs() <= 1.0));
        for pair in a.chunks_exact(2) {
            let n = (pair[0] * pair[0] + pair[1] * pair[1]).sqrt();
            assert!((n - 1.0).abs() < 1e-5, "fasor fora do círculo: {n}");
        }
    }

    #[test]
    fn telemetria_tdec_le_politica_do_estado() {
        let _env = crate::agent::dec_status::test_env::VegaEnv::clear();
        let state = Mutex::new(ApiState::new());
        {
            let mut st = state.lock().expect("lock");
            let mut mem = crate::agent::policy::PolicyMemory::new();
            mem.propose(crate::agent::dec_status::VEGA_POLICY_KEY, "1");
            st.policy = Some(mem);
        }
        let tdec_enabled = |state: &Mutex<ApiState>| {
            let snap = state.lock().expect("lock").bus.latest().expect("snap");
            snap.tomadas[..snap.tomadas_len]
                .iter()
                .find(|t| t.tomada == "T-DEC")
                .expect("T-DEC")
                .enabled
        };
        publish_telemetry(&state, crate::agent::AgentMetrics::default());
        assert!(tdec_enabled(&state));
        state.lock().expect("lock").policy = None;
        publish_telemetry(&state, crate::agent::AgentMetrics::default());
        assert!(!tdec_enabled(&state));
    }

    #[test]
    fn telemetria_hier_moe_status_default_off_sem_promover() {
        let prev = std::env::var("AETHER_HIER_MOE").ok();
        std::env::remove_var("AETHER_HIER_MOE");
        let state = Mutex::new(ApiState::new());
        publish_telemetry(&state, crate::agent::AgentMetrics::default());
        let snap = state.lock().expect("lock").bus.latest().expect("snap");
        let hier = snap.tomadas[..snap.tomadas_len]
            .iter()
            .find(|t| t.tomada == "T-MOE-HIER")
            .expect("T-MOE-HIER no inventário");
        assert!(
            !hier.enabled,
            "sem medida A5 / env off: may_enable deve ser false"
        );
        assert!(hier.degraded);
        let status = crate::agent::HierMoeStatus::from_env_with(None);
        assert!(!status.may_enable());
        assert_eq!(status.feature_on, cfg!(feature = "hier_moe"));
        match prev {
            Some(v) => std::env::set_var("AETHER_HIER_MOE", v),
            None => std::env::remove_var("AETHER_HIER_MOE"),
        }
    }

    #[test]
    fn scope_e_chave() {
        let s = Json::parse(r#"{"organism":1,"run":2,"app":3}"#).unwrap();
        assert_eq!(scope_from(Some(&s)), Some(ScopeId::new(1, 2, 3)));
        assert_eq!(
            key_from(Some(&Json::str("340282366920938463463374607431768211455"))),
            Some(u128::MAX)
        );
        assert_eq!(key_from(Some(&Json::num(7.0))), Some(7));
        assert_eq!(
            scope_json(ScopeId::new(1, 2, 3))
                .get("app")
                .and_then(Json::as_i64),
            Some(3)
        );
    }

    #[test]
    fn matriz_plana_e_aninhada() {
        let flat = Json::parse("[1,2,3,4]").unwrap();
        let nested = Json::parse("[[1,2],[3,4]]").unwrap();
        assert_eq!(
            flat_matrix(Some(&flat), 2, 2),
            Some(vec![1.0, 2.0, 3.0, 4.0])
        );
        assert_eq!(
            flat_matrix(Some(&nested), 2, 2),
            Some(vec![1.0, 2.0, 3.0, 4.0])
        );
        assert_eq!(flat_matrix(Some(&flat), 3, 2), None);
    }

    #[test]
    fn registro_roundtrip_json() {
        let r = DraftRecord {
            key: 42,
            layer: Layer::L6Graph,
            certificate: BridgeCertificate {
                energy: -1.5,
                gap: 0.25,
                violations: 3,
            },
            authority: 200,
            scope: ScopeId::new(1, 2, 3),
            tick: 10,
            wall_ms: 20,
            payload: phases_to_payload(&[0.5, 1.0, 1.5, 2.0]),
        };
        let text = record_to_json(&r).to_text();
        let back = Json::parse(&text).unwrap();
        let r2 = record_from_json(&back).unwrap();
        assert_eq!(r2.key, 42);
        assert_eq!(r2.layer, Layer::L6Graph);
        assert_eq!(r2.scope, ScopeId::new(1, 2, 3));
        assert_eq!(r2.authority, 200);
        assert_eq!(r2.payload, r.payload);
    }

    #[test]
    fn token_comparison() {
        assert!(token_eq("abc", "abc"));
        assert!(!token_eq("abc", "abd"));
        assert!(!token_eq("abc", "ab"));
    }

    #[test]
    fn config_do_pipeline_usa_o_organismo_do_token() {
        // O `bound` vem do token: o pipeline tem de rodar no organismo dele,
        // como `remember`/`cue` já fazem via `scope_or_bound`.
        assert_eq!(
            agent_pipeline_config(Some(7), None, None).scope,
            ScopeId::new(7, 0, 0)
        );
        let explicit = ScopeId::new(7, 2, 3);
        assert_eq!(
            agent_pipeline_config(Some(7), Some(explicit), None).scope,
            explicit
        );
        // Sem auth (`bound = None`) o escopo default da config é preservado.
        assert_eq!(
            agent_pipeline_config(None, None, None).scope,
            AgentConfig::default().scope
        );
    }

    #[test]
    fn pipeline_e_agent_leem_policy_do_arquivo() {
        struct PolicyEnvGuard {
            _lock: std::sync::MutexGuard<'static, ()>,
            previous: Option<String>,
            path: PathBuf,
        }
        impl Drop for PolicyEnvGuard {
            fn drop(&mut self) {
                match &self.previous {
                    Some(value) => std::env::set_var("AETHER_POLICY_PATH", value),
                    None => std::env::remove_var("AETHER_POLICY_PATH"),
                }
                let _ = std::fs::remove_file(&self.path);
            }
        }

        // W-18: JSON presente em AETHER_POLICY_PATH tem de chegar em AgentConfig.policy.
        let lock = crate::test_env::env_test_lock();
        let path =
            std::env::temp_dir().join(format!("aether_w18_policy_{}.json", std::process::id()));
        let guard = PolicyEnvGuard {
            _lock: lock,
            previous: std::env::var("AETHER_POLICY_PATH").ok(),
            path: path.clone(),
        };
        let mut mem = crate::agent::policy::PolicyMemory::new();
        mem.propose("dec.vega", "1");
        std::fs::write(&guard.path, mem.to_json().to_text()).expect("write policy");
        std::env::set_var("AETHER_POLICY_PATH", &guard.path);
        let loaded = crate::agent::policy::load_from_env();
        drop(guard);

        let policy = loaded.expect("policy do JSON");
        assert!(policy.flag("dec.vega"));
        let pipe = agent_pipeline_config(None, None, Some(policy.clone()));
        assert!(
            pipe.policy.as_ref().is_some_and(|p| p.flag("dec.vega")),
            "pipeline sem policy com JSON presente"
        );
        let agent = agent_from_cfg(&ApiConfig::default(), Some(policy));
        let _ = agent;
    }

    #[test]
    fn journal_de_undo_prefere_o_env() {
        let previous = std::env::var("AETHER_UNDO_JOURNAL").ok();
        std::env::set_var("AETHER_UNDO_JOURNAL", "target/test_undo_journal.jsonl");
        let path = undo_journal_path();
        match previous {
            Some(value) => std::env::set_var("AETHER_UNDO_JOURNAL", value),
            None => std::env::remove_var("AETHER_UNDO_JOURNAL"),
        }
        assert_eq!(path, PathBuf::from("target/test_undo_journal.jsonl"));
    }
}
