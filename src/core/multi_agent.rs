//! Fase 5 — Agentes multi-P2P UDP com sincronização Kuramoto.
//!
//! Comunicação ponto-a-ponto entre agentes AETHER via UDP binário de
//! **exatamente 40 bytes** ([`PhasePacket`] de `kuramoto_field.rs`): sem
//! texto, sem `serde`, sem `tokio`, sem `unsafe`.
//!
//! Contrato das 8 constraints:
//! - zero tokenização: só fases `f32` e perturbações `xi` no fio;
//! - zero Transformers: acoplamento `sin(θ_j − θ_i)`, sem atenção;
//! - zero protocolos semânticos: 40 bytes little-endian, sem JSON/XML;
//! - zero backprop global: cada nó integra localmente (Kuramoto semi-implícito);
//! - zero alocação no hot path: buffers de stack fixos e slots de peers fixos;
//! - zero `unsafe` fora do codec: este módulo não contém `unsafe`;
//! - zero async de runtime: socket não-bloqueante, drenagem até `WouldBlock`;
//! - invariantes físicos: `R > 0.95` após sincronização, pacote de 40 B.
//!
//! Fase 5+ acopla [`SensorPhaseSample`] (amostra física tipada, sem bytes no
//! núcleo) ao termo de perturbação `xi` e ao faseamento dos canais. O chamador
//! da camada de plataforma converte a leitura real do
//! [`crate::platform::host_transducer::HostTransducer`] para este POD.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::Instant;

use crate::core::kuramoto_field::{PhasePacket, PACKET_SIZE};
use crate::error::{AetherError, Result};

/// Canais de fase por agente (fixo pelo protocolo Kuramoto).
pub const CHANNELS: usize = 4;
/// Número máximo de peers por nó (slots fixos, zero alocação).
pub const MAX_PEERS: usize = 8;
/// Buffer de stack maior que o pacote para detectar datagramas inválidos.
const RECV_BUF_LEN: usize = 64;
/// Acoplamento Kuramoto `K`.
pub const KURAMOTO_K: f64 = 25.0;
/// Ticks consecutivos acima de `0.95` para declarar sincronia.
pub const SYNC_TICKS_REQUIRED: u64 = 10;
/// Limiar do parâmetro de ordem.
pub const SYNC_THRESHOLD: f64 = 0.95;
const TAU: f64 = std::f64::consts::TAU;

const _: () = assert!(std::mem::size_of::<PhasePacket>() == PACKET_SIZE);
const _: () = assert!(std::mem::align_of::<PhasePacket>() == 8);

/// Identificador único de um agente na malha P2P.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AgentId(pub u32);

impl AgentId {
    /// Cria um identificador a partir de `u32`.
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// Valor numérico do identificador.
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}

/// Amostra sensorial física tipada (POD, sem bytes, sem alocação).
///
/// Fase 5+: convertida de `HostTransducer::sample()` na camada de plataforma
/// e injetada no nó Kuramoto como perturbação `xi` + condução de fase.
#[derive(Clone, Copy, Debug, Default)]
pub struct SensorPhaseSample {
    /// Jitter absoluto do acordar (ns).
    pub jitter_ns: f32,
    /// Carga relativa de CPU em `[0, 1]`.
    pub load: f32,
    /// Último intervalo de cadência (µs).
    pub dt_us: f32,
    /// Onda física de 8 canais (os 4 primeiros conduzem a fase).
    pub wave: [f32; 8],
    /// Confiança da assinatura de identidade em `[0, 1]`.
    pub identity: f32,
}

impl SensorPhaseSample {
    /// Perturbação local `xi` limitada a `[-1, 1]`, determinística e finita.
    pub fn perturbation(&self) -> [f32; 3] {
        let safe = |v: f32| if v.is_finite() { v } else { 0.0 };
        let jitter = (safe(self.jitter_ns) / 100_000.0).tanh();
        let load = (safe(self.load) * 2.0 - 1.0).clamp(-1.0, 1.0);
        let dt = (safe(self.dt_us) / 100_000.0).tanh();
        [jitter, load, dt]
    }

