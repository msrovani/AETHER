//! Consumidor do contrato `S0Snapshot v1` (`AES0`) — Onda 3C.
//!
//! O repositório `NIXAIOS` (`nosd`) reside **fora** deste workspace; o contrato
//! entre os dois é o frame binário canônico de **80 bytes** publicado pelo
//! `aether-governor`/`aether-daemon` (`src/core/s0_snapshot.rs` no
//! `aether_engine`). Este módulo é o leitor/validador **dentro** do
//! `aether-decision`, pronto para ser consumido pelo `CapGate` do `nosd`:
//!
//! 1. lê os 80 B canônicos e valida magic `AES0`, versão, tamanho e **CRC-32
//!    IEEE**;
//! 2. aplica [`S0Frame::reconcile`] **sem LWW** (`OlderTick` rejeita;
//!    `SameTickDifferentDigest` é contradição tipada);
//! 3. traduz `(flow_regime, contradictions, self_field_err, auth_tiers)` em
//!    uma decisão de admissão tipada [`Admission`]:
//!    `Allow | Throttle | Quarantine | RequireHitl`.
//!
//! Sem dependência nova: CRC-32 e SHA-256 são implementados aqui (~100 linhas),
//! idênticos em resultado ao `aether_engine` (vetores de teste canônicos).
//!
//! # Regras de admissão (fail-closed)
//!
//! | Sinal | Decisão |
//! |---|---|
//! | frame válido, regime 0–1, zero contradições, erro de auto-predição baixo | `Allow` |
//! | erro de auto-predição médio (≥ `THROTTLE_ERR`) ou 1 contradição | `Throttle` |
//! | regime crítico (`3`), ou ≥ 2 contradições, ou erro alto (≥ `QUARANTINE_ERR`) | `Quarantine` |
//! | `SameTickDifferentDigest` entre réplicas (contradição sem LWW) | `RequireHitl` |
//!
//! Frame inválido (CRC/magic/versão) **não é silenciado**: [`read_s0_frame`]
//! devolve `Err` e o chamador fecha (`deny-default`).

use std::path::Path;

/// Magic do frame (`AES0`).
pub const SNAPSHOT_MAGIC: [u8; 4] = *b"AES0";
/// Versão do contrato aceita por este leitor.
pub const SNAPSHOT_VERSION: u16 = 1;
/// Tamanho fixo do frame.
pub const SNAPSHOT_BYTES: usize = 80;
/// Bytes cobertos pelo CRC.
const CRC_SPAN: usize = 76;
/// Offset do digest do certificado.
const DIGEST_OFFSET: usize = 40;

/// Erro de auto-predição que começa a throttle.
pub const THROTTLE_ERR: f32 = 0.25;
/// Erro de auto-predição que sanciona quarentena.
pub const QUARANTINE_ERR: f32 = 0.50;

/// Erros do leitor do contrato (nenhum panic; `deny-default`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum S0ReadError {
    /// I/O do SO.
    Io(String),
    /// Tamanho errado.
    BadSize(usize),
    /// Magic/version/bytes divergentes do contrato.
    BadHeader,
    /// CRC-32 não confere.
    BadCrc,
}

impl std::fmt::Display for S0ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "s0 io: {e}"),
            Self::BadSize(n) => write!(f, "s0: tamanho {n} != {SNAPSHOT_BYTES}"),
            Self::BadHeader => write!(f, "s0: magic/versão/bytes inválidos"),
            Self::BadCrc => write!(f, "s0: CRC-32 não confere"),
        }
    }
}

/// CRC-32 IEEE (idêntico ao `aether_engine::core::s0_snapshot::crc32_ieee`).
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

/// SHA-256 mínimo (idêntico em resultado ao `core::sha256::sha256`).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = [0u32; 8];
    h.copy_from_slice(&[
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ]);
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        // Escala de mensagem: `w[i] = σ₁(w[i−2]) + w[i−7] + σ₀(w[i−15]) + w[i−16]`.
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let k: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

/// Divergência entre dois frames (espelha `Divergence` do produtor).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divergence {
    /// Tick retrocedido: rejeitar, não sobrescrever.
    OlderTick,
    /// Mesmo tick, digest diferente: contradição tipada (sem LWW).
    SameTickDifferentDigest,
}

/// Frame `AES0` decodificado e validado (CRC + digest).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct S0Frame {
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
    /// Digest do corpo canônico (76 B) — identidade do conteúdo.
    pub content_digest: [u8; 32],
}

