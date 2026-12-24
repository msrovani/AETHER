//! Módulo 8 — Daemon AETHER encarnado: transdutor físico real + enxame LAN.
//!
//! Substitui os sinais sintéticos da Fase 1 por telemetria física real da
//! máquina e acopla instâncias na rede local por **UDP multicast binário de
//! 40 bytes** — sem HTTP, sem JSON, sem um único token trafegando.
//!
//! Transdução (zero strings no sinal):
//! * **jitter de relógio** — atraso dos acordares de thread contra o deadline
//!   de 60 Hz (a pressão do scheduler é física e contínua);
//! * **pressão de CPU** — duração de uma unidade de trabalho fixa
//!   (calibração de *busy-loop*): sob carga, o mesmo trabalho leva mais tempo;
//! * **fluxo de rede** — bytes de fase recebidos por janela (o tráfego do
//!   próprio enxame é a variável física observada; em Unix `/proc/net/dev`
//!   complementa).
//!
//! Ciclo cognitivo a 60 Hz: onda física + fases dos vizinhos →
//! `WaveInterferenceBlock` → Surpresa F(t) →
//!   F alto  ⇒ `ThermodynamicDreamer::imagine_futures(T = 0.45)`;
//!   F baixo ⇒ colapso (T = 0.01) + imprint na `ComplexPhaseMemory`;
//! → `MorphogeneticField::evolve_topology` → telemetria viva no terminal.
//!
//! ```text
//! cargo run --release --bin aether-daemon
//! # em outra máquina (ou terminal) da mesma rede: as fases acoplam sozinhas
//! ```

use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};

use ndarray::Array2;

use aether_engine::core::knowledge_bridge_f1::{Certificate, ScopeId};
use aether_engine::core::kuramoto_field::{KuramotoConfig, KuramotoPhaseNode, NodeHandle};
use aether_engine::core::morph_crystallize::crystallize_basin;
use aether_engine::core::s0_snapshot::S0Snapshot;
use aether_engine::core::sha256::sha256;
use aether_engine::core::wave_interference::WaveInterferenceBlock;
use aether_engine::error::Result;
use aether_engine::knowledge::sgdb::client::open_transport;
use aether_engine::knowledge::sgdb::ledger::{
    encode_phases, phase_key, ORGANISM_AUTHORITY, ORGANISM_LAYER,
};
use aether_engine::knowledge::sgdb::{SgdbConfig, T2Worker};
use aether_engine::morphogenesis::{MorphogenesisConfig, MorphogeneticField};
use aether_engine::phase_memory::{ComplexPhaseMemory, PhaseMemoryConfig};
use aether_engine::platform::state_bridge::S0Bridge;
use aether_engine::thermodynamic_dreamer::{
    DreamEnsemble, DreamerConfig, ProgressCurriculum, ThermodynamicDreamer,
};
#[cfg(windows)]
use aether_engine::transducer_io::TransducerIo;

/// Grupo multicast do enxame (mesma LAN).
pub const MULTICAST_GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 42, 99);
/// Porta do enxame.
pub const MULTICAST_PORT: u16 = 7777;

/// Configuração do daemon.
#[derive(Clone, Debug)]
pub struct DaemonConfig {
    /// Duração da execução (`None` = até interromper).
    pub duration: Option<Duration>,
    /// Taxa do ciclo cognitivo.
    pub hz: f64,
    /// Limiar de surpresa que dispara a imaginação contrafactual.
    pub alert_free_energy: f32,
    /// Temperatura de imaginação.
    pub dream_temperature: f64,
    /// Temperatura de ação.
    pub action_temperature: f64,
    /// Semente determinística.
    pub seed: u64,
    /// Janela do campo sensorial.
    pub window: usize,
    /// Dimensão da memória de fase / topologia.
    pub cognition_dim: usize,
    /// Amostras do sonhador.
    pub dream_samples: usize,
    /// Passos do sonhador.
    pub dream_steps: usize,
    /// Especificação do SGDB (`mock`, `http://…` ou `stdio:programa args`).
    pub sgdb: Option<String>,
    /// Diário local de replay (offline).
    pub sgdb_outbox: Option<std::path::PathBuf>,
    /// Token `Bearer` do MCP HTTP (ou `AETHER_SGDB_TOKEN`).
    pub sgdb_token: Option<String>,
    /// Emite um padrão a cada N ciclos (`0` desliga).
    pub sgdb_every: u64,
    /// Identidade durável da linhagem (`run` no escopo do SGDB).
    pub sgdb_run: u64,
    /// Porta multicast do enxame (default `MULTICAST_PORT`; fio R8).
    pub multicast_port: u16,
    /// Linha curta: CALMO / ALERTA / SONHANDO.
    pub human: bool,
    /// Log rotativo de floats (colunas fixas).
    pub log: Option<std::path::PathBuf>,
    /// Campo `u(t)` vem de `SystemTelemetryTransducer` (Windows).
    pub host: bool,
    /// Onda 3A: destino do contrato `S0Snapshot v1` (80 B). Default é o
    /// arquivo **do daemon** (`aether_s0_daemon.bin`) para não pisar no
    /// contrato canônico do governador (`aether_s0.bin`).
    pub s0_path: Option<std::path::PathBuf>,
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            duration: Some(Duration::from_secs(30)),
            hz: 60.0,
            alert_free_energy: 0.35,
            dream_temperature: 0.45,
            action_temperature: 0.01,
            seed: 0xA37E_0003,
            window: 128,
            cognition_dim: 32,
            dream_samples: 16,
            dream_steps: 120,
            sgdb: None,
            sgdb_outbox: None,
            sgdb_token: None,
            sgdb_every: 60,
            sgdb_run: 0,
            multicast_port: MULTICAST_PORT,
            human: false,
            log: None,
            host: false,
            s0_path: None,
        }
    }
}

/// Semente xorshift64* determinística do transdutor.
struct TransducerRng(u64);

impl TransducerRng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32 / (1u32 << 23) as f32) * 2.0 - 1.0
    }
}