    /// Condução de fase por canal, limitada a `[-0.25, 0.25]` rad/s.
    pub fn phase_drive(&self) -> [f64; CHANNELS] {
        let mut drive = [0.0f64; CHANNELS];
        for d in 0..CHANNELS {
            let w = self.wave[d];
            drive[d] = if w.is_finite() {
                (w.tanh() as f64) * 0.25
            } else {
                0.0
            };
        }
        drive
    }
}

/// Estado de um nó Kuramoto agente.
#[derive(Clone, Debug)]
pub struct KuramotoAgentNode {
    /// Identificador deste agente.
    pub id: AgentId,
    /// Frequências naturais `ω_d` dos canais.
    pub natural_frequencies: [f64; CHANNELS],
    /// Fases atuais `θ_d ∈ [0, 2π)`.
    pub phases: [f32; CHANNELS],
    /// Perturbação local recente `ξ` (3 primeiros canais).
    pub xi: [f32; 3],
    /// Parâmetro de ordem `R` local + peers.
    pub order_parameter: f64,
    /// Datagramas válidos recebidos.
    pub rx_packets: u64,
    /// Bytes válidos recebidos (múltiplos de 40).
    pub rx_bytes: u64,
    /// Amostras sensoriais injetadas.
    pub sensor_samples: u64,
}

impl KuramotoAgentNode {
    /// Cria um nó com fases iniciais em zero.
    pub fn new(id: AgentId, natural_frequencies: [f64; CHANNELS]) -> Self {
        Self {
            id,
            natural_frequencies,
            phases: [0.0f32; CHANNELS],
            xi: [0.0f32; 3],
            order_parameter: 0.0,
            rx_packets: 0,
            rx_bytes: 0,
            sensor_samples: 0,
        }
    }

    /// Injeta uma amostra física real: atualiza `xi` e modula as fases.
    ///
    /// Nenhum texto, nenhum token, nenhuma alocação.
    pub fn apply_sensor_sample(&mut self, sample: &SensorPhaseSample) {
        self.xi = sample.perturbation();
        let drive = sample.phase_drive();
        for d in 0..CHANNELS {
            let phase = f64::from(self.phases[d]) + drive[d] * 0.01;
            self.phases[d] = phase.rem_euclid(TAU) as f32;
        }
        self.sensor_samples = self.sensor_samples.saturating_add(1);
    }

    /// Integra Kuramoto semi-implícito com contribuições dos peers.
    ///
    /// `peer_delta` contém `(node_id, phases[4], xi[3])` dos peers ouvidos.
    pub fn update_phases(&mut self, dt: f64, peer_delta: &[(u32, [f32; CHANNELS], [f32; 3])]) {
        let n = peer_delta.len().max(1) as f64;
        for d in 0..CHANNELS {
            let mut sum_sin = 0.0f64;
            for &(peer_id, peer_phase, peer_xi) in peer_delta {
                if peer_id == self.id.as_u32() {
                    continue;
                }
                let diff = f64::from(peer_phase[d]) - f64::from(self.phases[d]);
                sum_sin += diff.sin() * (1.0 + f64::from(peer_xi[d % 3]).clamp(-1.0, 1.0) * 0.1);
            }
            let coupling = (KURAMOTO_K / n) * sum_sin;
            let omega = self.natural_frequencies[d];
            let next = f64::from(self.phases[d]) + (omega + coupling) * dt;
            self.phases[d] = next.rem_euclid(TAU) as f32;
        }
    }

