//! Fase 5+ — Ponte edge: sensores reais → malha Kuramoto P2P → telemetria viva.
//!
//! Fecha o ciclo entre a camada de plataforma e a Fase 5:
//!
//! ```text
//! HostTransducer (jitter, carga, cadência, onda, identidade)
//!        │  SensorPhaseSample (POD, sem bytes no núcleo)
//!        ▼
//! MultiAgentP2P::step_with_sensor (UDP 40 B, Kuramoto, zero unsafe)
//!        │  EdgeTelemetry (R, peers, packets, xi, sensor)
//!        ├──► EdgeFrame (48 B, CRC-32 IEEE, rename atômico)  → consumidores locais
//!        └──► aether_edge.json (serde_json, sem serde derive) → dashboard
//! ```
//!
//! Constraints preservadas: zero tokenização, zero Transformers, zero
//! protocolos semânticos no fio, zero backprop global, zero alocação no hot
//! path de amostragem/integração, zero `unsafe`, zero async de runtime,
//! invariantes físicos medidos (`R`, 40 B no fio, CRC-32 no frame).

use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;

use crate::core::multi_agent::{EdgeTelemetry, MultiAgentP2P, SensorPhaseSample, CHANNELS};
use crate::error::{AetherError, Result};
use crate::platform::host_transducer::{HostTransducer, Sample, WAVE_CHANNELS};
use crate::platform::state_bridge::{crc32_ieee, is_transient_sharing_error};

/// Magic do frame edge (`AEDE`).
pub const EDGE_MAGIC: [u8; 4] = *b"AEDE";
/// Tamanho total do frame binário de telemetria.
pub const EDGE_BYTES: usize = 48;
/// Bytes cobertos pelo CRC-32.
pub const EDGE_CRC_SPAN: usize = 44;
/// Intervalo de publicação da telemetria (4 Hz).
pub const EDGE_PUBLISH_INTERVAL: Duration = Duration::from_millis(250);

const _: () = assert!(EDGE_BYTES == EDGE_CRC_SPAN + 4);

/// Configuração do nó edge.
#[derive(Clone, Debug)]
pub struct EdgeConfig {
    /// Identificador do agente na malha P2P.
    pub node_id: u32,
    /// Endereço de bind (`127.0.0.1` local, `0.0.0.0` LAN).
    pub bind_host: Ipv4Addr,
    /// Porta local (`0` = efêmera).
    pub port: u16,
    /// Peers `(porta, node_id)` no mesmo host/rede.
    pub peers: Vec<(u16, u32)>,
    /// Frequência de integração Kuramoto (Hz).
    pub hz: f64,
    /// Semente determinística do transdutor de hardware.
    pub seed: u64,
    /// Caminho do frame binário (default `target/aether_edge.bin`).
    pub binary_path: Option<PathBuf>,
    /// Caminho do JSON para o dashboard (default `target/aether_edge.json`).
    pub json_path: Option<PathBuf>,
}

impl Default for EdgeConfig {
    fn default() -> Self {
        Self {
            node_id: 1,
            bind_host: Ipv4Addr::LOCALHOST,
            port: 0,
            peers: Vec::new(),
            hz: 60.0,
            seed: 0xA37E_6006,
            binary_path: None,
            json_path: None,
        }
    }
}

/// Frame binário de telemetria edge (48 B, little-endian, CRC-32 IEEE).
///
/// | offset | bytes | campo |
/// |-------:|------:|-------|
/// | 0 | 4 | `AEDE` |
/// | 4 | 4 | `order_parameter` (f32) |
/// | 8 | 2 | `active_peers` (u16) |
/// | 10 | 2 | `configured_peers` (u16) |
/// | 12 | 4 | `rx_packets` (u32) |
/// | 16 | 4 | `sensor_jitter_ns` (f32) |
/// | 20 | 4 | `sensor_load` (f32) |
/// | 24 | 4 | `sensor_dt_us` (f32) |
/// | 28 | 4 | `sensor_identity` (f32) |
/// | 32 | 12 | `xi` (3×f32) |
/// | 44 | 4 | `crc32_ieee` de `[0..44]` |
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgeFrame {
    pub order_parameter: f32,
    pub active_peers: u16,
    pub configured_peers: u16,
    pub rx_packets: u32,
    pub sensor_jitter_ns: f32,
    pub sensor_load: f32,
    pub sensor_dt_us: f32,
    pub sensor_identity: f32,
    pub xi: [f32; 3],
}

