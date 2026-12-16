//! Gate da frente C (semente): bytes ↔ fases sem vocabulário.

#![cfg(feature = "agent")]

use aether_engine::agent::byte_phase::{BytePhaseCodec, MAX_WINDOW};
use aether_engine::core::phase_language::D;

#[test]
fn codifica_e_decodifica_bytes_sem_vocabulario() {
    let codec = BytePhaseCodec::new(0xB17E);
    for text in ["AETHER", "fase", "0.9.5"] {
        let data = text.as_bytes();
        let mut state = [0u16; D];
        let n = codec.encode(data, &mut state);
        assert_eq!(n, data.len());
        let mut out = vec![0u8; n];
        codec.decode(&state, n, &mut out);
        assert_eq!(out, data, "{text}");
    }
}

#[test]
fn janela_e_limitada_e_similaridade_reflete_prefixo() {
    let codec = BytePhaseCodec::new(0xB17E);
    let big = vec![b'x'; 100];
    let mut state = [0u16; D];
    assert_eq!(codec.encode(&big, &mut state), MAX_WINDOW);

    let (mut a, mut b, mut c) = ([0u16; D], [0u16; D], [0u16; D]);
    codec.encode(b"AETHER", &mut a);
    codec.encode(b"AETH", &mut b);
    codec.encode(b"ZZZZZZ", &mut c);
    assert!(
        codec.similarity(&a, &b) > codec.similarity(&a, &c),
        "prefixo comum deveria aproximar"
    );
}
