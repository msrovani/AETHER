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
//! | 37 | 1 | `niche_role` (`0..=2`) | u8 |
//! | 38 | 2 | `flags` (bit 0 = `FLAG_DEGRADED_LOCKED`) | u16 |
//! | 40 | 32 | `cert_digest` (SHA-256 do certificado) | `[u8;32]` |
//! | 72 | 4 | reservado (zeros) | — |
//! | 76 | 4 | `crc32` de `[0..76]` | u32 |
//!
//! # Campos carvados do reservado (divergência documentada)
//!
//! A especificação de produto (`S0Snapshot v1` com `flags`/`niche_role`) pedia
//! `flags` em `6..8` e `niche_role` em `33`. Esses offsets **não** estão livres
//! no v1 congelado: `6..8` é o campo auto-descritivo `bytes` (= 80) e `33..37`
//! é a escada de autoridade publicada — mexer neles quebraria os bytes
//! dourados do gate, o governador, o daemon e a borda `api`. Em vez disso os
//! dois campos ocupam **bytes que já eram reservados e zerados**:
//!
//! * `niche_role` no offset 37 (antes `reserved[0]`);
//! * `flags` (u16 LE) nos offsets 38..40 (antes `reserved[1..3]`).
//!
//! Compatibilidade: um publicador antigo (ou um frame com os campos zerados)
//! continua válido e decodifica com `niche_role = 0` / `flags = 0`; o tamanho,
//! o magic, o CRC e o `content_digest` (76 bytes de corpo) não mudaram, então
//! `version` permanece `1`.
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
/// Offset do papel ecológico (carvado de `reserved[0]`).
pub const NICHE_ROLE_OFFSET: usize = 37;
/// Offset dos flags (u16 LE, carvado de `reserved[1..3]`).
pub const FLAGS_OFFSET: usize = 38;
/// Escada de autoridade publicada (`96, 120, 128, 200`).
pub const SNAPSHOT_AUTH_TIERS: [u8; 4] = [96, 120, 128, 200];
/// Bit 0 de [`S0Snapshot::flags`]: o latch de degradação está travado.
pub const FLAG_DEGRADED_LOCKED: u16 = 0b0000_0001;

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

/// Motivo tipado de rejeição de um frame (`from_le_bytes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    /// Buffer com tamanho diferente de [`SNAPSHOT_BYTES`].
    ShortBuffer {
        /// Tamanho recebido.
        len: usize,
    },
    /// Magic diferente de `AES0`.
    Magic {
        /// Magic recebido.
        found: [u8; 4],
    },
    /// Versão de contrato desconhecida.
    Version {
        /// Versão recebida.
        found: u16,
    },
    /// Campo auto-descritivo `bytes` divergente.
    Length {
        /// Valor recebido.
        found: u16,
    },
    /// CRC-32 IEEE não confere (corrupção ou truncamento).
    Crc {
        /// CRC calculado sobre `[0..76]`.
        expected: u32,
        /// CRC gravado no frame.
        found: u32,
    },
    /// Escada de autoridade fora do contrato (`96 < 120 < 128 < 200`).
    AuthLadder {
        /// Escada recebida.
        found: [u8; 4],
    },
    /// Papel ecológico fora de `0..=2` (`Sentinel`/`Architect`/`Regulator`).
    NicheRole {
        /// Byte recebido.
        found: u8,
    },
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
    /// Papel ecológico (`0 = Sentinel`, `1 = Architect`, `2 = Regulator`).
    pub niche_role: u8,
    /// Flags de estado (bit 0 = [`FLAG_DEGRADED_LOCKED`]).
    pub flags: u16,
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

fn u16_at(buf: &[u8; SNAPSHOT_BYTES], o: usize) -> u16 {
    u16::from_le_bytes([buf[o], buf[o + 1]])
}

fn u32_at(buf: &[u8; SNAPSHOT_BYTES], o: usize) -> u32 {
    u32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]])
}

fn u64_at(buf: &[u8; SNAPSHOT_BYTES], o: usize) -> u64 {
    u64::from_le_bytes([
        buf[o],
        buf[o + 1],
        buf[o + 2],
        buf[o + 3],
        buf[o + 4],
        buf[o + 5],
        buf[o + 6],
        buf[o + 7],
    ])
}

