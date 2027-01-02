//! Pilares fisicos do motor AETHER.
//!
//! Cada pilar vive atras de uma feature (`m1`, `m2`, `m3`) para permitir
//! builds isolados — e' assim que varios agentes trabalham em paralelo sem
//! colisao de codigo e sem bloquear o build uns dos outros.

pub mod ct;

#[cfg(feature = "m1")]
pub mod thermodynamic_solver;

#[cfg(feature = "m1")]
pub mod certificate;

#[cfg(feature = "m1")]
pub mod presolve;
// E2c-3 - busca exata guiada por persistencia (roof dual como propagador).
// Depende de `certificate`/`presolve` (ambos `m1`); sem o gate, `cargo check
// --no-default-features --features m2` quebra (CI feature isolada).
#[cfg(feature = "m1")]
pub mod persistency_search;

// E2 — pipeline lógico de 5 estágios (presolve → persistência → decomposição
// → BSB+Lagrange → certificado). Depende do solver e do certificado.
#[cfg(feature = "m1")]
pub mod logic_pipeline;

// E2d — CSP Sudoku-like (oráculo de violações) + aquisição CRAM de custos
// pairwise → QUBO → BsbCore → Certificate. Lab only; ver docs/CRAM_LOGOS.md.
#[cfg(feature = "m1")]
pub mod sudoku_csp;

#[cfg(feature = "m1")]
pub mod constraint_acquisition;

// INTAKE_TRANSPLANT (MSG 0229/0244) — HvBank AETHV1, camada T1/T2 (não T0).
#[cfg(feature = "m1")]
pub mod hv;

// F1/E3 — proveniência e ponte de eventos read-only (SPSC, zero-alloc).
#[cfg(feature = "m1")]
pub mod knowledge_bridge;

// F1 (Vol. III §7) — ponte T0→T1→T2 com payload de fase, escopo e certificado.
// Arquivo separado do `knowledge_bridge.rs` (claim MSG 0107); ver doc do módulo.
#[cfg(feature = "m1")]
pub mod knowledge_bridge_f1;

// E3 — transplantação geométrica (JL binário + fases lineares + verificador).
#[cfg(feature = "m1")]
pub mod transplant;

#[cfg(feature = "m1")]
pub mod active_inference;

// E4 — self-field de 16 canais (auto-predição + abstenção metacognitiva).
#[cfg(feature = "m1")]
pub mod self_field;

// F2/F3 — consolidação T1, gist L4 e fusão 2D com cue_into escopado.
#[cfg(feature = "m1")]
pub mod knowledge_fusion;

// E8 — reservatório congelado × física plástica (readout RLS).
#[cfg(feature = "m1")]
pub mod reservoir;

// E7 — corpo S0: telemetria real + 4 atuadores + teste anti-passeio.
#[cfg(feature = "m1")]
pub mod s0_body;

#[cfg(feature = "m1")]
pub mod koopman_sindy;

// F3/G-LAW — aceitação de lei: held-out + MDL versionado + conflito tipado.
#[cfg(feature = "m1")]
pub mod law_acceptance;

// G-ISO — transposição analógica por assinatura macro (sem IDs de domínio).
#[cfg(feature = "m1")]
pub mod iso_transfer;

// G-MORPH — cristalização de bacia nascente na memória de fase.
#[cfg(feature = "m1")]
pub mod morph_crystallize;

// Schema fixo de supervisão (métricas não-gameáveis, layout congelado).
#[cfg(feature = "m1")]
pub mod supervision;

// Onda 3A — barramento de telemetria back↔front (snapshot atômico; produtor
// `T1`/`T2` nunca bloqueia; leitor HTTP não toca o caminho cognitivo).
#[cfg(feature = "m1")]
pub mod telemetry_bus;

// Fase 4 — contrato binário canônico `S0Snapshot v1` (80 B, CRC-32 + SHA-256).
pub mod s0_snapshot;

// Tomada 1 — produto externo de propriocepção (`SystemPosture`) derivado do S0.
pub mod system_posture;

// Tomada 1 ∩ 4 — política server-authored de capacidades (`CapGate`).
pub mod authority;
pub mod capgate;

// Tomada 4 — veredito 2D da borda (`Act | Cite | Propose | Abstain`).
pub mod verdict;

#[cfg(feature = "m1")]
pub mod renormalization;

#[cfg(feature = "m1")]
pub mod swarm_speciation;

#[cfg(feature = "m2")]
pub mod wave_interference;

#[cfg(feature = "m3")]
pub mod kuramoto_field;

/// Fase 5: agentes multi-P2P UDP com sincronização Kuramoto.
#[cfg(feature = "multi_agent")]
pub mod multi_agent;

#[cfg(feature = "m5")]
pub mod fhrr;
pub mod sha256;

// FASE 5 — hardware extremus.
pub mod bam_phase;
pub mod bam_store;
pub mod core_topology;
pub mod silicon_entropy;
pub mod spsc_ring;

#[cfg(feature = "m1")]
pub mod sindy_jit;

#[cfg(feature = "m1")]
pub mod aether_governor;

#[cfg(feature = "m1")]
pub mod affinity;
#[cfg(feature = "m5")]
pub mod fhrr_bam;
// E1 — Phase-Language Head (sharded + ressonador ACF + acoplamento RG).
pub mod gpu_gate;

// GPU opt-in (`--features gpu`): GEMM do transplante. O módulo existe sempre
// (contrato de status/fallback); o backend interno é gated na feature.
pub mod gpu;
pub mod noise;
// E1 — núcleo independente (m5); o acoplamento RG é opcional sob `m1`.
#[cfg(feature = "m5")]
pub mod phase_language;

/// Identidade canônica (sha256 incremental, campos ordenados) das crenças.
pub mod canonical;

// Arena inerte/std-puro compilada sempre; a integração ao organismo é cfg(feature = "arena").
pub mod arena;

pub use crate::error::{AetherError, Result};
