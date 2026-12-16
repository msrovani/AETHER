//! Laço contínuo **A→B→C**: fases semânticas, raciocínio latente certificado e
//! decodificação de bytes.
//!
//! O certificado é **composto**: o atrator tem de ser o esperado, com margem,
//! **e** o estado tem de re-decodificar exatamente os bytes de origem. O
//! raciocínio só aceita um estado que é, ao mesmo tempo, associativo e
//! invertível pelo codec de bytes.

use super::byte_phase::{BytePhaseCodec, MAX_WINDOW};
use super::latent_reason::{LatentConfig, LatentReasoner, LatentTrace};
use crate::quasi_qi::m5_dense::SHOP_DIM;

/// Resultado do laço.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContinuousTrace {
    /// Rastro do raciocínio latente.
    pub latent: LatentTrace,
    /// Bytes decodificados do estado final.
    pub decoded: [u8; MAX_WINDOW],
    /// Comprimento válido de `decoded`.
    pub len: usize,
    /// O estado final decodifica exatamente a fonte?
    pub decoded_ok: bool,
}

/// Laço que compõe A (fases), B (raciocínio) e C (bytes).
#[derive(Debug)]
pub struct ContinuousLoop {
    reasoner: LatentReasoner,
    codec: BytePhaseCodec,
    expected: usize,
    source: Vec<u8>,
}

impl ContinuousLoop {
    /// Monta o laço; a fonte precisa caber em [`MAX_WINDOW`].
    pub fn new(
        patterns: Vec<[f32; SHOP_DIM]>,
        codec: BytePhaseCodec,
        expected: usize,
        source: Vec<u8>,
    ) -> Option<Self> {
        if source.is_empty() || source.len() > MAX_WINDOW {
            return None;
        }
        let reasoner = LatentReasoner::new(patterns, LatentConfig::default())?;
        Some(Self {
            reasoner,
            codec,
            expected,
            source,
        })
    }

    /// Bytes de origem.
    pub fn source(&self) -> &[u8] {
        &self.source
    }

    /// Executa o laço sobre uma pista.
    pub fn run(&self, cue: &[f32; SHOP_DIM]) -> ContinuousTrace {
        let len = self.source.len();
        let expected = self.expected;
        let source = &self.source;
        let codec = &self.codec;
        let mut state = [0.0f32; SHOP_DIM];
        let latent = self.reasoner.reason_state(
            cue,
            |phase_state: &[f32; SHOP_DIM], best: usize, margin: f32| {
                let phases = BytePhaseCodec::radians_to_phases(phase_state);
                let mut buf = [0u8; MAX_WINDOW];
                codec.decode(&phases, len, &mut buf);
                best == expected && margin > 0.30 && buf[..len] == source[..]
            },
            &mut state,
        );
        let phases = BytePhaseCodec::radians_to_phases(&state);
        let mut decoded = [0u8; MAX_WINDOW];
        self.codec.decode(&phases, len, &mut decoded);
        ContinuousTrace {
            latent,
            decoded,
            len,
            decoded_ok: decoded[..len] == self.source[..],
        }
    }
}