    /// Recalcula `R = |(1/N) Σ e^(iθ_n)|` sobre este nó + fases dos peers.
    pub fn recalculate_order_parameter(&mut self, peer_phases: &[[f32; CHANNELS]]) {
        let mut sum_cos = 0.0f64;
        let mut sum_sin = 0.0f64;
        let mut n = 0u64;

        for &theta in &self.phases {
            sum_cos += f64::from(theta).cos();
            sum_sin += f64::from(theta).sin();
            n += 1;
        }
        for phases in peer_phases {
            for &theta in phases {
                sum_cos += f64::from(theta).cos();
                sum_sin += f64::from(theta).sin();
                n += 1;
            }
        }
        if n == 0 {
            self.order_parameter = 0.0;
        } else {
            self.order_parameter = (sum_cos * sum_cos + sum_sin * sum_sin).sqrt() / n as f64;
        }
    }

    /// Serializa o estado atual em um pacote de 40 bytes (zero `unsafe`).
    pub fn encode_packet(&self, timestamp_ns: u64) -> [u8; PACKET_SIZE] {
        PhasePacket {
            timestamp_ns,
            node_id: self.id.as_u32(),
            phase: self.phases,
            xi: self.xi,
        }
        .encode()
    }
}

/// Slot fixo de peer (sem alocação no hot path).
#[derive(Clone, Copy, Debug)]
struct PeerSlot {
    addr: SocketAddr,
    id: AgentId,
    last_phases: [f32; CHANNELS],
    last_xi: [f32; 3],
    last_rx: Option<Instant>,
}

/// Telemetria viva do nó (POD para a camada de plataforma / dashboard).
#[derive(Clone, Copy, Debug, Default)]
pub struct EdgeTelemetry {
    /// Parâmetro de ordem Kuramoto local (`R`).
    pub order_parameter: f64,
    /// Peers com pacote válido recebido.
    pub active_peers: u16,
    /// Peers configurados.
    pub configured_peers: u16,
    /// Datagramas válidos recebidos.
    pub rx_packets: u64,
    /// Bytes válidos recebidos.
    pub rx_bytes: u64,
    /// Amostras sensoriais injetadas.
    pub sensor_samples: u64,
    /// Fases dos 4 canais.
    pub phases: [f32; CHANNELS],
    /// Perturbação local `xi`.
    pub xi: [f32; 3],
    /// Jitter do sensor (ns).
    pub sensor_jitter_ns: f32,
    /// Carga do sensor.
    pub sensor_load: f32,
    /// Cadência do sensor (µs).
    pub sensor_dt_us: f32,
    /// Identidade do sensor.
    pub sensor_identity: f32,
    /// Sincronização global alcançada (`R > 0.95` por `SYNC_TICKS_REQUIRED`).
    pub sync_achieved: bool,
}

/// Agente multi-P2P UDP com socket não-bloqueante dedicado.
#[derive(Debug)]
pub struct MultiAgentP2P {
    socket: UdpSocket,
    agent: KuramotoAgentNode,
    local_addr: SocketAddr,
    peers: [Option<PeerSlot>; MAX_PEERS],
    epoch: Instant,
    sync_ticks: u64,
}

impl MultiAgentP2P {
    /// Cria nó em `127.0.0.1:port` (`port = 0` delega a porta ao SO).
    ///
    /// `peer_addrs` lista `(porta, agent_id)` de peers locais.
    pub fn new(
        id: u32,
        port: u16,
        natural_frequencies: [f64; CHANNELS],
        peer_addrs: &[(u16, u32)],
    ) -> Result<Self> {
        Self::new_on(
            Ipv4Addr::LOCALHOST,
            id,
            port,
            natural_frequencies,
            peer_addrs,
        )
    }