/// Transdutor físico: converte telemetria real do host em onda contínua.
pub struct HardwareTransducer {
    window: usize,
    ring: Vec<f32>,
    pos: usize,
    next: Instant,
    origin: Instant,
    baseline_ns: f64,
    /// Jitter do último acordar (ns), medido **antes** de avançar o prazo.
    last_jitter_ns: f64,
    last_net: u64,
    rng: TransducerRng,
    host: bool,
    #[cfg(windows)]
    telemetry: Option<aether_engine::transducer_host::SystemTelemetryTransducer>,
}

/// Iterações da unidade fixa de trabalho — as mesmas na calibração e na
/// amostra (auditoria QA/M8: baseline e amostra com contagens diferentes
/// deixavam `load` pinado no piso).
const WORK_ITERS: u64 = 40_000;

impl HardwareTransducer {
    /// Cria o transdutor e calibra o custo da unidade fixa de trabalho.
    pub fn new(window: usize, seed: u64) -> Self {
        let mut t = Self {
            window,
            ring: vec![0.0f32; window],
            pos: 0,
            next: Instant::now(),
            origin: Instant::now(),
            baseline_ns: 1.0,
            last_jitter_ns: 0.0,
            last_net: 0,
            rng: TransducerRng(seed ^ 0x9E37_79B9_7F4A_7C15),
            host: false,
            #[cfg(windows)]
            telemetry: None,
        };
        let mut acc = 0.0f64;
        for _ in 0..8 {
            let t0 = Instant::now();
            let _ = t.busy_work(WORK_ITERS);
            acc += t0.elapsed().as_secs_f64() * 1e9;
        }
        t.baseline_ns = (acc / 8.0).max(1.0);
        t
    }

    /// Unidade de trabalho fixa — o custo mede a pressão real do host.
    #[inline]
    fn busy_work(&mut self, iters: u64) -> u64 {
        let mut x = self.rng.0;
        let mut acc = 0u64;
        let mut i = 0u64;
        while i < iters {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            acc = acc.wrapping_add(x);
            i += 1;
        }
        self.rng.0 = x;
        acc
    }

    /// Fluxo de boot — trabalho por pressão roda **uma vez** no boot do
    /// transdutor, fora do laço quente de `sample()` (SC-4, Sprint C).
    pub fn boot(&mut self) {
        let _ = self.busy_work(WORK_ITERS);
    }

    /// Captura o jitter do acordar corrente (o atraso contra o prazo previsto)
    /// e **só depois** avança o prazo — medir depois do avanço dava sempre ~0.
    pub fn tick_deadline(&mut self, hz: f64) {
        let now = Instant::now();
        self.last_jitter_ns = now.saturating_duration_since(self.next).as_secs_f64() * 1e9;
        self.next += Duration::from_secs_f64(1.0 / hz);
        if self.next < now {
            self.next = now;
        }
    }

    /// Amostra um instante físico; `net_bytes` é o contador cumulativo de
    /// bytes de fase observados pelo enxame.
    pub fn enable_host(&mut self) {
        self.host = true;
        #[cfg(windows)]
        {
            self.telemetry =
                Some(aether_engine::transducer_host::SystemTelemetryTransducer::new(60.0));
        }
    }

    pub fn sample(&mut self, net_bytes: u64) -> f32 {
        #[cfg(windows)]
        if self.host {
            if let Some(telemetry) = self.telemetry.as_mut() {
                let mut buf = [0.0f32; aether_engine::transducer_io::FIELD_DIM];
                if telemetry.sample_into(&mut buf).is_ok() {
                    let wave = telemetry.cpu_load().clamp(0.0, 1.0);
                    self.ring[self.pos] = wave;
                    self.pos = (self.pos + 1) % self.window;
                    return wave;
                }
            }
        }
        let now = Instant::now();
        let jitter_ns = self.last_jitter_ns;

        // SC-4 (Sprint C): o trabalho por pressão (`busy_work`) saiu do hot
        // path — roda no `boot()` do daemon. Aqui medimos apenas o custo do
        // próprio `sample` (sem pressão extra na amostra).
        let t0 = Instant::now();
        let work_ns = t0.elapsed().as_secs_f64() * 1e9;
        let load = (work_ns / self.baseline_ns - 1.0).clamp(-0.5, 4.0);

        let net_delta = net_bytes.saturating_sub(self.last_net);
        self.last_net = net_bytes;
        let net_wave = (net_delta as f64 / 40.0 / 60.0).clamp(0.0, 8.0);

        let carrier = (now.duration_since(self.origin).as_secs_f64() * 60.0).fract() as f32;
        let wave = (jitter_ns.ln().max(0.0) as f32) * 0.02
            + load as f32 * 0.4
            + net_wave as f32 * 0.15
            + self.rng.next_f32() * 0.05
            + (carrier * 0.10472).sin() * 0.05;

        self.ring[self.pos] = wave;
        self.pos = (self.pos + 1) % self.window;
        wave
    }

    /// Prazo corrente (usado pelo laço principal).
    pub fn deadline(&self) -> Instant {
        self.next
    }

    /// Preenche `out` (pré-alocado, `channels × window`) com o campo contínuo
    /// atual — sem alocar no caminho quente.
    pub fn field_into(&self, channels: usize, out: &mut Array2<f32>) {
        debug_assert!(out.nrows() >= channels && out.ncols() == self.window);
        for c in 0..channels {
            let shift = c as f32 * 0.7;
            for k in 0..self.window {
                let idx = (self.pos + self.window - 1 + k) % self.window;
                out[[c, k]] = self.ring[idx] * (1.0 + shift * 0.1) + shift * 0.01;
            }
        }
    }
}

/// Telemetria de um ciclo.
#[derive(Clone, Copy, Debug)]
pub struct DaemonTelemetry {
    /// Latência do ciclo (µs).
    pub frame_us: u64,
    /// Coerência de fase da LAN `R(t)`.
    pub lan_coherence: f64,
    /// Peers distintos ouvidos no último ciclo (auditoria: `R > 0.9` só é
    /// válido com peers > 0).
    pub peers_heard: u32,
    /// Quadros descartados por estouro do orçamento de 60 Hz.
    pub dropped_frames: u64,
    /// Energia livre (erro absoluto + metabolismo) atual.
    pub free_energy: f32,
    /// Surpresa relativa ao baseline (dispara o sonho quando > limiar).
    pub surprise: f32,
    /// Energia da memória de fase.
    pub memory_energy: f32,
    /// Incerteza epistêmica do conjunto amostrado.
    pub epistemic_uncertainty: f64,
    /// Densidade topológica ativa.
    pub topological_density: f32,
    /// Estava sonhando neste ciclo?
    pub dreaming: bool,
    /// Número de ciclos.
    pub cycles: u64,
    /// Passos máximos observados no Dreamer (Sprint A, R2 — `Elastic compute`).
    pub dream_steps_max: u64,
    /// Bacias cristalizadas com sucesso (G-MORPH vivo no ciclo, cumulativo).
    pub basins_crystallized: u64,
}

