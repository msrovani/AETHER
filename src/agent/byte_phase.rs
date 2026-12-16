//! Frente **C** (semente): bytes → fases, sem vocabulário.
//!
//! Cada byte vira um átomo de fase determinístico; cada posição vira uma âncora.
//! Uma janela é o *bundle* de `bind(byte, posição)`. Decodificar desvincula a
//! posição e faz cleanup nos 256 átomos de byte.
//!
//! É a semente do caminho tokenizer-free: não aprende fronteiras (isso é o
//! ByteFlow/MegaByte), mas prova que o núcleo consome **bytes crus** por álgebra
//! de fase, sem tabela de tokens.
//!
//! Zero alocação por janela além dos buffers do próprio tipo (`MAX_WINDOW`).

use crate::core::bam_phase::BamPhase;
use crate::core::phase_language::{bind, tri_sim, unit_phasor, BVec, Phases, D};
use crate::core::silicon_entropy::splitmix64;

/// Janela máxima codificável.
pub const MAX_WINDOW: usize = 64;

/// Codec byte↔fase.
pub struct BytePhaseCodec {
    bytes: Vec<BVec>,
    positions: Vec<BVec>,
}

impl std::fmt::Debug for BytePhaseCodec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BytePhaseCodec")
            .field("bytes", &self.bytes.len())
            .field("window", &self.positions.len())
            .finish()
    }
}

fn random_phases(seed: &mut u64) -> Phases {
    std::array::from_fn(|_| {
        let x = splitmix64(seed);
        (x >> 48) as u16
    })
}

impl BytePhaseCodec {
    /// Cria 256 átomos de byte e [`MAX_WINDOW`] âncoras de posição.
    pub fn new(seed: u64) -> Self {
        let mut state = seed | 1;
        let bytes: Vec<BVec> = (0..256)
            .map(|_| BVec::from_phases(random_phases(&mut state)))
            .collect();
        let positions: Vec<BVec> = (0..MAX_WINDOW)
            .map(|_| BVec::from_phases(random_phases(&mut state)))
            .collect();
        Self { bytes, positions }
    }

    /// Janela codificada; devolve o comprimento efetivo (até [`MAX_WINDOW`]).
    pub fn encode(&self, data: &[u8], out: &mut Phases) -> usize {
        let len = data.len().min(MAX_WINDOW);
        let mut re = [0.0f32; D];
        let mut im = [0.0f32; D];
        for (pos, byte) in data.iter().take(len).enumerate() {
            let term = bind(
                self.bytes[*byte as usize].as_slice(),
                self.positions[pos].as_slice(),
            );
            let (tr, ti) = unit_phasor(&term);
            for j in 0..D {
                re[j] += tr[j];
                im[j] += ti[j];
            }
        }
        for (j, slot) in out.iter_mut().enumerate() {
            *slot = BamPhase::from_radians(im[j].atan2(re[j])).0;
        }
        len
    }

    /// Decodifica `len` bytes por cleanup de posição.
    pub fn decode(&self, state: &Phases, len: usize, out: &mut [u8]) {
        for (pos, slot) in out.iter_mut().enumerate().take(len.min(MAX_WINDOW)) {
            let mut term = [0u16; D];
            for j in 0..D {
                term[j] = state[j].wrapping_sub(self.positions[pos].as_slice()[j]);
            }
            let mut best = 0usize;
            let mut best_sim = f32::NEG_INFINITY;
            for (b, atom) in self.bytes.iter().enumerate() {
                let sim = tri_sim(&term, atom.as_slice());
                if sim > best_sim {
                    best_sim = sim;
                    best = b;
                }
            }
            *slot = best as u8;
        }
    }

    /// Erro de reconstrução de uma janela (`1 − acertos/len`), sem alocar.
    pub fn window_error(&self, data: &[u8]) -> f32 {
        let n = data.len().min(MAX_WINDOW);
        if n == 0 {
            return 0.0;
        }
        let mut state = [0u16; D];
        self.encode(&data[..n], &mut state);
        let mut out = [0u8; MAX_WINDOW];
        self.decode(&state, n, &mut out);
        let hits = out[..n]
            .iter()
            .zip(&data[..n])
            .filter(|(a, b)| a == b)
            .count();
        1.0 - hits as f32 / n as f32
    }

    /// Segmenta por taxa de reconstrução: corta quando a janela deixa de
    /// decodificar acima de `threshold`, respeitando `min_len..=max_len`.
    ///
    /// É o proxy determinístico do *coding rate* do ByteFlow: a fronteira é
    /// onde o bundle de fases deixa de ser invertível. Escreve os **fins** de
    /// segmento em `out` e devolve a contagem.
    pub fn segment_into(
        &self,
        data: &[u8],
        min_len: usize,
        max_len: usize,
        threshold: f32,
        out: &mut [usize],
    ) -> usize {
        let min_len = min_len.clamp(1, MAX_WINDOW);
        let max_len = max_len.clamp(min_len, MAX_WINDOW);
        let mut pos = 0usize;
        let mut count = 0usize;
        while pos < data.len() && count < out.len() {
            let mut best = (pos + min_len).min(data.len());
            let mut end = best;
            while end < data.len() && end - pos < max_len {
                if self.window_error(&data[pos..=end]) > threshold {
                    break;
                }
                end += 1;
                best = end;
            }
            best = best.max((pos + min_len).min(data.len()));
            out[count] = best;
            count += 1;
            pos = best;
        }
        count
    }

    /// Similaridade de fase entre duas janelas (`1` = idênticas).
    pub fn similarity(&self, a: &Phases, b: &Phases) -> f32 {
        tri_sim(a, b)
    }

    /// Fases BAM (`u16`) → radianos (`f32`), para o raciocínio latente.
    pub fn phases_to_radians(phases: &Phases) -> [f32; D] {
        std::array::from_fn(|j| BamPhase(phases[j]).to_radians())
    }

    /// Radianos (`f32`) → fases BAM (`u16`), para o cleanup de bytes.
    pub fn radians_to_phases(radians: &[f32; D]) -> Phases {
        std::array::from_fn(|j| BamPhase::from_radians(radians[j]).0)
    }

    /// Átomo de um byte (leitura para gates).
    pub fn byte_atom(&self, byte: u8) -> &[u16; D] {
        self.bytes[byte as usize].as_slice()
    }
}