fn f32_at(buf: &[u8; SNAPSHOT_BYTES], o: usize) -> f32 {
    f32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]])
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
            niche_role: 0,
            flags: 0,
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
        buf[NICHE_ROLE_OFFSET] = self.niche_role;
        buf[FLAGS_OFFSET..FLAGS_OFFSET + 2].copy_from_slice(&self.flags.to_le_bytes());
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

    /// Decodifica um frame de tamanho exato, com o motivo tipado da rejeição.
    ///
    /// Valida, nesta ordem: magic, versão, `bytes`, CRC-32 IEEE do corpo,
    /// escada de autoridade publicada e `niche_role` (`0..=2`). Zero alocação.
    pub fn from_le_bytes(buf: &[u8; SNAPSHOT_BYTES]) -> Result<Self, SnapshotError> {
        if buf[0..4] != SNAPSHOT_MAGIC {
            return Err(SnapshotError::Magic {
                found: [buf[0], buf[1], buf[2], buf[3]],
            });
        }
        let version = u16_at(buf, 4);
        if version != SNAPSHOT_VERSION {
            return Err(SnapshotError::Version { found: version });
        }
        let declared = u16_at(buf, 6);
        if declared as usize != SNAPSHOT_BYTES {
            return Err(SnapshotError::Length { found: declared });
        }
        let expected = crc32_ieee(&buf[..SNAPSHOT_CRC_SPAN]);
        let found = u32_at(buf, SNAPSHOT_CRC_SPAN);
        if expected != found {
            return Err(SnapshotError::Crc { expected, found });
        }
        let mut tiers = [0u8; 4];
        tiers.copy_from_slice(&buf[33..37]);
        if tiers != SNAPSHOT_AUTH_TIERS {
            return Err(SnapshotError::AuthLadder { found: tiers });
        }
        let niche_role = buf[NICHE_ROLE_OFFSET];
        if niche_role > 2 {
            return Err(SnapshotError::NicheRole { found: niche_role });
        }
        let mut digest = [0u8; 32];
        digest.copy_from_slice(&buf[DIGEST_OFFSET..DIGEST_OFFSET + 32]);
        Ok(Self {
            tick: u64_at(buf, 8),
            r_order: f32_at(buf, 16),
            free_energy: f32_at(buf, 20),
            self_field_err: f32_at(buf, 24),
            contradictions: u32_at(buf, 28),
            flow_regime: buf[32],
            niche_role,
            flags: u16_at(buf, FLAGS_OFFSET),
            cert_digest: digest,
        })
    }

    /// Decodifica e valida magic, versão, tamanho e CRC.
    ///
    /// Wrapper de [`S0Snapshot::from_le_bytes`] para chamadores que só querem
    /// "válido ou não" (borda `api`, ponte de estado).
    pub fn decode(buf: &[u8]) -> Option<Self> {
        let exact: &[u8; SNAPSHOT_BYTES] = buf.try_into().ok()?;
        Self::from_le_bytes(exact).ok()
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
            niche_role: 0,
            flags: 0,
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
    fn campos_do_reservado_sobrevivem_ao_roundtrip() {
        let mut s = sample();
        s.niche_role = 2;
        s.flags = FLAG_DEGRADED_LOCKED;
        let buf = s.encode();
        assert_eq!(buf[NICHE_ROLE_OFFSET], 2);
        assert_eq!(u16_at(&buf, FLAGS_OFFSET), FLAG_DEGRADED_LOCKED);
        let back = S0Snapshot::from_le_bytes(&buf).expect("frame valido");
        assert_eq!(back, s);
        assert_ne!(back.content_digest(), sample().content_digest());
    }

    #[test]
    fn from_le_bytes_rejeita_com_motivo_tipado() {
        let buf = sample().encode();
        let mut bad = buf;
        bad[0] = b'X';
        assert_eq!(
            S0Snapshot::from_le_bytes(&bad),
            Err(SnapshotError::Magic { found: *b"XES0" })
        );
        let mut bad = buf;
        bad[4] = 2;
        assert_eq!(
            S0Snapshot::from_le_bytes(&bad),
            Err(SnapshotError::Version { found: 2 })
        );
        let mut bad = buf;
        bad[6] = 79;
        assert_eq!(
            S0Snapshot::from_le_bytes(&bad),
            Err(SnapshotError::Length { found: 79 })
        );
        let mut bad = buf;
        bad[24] ^= 0x08;
        assert!(matches!(
            S0Snapshot::from_le_bytes(&bad),
            Err(SnapshotError::Crc { .. })
        ));
        // Escada de autoridade adulterada (CRC refeito para isolar a regra).
        let mut bad = buf;
        bad[33] = 90;
        let crc = crc32_ieee(&bad[..SNAPSHOT_CRC_SPAN]);
        bad[SNAPSHOT_CRC_SPAN..].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(
            S0Snapshot::from_le_bytes(&bad),
            Err(SnapshotError::AuthLadder {
                found: [90, 120, 128, 200]
            })
        );
        // Papel ecológico inválido (3 não existe).
        let mut bad = buf;
        bad[NICHE_ROLE_OFFSET] = 3;
        let crc = crc32_ieee(&bad[..SNAPSHOT_CRC_SPAN]);
        bad[SNAPSHOT_CRC_SPAN..].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(
            S0Snapshot::from_le_bytes(&bad),
            Err(SnapshotError::NicheRole { found: 3 })
        );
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