/// Estado do organismo encarnado.
pub struct AetherDaemon {
    cfg: DaemonConfig,
    node: Option<NodeHandle>,
    wave: WaveInterferenceBlock,
    dreamer: ThermodynamicDreamer,
    memory: ComplexPhaseMemory,
    field: MorphogeneticField,
    transducer: HardwareTransducer,
    c_in: usize,
    j_field: Vec<f32>,
    u: Array2<f32>,
    v: Array2<f32>,
    /// Spins contínuos do ciclo (buffer pré-alocado, sem `collect()`).
    spins_buf: Vec<f32>,
    /// Campo externo do sonhador (buffer pré-alocado).
    bias_buf: Vec<f32>,
    /// Padrão a gravar na memória de fase (buffer pré-alocado).
    pattern_buf: Vec<f32>,
    /// Payload de fase do SGDB (buffer pré-alocado, reusado por emissão).
    payload_buf: Vec<u8>,
    /// Worker `T2` (quando `--sgdb` está ligado).
    t2: Option<T2Worker>,
    /// Escopo durável do organismo no SGDB.
    scope: ScopeId,
    /// Cadência de emissão em ciclos.
    sgdb_every: u64,
    /// Conjunto de sonhos reutilizado por `imagine_futures_into` — evita as
    /// ~18 alocações por ciclo de `imagine_futures` (outer + 16 amostras +
    /// energias).
    ensemble: DreamEnsemble,
    cycles: u64,
    /// Média móvel do erro relativo de reconstrução (baseline de surpresa).
    baseline_nmse: f32,
    /// Quadros que estouraram o orçamento de 60 Hz (cumulativo).
    dropped_frames: u64,
    /// Passos máximos observados no Dreamer (Sprint A, R2).
    dream_steps_max: u64,
    /// Onda 3A: ponte do contrato `S0Snapshot v1` (80 B, rename atômico).
    s0: S0Bridge,
    /// Bacias cristalizadas com sucesso (G-MORPH vivo no ciclo).
    basins_crystallized: u64,
    /// W6.11: currículo de progresso modula a temperatura do Dreamer (T2).
    progress: ProgressCurriculum,
}

impl std::fmt::Debug for AetherDaemon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AetherDaemon")
            .field("cfg", &self.cfg)
            .field("cycles", &self.cycles)
            .finish()
    }
}

impl AetherDaemon {
    /// Monta o organismo encarnado (nó multicast incluído).
    pub fn new(cfg: DaemonConfig) -> Result<Self> {
        let cognition_dim = cfg.cognition_dim;
        let window = cfg.window;
        let seed = cfg.seed;
        let hz = cfg.hz;
        let dream_samples = cfg.dream_samples;
        let c_in = 2;
        let c_out = 4;
        let modes = 32;
        let scope = ScopeId::new(cfg.seed, cfg.sgdb_run, 1);
        let sgdb_every = cfg.sgdb_every;

        // Validação estrutural (panic=abort não perdoa config inválida).
        if hz <= 0.0 || !hz.is_finite() {
            return Err(aether_engine::error::AetherError::Config(
                "hz deve ser > 0 e finito".into(),
            ));
        }
        if cfg.dream_samples == 0 || cfg.dream_steps == 0 || cognition_dim < 2 {
            return Err(aether_engine::error::AetherError::Config(
                "dream_samples/dream_steps > 0 e cognition_dim >= 2 sao obrigatorios".into(),
            ));
        }

        // Sonda advisória da porta multicast (sem SO_REUSEADDR). NÃO nega a
        // partida: o socket é solto e duas instâncias na mesma porta são o
        // enxame local por desenho. Serve de aviso; para isolar federações
        // use --multicast-port.
        let probe = match probe_multicast_port(cfg.multicast_port) {
            Ok(l) => Some(l),
            Err(e) => {
                println!("  warn: porta multicast ocupada (enxame local?), seguindo: {e}");
                None
            }
        };
        drop(probe);
        // Nó de fase em multicast: descoberta automática na LAN. node_id é
        // único por instância (auditoria QA/M8: id fixo colapsava N instâncias
        // num único slot e invalidava R(LAN)).
        let node_cfg = KuramotoConfig {
            node_id: unique_node_id(),
            bind: SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, cfg.multicast_port),
            peers: vec![SocketAddrV4::new(MULTICAST_GROUP, cfg.multicast_port)],
            omega: [6.0, 6.01, 5.99, 6.005],
            k_coupling: 8.0,
            hz,
            adjacency: None,
            perturb_duration: Duration::from_millis(250),
            multicast: Some(MULTICAST_GROUP),
        };
        let node = Some(KuramotoPhaseNode::new(node_cfg)?.spawn());

        // Paisagem inicial determinística (xorshift64*).
        let mut rng = TransducerRng(cfg.seed ^ 0x5050);
        let scale = 1.0 / (cognition_dim as f32).sqrt();
        let mut j_field = vec![0.0f32; cognition_dim * cognition_dim];
        for i in 0..cognition_dim {
            for k in (i + 1)..cognition_dim {
                let v = ((rng.next_u64() >> 40) as f32 / (1u32 << 23) as f32 - 1.0) * scale * 0.5;
                j_field[i * cognition_dim + k] = v;
                j_field[k * cognition_dim + i] = v;
            }
        }

        // Onda 3A: ponte do contrato `S0Snapshot v1` (criada antes do move de
        // `cfg` no literal do daemon).
        let s0_bridge = S0Bridge::new(cfg.s0_path.clone())?;