impl EdgeFrame {
    /// Converte telemetria viva em frame binário com CRC.
    pub fn from_telemetry(t: &EdgeTelemetry) -> Self {
        Self {
            order_parameter: t.order_parameter as f32,
            active_peers: t.active_peers,
            configured_peers: t.configured_peers,
            rx_packets: t.rx_packets.min(u32::MAX as u64) as u32,
            sensor_jitter_ns: t.sensor_jitter_ns,
            sensor_load: t.sensor_load,
            sensor_dt_us: t.sensor_dt_us,
            sensor_identity: t.sensor_identity,
            xi: t.xi,
        }
    }

    /// Serializa em 48 bytes (zero `unsafe`, zero alocação).
    pub fn encode(&self) -> [u8; EDGE_BYTES] {
        let mut out = [0u8; EDGE_BYTES];
        out[0..4].copy_from_slice(&EDGE_MAGIC);
        out[4..8].copy_from_slice(&self.order_parameter.to_le_bytes());
        out[8..10].copy_from_slice(&self.active_peers.to_le_bytes());
        out[10..12].copy_from_slice(&self.configured_peers.to_le_bytes());
        out[12..16].copy_from_slice(&self.rx_packets.to_le_bytes());
        out[16..20].copy_from_slice(&self.sensor_jitter_ns.to_le_bytes());
        out[20..24].copy_from_slice(&self.sensor_load.to_le_bytes());
        out[24..28].copy_from_slice(&self.sensor_dt_us.to_le_bytes());
        out[28..32].copy_from_slice(&self.sensor_identity.to_le_bytes());
        for (d, &v) in self.xi.iter().enumerate() {
            let off = 32 + d * 4;
            out[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        let crc = crc32_ieee(&out[..EDGE_CRC_SPAN]);
        out[EDGE_CRC_SPAN..EDGE_BYTES].copy_from_slice(&crc.to_le_bytes());
        out
    }

    /// Decodifica e valida magic + CRC-32.
    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() != EDGE_BYTES || buf[0..4] != EDGE_MAGIC {
            return None;
        }
        let expected = u32::from_le_bytes(buf[EDGE_CRC_SPAN..EDGE_BYTES].try_into().ok()?);
        if crc32_ieee(&buf[..EDGE_CRC_SPAN]) != expected {
            return None;
        }
        let f4 = |off: usize| -> Option<f32> {
            Some(f32::from_le_bytes(buf[off..off + 4].try_into().ok()?))
        };
        let u2 = |off: usize| -> Option<u16> {
            Some(u16::from_le_bytes(buf[off..off + 2].try_into().ok()?))
        };
        Some(Self {
            order_parameter: f4(4)?,
            active_peers: u2(8)?,
            configured_peers: u2(10)?,
            rx_packets: u32::from_le_bytes(buf[12..16].try_into().ok()?),
            sensor_jitter_ns: f4(16)?,
            sensor_load: f4(20)?,
            sensor_dt_us: f4(24)?,
            sensor_identity: f4(28)?,
            xi: [f4(32)?, f4(36)?, f4(40)?],
        })
    }
}

/// Converte [`Sample`] do transdutor em POD para o núcleo Kuramoto.
pub fn sensor_phase_sample(sample: &Sample) -> SensorPhaseSample {
    SensorPhaseSample {
        jitter_ns: sample.jitter_ns,
        load: sample.load,
        dt_us: sample.dt_us,
        wave: sample.wave,
        identity: sample.identity,
    }
}

/// Ponte edge viva (sensores reais + malha P2P + publicação).
pub struct EdgeBridge {
    cfg: EdgeConfig,
    transducer: HostTransducer,
    node: Option<MultiAgentP2P>,
    wave: [f32; WAVE_CHANNELS],
    binary_path: PathBuf,
    json_path: PathBuf,
    last_publish: Instant,
    ticks: u64,
}

impl std::fmt::Debug for EdgeBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EdgeBridge")
            .field("node_id", &self.cfg.node_id)
            .field("local_addr", &self.node.as_ref().map(|n| n.local_addr()))
            .field("ticks", &self.ticks)
            .finish_non_exhaustive()
    }
}

