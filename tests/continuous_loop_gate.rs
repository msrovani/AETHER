//! Gate do item 1: laço contínuo A→B→C com certificado composto
//! (atrator esperado + margem + re-decodificação exata dos bytes).

#![cfg(feature = "agent")]

use aether_engine::agent::byte_phase::BytePhaseCodec;
use aether_engine::agent::continuous_loop::ContinuousLoop;
use aether_engine::core::phase_language::D;
use aether_engine::quasi_qi::m5_dense::SHOP_DIM;

const SOURCES: [&[u8]; 4] = [b"AETHER", b"fase", b"0.9.7", b"gato"];

fn encode(codec: &BytePhaseCodec, data: &[u8]) -> [f32; SHOP_DIM] {
    let mut phases = [0u16; D];
    codec.encode(data, &mut phases);
    BytePhaseCodec::phases_to_radians(&phases)
}

fn noisy(base: &[f32; SHOP_DIM], amplitude: f32, seed: u64) -> [f32; SHOP_DIM] {
    let mut x = seed | 1;
    std::array::from_fn(|j| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        base[j] + ((x >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * amplitude
    })
}

#[test]
fn certifica_atrator_e_bytes() {
    let codec = BytePhaseCodec::new(0xB17E);
    let patterns: Vec<[f32; SHOP_DIM]> = SOURCES.iter().map(|s| encode(&codec, s)).collect();
    let expected = 2usize;
    let runner = ContinuousLoop::new(
        patterns.clone(),
        codec,
        expected,
        SOURCES[expected].to_vec(),
    )
    .expect("laco");
    let cue = noisy(&patterns[expected], 0.4, 7);
    let trace = runner.run(&cue);
    assert!(trace.latent.certified, "{trace:?}");
    assert!(trace.decoded_ok);
    assert_eq!(&trace.decoded[..trace.len], SOURCES[expected]);
    assert_eq!(trace, runner.run(&cue), "deterministico");
}

#[test]
fn recusa_atrator_espurio() {
    let codec = BytePhaseCodec::new(0xB17E);
    let patterns: Vec<[f32; SHOP_DIM]> = SOURCES.iter().map(|s| encode(&codec, s)).collect();
    // Espera o padrão 2, mas a pista é o padrão 0: nem o atrator nem os bytes
    // correspondem, então o certificado recusa.
    let runner =
        ContinuousLoop::new(patterns.clone(), codec, 2, SOURCES[2].to_vec()).expect("laco");
    let trace = runner.run(&patterns[0]);
    assert!(
        !trace.latent.certified,
        "aceitou atrator espurio: {trace:?}"
    );
}