    /// Cria nó ligado a `host` (use `Ipv4Addr::LOCALHOST` em testes;
    /// `Ipv4Addr::UNSPECIFIED` ou IP da LAN em produção).
    pub fn new_on(
        host: Ipv4Addr,
        id: u32,
        port: u16,
        natural_frequencies: [f64; CHANNELS],
        peer_addrs: &[(u16, u32)],
    ) -> Result<Self> {
        let socket = UdpSocket::bind(SocketAddrV4::new(host, port))?;
        socket.set_nonblocking(true)?;
        let local_addr = socket.local_addr()?;
        let mut peers = [None; MAX_PEERS];
        for (idx, &(peer_port, peer_id)) in peer_addrs.iter().take(MAX_PEERS).enumerate() {
            peers[idx] = Some(PeerSlot {
                addr: SocketAddrV4::new(host, peer_port).into(),
                id: AgentId::new(peer_id),
                last_phases: [0.0; CHANNELS],
                last_xi: [0.0; 3],
                last_rx: None,
            });
        }
        Ok(Self {
            socket,
            agent: KuramotoAgentNode::new(AgentId::new(id), natural_frequencies),
            local_addr,
            peers,
            epoch: Instant::now(),
            sync_ticks: 0,
        })
    }

    /// Endereço local efetivo (útil quando `port = 0`).
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Acesso somente-leitura ao nó Kuramoto interno.
    pub fn node(&self) -> &KuramotoAgentNode {
        &self.agent
    }

    /// Conecta um peer em slot livre. Erro se a tabela estiver cheia.
    pub fn connect_peer(&mut self, addr: SocketAddr, agent_id: AgentId) -> Result<()> {
        let slot = self
            .peers
            .iter()
            .position(|p| p.is_none())
            .ok_or_else(|| AetherError::Config("tabela de peers cheia".into()))?;
        self.peers[slot] = Some(PeerSlot {
            addr,
            id: agent_id,
            last_phases: [0.0; CHANNELS],
            last_xi: [0.0; 3],
            last_rx: None,
        });
        Ok(())
    }

    /// Um passo de sincronização sem amostra sensorial.
    pub fn step(&mut self, dt: f64) -> Result<f64> {
        self.step_inner(dt, None)
    }

    /// Um passo acoplado a uma amostra física real (Fase 5+).
    pub fn step_with_sensor(&mut self, dt: f64, sample: &SensorPhaseSample) -> Result<f64> {
        self.step_inner(dt, Some(sample))
    }

    /// Alias de `step` para compatibilidade com chamadores da Fase 5.
    pub fn update(&mut self, dt: f64, _now: Instant) -> Result<f64> {
        self.step(dt)
    }

    fn step_inner(&mut self, dt: f64, sample: Option<&SensorPhaseSample>) -> Result<f64> {
        // 1. Drena o socket até WouldBlock (nenhum datagrama fica para trás).
        self.drain_rx()?;

        // 2. Injeta sensor real antes da integração.
        if let Some(s) = sample {
            self.agent.apply_sensor_sample(s);
        }

        // 3. Monta arrays de stack a partir dos últimos estados recebidos.
        let mut delta = [(0u32, [0.0f32; CHANNELS], [0.0f32; 3]); MAX_PEERS];
        let mut peer_phases = [[0.0f32; CHANNELS]; MAX_PEERS];
        let mut count = 0usize;
        for slot in self.peers.iter().flatten() {
            if slot.last_rx.is_some() {
                delta[count] = (slot.id.as_u32(), slot.last_phases, slot.last_xi);
                peer_phases[count] = slot.last_phases;
                count += 1;
            }
        }

        // 4. Integra Kuramoto e recalcula R.
        self.agent.update_phases(dt, &delta[..count]);
        self.agent
            .recalculate_order_parameter(&peer_phases[..count]);

        // 5. Publica o pacote local para todos os peers.
        self.broadcast()?;

        // 6. Latch monotônico de sincronia.
        if self.agent.order_parameter > SYNC_THRESHOLD {
            self.sync_ticks = self.sync_ticks.saturating_add(1);
        } else {
            self.sync_ticks = 0;
        }

        Ok(self.agent.order_parameter)
    }