impl EdgeBridge {
    /// Inicializa sensores calibrados e (se houver peers ou porta fixa) o nó P2P.
    pub fn new(cfg: EdgeConfig) -> Result<Self> {
        let mut transducer = HostTransducer::new(cfg.seed)?;
        transducer.calibrate();

        let node = if cfg.port != 0 || !cfg.peers.is_empty() {
            let freqs = [0.25f64; CHANNELS];
            Some(MultiAgentP2P::new_on(
                cfg.bind_host,
                cfg.node_id,
                cfg.port,
                freqs,
                &cfg.peers,
            )?)
        } else {
            None
        };

        let dir = PathBuf::from("target");
        let binary_path = cfg
            .binary_path
            .clone()
            .unwrap_or_else(|| dir.join("aether_edge.bin"));
        let json_path = cfg
            .json_path
            .clone()
            .unwrap_or_else(|| dir.join("aether_edge.json"));

        Ok(Self {
            cfg,
            transducer,
            node,
            wave: [0.0f32; WAVE_CHANNELS],
            binary_path,
            json_path,
            last_publish: Instant::now() - EDGE_PUBLISH_INTERVAL,
            ticks: 0,
        })
    }

    /// Endereço UDP local (`None` se o nó P2P estiver desligado).
    pub fn local_addr(&self) -> Option<std::net::SocketAddr> {
        self.node.as_ref().map(|n| n.local_addr())
    }

    /// Conecta um peer dinamicamente.
    pub fn connect_peer(&mut self, addr: std::net::SocketAddr, id: u32) -> Result<()> {
        match self.node.as_mut() {
            Some(n) => n.connect_peer(addr, crate::core::multi_agent::AgentId::new(id)),
            None => Err(AetherError::Config(
                "nó P2P desligado (porta 0 sem peers)".into(),
            )),
        }
    }

    /// Um ciclo: sensores reais → Kuramoto → telemetria; publica no intervalo.
    pub fn step(&mut self) -> Result<EdgeTelemetry> {
        self.transducer.sample_wave_into(&mut self.wave)?;
        let hw = self.transducer.sample();
        let sample = sensor_phase_sample(&hw);
        let dt = 1.0 / self.cfg.hz.max(1.0);

        let telemetry = match self.node.as_mut() {
            Some(node) => {
                let _r = node.step_with_sensor(dt, &sample)?;
                node.telemetry(Some(&sample))
            }
            None => EdgeTelemetry {
                sensor_jitter_ns: sample.jitter_ns,
                sensor_load: sample.load,
                sensor_dt_us: sample.dt_us,
                sensor_identity: sample.identity,
                sensor_samples: 1,
                xi: sample.perturbation(),
                ..EdgeTelemetry::default()
            },
        };

        self.ticks = self.ticks.saturating_add(1);
        if self.last_publish.elapsed() >= EDGE_PUBLISH_INTERVAL {
            self.publish(&telemetry)?;
            self.last_publish = Instant::now();
        }
        Ok(telemetry)
    }

