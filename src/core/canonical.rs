//! Forma canônica de crenças — digest `sha256` sobre campos ordenados.
//!
//! Duas afirmações iguais escritas por caminhos diferentes precisam colidir no
//! **mesmo** digest, e duas diferentes nunca podem colidir por ambiguidade de
//! concatenação. Por isso todo campo é **prefixado por comprimento** (strings,
//! `u8/u32/u64` LE) e todo `f32` é **quantizado em `1e-6`** e codificado como
//! inteiro — o digest não depende de bits de `f32` (`-0.0`, `NaN`, arredondamento
//! de plataforma). Nada de `HashMap` na ordem dos campos: a ordem é a da
//! estrutura, fixa no código.
//!
//! O hasher é **incremental e sem alocação**: `CanonicalHasher` mantém um bloco
//! de 64 bytes e o estado de 8 palavras; nenhum `Vec`, nenhum `String`.
//!
//! # Por que não `sha256(&format!(...))`
//!
//! `format!` aloca e o texto resultante é ambíguo (`("ab","c")` e `("a","bc")`
//! dariam o mesmo fluxo). Prefixar comprimento elimina as duas coisas.

use crate::core::sha256::{compress, INITIAL_STATE};

/// Escala de quantização de `f32` (6 casas decimais).
pub const FLOAT_SCALE: i64 = 1_000_000;

/// Hasher SHA-256 incremental, sem alocação.
#[derive(Clone, Debug)]
pub struct CanonicalHasher {
    state: [u32; 8],
    block: [u8; 64],
    fill: usize,
    len: u64,
}

impl Default for CanonicalHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl CanonicalHasher {
    /// Estado inicial (mesmos vetores do `sha256` one-shot).
    pub fn new() -> Self {
        Self {
            state: INITIAL_STATE,
            block: [0u8; 64],
            fill: 0,
            len: 0,
        }
    }

    /// Consome bytes crus.
    pub fn update(&mut self, data: &[u8]) {
        self.len = self.len.wrapping_add(data.len() as u64);
        let mut rest = data;
        while !rest.is_empty() {
            let take = (64 - self.fill).min(rest.len());
            self.block[self.fill..self.fill + take].copy_from_slice(&rest[..take]);
            self.fill += take;
            rest = &rest[take..];
            if self.fill == 64 {
                compress(&mut self.state, &self.block);
                self.fill = 0;
            }
        }
    }

    /// String com prefixo de comprimento (sem ambiguidade de concatenação).
    pub fn feed_str(&mut self, s: &str) {
        self.feed_u64(s.len() as u64);
        self.update(s.as_bytes());
    }

    /// `u8` cru.
    pub fn feed_u8(&mut self, v: u8) {
        self.update(&[v]);
    }

    /// `u32` little-endian.
    pub fn feed_u32(&mut self, v: u32) {
        self.update(&v.to_le_bytes());
    }

    /// `u64` little-endian.
    pub fn feed_u64(&mut self, v: u64) {
        self.update(&v.to_le_bytes());
    }

    /// `f32` quantizado em `1e-6` e codificado como inteiro.
    ///
    /// `NaN`/`∞` colapsam em um valor sentinela fixo (o digest de uma claim não
    /// pode depender de qual `NaN` foi produzido); `-0,0` vira `0`.
    pub fn feed_f32(&mut self, v: f32) {
        self.feed_i64(quantize_f32(v));
    }

    /// `f64` quantizado em `1e-6`.
    pub fn feed_f64(&mut self, v: f64) {
        self.feed_i64(if v.is_finite() {
            (v * FLOAT_SCALE as f64).round() as i64
        } else {
            i64::MIN
        });
    }

    /// `i64` little-endian.
    pub fn feed_i64(&mut self, v: i64) {
        self.update(&v.to_le_bytes());
    }

    /// Escopo `(organism, run, app)` como três inteiros.
    pub fn feed_scope(&mut self, organism: u64, run: u64, app: u32) {
        self.feed_u64(organism);
        self.feed_u64(run);
        self.feed_u32(app);
    }

    /// Fecha o digest (padding FIPS 180-4).
    pub fn finish(mut self) -> [u8; 32] {
        let bit_len = self.len.wrapping_mul(8);
        self.update(&[0x80]);
        while self.fill != 56 {
            self.update(&[0x00]);
        }
        // `update` já contou os bytes de padding em `len`; o comprimento é o
        // original, capturado antes.
        self.block[56..64].copy_from_slice(&bit_len.to_be_bytes());
        compress(&mut self.state, &self.block);
        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    /// Digest do fluxo atual (consome o hasher).
    pub fn digest(self) -> [u8; 32] {
        self.finish()
    }
}

/// Quantização canônica de `f32` (`1e-6`, sem `-0`, `NaN` sentinela).
pub fn quantize_f32(v: f32) -> i64 {
    if !v.is_finite() {
        return i64::MIN;
    }
    let scaled = (f64::from(v) * FLOAT_SCALE as f64).round();
    if scaled == 0.0 {
        0
    } else {
        scaled as i64
    }
}

/// Digest curto em hex (para logs e chaves de dedup legíveis).
pub fn digest_hex(digest: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hasher_incremental_igual_ao_one_shot() {
        let data = b"aether canonical claim digest";
        let one = crate::core::sha256::sha256(data);
        let mut h = CanonicalHasher::new();
        for chunk in data.chunks(5) {
            h.update(chunk);
        }
        assert_eq!(h.finish(), one);
    }

    #[test]
    fn concatenacao_nao_e_ambigua() {
        let mut a = CanonicalHasher::new();
        a.feed_str("ab");
        a.feed_str("c");
        let mut b = CanonicalHasher::new();
        b.feed_str("a");
        b.feed_str("bc");
        assert_ne!(a.finish(), b.finish());
    }

    #[test]
    fn floats_sao_normalizados() {
        let mut a = CanonicalHasher::new();
        a.feed_f32(0.1);
        let mut b = CanonicalHasher::new();
        b.feed_f32(0.1 + 1e-9);
        assert_eq!(
            a.finish(),
            b.finish(),
            "ruído abaixo de 1e-6 não muda a identidade"
        );
        let mut c = CanonicalHasher::new();
        c.feed_f32(-0.0);
        let mut d = CanonicalHasher::new();
        d.feed_f32(0.0);
        assert_eq!(c.finish(), d.finish(), "-0.0 == 0.0");
        assert_eq!(quantize_f32(f32::NAN), i64::MIN);
    }
}