    /// Lê todos os datagramas disponíveis; `WouldBlock` encerra sem erro.
    fn drain_rx(&mut self) -> Result<()> {
        let mut buf = [0u8; RECV_BUF_LEN];
        loop {
            match self.socket.recv_from(&mut buf) {
                Ok((len, _)) => {
                    // `PhasePacket::decode` valida exatamente 40 bytes (INV-K2).
                    if let Ok(pkt) = PhasePacket::decode(&buf[..len]) {
                        self.agent.rx_packets = self.agent.rx_packets.saturating_add(1);
                        self.agent.rx_bytes =
                            self.agent.rx_bytes.saturating_add(PACKET_SIZE as u64);
                        for slot in self.peers.iter_mut().flatten() {
                            if slot.id.as_u32() == pkt.node_id {
                                slot.last_phases = pkt.phase;
                                slot.last_xi = pkt.xi;
                                slot.last_rx = Some(Instant::now());
                            }
                        }
                    }
                }
                Err(e) => match e.kind() {
                    std::io::ErrorKind::WouldBlock
                    | std::io::ErrorKind::TimedOut
                    | std::io::ErrorKind::Interrupted
                    // UDP em Windows: ICMP "porta inalcançável" de peer ainda
                    // não inicializado vira WSAECONNRESET/ConnectionReset;
                    // é transitório e não deve encerrar o nó.
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::ConnectionRefused => return Ok(()),
                    _ => return Err(AetherError::Io(e)),
                },
            }
        }
    }

    /// Envia o pacote local a todos os peers (erros transitórios ignorados).
    fn broadcast(&self) -> Result<()> {
        let ts = self.epoch.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        let bytes = self.agent.encode_packet(ts);
        for slot in self.peers.iter().flatten() {
            let _ = self.socket.send_to(&bytes, slot.addr);
        }
        Ok(())
    }

    /// Snapshot de telemetria para consumo do dashboard (Fase 5+).
    pub fn telemetry(&self, sample: Option<&SensorPhaseSample>) -> EdgeTelemetry {
        let active_peers = self
            .peers
            .iter()
            .flatten()
            .filter(|p| p.last_rx.is_some())
            .count() as u16;
        let configured_peers = self.peers.iter().flatten().count() as u16;
        let (jitter, load, dt_us, identity) = match sample {
            Some(s) => (s.jitter_ns, s.load, s.dt_us, s.identity),
            None => (0.0, 0.0, 0.0, 0.0),
        };
        EdgeTelemetry {
            order_parameter: self.agent.order_parameter,
            active_peers,
            configured_peers,
            rx_packets: self.agent.rx_packets,
            rx_bytes: self.agent.rx_bytes,
            sensor_samples: self.agent.sensor_samples,
            phases: self.agent.phases,
            xi: self.agent.xi,
            sensor_jitter_ns: jitter,
            sensor_load: load,
            sensor_dt_us: dt_us,
            sensor_identity: identity,
            sync_achieved: self.sync_ticks >= SYNC_TICKS_REQUIRED,
        }
    }
}

/// Parâmetro de ordem global sobre nós Kuramoto.
pub fn global_order_parameter_nodes(nodes: &[KuramotoAgentNode]) -> f64 {
    let mut sum_cos = 0.0f64;
    let mut sum_sin = 0.0f64;
    let mut n = 0u64;
    for node in nodes {
        for &theta in &node.phases {
            sum_cos += f64::from(theta).cos();
            sum_sin += f64::from(theta).sin();
            n += 1;
        }
    }
    if n == 0 {
        0.0
    } else {
        (sum_cos * sum_cos + sum_sin * sum_sin).sqrt() / n as f64
    }
}

/// Parâmetro de ordem global sobre agentes P2P.
pub fn global_order_parameter(agents: &[&MultiAgentP2P]) -> f64 {
    let mut sum_cos = 0.0f64;
    let mut sum_sin = 0.0f64;
    let mut n = 0u64;
    for agent in agents {
        for &theta in &agent.agent.phases {
            sum_cos += f64::from(theta).cos();
            sum_sin += f64::from(theta).sin();
            n += 1;
        }
    }
    if n == 0 {
        0.0
    } else {
        (sum_cos * sum_cos + sum_sin * sum_sin).sqrt() / n as f64
    }
}