impl S0Frame {
    /// Decodifica e valida 80 B (magic, versão, tamanho, CRC, digest).
    pub fn decode(buf: &[u8]) -> Result<Self, S0ReadError> {
        if buf.len() != SNAPSHOT_BYTES {
            return Err(S0ReadError::BadSize(buf.len()));
        }
        if buf[0..4] != SNAPSHOT_MAGIC
            || u16::from_le_bytes([buf[4], buf[5]]) != SNAPSHOT_VERSION
            || u16::from_le_bytes([buf[6], buf[7]]) as usize != SNAPSHOT_BYTES
        {
            return Err(S0ReadError::BadHeader);
        }
        let want = u32::from_le_bytes([
            buf[CRC_SPAN],
            buf[CRC_SPAN + 1],
            buf[CRC_SPAN + 2],
            buf[CRC_SPAN + 3],
        ]);
        if crc32_ieee(&buf[..CRC_SPAN]) != want {
            return Err(S0ReadError::BadCrc);
        }
        let f32_at = |o: usize| f32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
        let mut cert_digest = [0u8; 32];
        cert_digest.copy_from_slice(&buf[DIGEST_OFFSET..DIGEST_OFFSET + 32]);
        let content_digest = sha256(&buf[..CRC_SPAN]);
        Ok(Self {
            tick: u64::from_le_bytes(buf[8..16].try_into().expect("8 bytes fixos")),
            r_order: f32_at(16),
            free_energy: f32_at(20),
            self_field_err: f32_at(24),
            contradictions: u32::from_le_bytes(buf[28..32].try_into().expect("4 bytes fixos")),
            flow_regime: buf[32],
            cert_digest,
            content_digest,
        })
    }

    /// Compara com o frame anterior. `None` = aceitar; `Some` = divergência
    /// tipada (nunca resolve por tempo — sem LWW).
    pub fn reconcile(&self, prev: &Self) -> Option<Divergence> {
        if self.tick < prev.tick {
            return Some(Divergence::OlderTick);
        }
        if self.tick == prev.tick && self.content_digest != prev.content_digest {
            return Some(Divergence::SameTickDifferentDigest);
        }
        None
    }

    /// Decisão de admissão tipada para o `CapGate` do `nosd`.
    ///
    /// `hitl` entra quando há contradição entre réplicas
    /// (`SameTickDifferentDigest`): sancionar é humano.
    pub fn admit(&self, divergence: Option<Divergence>) -> Admission {
        if divergence == Some(Divergence::SameTickDifferentDigest) {
            return Admission::RequireHitl;
        }
        // Auditoria 2026-11-30: `OlderTick` é quarentena, nunca `Allow`.
        // `jarbas_system0` já fazia isso; o consumidor da crate divergia.
        if divergence == Some(Divergence::OlderTick) {
            return Admission::Quarantine;
        }
        let err = if self.self_field_err.is_finite() {
            self.self_field_err.max(0.0)
        } else {
            f32::INFINITY // não-finito é o pior caso possível
        };
        let clean = self.r_order.is_finite() && self.free_energy.is_finite();
        if !clean || self.flow_regime >= 3 || self.contradictions >= 2 || err >= QUARANTINE_ERR {
            return Admission::Quarantine;
        }
        if self.contradictions >= 1 || err >= THROTTLE_ERR {
            return Admission::Throttle;
        }
        Admission::Allow
    }
}

/// Lê e valida o frame do caminho (80 B + CRC + digest).
pub fn read_s0_frame(path: &Path) -> Result<S0Frame, S0ReadError> {
    let raw = std::fs::read(path).map_err(|e| S0ReadError::Io(e.to_string()))?;
    S0Frame::decode(&raw)
}

/// Decisão de admissão/contenção tipada (`nosd`/`CapGate`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    /// Contrato saudável: fluxo permitido.
    Allow,
    /// Sinal de degradação: reduza cadência/orçamento.
    Throttle,
    /// Regime crítico ou erro alto: contenha, não confie no organismo.
    Quarantine,
    /// Contradição entre réplicas no mesmo tick: só humano resolve.
    RequireHitl,
}

impl Admission {
    /// Rótulo estável (log/telemetria).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Throttle => "throttle",
            Self::Quarantine => "quarantine",
            Self::RequireHitl => "require_hitl",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frame de teste com os mesmos offsets do produtor (`aether_engine`).
    fn frame_bytes(
        tick: u64,
        r_order: f32,
        free_energy: f32,
        self_field_err: f32,
        contradictions: u32,
        flow_regime: u8,
    ) -> [u8; 80] {
        let mut b = [0u8; 80];
        b[0..4].copy_from_slice(&SNAPSHOT_MAGIC);
        b[4..6].copy_from_slice(&SNAPSHOT_VERSION.to_le_bytes());
        b[6..8].copy_from_slice(&(SNAPSHOT_BYTES as u16).to_le_bytes());
        b[8..16].copy_from_slice(&tick.to_le_bytes());
        b[16..20].copy_from_slice(&r_order.to_le_bytes());
        b[20..24].copy_from_slice(&free_energy.to_le_bytes());
        b[24..28].copy_from_slice(&self_field_err.to_le_bytes());
        b[28..32].copy_from_slice(&contradictions.to_le_bytes());
        b[32] = flow_regime;
        b[33..37].copy_from_slice(&[96, 120, 128, 200]);
        for (i, byte) in b.iter_mut().enumerate().take(76).skip(37) {
            *byte = (i as u8).wrapping_mul(7); // corpo com conteúdo
        }
        let crc = crc32_ieee(&b[..CRC_SPAN]);
        b[76..80].copy_from_slice(&crc.to_le_bytes());
        b
    }

