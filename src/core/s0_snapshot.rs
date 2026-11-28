//! `S0Snapshot v1` — contrato binário canônico do estado S0 (Fase 4).
//!
//! O `aether_state.bin` do governador é um frame *operacional* de 32 bytes; este
//! é o contrato **estável** para consumidores externos (barramento de sistema,
//! NIXAIOS). Layout congelado, little-endian, CRC-32 IEEE e digest SHA-256 do
//! conteúdo. Nada de `unsafe`, nada de alocação no caminho de codificação.
//!
//! # Layout (`repr(C)`, little-endian, 80 bytes)
//!
//! | Offset | Bytes | Campo | Tipo |
//! |---:|---:|---|---|
//! | 0 | 4 | `magic` = `AES0` | `[u8;4]` |
//! | 4 | 2 | `version` = 1 | u16 |
//! | 6 | 2 | `bytes` = 80 | u16 |
//! | 8 | 8 | `tick` (monotônico) | u64 |
//! | 16 | 4 | `r_order` | f32 |
//! | 20 | 4 | `free_energy` | f32 |
//! | 24 | 4 | `self_field_err` | f32 |
//! | 28 | 4 | `contradictions` | u32 |
//! | 32 | 1 | `flow_regime` (`0..=3`) | u8 |
//! | 33 | 4 | `auth_tiers` = `[96,120,128,200]` | `[u8;4]` |
//! | 37 | 3 | reservado (zeros) | — |
//! | 40 | 32 | `cert_digest` (SHA-256 do certificado) | `[u8;32]` |
//! | 72 | 4 | reservado (zeros) | — |
//! | 76 | 4 | `crc32` de `[0..76]` | u32 |
//!
//! # Divergência sem LWW
//!
//! [`S0Snapshot::reconcile`] **não** escolhe vencedor por tempo: um snapshot com
//! `tick` menor é rejeitado ([`Divergence::OlderTick`]) e dois snapshots com o
//! mesmo `tick` e digest diferente são uma contradição tipada
//! ([`Divergence::SameTickDifferentDigest`]) que o chamador registra como
//! `Claim { relação: "contradicts" }` — `coherence.rs` decide.

#![deny(unsafe_code)]

use crate::core::sha256::sha256;

/// Magic do frame (`AES0`).
pub const SNAPSHOT_MAGIC: [u8; 4] = *b"AES0";
/// Versão do contrato.
pub const SNAPSHOT_VERSION: u16 = 1;
/// Tamanho fixo do frame.
pub const SNAPSHOT_BYTES: usize = 80;
/// Bytes cobertos pelo CRC.
pub const SNAPSHOT_CRC_SPAN: usize = 76;
/// Offset do digest.
const DIGEST_OFFSET: usize = 40;
/// Escada de autoridade publicada (`96, 120, 128, 200`).
pub const SNAPSHOT_AUTH_TIERS: [u8; 4] = [96, 120, 128, 200];

/// CRC-32 IEEE (idêntico ao do `state_bridge`, sem tabela).
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Estado S0 congelado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct S0Snapshot {
    /// Contador monotônico de quadros.
    pub tick: u64,
    /// Parâmetro de ordem `R ∈ [0,1]`.
    pub r_order: f32,
    /// Energia livre variacional.
    pub free_energy: f32,
    /// Erro de auto-predição do `SelfField`.
    pub self_field_err: f32,
    /// Contradições abertas.
    pub contradictions: u32,
    /// Regime de fluxo (`0..=3`).
    pub flow_regime: u8,
    /// Digest SHA-256 do certificado que sustenta o quadro.
    pub cert_digest: [u8; 32],
}

/// Divergência entre dois snapshots (sem resolução por tempo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divergence {
    /// O snapshot é mais antigo que o anterior: rejeitar, não sobrescrever.
    OlderTick,
    /// Mesmo `tick`, conteúdo diferente: contradição tipada (não é LWW).
    SameTickDifferentDigest,
}

impl S0Snapshot {
    /// Snapshot zerado no `tick` dado.
    pub fn at(tick: u64) -> Self {
        Self {
            tick,
            r_order: 0.0,
            free_energy: 0.0,
            self_field_err: 0.0,
            contradictions: 0,
            flow_regime: 0,
            cert_digest: [0u8; 32],
        }
    }