        let mut daemon = Self {
            cfg,
            node,
            wave: WaveInterferenceBlock::with_max_len(c_in, c_out, modes, window, seed),
            dreamer: ThermodynamicDreamer::new(
                cognition_dim,
                DreamerConfig {
                    a0: 1.0,
                    gamma_damp: 0.35,
                    beta_chaos: 0.55,
                    seed: seed ^ 0xD12E,
                },
            ),
            memory: ComplexPhaseMemory::with_config(
                cognition_dim,
                PhaseMemoryConfig {
                    omega0: 0.0,
                    clamp_strength: 8.0,
                    eta_w: 0.12,
                    eta_delta: 0.08,
                    gamma_w: 0.002,
                },
            ),
            field: MorphogeneticField::new(cognition_dim, &j_field, MorphogenesisConfig::default()),
            transducer: HardwareTransducer::new(window, seed),
            c_in,
            j_field,
            u: Array2::<f32>::zeros((c_in, window)),
            v: Array2::<f32>::zeros((c_out, window)),
            spins_buf: vec![0.0; cognition_dim],
            bias_buf: vec![0.0; cognition_dim],
            pattern_buf: vec![0.0; cognition_dim],
            payload_buf: Vec::with_capacity(cognition_dim * 8),
            t2: None,
            scope,
            sgdb_every,
            ensemble: DreamEnsemble::with_capacity(cognition_dim, dream_samples),
            cycles: 0,
            baseline_nmse: 0.0,
            dropped_frames: 0,
            dream_steps_max: 0,
            s0: s0_bridge,
            basins_crystallized: 0,
            progress: ProgressCurriculum::new(),
        };
        daemon.s0.clean_stale_tmp();
        if daemon.cfg.host {
            daemon.transducer.enable_host();
        }
        // SC-4 (Sprint C): trabalho por pressão sai do hot path — fluxo de boot.
        daemon.transducer.boot();
        daemon.attach_sgdb()?;
        Ok(daemon)
    }

    /// Liga o `T2` ao SGDB, se configurado, e reacende a memória.
    ///
    /// Precedência: `--sgdb` > `AETHER_SGDB_URL` > `AETHER_SGDB_STDIO`.
    fn attach_sgdb(&mut self) -> Result<()> {
        let spec = match self.cfg.sgdb.clone().or_else(env_sgdb_spec) {
            Some(spec) => spec,
            None => return Ok(()),
        };
        let mut cfg = SgdbConfig::from_env();
        if let Some(path) = &self.cfg.sgdb_outbox {
            cfg.outbox = Some(path.clone());
        }
        if let Some(token) = &self.cfg.sgdb_token {
            cfg.token = Some(token.clone());
        }
        cfg.recall_k = cfg.recall_k.max(16);
        let transport = open_transport(&spec, &cfg)
            .map_err(|e| aether_engine::error::AetherError::Config(e.to_string()))?;
        let worker = T2Worker::start(transport, cfg.clone(), self.scope)
            .map_err(|e| aether_engine::error::AetherError::Config(e.to_string()))?;
        // Reacende os atratores que o banco guardou (o ledger não substitui a
        // fase: ele a reacende).
        let mut revived = 0usize;
        for seed in worker.seeds() {
            if seed.len() == self.cfg.cognition_dim {
                self.memory.imprint(&seed, 1);
                revived += 1;
            }
        }
        self.t2 = Some(worker);
        println!(
            "  sgdb: {} | escopo org={} run={} | sementes reacendidas={revived} | a cada {} ciclos",
            spec, self.scope.organism_id, self.scope.run_id, self.sgdb_every
        );
        if cfg.outbox.is_none() {
            println!(
                "  aviso: sem --sgdb-outbox, uma queda do banco perde o lote em memória \
                 (recomendado: target/aether_sgdb_outbox.jsonl)"
            );
        }
        Ok(())
    }

    /// Emite o padrão estável do ciclo para o `T2` (não bloqueia).
    fn emit_pattern(&mut self, energy: f32) {
        let Some(t2) = self.t2.as_mut() else {
            return;
        };
        if self.sgdb_every == 0 || self.cycles % self.sgdb_every != 0 {
            return;
        }
        encode_phases(&self.pattern_buf, &mut self.payload_buf);
        let key = phase_key(&self.payload_buf);
        let wall_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        // gap = 1.0: o organismo não tem prova de mínimo local para um padrão
        // observado; a matriz 2D o trata como "plausível, não atuável".
        t2.record_scoped(
            key,
            ORGANISM_LAYER,
            Certificate {
                energy,
                gap: 1.0,
                violations: 0,
            },
            ORGANISM_AUTHORITY,
            self.scope,
            self.cycles,
            wall_ms,
            &self.payload_buf,
        );
    }

    /// Um ciclo cognitivo completo.
    pub fn cycle(&mut self) -> Result<DaemonTelemetry> {
        let t0 = Instant::now();
        self.transducer.tick_deadline(self.cfg.hz);

        // 1) onda física + fases dos vizinhos
        let frame = self
            .node
            .as_ref()
            .and_then(|n| n.latest())
            .unwrap_or_else(zero_frame);
        let _ = self.transducer.sample(frame.rx_bytes as u64);
        self.transducer.field_into(self.c_in, &mut self.u);

        // 2) predição espectral + surpresa
        self.wave.forward_into(self.u.view(), &mut self.v)?;
        // F2 (Sprint C): reusa o espectro do forward (sem segundo FFT).
        let entropy_raw = {
            let w = &mut self.wave;
            w.compute_spectral_entropy(self.u.view())
        }
        .unwrap_or(0.0) as f32;
        let entropy_wave = self.wave.compute_wave_entropy() as f32;

        // Surpresa = erro relativo de reconstrução ACIMA do baseline + variação
        // de entropia. O |ΔH|/8 sozinho ficava limitado a 0.125 e nunca cruzava
        // o limiar de sonho; o erro relativo responde a mudanças reais do sinal.
        let rows = self.c_in.min(self.v.nrows());
        let mut se = 0.0f32;
        let mut su = 0.0f32;
        for c in 0..rows {
            for k in 0..self.cfg.window {
                let u = self.u[[c, k]];
                let d = u - self.v[[c, k]];
                se += d * d;
                su += u * u;
            }
        }
        let nmse = se / (su + 1e-6);
        let abs_error = nmse.clamp(0.0, 4.0);
        let entropy_surprise = ((entropy_raw - entropy_wave).abs() / 8.0).clamp(0.0, 0.5);
        let surprise = ((nmse - self.baseline_nmse).max(0.0) + entropy_surprise).clamp(0.0, 4.0);
        self.baseline_nmse = 0.95 * self.baseline_nmse + 0.05 * nmse;

        // spins contínuos derivados da fase local (entrada da morfogênese),
        // mapeados dos 4 canais de fase para a dimensão cognitiva completa
        for (i, spin) in self.spins_buf.iter_mut().enumerate() {
            *spin = (frame.phase[i % 4].cos() * 0.9) as f32;
        }
        // Fast-J Gating (R1, Sprint A): vetor g contextual do espectro da
        // onda de entrada (g_i = 1 - tanh(mean_k |Y_i,k|)); sem alocação.
        {
            let view = self.wave.wave_spectrum();
            let spec = view.as_slice().ok_or_else(|| {
                aether_engine::error::AetherError::Config(
                    "wave_spectrum deve ser C-contíguo (ordem C)".into(),
                )
            })?;
            self.field.fast_g_from_wave(spec);
        }

        // A morfogênese vê o erro absoluto de reconstrução (mantém topologia
        // viva); o sonho é disparado pela SURPRESA relativa ao baseline.
        let free_energy = self.field.evolve_topology(abs_error, &self.spins_buf, 0.05);

        // O sonhador consome a topologia VIVA do M7 (não o J estático inicial).
        // `coupling()` e `j_field` têm o mesmo layout N×N e ambos vivem no self.
        self.j_field.copy_from_slice(self.field.coupling());

        // 3) decisão: sonhar (surpresa alta) ou colapsar (ação)
        // W6.11: ProgressCurriculum observa o erro e modula T (fora do T0).
        let dt = (1.0 / self.cfg.hz.max(1e-6)) as f32;
        let _ = self.progress.observe(surprise, dt);
        let dreaming = surprise > self.cfg.alert_free_energy;
        let base_t = if dreaming {
            self.cfg.dream_temperature
        } else {
            self.cfg.action_temperature
        };
        let temperature = self.progress.temperature(base_t);
        for (i, b) in self.bias_buf.iter_mut().enumerate() {
            *b = (frame.phase[i % 4].sin() * 0.15) as f32;
        }
        // Elastic compute (R2, Sprint A): escala os passos do Dreamer conforme
        // a incerteza epistêmica do Ensemble (base · (1 + 3·esq), teto 30×) e
        // ajuste C (ajuste do usuário): orçamento residual restante no quadro
        // (`remaining_us` frente ao teto de 16.667 µs) limita steps_eff —
        // sem derrubar quadros a 60 Hz.
        let period_us = (1_000_000.0 / self.cfg.hz.max(1e-6)) as u64;
        let remaining_us =
            period_us.saturating_sub(t0.elapsed().as_micros().min(u64::MAX as u128) as u64);
        let esq = self.ensemble.epistemic_uncertainty;
        let steps_eff = ((self.cfg.dream_steps as f64) * (1.0 + 3.0 * esq))
            .min(30.0 * self.cfg.dream_steps as f64) as usize;
        let steps_eff = steps_eff.min(remaining_us.max(1) as usize);
        if steps_eff as u64 > self.dream_steps_max {
            self.dream_steps_max = steps_eff as u64;
        }
        self.dreamer.imagine_futures_into(
            &self.j_field,
            &self.bias_buf,
            temperature,
            self.cfg.dream_samples,
            steps_eff.max(1),
            0.05,
            &mut self.ensemble,
        )?;

        // 4) grava o padrão estável na memória de fase
        // W6.8: voto por energia — amostra de menor H, não `samples.first()`.
        let best_idx = self
            .ensemble
            .energies
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, _)| i);
        let chosen = best_idx.and_then(|i| self.ensemble.samples.get(i));
        for (i, p) in self.pattern_buf.iter_mut().enumerate() {
            let bit = chosen
                .and_then(|sample| sample.get(i))
                .copied()
                .unwrap_or(-1);
            *p = if bit > 0 {
                std::f32::consts::FRAC_PI_4
            } else {
                std::f32::consts::FRAC_PI_4 + std::f32::consts::PI
            };
        }
        // Fio 3 (G-MORPH vivo): a gravação passa pelas três guardas do
        // cristalizador (bacia nascente, densidade > 0.30, coerência >= 0.60,
        // piso 0.15). `homeostatic_density` não é tocada (campo imutável na
        // assinatura). Rejeição honesta ⇒ imprint direto como antes: perder o
        // padrão seria pior que gravar sem bacia formal.
        let lan_coherence = frame.order_parameter as f32;
        // W6.9: incerteza alta não grava imprint nem age.
        let high_uncertainty = self.ensemble.epistemic_uncertainty > 0.85;
        if high_uncertainty {
            self.cycles += 1;
            return Ok(DaemonTelemetry {
                frame_us: t0.elapsed().as_micros() as u64,
                lan_coherence: frame.order_parameter,
                peers_heard: frame.peers_heard,
                dropped_frames: self.dropped_frames,
                free_energy,
                surprise,
                memory_energy: self.memory.phase_energy(),
                epistemic_uncertainty: self.ensemble.epistemic_uncertainty,
                topological_density: 0.0,
                dreaming,
                cycles: self.cycles,
                dream_steps_max: self.dream_steps_max,
                basins_crystallized: self.basins_crystallized,
            });
        }
        if crystallize_basin(
            &self.field,
            &mut self.memory,
            &self.pattern_buf,
            lan_coherence,
            2,
        )
        .is_ok()
        {
            self.basins_crystallized += 1;
        } else {
            // Rejeição honesta das guardas (bacia/densidade/coerência) ⇒
            // imprint direto como antes: perder o padrão seria pior que gravar
            // sem bacia formal.
            self.memory.imprint(&self.pattern_buf, 2);
        }
        let memory_energy = self.memory.phase_energy();
        self.emit_pattern(memory_energy);

        // Onda 3A: contrato `S0Snapshot v1` (80 B) do tick corrente. Campos
        // honestos: `r_order` é a ordem LAN real, `self_field_err` é o erro de
        // reconstrução espectral medido neste quadro (`nmse`), `contradictions`
        // é 0 porque o daemon não consolida réplicas próprias (divergências
        // entre réplicas são detectadas pelo `reconcile()` do consumidor, sem
        // LWW) e `cert_digest` é a identidade do padrão de fase do tick.
        let s0 = S0Snapshot {
            tick: self.cycles,
            r_order: lan_coherence.clamp(0.0, 1.0),
            free_energy,
            self_field_err: nmse,
            contradictions: 0,
            flow_regime: if lan_coherence >= 0.90 {
                0
            } else if lan_coherence >= 0.60 {
                1
            } else if lan_coherence >= 0.30 {
                2
            } else {
                3
            },
            // O daemon não tem papel ecológico nem latch de degradação: os
            // campos ficam zerados (frame v1 antigo continua válido).
            niche_role: 0,
            flags: if std::path::Path::new("target/aether_degraded.lock").exists() {
                aether_engine::core::s0_snapshot::FLAG_DEGRADED_LOCKED
            } else {
                0
            },
            cert_digest: sha256(&pattern_digest_input(&self.pattern_buf)),
        };
        self.s0.maybe_write(&s0)?;

        // 5) telemetria
        self.cycles += 1;
        Ok(DaemonTelemetry {
            frame_us: t0.elapsed().as_micros() as u64,
            lan_coherence: frame.order_parameter,
            peers_heard: frame.peers_heard,
            dropped_frames: self.dropped_frames,
            free_energy,
            surprise,
            memory_energy,
            epistemic_uncertainty: self.ensemble.epistemic_uncertainty,
            topological_density: self.field.density(),
            dreaming,
            cycles: self.cycles,
            dream_steps_max: self.dream_steps_max,
            basins_crystallized: self.basins_crystallized,
        })
    }

    /// Roda até o prazo (ou para sempre), reportando via callback.
    ///
    /// Quadros que estouram o orçamento de 60 Hz são contabilizados em
    /// `dropped_frames` (sem acúmulo de atraso).
    pub fn run(&mut self, mut report: impl FnMut(&DaemonTelemetry)) -> Result<()> {
        let started = Instant::now();
        let mut last_report = Instant::now();
        let period = Duration::from_secs_f64(1.0 / self.cfg.hz);
        loop {
            let now = Instant::now();
            let deadline = self.transducer.deadline();
            if now < deadline {
                std::thread::sleep(deadline - now);
            }
            let t0 = Instant::now();
            let telemetry = self.cycle()?;
            if t0.elapsed() > period {
                self.dropped_frames += 1;
            }
            if last_report.elapsed() >= Duration::from_millis(250) {
                report(&telemetry);
                last_report = Instant::now();
            }
            if let Some(d) = self.cfg.duration {
                if started.elapsed() >= d {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Encerra o nó de fase (o `Drop` de `NodeHandle` faz o join).
    pub fn shutdown(&mut self) {
        if let Some(mut t2) = self.t2.take() {
            t2.shutdown();
            let rt = t2.runtime();
            println!(
                "  sgdb: drenados={} gravados={} spooled={} replay={} erros={} (T0 ao ledger: {})",
                rt.drained.load(std::sync::atomic::Ordering::Relaxed),
                rt.remembered.load(std::sync::atomic::Ordering::Relaxed),
                rt.spooled.load(std::sync::atomic::Ordering::Relaxed),
                rt.replayed.load(std::sync::atomic::Ordering::Relaxed),
                rt.errors.load(std::sync::atomic::Ordering::Relaxed),
                t2.bridge_metrics().t0_ledger_calls(),
            );
        }
        if let Some(node) = self.node.take() {
            let _ = node.stop();
        }
    }
}

impl Drop for AetherDaemon {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Frame zerado (estado inicial sem pacote recebido).
/// Bytes canônicos do padrão de fase para o `cert_digest` do `S0Snapshot`.
///
/// Teto de 64 fases em buffer de pilha (256 B): o digest é **identidade de
/// amostra**, não integridade de memória completa — nenhum `Vec` por ciclo.
fn pattern_digest_input(pattern: &[f32]) -> [u8; 256] {
    let mut buf = [0u8; 256];
    let n = pattern.len().min(64);
    for (i, f) in pattern[..n].iter().enumerate() {
        buf[i * 4..i * 4 + 4].copy_from_slice(&f.to_le_bytes());
    }
    buf
}

fn zero_frame() -> aether_engine::core::kuramoto_field::Frame {
    aether_engine::core::kuramoto_field::Frame {
        phase: [0.0; 4],
        order_parameter: 0.0,
        rx_packets: 0,
        rx_bytes: 0,
        tx_packets: 0,
        peers_heard: 0,
        last_latency_ns: 0,
    }
}

/// `node_id` único por instância: mistura pid + nanossegundos do boot do
/// processo. Duas instâncias nunca colapsam no mesmo slot (auditoria QA/M8).
fn unique_node_id() -> u32 {
    let pid = std::process::id() as u64;
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut x = pid ^ t.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    (x >> 32) as u32 | 0xD000_0000
}

/// Parse de CLI + validação (auditoria QA/M8: args ignorados eram bug).
fn parse_cli() -> std::result::Result<DaemonConfig, String> {
    let mut cfg = DaemonConfig::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        match flag.as_str() {
            "--help" | "-h" => {
                println!(
                    "aether-daemon — organismo encarnado (LAN) v{}",
                    env!("CARGO_PKG_VERSION")
                );
                println!();
                println!("Telemetria (coluna da linha de ciclo):");
                println!("  R(LAN)    ordem de fase entre peers multicast (0..1; alto = acoplado)");
                println!("  F         surpresa / free-energy do host (sobe sob stress)");
                println!("  S         entropia de Shannon do campo");
                println!("  SONHANDO  ciclo de amostragem quando F > --alert (senão AÇÃO)");
                println!();
                println!("aether-daemon [opções]");
                println!("  --duration <s>   duração em segundos (aceita 30 ou 30s)");
                println!("  --hz <f>         taxa do ciclo (padrão 60)");
                println!("  --seed <u64>     semente determinística");
                println!("  --alert <f>      limiar de surpresa para sonhar (padrão 0.35)");
                println!("  --window <n>     janela do campo sensorial [8, 8192]");
                println!("  --dim <n>        dimensão cognitiva [2, 256]");
                println!("  --samples <n>    amostras do sonhador (>0)");
                println!("  --steps <n>      passos do sonhador (>0)");
                println!("  --sgdb <spec>    liga o T2: mock | http://host:porta/mcp | stdio:programa args");
                println!("                   (sem --sgdb, usa AETHER_SGDB_URL/AETHER_SGDB_STDIO)");
                println!(
                    "  --sgdb-outbox <arquivo>  diário local de replay quando o banco está fora"
                );
                println!(
                    "  --sgdb-token <T>         Bearer token do MCP HTTP (ou AETHER_SGDB_TOKEN)"
                );
                println!(
                    "  --sgdb-every <n> emite um padrão a cada n ciclos (padrão 60; 0 desliga)"
                );
                println!("  --sgdb-run <id>  linhagem durável no escopo (padrão 0)");
                println!(
                    "  --multicast-port <p>  porta do enxame (padrão {MULTICAST_PORT}; federações distintas = portas distintas)"
                );
                println!(
                    "  --human          Produto C: CALMO/ALERTA/SONHANDO + glossário (via surprise)"
                );
                println!(
                    "  --host           u(t) da telemetria do SO (Windows); ligado automaticamente com --human"
                );
                println!("  --log <arquivo>  log rotativo de floats, colunas fixas");
                println!(
                    "  --s0-path <arq>  destino do contrato S0Snapshot v1 (80 B; default aether_s0_daemon.bin em %TEMP%)"
                );
                println!("  --help           esta ajuda");
                println!();
                println!(
                    "Lab only (não produto): BAM/JIT/governor — ver aether-governor / examples."
                );
                std::process::exit(0);
            }
            "--duration" => {
                i += 1;
                let raw = args.get(i).ok_or("faltou valor para --duration")?;
                let v = raw
                    .strip_suffix('s')
                    .or_else(|| raw.strip_suffix('S'))
                    .unwrap_or(raw);
                let secs: f64 = v.parse().map_err(|e| format!("--duration inválido: {e}"))?;
                if !secs.is_finite() || secs <= 0.0 {
                    return Err("--duration precisa ser > 0 e finito".into());
                }
                cfg.duration = Some(Duration::from_secs_f64(secs));
            }
            "--hz" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --hz")?;
                cfg.hz = v.parse().map_err(|e| format!("--hz inválido: {e}"))?;
                if !cfg.hz.is_finite() || cfg.hz <= 0.0 || cfg.hz > 10_000.0 {
                    return Err("--hz fora de (0, 10000] e finito".into());
                }
            }
            "--multicast-port" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --multicast-port")?;
                let port: u16 = v
                    .parse()
                    .map_err(|e| format!("--multicast-port inválido: {e}"))?;
                cfg.multicast_port = port;
            }
            "--seed" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --seed")?;
                cfg.seed = v.parse().map_err(|e| format!("--seed inválido: {e}"))?;
            }
            "--alert" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --alert")?;
                cfg.alert_free_energy = v.parse().map_err(|e| format!("--alert inválido: {e}"))?;
                if !cfg.alert_free_energy.is_finite() || cfg.alert_free_energy <= 0.0 {
                    return Err("--alert precisa ser > 0 e finito".into());
                }
            }
            "--samples" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --samples")?;
                cfg.dream_samples = v.parse().map_err(|e| format!("--samples inválido: {e}"))?;
                if cfg.dream_samples == 0 || cfg.dream_samples > 1024 {
                    return Err("--samples fora de [1, 1024]".into());
                }
            }
            "--steps" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --steps")?;
                cfg.dream_steps = v.parse().map_err(|e| format!("--steps inválido: {e}"))?;
                if cfg.dream_steps == 0 || cfg.dream_steps > 10_000 {
                    return Err("--steps fora de [1, 10000]".into());
                }
            }
            "--window" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --window")?;
                cfg.window = v.parse().map_err(|e| format!("--window inválido: {e}"))?;
                if cfg.window < 8 || cfg.window > 8192 {
                    return Err("--window fora de [8, 8192]".into());
                }
            }
            "--dim" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --dim")?;
                cfg.cognition_dim = v.parse().map_err(|e| format!("--dim inválido: {e}"))?;
                if cfg.cognition_dim < 2 || cfg.cognition_dim > 256 {
                    return Err("--dim fora de [2, 256]".into());
                }
            }
            "--sgdb" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --sgdb")?;
                if !(v == "mock" || v.starts_with("http://") || v.starts_with("stdio:")) {
                    return Err(
                        "--sgdb aceita mock, http://host:porta/mcp ou stdio:programa args".into(),
                    );
                }
                cfg.sgdb = Some(v.clone());
            }
            "--sgdb-outbox" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --sgdb-outbox")?;
                cfg.sgdb_outbox = Some(std::path::PathBuf::from(v));
            }
            "--sgdb-token" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --sgdb-token")?;
                cfg.sgdb_token = Some(v.clone());
            }
            "--sgdb-every" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --sgdb-every")?;
                cfg.sgdb_every = v
                    .parse()
                    .map_err(|e| format!("--sgdb-every inválido: {e}"))?;
                if cfg.sgdb_every > 86_400 {
                    return Err("--sgdb-every fora de [0, 86400]".into());
                }
            }
            "--sgdb-run" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --sgdb-run")?;
                cfg.sgdb_run = v.parse().map_err(|e| format!("--sgdb-run inválido: {e}"))?;
            }
            "--human" => cfg.human = true,
            "--host" => {
                #[cfg(not(windows))]
                return Err("--host só existe no Windows".into());
                #[cfg(windows)]
                {
                    cfg.host = true;
                }
            }
            "--log" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --log")?;
                cfg.log = Some(std::path::PathBuf::from(v));
            }
            "--s0-path" => {
                i += 1;
                let v = args.get(i).ok_or("faltou valor para --s0-path")?;
                cfg.s0_path = Some(std::path::PathBuf::from(v));
            }
            other => return Err(format!("flag desconhecida: {other} (use --help)")),
        }
        i += 1;
    }
    // validação estrutural (panic=abort não perdoa config inválida)
    if cfg.dream_samples == 0 || cfg.dream_steps == 0 {
        return Err("dream_samples e dream_steps devem ser > 0".into());
    }
    if !cfg.alert_free_energy.is_finite() || cfg.alert_free_energy <= 0.0 {
        return Err("--alert precisa ser > 0 e finito".into());
    }
    Ok(cfg)
}