/// Integra todos os agentes por um passo `dt` (fora do hot path crítico).
pub fn integrate_agents(agents: &mut [&mut MultiAgentP2P], dt: f64) -> Vec<f64> {
    agents
        .iter_mut()
        .map(|a| a.step(dt).unwrap_or(0.0))
        .collect()
}

/// `true` se todos os agentes estão acima de `threshold`.
pub fn check_global_sync(agents: &[&MultiAgentP2P], threshold: f64) -> bool {
    !agents.is_empty() && agents.iter().all(|a| a.agent.order_parameter > threshold)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_packet_contract_40_bytes() {
        const _: () = assert!(std::mem::size_of::<PhasePacket>() == 40);
        let node = KuramotoAgentNode::new(AgentId::new(7), [1.0; CHANNELS]);
        let bytes = node.encode_packet(1234);
        assert_eq!(bytes.len(), 40);
        let pkt = PhasePacket::decode(&bytes).expect("decode");
        assert_eq!(pkt.node_id, 7);
        assert_eq!(pkt.timestamp_ns, 1234);
        assert!(PhasePacket::decode(&bytes[..39]).is_err());
    }

    #[test]
    fn sensor_perturbation_is_bounded_and_finite() {
        let s = SensorPhaseSample {
            jitter_ns: 1.0e9,
            load: 3.0,
            dt_us: -5.0e9,
            wave: [10.0, -10.0, f32::NAN, 0.0, 0.0, 0.0, 0.0, 0.0],
            identity: 1.0,
        };
        for &v in &s.perturbation() {
            assert!(v.is_finite() && (-1.0..=1.0).contains(&v));
        }
        for &d in &s.phase_drive() {
            assert!(d.is_finite() && (-0.25..=0.25).contains(&d));
        }
        let mut node = KuramotoAgentNode::new(AgentId::new(1), [0.0; CHANNELS]);
        node.apply_sensor_sample(&s);
        assert_eq!(node.sensor_samples, 1);
        assert!(node.phases.iter().all(|p| p.is_finite()));
    }

    #[test]
    fn order_parameter_aligned_and_opposed() {
        let mut a = KuramotoAgentNode::new(AgentId::new(1), [0.0; CHANNELS]);
        let mut b = KuramotoAgentNode::new(AgentId::new(2), [0.0; CHANNELS]);
        a.phases = [0.0; CHANNELS];
        b.phases = [0.0; CHANNELS];
        b.recalculate_order_parameter(&[a.phases]);
        assert!(b.order_parameter > 0.99);

        b.phases = [std::f32::consts::PI; CHANNELS];
        b.recalculate_order_parameter(&[a.phases]);
        assert!(b.order_parameter < 0.01);
    }

    #[test]
    fn two_local_nodes_exchange_phases() {
        let mut a = MultiAgentP2P::new(1, 0, [0.0; CHANNELS], &[]).expect("bind a");
        let mut b = MultiAgentP2P::new(2, 0, [0.0; CHANNELS], &[]).expect("bind b");
        let pa = a.local_addr().port();
        let pb = b.local_addr().port();
        a.connect_peer(b.local_addr(), AgentId::new(2)).unwrap();
        b.connect_peer(a.local_addr(), AgentId::new(1)).unwrap();

        let sample = SensorPhaseSample {
            jitter_ns: 250.0,
            load: 0.4,
            dt_us: 1200.0,
            wave: [0.1; 8],
            identity: 0.8,
        };
        for _ in 0..20 {
            let _ = a.step_with_sensor(1.0 / 60.0, &sample);
            let _ = b.step_with_sensor(1.0 / 60.0, &sample);
        }
        assert!(a.telemetry(Some(&sample)).rx_packets > 0);
        assert!(b.telemetry(Some(&sample)).rx_packets > 0);
        assert_eq!(a.telemetry(Some(&sample)).sensor_samples, 20);
        let _ = (pa, pb);
    }
}