    /// Corpo canônico (sem o CRC): 76 bytes.
    pub fn body(&self) -> [u8; SNAPSHOT_CRC_SPAN] {
        let mut buf = [0u8; SNAPSHOT_CRC_SPAN];
        buf[0..4].copy_from_slice(&SNAPSHOT_MAGIC);
        buf[4..6].copy_from_slice(&SNAPSHOT_VERSION.to_le_bytes());
        buf[6..8].copy_from_slice(&(SNAPSHOT_BYTES as u16).to_le_bytes());
        buf[8..16].copy_from_slice(&self.tick.to_le_bytes());
        buf[16..20].copy_from_slice(&self.r_order.to_le_bytes());
        buf[20..24].copy_from_slice(&self.free_energy.to_le_bytes());
        buf[24..28].copy_from_slice(&self.self_field_err.to_le_bytes());
        buf[28..32].copy_from_slice(&self.contradictions.to_le_bytes());
        buf[32] = self.flow_regime;
        buf[33..37].copy_from_slice(&SNAPSHOT_AUTH_TIERS);
        buf[DIGEST_OFFSET..DIGEST_OFFSET + 32].copy_from_slice(&self.cert_digest);
        buf
    }

    /// Frame completo de 80 bytes (corpo + CRC).
    pub fn encode(&self) -> [u8; SNAPSHOT_BYTES] {
        let mut buf = [0u8; SNAPSHOT_BYTES];
        buf[..SNAPSHOT_CRC_SPAN].copy_from_slice(&self.body());
        let crc = crc32_ieee(&buf[..SNAPSHOT_CRC_SPAN]);
        buf[SNAPSHOT_CRC_SPAN..].copy_from_slice(&crc.to_le_bytes());
        buf
    }

    /// Decodifica e valida magic, versão, tamanho e CRC.
    pub fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() != SNAPSHOT_BYTES {
            return None;
        }
        if buf[0..4] != SNAPSHOT_MAGIC
            || u16::from_le_bytes([buf[4], buf[5]]) != SNAPSHOT_VERSION
            || u16::from_le_bytes([buf[6], buf[7]]) as usize != SNAPSHOT_BYTES
        {
            return None;
        }
        let want = u32::from_le_bytes([
            buf[SNAPSHOT_CRC_SPAN],
            buf[SNAPSHOT_CRC_SPAN + 1],
            buf[SNAPSHOT_CRC_SPAN + 2],
            buf[SNAPSHOT_CRC_SPAN + 3],
        ]);
        if crc32_ieee(&buf[..SNAPSHOT_CRC_SPAN]) != want {
            return None;
        }
        let f32_at = |o: usize| f32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
        let mut digest = [0u8; 32];
        digest.copy_from_slice(&buf[DIGEST_OFFSET..DIGEST_OFFSET + 32]);
        Some(Self {
            tick: u64::from_le_bytes(buf[8..16].try_into().ok()?),
            r_order: f32_at(16),
            free_energy: f32_at(20),
            self_field_err: f32_at(24),
            contradictions: u32::from_le_bytes(buf[28..32].try_into().ok()?),
            flow_regime: buf[32],
            cert_digest: digest,
        })
    }

    /// Digest SHA-256 do corpo canônico (inclui `cert_digest`).
    pub fn content_digest(&self) -> [u8; 32] {
        sha256(&self.body())
    }

    /// Comparação com o snapshot anterior. `None` = aceitar; `Some` = divergência
    /// tipada que o chamador registra (nunca resolve por `tick` mais novo).
    pub fn reconcile(&self, prev: &Self) -> Option<Divergence> {
        if self.tick < prev.tick {
            return Some(Divergence::OlderTick);
        }
        if self.tick == prev.tick && self.content_digest() != prev.content_digest() {
            return Some(Divergence::SameTickDifferentDigest);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> S0Snapshot {
        S0Snapshot {
            tick: 42,
            r_order: 0.87,
            free_energy: 0.041,
            self_field_err: 0.12,
            contradictions: 2,
            flow_regime: 1,
            cert_digest: [7u8; 32],
        }
    }

    #[test]
    fn roundtrip_e_crc() {
        let s = sample();
        let buf = s.encode();
        assert_eq!(buf.len(), SNAPSHOT_BYTES);
        assert_eq!(S0Snapshot::decode(&buf), Some(s));
        let mut bad = buf;
        bad[20] ^= 0x10;
        assert_eq!(S0Snapshot::decode(&bad), None);
        assert_eq!(S0Snapshot::decode(&buf[..79]), None);
    }

    #[test]
    fn divergencia_nao_e_lww() {
        let mut a = sample();
        let mut b = a;
        b.tick = a.tick - 1;
        assert_eq!(b.reconcile(&a), Some(Divergence::OlderTick));
        let mut c = a;
        c.r_order = 0.5;
        assert_eq!(c.reconcile(&a), Some(Divergence::SameTickDifferentDigest));
        a.tick += 1;
        assert_eq!(a.reconcile(&sample()), None);
    }
}