    #[test]
    fn sha256_vetor_canonico() {
        let hex = |d: [u8; 32]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(
            hex(sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn crc32_vetor_canonico() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn decode_valida_e_rejeita_corrupcao() {
        let b = frame_bytes(42, 0.87, 0.041, 0.12, 2, 1);
        let f = S0Frame::decode(&b).expect("frame válido");
        assert_eq!(f.tick, 42);
        assert_eq!(f.contradictions, 2);
        assert_eq!(f.flow_regime, 1);
        assert_eq!(f.content_digest, sha256(&b[..CRC_SPAN]));
        let mut bad = b;
        bad[20] ^= 0x10;
        assert_eq!(S0Frame::decode(&bad), Err(S0ReadError::BadCrc));
        assert_eq!(S0Frame::decode(&b[..79]), Err(S0ReadError::BadSize(79)));
        let mut hdr = b;
        hdr[0] = b'X';
        assert_eq!(S0Frame::decode(&hdr), Err(S0ReadError::BadHeader));
    }

    #[test]
    fn admissao_tipada_e_fail_closed() {
        let sano = S0Frame::decode(&frame_bytes(1, 0.9, 0.02, 0.05, 0, 0)).expect("sano");
        assert_eq!(sano.admit(None), Admission::Allow);
        let degradado =
            S0Frame::decode(&frame_bytes(2, 0.5, 0.2, THROTTLE_ERR, 0, 2)).expect("degradado");
        assert_eq!(degradado.admit(None), Admission::Throttle);
        let critico = S0Frame::decode(&frame_bytes(3, 0.1, 0.9, 0.7, 5, 3)).expect("critico");
        assert_eq!(critico.admit(None), Admission::Quarantine);
        let divergente =
            S0Frame::decode(&frame_bytes(4, 0.9, 0.02, 0.05, 0, 1)).expect("divergente");
        assert_eq!(
            divergente.admit(Some(Divergence::SameTickDifferentDigest)),
            Admission::RequireHitl
        );
        // Entrada não-finita é o pior caso (quarentena), nunca allow.
        let louco = S0Frame::decode(&frame_bytes(5, f32::NAN, 0.0, 0.0, 0, 0)).expect("louco");
        assert_eq!(louco.admit(None), Admission::Quarantine);
    }

    #[test]
    fn reconcile_sem_lww() {
        let a = S0Frame::decode(&frame_bytes(10, 0.9, 0.0, 0.0, 0, 1)).expect("a");
        let antigo = S0Frame::decode(&frame_bytes(9, 0.9, 0.0, 0.0, 0, 1)).expect("antigo");
        assert_eq!(antigo.reconcile(&a), Some(Divergence::OlderTick));
        assert_eq!(
            antigo.admit(Some(Divergence::OlderTick)),
            Admission::Quarantine,
            "tick antigo nunca é Allow"
        );
        // Mesmo tick, digest diferente: mudo o corpo **e** re-CRC (o produtor
        // teria feito o mesmo; só o conteúdo muda).
        let mut corpo = frame_bytes(10, 0.9, 0.0, 0.0, 0, 1);
        corpo[16..20].copy_from_slice(&0.5f32.to_le_bytes());
        let crc = crc32_ieee(&corpo[..CRC_SPAN]);
        corpo[76..80].copy_from_slice(&crc.to_le_bytes());
        let b = S0Frame::decode(&corpo).expect("b");
        assert_eq!(b.reconcile(&a), Some(Divergence::SameTickDifferentDigest));
        let futuro = S0Frame::decode(&frame_bytes(11, 0.9, 0.0, 0.0, 0, 1)).expect("futuro");
        assert_eq!(futuro.reconcile(&a), None);
    }

    #[test]
    fn leitor_de_arquivo_reporta_io() {
        let p = std::path::Path::new("nao/existe/aether_s0.bin");
        assert!(matches!(read_s0_frame(p), Err(S0ReadError::Io(_))));
    }
}
