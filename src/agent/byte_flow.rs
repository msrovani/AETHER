//! Frente **C** (ByteFlow aprendido): fronteiras de segmento **aprendidas**.
//!
//! A semente (`byte_phase`) corta por um limiar fixo de erro de reconstrução.
//! Aqui um classificador linear online aprende, por sinal auto-supervisionado
//! (o quanto dividir melhora a codificação local), onde cortar: as features vêm
//! da vizinhança do byte e o rótulo é "dividir aqui reduz o erro". É a versão de
//! bolso do objetivo de *coding rate* do ByteFlow/MegaByte — **não** é o modelo
//! original (sem treino end-to-end, sem atenção, sem batch).
//!
//! Segmentar não aloca: buffers de tamanho fixo no tipo.

use super::byte_phase::{BytePhaseCodec, MAX_WINDOW};

/// Meia-janela de contexto das features.
pub const HALF: usize = 6;
/// Número de features do classificador.
pub const FEATURES: usize = 6;

/// Segmentador aprendido: classificador logístico + política de corte.
#[derive(Clone, Debug, PartialEq)]
pub struct LearnedSegmenter {
    weights: [f32; FEATURES],
    bias: f32,
    lr: f32,
    epochs: usize,
    cuts: u64,
}

impl LearnedSegmenter {
    /// Segmentador novo com pesos zero (aprende do zero no [`Self::train`]).
    pub fn new(lr: f32, epochs: usize) -> Self {
        Self {
            weights: [0.0; FEATURES],
            bias: 0.0,
            lr,
            epochs: epochs.max(1),
            cuts: 0,
        }
    }

    /// Pesos atuais (auditoria e determinismo).
    pub fn weights(&self) -> [f32; FEATURES] {
        self.weights
    }

    /// Polarização atual.
    pub fn bias(&self) -> f32 {
        self.bias
    }

    /// Cortes feitos desde a criação.
    pub fn cuts(&self) -> u64 {
        self.cuts
    }

    /// Features locais: erros de reconstrução do todo e das metades, o ganho de
    /// dividir, mudança de byte e uma constante.
    fn features(codec: &BytePhaseCodec, data: &[u8], pos: usize) -> [f32; FEATURES] {
        let lo = pos.saturating_sub(HALF);
        let hi = (pos + HALF).min(data.len());
        let e_join = codec.window_error(&data[lo..hi]);
        let e_left = codec.window_error(&data[lo..pos]);
        let e_right = codec.window_error(&data[pos..hi]);
        let changed = pos > 0 && data[pos] != data[pos - 1];
        [
            e_join,
            e_left,
            e_right,
            e_join - 0.5 * (e_left + e_right),
            f32::from(changed),
            1.0,
        ]
    }

    fn prob(&self, x: &[f32; FEATURES]) -> f32 {
        let mut z = self.bias;
        for (w, v) in self.weights.iter().zip(x) {
            z += w * v;
        }
        1.0 / (1.0 + (-z).exp())
    }

    /// Treina no fluxo dado (épocas fixas, ordem determinística).
    ///
    /// Rótulo auto-supervisionado de capacidade: fronteira quando juntar os dois
    /// lados custa mais que mantê-los separados (`e_todo > e_esq + e_dir`), isto
    /// é, onde a janela deixa de ser invertível.
    pub fn train(&mut self, codec: &BytePhaseCodec, data: &[u8]) {
        if data.len() < 3 {
            return;
        }
        for _ in 0..self.epochs {
            for pos in 1..data.len() - 1 {
                let x = Self::features(codec, data, pos);
                let label = if x[0] > x[1] + x[2] { 1.0 } else { 0.0 };
                let g = (label - self.prob(&x)) * self.lr;
                for (w, v) in self.weights.iter_mut().zip(&x) {
                    *w += g * v;
                }
                self.bias += g;
            }
        }
    }

    /// Probabilidade de fronteira em `pos` (`0` nas bordas).
    pub fn boundary(&self, codec: &BytePhaseCodec, data: &[u8], pos: usize) -> f32 {
        if pos == 0 || pos >= data.len() {
            return 0.0;
        }
        self.prob(&Self::features(codec, data, pos))
    }

    /// Segmenta escolhendo a fronteira mais **cedo** acima de `0,5` em
    /// `min_len..=max_len` (sem candidata, corta no máximo). Escreve os **fins**
    /// de segmento em `out` e devolve a contagem.
    pub fn segment_into(
        &mut self,
        codec: &BytePhaseCodec,
        data: &[u8],
        min_len: usize,
        max_len: usize,
        out: &mut [usize],
    ) -> usize {
        let min_len = min_len.clamp(1, MAX_WINDOW);
        let max_len = max_len.clamp(min_len, MAX_WINDOW);
        let mut pos = 0usize;
        let mut count = 0usize;
        while pos < data.len() && count < out.len() {
            let lo = (pos + min_len).min(data.len());
            let hi = (pos + max_len).min(data.len());
            let mut end = hi;
            for candidate in lo..hi {
                if self.boundary(codec, data, candidate) > 0.5 {
                    end = candidate;
                    break;
                }
            }
            out[count] = end;
            count += 1;
            self.cuts = self.cuts.wrapping_add(1);
            pos = end;
        }
        count
    }
}
