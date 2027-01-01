//! Lógica pura do seqlock do `SharedFrame` (sem `unsafe`, testável sob Miri).
//!
//! O mapeamento de memória compartilhada vive em [`super::s0_mmap`]; aqui só
//! há operações com `AtomicU64` sobre palavras alinhadas. O publicador escreve
//! a sequência ímpar, as palavras de dados com `Relaxed` e a sequência par com
//! `Release`; o leitor pareia os `Acquire` de entrada/saída e descarta qualquer
//! leitura cuja sequência mude ou esteja ímpar/zero.

use std::sync::atomic::{AtomicU64, Ordering};

/// Tentativas por leitura antes de devolver `ok = false`.
pub(super) const READ_ATTEMPTS: u32 = 4;

/// Resultado de uma leitura com contagem de conflitos internos.
pub(super) struct ReadOutcome {
    pub(super) ok: bool,
    /// Quantas tentativas detectaram sequência ímpar/zero ou mudança.
    pub(super) retries: u32,
}

/// Publica `frame` em `data` sob o seqlock `seq`.
///
/// Invariantes: `data.len() * 8 == frame.len()` e `seq` começa em 0 (par).
pub(super) fn publish(seq: &AtomicU64, data: &[AtomicU64], frame: &[u8]) {
    assert_eq!(data.len() * 8, frame.len(), "seqlock: palavras vs frame");
    seq.fetch_add(1, Ordering::AcqRel);
    for (i, slot) in data.iter().enumerate() {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&frame[i * 8..i * 8 + 8]);
        slot.store(u64::from_ne_bytes(bytes), Ordering::Relaxed);
    }
    seq.fetch_add(1, Ordering::Release);
}

/// Lê um frame estável em `out`; devolve `ok = false` se não estabilizar em
/// [`READ_ATTEMPTS`]. Quando `ok` é `false`, o conteúdo de `out` é descartado
/// pelo chamador (pode conter leitura rasgada).
pub(super) fn read(seq: &AtomicU64, data: &[AtomicU64], out: &mut [u8]) -> ReadOutcome {
    assert_eq!(data.len() * 8, out.len(), "seqlock: palavras vs saída");
    let mut retries = 0u32;
    for _ in 0..READ_ATTEMPTS {
        let before = seq.load(Ordering::Acquire);
        if before == 0 || before & 1 != 0 {
            retries += 1;
            continue;
        }
        for (i, slot) in data.iter().enumerate() {
            let word = slot.load(Ordering::Relaxed).to_ne_bytes();
            out[i * 8..i * 8 + 8].copy_from_slice(&word);
        }
        if seq.load(Ordering::Acquire) == before {
            return ReadOutcome { ok: true, retries };
        }
        retries += 1;
    }
    ReadOutcome { ok: false, retries }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    const WORDS: usize = 14;
    const BYTES: usize = WORDS * 8;

    #[test]
    fn roundtrip_e_paridade() {
        let seq = AtomicU64::new(0);
        let data: Vec<AtomicU64> = (0..WORDS).map(|_| AtomicU64::new(0)).collect();
        let mut frame = [0u8; BYTES];
        for (i, b) in frame.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(37) ^ 0xa5;
        }
        let mut out = [0u8; BYTES];
        assert!(!read(&seq, &data, &mut out).ok, "seq=0 não é frame");
        publish(&seq, &data, &frame);
        assert_eq!(seq.load(Ordering::Acquire), 2);
        assert!(read(&seq, &data, &mut out).ok);
        assert_eq!(out, frame);
        // Novo publish nunca reinicia a sequência.
        publish(&seq, &data, &frame);
        assert_eq!(seq.load(Ordering::Acquire), 4);
        assert!(read(&seq, &data, &mut out).ok);
    }

    #[test]
    fn sequencia_impar_falha_em_quatro_tentativas() {
        let seq = AtomicU64::new(1);
        let data: Vec<AtomicU64> = (0..WORDS).map(|_| AtomicU64::new(0)).collect();
        let mut out = [0u8; BYTES];
        let r = read(&seq, &data, &mut out);
        assert!(!r.ok);
        assert_eq!(r.retries, READ_ATTEMPTS);
    }

    #[test]
    fn leitor_concorrente_nunca_ve_frame_rasgado() {
        let seq = Arc::new(AtomicU64::new(0));
        let data: Arc<Vec<AtomicU64>> = Arc::new((0..WORDS).map(|_| AtomicU64::new(0)).collect());
        let frame_a = [0x11u8; BYTES];
        let mut frame_b = [0x22u8; BYTES];
        for (i, b) in frame_b.iter_mut().enumerate() {
            *b = (i as u8).wrapping_add(0x80);
        }
        let done = Arc::new(AtomicBool::new(false));
        let writer = {
            let seq = Arc::clone(&seq);
            let data = Arc::clone(&data);
            let done = Arc::clone(&done);
            let iterations = if cfg!(miri) { 64 } else { 20_000 };
            std::thread::spawn(move || {
                for i in 0..iterations {
                    if i % 2 == 0 {
                        publish(&seq, &data, &frame_a);
                    } else {
                        publish(&seq, &data, &frame_b);
                    }
                    // Cede o escalonador periodicamente para que o leitor
                    // concorrente tenha progresso garantido sob carga paralela.
                    if i % 64 == 0 {
                        std::thread::yield_now();
                    }
                }
                done.store(true, Ordering::Release);
            })
        };
        let mut reads = 0usize;
        let mut out = [0u8; BYTES];
        while !done.load(Ordering::Acquire) {
            let r = read(&seq, &data, &mut out);
            if r.ok {
                assert!(out == frame_a || out == frame_b, "frame rasgado aceito");
                reads += 1;
            }
        }
        writer.join().expect("writer");
        assert!(read(&seq, &data, &mut out).ok);
        assert!(out == frame_a || out == frame_b);
        // Sob Miri o escalonamento pode não render nenhuma leitura; o caminho
        // nativo exige progresso real do leitor.
        if !cfg!(miri) {
            assert!(reads > 0, "leitor não observou frame estável");
        }
    }
}