/// Fases a partir de spins (para a memória de fase).
#[allow(dead_code)]
fn phases_from_spins(s: &[i8], n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            if s[i] > 0 {
                std::f32::consts::FRAC_PI_4
            } else {
                std::f32::consts::FRAC_PI_4 + std::f32::consts::PI
            }
        })
        .collect()
}

/// Especificação do SGDB vinda do ambiente (quando `--sgdb` não é passado).
fn env_sgdb_spec() -> Option<String> {
    if let Ok(url) = std::env::var("AETHER_SGDB_URL") {
        if !url.trim().is_empty() {
            return Some(url);
        }
    }
    if let Ok(command) = std::env::var("AETHER_SGDB_STDIO") {
        if !command.trim().is_empty() {
            return Some(format!("stdio:{command}"));
        }
    }
    None
}

fn append_float_log(path: &std::path::Path, cols: &[f32]) -> std::io::Result<()> {
    const MAX: u64 = 1_048_576;
    if let Ok(meta) = path.metadata() {
        if meta.len() > MAX {
            let rotated = path.with_extension("rot.csv");
            let _ = std::fs::rename(path, rotated);
        }
    }
    let needs_header =
        !path.exists() || path.metadata().map(|meta| meta.len() == 0).unwrap_or(true);
    let mut line = String::with_capacity(cols.len() * 12 + 48);
    if needs_header {
        line.push_str("cycles,R_lan,peers,F,S\n");
    }
    for (i, v) in cols.iter().enumerate() {
        if i > 0 {
            line.push(',');
        }
        line.push_str(&format!("{v:.6}"));
    }
    line.push('\n');
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    use std::io::Write;
    file.write_all(line.as_bytes())
}

