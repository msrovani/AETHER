//! Gate do fim da frente C: segmentação adaptativa e escala por mitose.
//!
//! 1. chunk fixo longo falha a decodificação; a segmentação por taxa de
//!    reconstrução mantém todo segmento decodificável;
//! 2. um stream longo é particionado pelos descritores de mitose e cada
//!    partição decodifica exata (escala sem perder bytes).

#![cfg(feature = "agent")]

use aether_engine::agent::byte_phase::BytePhaseCodec;
use aether_engine::core::knowledge_bridge_f1::ScopeId;
use aether_engine::core::phase_language::D;
use aether_engine::platform::mitosis::{plan, supervise, MitosisInput};

fn pseudo_bytes(n: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (32 + (x % 90)) as u8
        })
        .collect()
}

#[test]
fn segmenta_para_manter_decodificacao() {
    let codec = BytePhaseCodec::new(0xB17E);
    let data = pseudo_bytes(48, 0x1234);
    let fixed_err: f32 = data
        .chunks(20)
        .map(|chunk| codec.window_error(chunk))
        .sum::<f32>()
        / data.chunks(20).count() as f32;
    assert!(fixed_err > 0.0, "chunk fixo de 20 deveria falhar");

    let mut bounds = [0usize; 64];
    let n = codec.segment_into(&data, 2, 8, 0.0, &mut bounds);
    let mut start = 0usize;
    let mut max_err = 0.0f32;
    for &end in bounds.iter().take(n) {
        assert!(end > start && end - start <= 8, "segmento {start}..{end}");
        max_err = max_err.max(codec.window_error(&data[start..end]));
        start = end;
    }
    assert_eq!(start, data.len(), "nem todos os bytes foram cobertos");
    assert_eq!(
        max_err, 0.0,
        "segmento acima do cap deveria decodificar exato"
    );
}

#[test]
fn mitose_particiona_o_stream_sem_perda() {
    let codec = BytePhaseCodec::new(0xB17E);
    let data = pseudo_bytes(200, 0x99);
    let hot = MitosisInput {
        working_bytes: 4_000_000,
        coupling_density: 0.9,
        facts: data.len(),
        shards: 24,
        local_order: 0.9,
    };
    let shards = supervise(&plan(hot), ScopeId::new(1, 0, 1), data.len());
    assert!(shards.len() >= 2, "deveria particionar");
    assert_eq!(
        shards.iter().map(|s| s.facts).sum::<usize>(),
        data.len(),
        "partição perdeu bytes"
    );
    let mut offset = 0usize;
    for shard in &shards {
        let slice = &data[offset..offset + shard.facts];
        // Dentro de cada shard, a segmentação adaptativa mantém janelas
        // decodificáveis: mitose escala, segmentação garante reconstrução.
        let mut bounds = [0usize; 256];
        let n = codec.segment_into(slice, 2, 8, 0.0, &mut bounds);
        let mut start = 0usize;
        for &end in bounds.iter().take(n) {
            let mut state = [0u16; D];
            codec.encode(&slice[start..end], &mut state);
            let mut out = vec![0u8; end - start];
            codec.decode(&state, end - start, &mut out);
            assert_eq!(out, slice[start..end], "shard não decodifica");
            start = end;
        }
        assert_eq!(start, slice.len(), "shard não coberto");
        offset += shard.facts;
    }
}
