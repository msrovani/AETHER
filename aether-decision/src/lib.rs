//! `aether-decision` — a face única do vega dentro do AETHER (Eixo E do plano
//! F2→F3, `docs/VEGA_F3_PLANO_CONSOLIDADO.md`).
//!
//! O resto do AETHER nunca chama o Python diretamente: ele fala com a trait
//! [`DecisionPort`](port::DecisionPort). Trocar a implementação (stub, roteirizada,
//! PyO3 real, AND gate) não toca o chat.
//!
//! ## Camadas
//!
//! | módulo | papel |
//! |---|---|
//! | [`types`] | contrato estável: `Answer`, `DecisionRequest/Response`, `AbstainReason` |
//! | [`port`] | a trait + `StubPort`/`ScriptedPort`/`AndGatePort` |
//! | [`gate`] | o AND gate puro (dois leitores, acordo obrigatório) |
//! | [`watchdog`] | orçamento de VRAM — estouro vira `engine_unavailable` |
//! | [`bootstrap`] | máquina de estados do warmup (`load` + `fit`) |
//! | [`config`] | pinos de versão (interpreter, modelo, corpus, orçamento) |
//! | `pyo3_impl` | o binding real (feature `pyo3`) |
//!
//! ## Regra de ouro
//!
//! O port **nunca** inventa resposta: falha de engine, exceção Python ou
//! estouro de VRAM viram [`AbstainReason::EngineUnavailable`](types::AbstainReason),
//! e o chamador degrada com honestidade.

pub mod bootstrap;
pub mod config;
pub mod gate;
pub mod port;
// Onda 3C — consumidor do contrato `S0Snapshot v1` (80 B `AES0`) para o
// `CapGate` do `nosd`: CRC-32 + SHA-256 + reconcile sem LWW + `Admission`.
pub mod s0_consumer;
pub mod types;
pub mod watchdog;

#[cfg(feature = "pyo3")]
pub mod pyo3_impl;

pub use config::EngineConfig;
pub use gate::combine;
pub use port::{AndGatePort, DecisionPort, ScriptedPort, StubPort};
pub use s0_consumer::{read_s0_frame, Admission, Divergence, S0Frame, S0ReadError};
pub use types::{
    AbstainReason, AetherDecision, Answer, DecisionError, DecisionMeta, DecisionRequest,
    DecisionResponse,
};

/// Versão do contrato (Eixo B: schema estável). Muda quando o JSON muda.
pub const CONTRACT_VERSION: &str = "decision/1";