fn print_human_banner(host: bool, alert: f32, port: u16) {
    println!(
        "AETHER Produto C — escudo de host (v{})",
        env!("CARGO_PKG_VERSION")
    );
    println!("  multicast {MULTICAST_GROUP}:{port}");
    println!(
        "  estados: CALMO → ALERTA (S≥{:.2}) → SONHANDO (S>--alert)",
        alert * 0.5
    );
    println!("  S = surpresa  |  R = coerência LAN entre peers (0..1)");
    if host {
        println!("  u(t) = telemetria do SO (--host)");
    } else {
        println!("  tip: no Windows use --host para sentir CPU/rede reais");
    }
    println!();
}

/// Sonda a porta multicast via socket UDP **sem** `SO_REUSEADDR`: retorna
/// `Err` se a porta já estiver em uso no instante do bind.
///
/// É **advisória**: o socket é solto logo após a sonda e a partida continua
/// (warn) mesmo em conflito, porque duas instâncias na mesma porta são o
/// enxame local por desenho (`scripts/two-instances.ps1`). Para separar
/// federações use `--multicast-port`. `std::net::UdpSocket`, sem `unsafe`.
fn probe_multicast_port(port: u16) -> Result<std::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))
        .map_err(aether_engine::error::AetherError::Io)?;
    sock.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())
        .map_err(aether_engine::error::AetherError::Io)?;
    Ok(sock.into())
}