    /// Publica frame binário e snapshot JSON (rename atômico; erros transitórios
    /// de compartilhamento não derrubam o laço).
    pub fn publish(&self, t: &EdgeTelemetry) -> Result<()> {
        let frame = EdgeFrame::from_telemetry(t);
        write_atomic(&self.binary_path, &frame.encode())?;

        let payload = json!({
            "schema": "aether-edge/v1",
            "node_id": self.cfg.node_id,
            "ticks": self.ticks,
            "order_parameter": t.order_parameter,
            "active_peers": t.active_peers,
            "configured_peers": t.configured_peers,
            "rx_packets": t.rx_packets,
            "sensor_samples": t.sensor_samples,
            "sensor_jitter_ns": t.sensor_jitter_ns,
            "sensor_load": t.sensor_load,
            "sensor_dt_us": t.sensor_dt_us,
            "sensor_identity": t.sensor_identity,
            "xi": t.xi,
            "phases": t.phases,
            "sync_achieved": t.sync_achieved,
        });
        let text = payload.to_string();
        write_atomic(&self.json_path, text.as_bytes())?;
        Ok(())
    }
}

/// Escrita atômica via arquivo temporário no mesmo diretório + `rename`.
fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("tmp");
    match fs::write(&tmp, bytes) {
        Ok(()) => match fs::rename(&tmp, dest) {
            Ok(()) => Ok(()),
            Err(e) => {
                if is_transient_sharing_error(&e) {
                    Ok(())
                } else {
                    Err(AetherError::Io(e))
                }
            }
        },
        Err(e) => {
            if is_transient_sharing_error(&e) {
                Ok(())
            } else {
                Err(AetherError::Io(e))
            }
        }
    }
}

/// Lê o frame binário publicado (valida CRC-32).
pub fn read_edge_frame(path: &Path) -> Result<Option<EdgeFrame>> {
    match fs::read(path) {
        Ok(buf) => Ok(EdgeFrame::decode(&buf)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AetherError::Io(e)),
    }
}

/// Caminho padrão do snapshot JSON consumido pelo dashboard.
pub fn default_edge_json_path() -> PathBuf {
    PathBuf::from("target/aether_edge.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_frame_roundtrip_and_crc() {
        let t = EdgeTelemetry {
            order_parameter: 0.97,
            active_peers: 2,
            configured_peers: 3,
            rx_packets: 42,
            sensor_jitter_ns: 1200.0,
            sensor_load: 0.35,
            sensor_dt_us: 8000.0,
            sensor_identity: 0.71,
            xi: [0.1, -0.2, 0.3],
            ..EdgeTelemetry::default()
        };
        let mut raw = EdgeFrame::from_telemetry(&t).encode();
        assert_eq!(raw.len(), 48);
        let decoded = EdgeFrame::decode(&raw).expect("decode");
        assert!((decoded.order_parameter - 0.97).abs() < 1e-6);
        assert_eq!(decoded.active_peers, 2);
        raw[47] ^= 0xFF;
        assert!(
            EdgeFrame::decode(&raw).is_none(),
            "CRC deve rejeitar corrupção"
        );
    }

    #[test]
    fn edge_bridge_step_without_p2p() {
        let dir = std::env::temp_dir().join("aether_edge_test");
        let cfg = EdgeConfig {
            binary_path: Some(dir.join("edge.bin")),
            json_path: Some(dir.join("edge.json")),
            ..EdgeConfig::default()
        };
        let mut bridge = EdgeBridge::new(cfg).expect("bridge");
        let t = bridge.step().expect("step");
        assert!(t.sensor_jitter_ns.is_finite());
        assert!(t.sensor_load.is_finite());
        assert_eq!(t.sensor_samples, 1);
        bridge.publish(&t).expect("publish");
        assert!(read_edge_frame(&dir.join("edge.bin")).unwrap().is_some());
        assert!(dir.join("edge.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
