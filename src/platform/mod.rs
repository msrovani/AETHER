//! Camada de plataforma: hardware real, estado binário e LAN (Fase 6).
//!
//! O núcleo auditado (`crate::core`) permanece congelado em `v1.0-core`; tudo
//! que toca o sistema operacional — tempo real, terminal, arquivos e rede —
//! vive aqui. Com exceção de [`s0_mmap`] (FFI de memória mapeada, confinado e
//! documentado), nenhum módulo desta casca usa `unsafe`.
//!
//! * [`state_bridge`] — frame binário de 32 bytes com CRC-32 (consumo externo);
//! * [`host_transducer`] — sensores reais do PC (jitter, carga, cadência);
//! * [`lan`] — configuração de multicast para o nó Kuramoto (rede local).

pub mod cadence;
pub mod job_object;
pub mod mitosis;
pub mod priority;
pub mod s0_mmap;
mod seq_lock;
pub mod stage_profile;
pub mod state_bridge;

#[cfg(all(feature = "m2", feature = "m5"))]
pub mod host_transducer;

#[cfg(all(feature = "m2", feature = "m5"))]
pub mod transducer_pump;

/// Fase 5+: ponte de sensores reais → malha Kuramoto P2P → telemetria viva.
#[cfg(all(feature = "m2", feature = "m5", feature = "multi_agent"))]
pub mod edge_bridge;

#[cfg(feature = "m3")]
pub mod lan;