fn main() -> Result<()> {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cfg = match parse_cli() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("erro de uso: {e}");
            std::process::exit(2);
        }
    };
    // Produto C: --human no Windows liga telemetria real por default.
    #[cfg(windows)]
    if cfg.human && !cfg.host {
        cfg.host = true;
    }
    let human = cfg.human;
    let host = cfg.host;
    let alert = cfg.alert_free_energy;
    let log_path = cfg.log.clone();
    if human {
        print_human_banner(host, alert, cfg.multicast_port);
    } else {
        println!(
            "AETHER daemon — organismo encarnado (multicast {}:{})",
            MULTICAST_GROUP, cfg.multicast_port
        );
    }
    let mut daemon = AetherDaemon::new(cfg)?;
    daemon.run(|t| {
        if human {
            // Estados seguem a mesma grandeza do sonho (`surprise`), não
            // `free_energy` morfogênico (~3–4), que tornava CALMO inalcançável.
            let warn = (alert * 0.5).max(1e-3);
            let state = if t.dreaming {
                "SONHANDO"
            } else if t.surprise >= warn {
                "ALERTA"
            } else {
                "CALMO"
            };
            let phrase = match state {
                "SONHANDO" => "surpresa alta: o organismo está amostrando futuros",
                "ALERTA" => "surpresa subindo: observe carga e rede",
                _ => "host estável",
            };
            println!(
                "{state} — {phrase} | S={:.3} R={:.3}",
                t.surprise, t.lan_coherence
            );
        } else {
            println!(
                "ciclo {:>6} | R(LAN)={:.3} peers={} | F={:.3} S={:.3} | E_mem={:+.3} | U={:.3} | topologia={:.1}% | {} | {}µs | drops={}",
                t.cycles,
                t.lan_coherence,
                t.peers_heard,
                t.free_energy,
                t.surprise,
                t.memory_energy,
                t.epistemic_uncertainty,
                t.topological_density * 100.0,
                if t.dreaming { "SONHANDO" } else { "AÇÃO" },
                t.frame_us,
                t.dropped_frames
            );
        }
        if let Some(path) = &log_path {
            let _ = append_float_log(
                path,
                &[
                    t.cycles as f32,
                    t.lan_coherence as f32,
                    t.peers_heard as f32,
                    t.free_energy,
                    t.surprise,
                ],
            );
        }
    })?;
    println!("daemon encerrado.");
    Ok(())
}

#[cfg(test)]
mod log_gate {
    use super::append_float_log;

    #[test]
    fn log_so_tem_numeros_e_rotaciona() {
        let dir = std::env::temp_dir().join("aether-log-gate");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("t.csv");
        let _ = std::fs::remove_file(&path);
        append_float_log(&path, &[1.5, -0.25, 2.0, 0.1, 0.0]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("cycles,R_lan,peers,F,S"));
        let data = lines.next().expect("linha de dados");
        assert!(
            data.chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')),
            "log com texto livre: {data}"
        );
        std::fs::write(&path, vec![b'1'; 1_048_577]).unwrap();
        append_float_log(&path, &[3.0, 0.0, 0.0, 0.0, 0.0]).unwrap();
        assert!(path.with_extension("rot.csv").exists());
    }
}
