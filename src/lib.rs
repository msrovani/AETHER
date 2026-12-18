//! # AETHER — computacao pos-token baseada em fisica continua
//!
//! Prototipo experimental. Nenhuma parte do motor tokeniza, embute texto ou
//! transmite comandos semanticos: a informacao trafega sempre como sinal
//! continuo (onda, campo, fase de oscilador).
//!
//! Pilares:
//! * [`core::thermodynamic_solver`] (feature `m1`) — relaxamento termodinamico
//!   de Ising continuo via Bifurcacao Simulada Balistica (bSB).
//! * [`core::wave_interference`] (feature `m2`) — operador neural de Fourier
//!   (interferencia espectral) com transferencia independente da resolucao.
//! * [`core::kuramoto_field`] (feature `m3`) — acoplamento de fase P2P por
//!   datagramas UDP binarios de 40 bytes (zero texto, zero comando).
//! * [`simulation::closed_loop_organism`] (feature `m4`) — organismo integrado.

// `deny(unsafe_code)` (e não `forbid`): o macro `s!` do ndarray traz um
// `#[allow(unsafe_code)]` interno que um `forbid` na raiz do crate anularia.
// Exceções auditadas, cada uma com `#![allow(unsafe_code)]` no próprio módulo:
//   * core/spsc_ring.rs       — UnsafeCell/MaybeUninit do anel SPSC (ponte F1/T0);
//   * core/silicon_entropy.rs — `_rdtsc` em read_cycle_counter (entropia de HW
//                               consumida por noise/bam_phase);
//   * core/core_topology.rs   — FFI de afinidade/topologia (plataforma);
//   * core/gpu/mod.rs         — wgpu, feature `gpu` (opcional, fora do T0);
//   * core/sindy_jit.rs       — JIT Cranelift, feature `jit` (T2);
//   * transducer_host.rs      — FFI de QPC/GetSystemTimes (plataforma).
//   * platform/job_object.rs  — FFI Win32 Job Object (KILL_ON_JOB_CLOSE).
// Nenhum outro módulo contém `unsafe`.
#![deny(unsafe_code)]
#![deny(rust_2018_idioms)]
#![warn(missing_debug_implementations)]

pub mod core;
pub mod error;

/// Log JSON-lines mínimo (T14 mitigado; `AETHER_LOG=1` liga).
pub mod log;

pub mod json;

/// Trava de env para gates de teste (R14; infra, não contrato).
#[doc(hidden)]
pub mod test_env;

/// Agente AETHER: inferência, MoE, coerência e autoaprendizado (`T2`).
#[cfg(feature = "agent")]
pub mod agent;

/// Laboratório T2 do plano QUASI-QI (fora do hot path).
#[cfg(feature = "agent")]
pub mod quasi_qi;

/// Ponte SGDB / intake (INTAKE_TRANSPLANT) — fora do hot path.
#[cfg(feature = "m1")]
pub mod knowledge;

/// Camada de plataforma (Fase 6): sensores reais, estado binário e LAN.
///
/// O núcleo auditado permanece congelado; I/O, tempo real e rede vivem aqui.
pub mod platform;

#[cfg(feature = "m4")]
pub mod simulation;

#[cfg(feature = "m5")]
pub mod phase_memory;

#[cfg(feature = "m6")]
pub mod thermodynamic_dreamer;

#[cfg(feature = "m7")]
pub mod morphogenesis;

#[cfg(feature = "m8")]
pub mod transducer_io;

#[cfg(all(feature = "m8", windows))]
pub mod transducer_host;

#[cfg(feature = "dashboard")]
pub mod dashboard;

/// Borda externa HTTP/JSON (T2) para apps de IA — `feature = "api"`.
#[cfg(feature = "api")]
pub mod api;

pub use error::{AetherError, Result};

/// Versao do protocolo de pacotes de fase (UDP, 40 bytes, little-endian).
pub const WIRE_PROTOCOL_VERSION: u8 = 1;
