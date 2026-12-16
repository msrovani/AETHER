//! Gate do item 5 (C): segmentação **aprendida** de bytes.
//!
//! O codec de fases usa átomos independentes por `(byte, posição)`: não há
//! estatística entre bytes para aprender, então o objetivo aprendível é a
//! **fronteira de capacidade** (onde a janela deixa de ser invertível), não a
//! fronteira linguística do ByteFlow original. O gate mede o que é real: os
//! segmentos aprendidos decodificam exato no fluxo de avaliação, o treino é
//! determinístico e a segmentação cobre tudo.
//!
//! **NO-GO registrado:** com este codec o aprendido não supera um corte fixo de
//! comprimento igual (ambos saturam em 1,000). O ByteFlow de verdade exige
//! embeddings de byte *aprendidos* (estatística entre bytes), que este caminho
//! de átomos aleatórios não tem. O número fica impresso para comparação.
//!
//! Tentativas de pesos preservadas (medidas neste gate):
//!
//! | `(lr, épocas)` | exatos | segmentos | pesos `[f0..f5]`, bias | leitura |
//! |---|---|---|---|---|
//! | `(0,1, 3)` | 0,667 | 9 | `[1,17, 0, 0, 1,17, −0,12, −0,25]`, −0,25 | sub-dispara (`p≈0,4`) |
//! | `(0,3, 12)` | 1,000 | 31 | `[9,95, 0, 0, 9,95, 0,27, −0,86]`, −0,86 | conservador (corta curto) |
//!
//! `f1`/`f2` ficam em zero: o rótulo depende das metades só pela soma, e o
//! classificador concentra tudo em `f0 + f3` (= peso efetivo no erro do todo).
//!
//! Varredura preservada (48 cenários = 2 pares de seeds × 6 pares
//! `(lr, épocas)` × 4 faixas `min..max`): **0 vitórias** do aprendido sobre o
//! fixo. Empata só no teto (1,000), às vezes com 1 segmento a menos; na faixa
//! intermediária o fixo ganha (ex.: `(0,1, 12)` em `2..12`: 0,727 vs 1,000;
//! `(0,1, 3)` em `2..16`: 0,286 vs 0,750). Nenhum cenário justifica promover
//! o aprendido com este codec.

#![cfg(feature = "agent")]

use aether_engine::agent::byte_flow::LearnedSegmenter;
use aether_engine::agent::byte_phase::BytePhaseCodec;
use aether_engine::core::phase_language::D;

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

fn byte_stream(len: usize, seed: u64) -> Vec<u8> {
    let mut rng = seed | 1;
    (0..len).map(|_| (next(&mut rng) >> 32) as u8).collect()
}

fn decodes_exactly(codec: &BytePhaseCodec, data: &[u8]) -> bool {
    let mut state = [0u16; D];
    codec.encode(data, &mut state);
    let mut out = vec![0u8; data.len()];
    codec.decode(&state, data.len(), &mut out);
    out == data
}

/// Fração de segmentos que decodificam exato.
fn exact_rate(codec: &BytePhaseCodec, data: &[u8], ends: &[usize]) -> f64 {
    let mut start = 0usize;
    let mut ok = 0usize;
    for &end in ends {
        if decodes_exactly(codec, &data[start..end]) {
            ok += 1;
        }
        start = end;
    }
    ok as f64 / ends.len().max(1) as f64
}

#[test]
fn segmentacao_aprendida_decodifica_exato_e_e_deterministica() {
    let codec = BytePhaseCodec::new(0xB17E);
    let train = byte_stream(160, 0x5EED);
    let eval = byte_stream(96, 0xF00D);

    let mut learned = LearnedSegmenter::new(0.3, 12);
    learned.train(&codec, &train);
    let mut bounds = [0usize; 256];
    let n = learned.segment_into(&codec, &eval, 2, 12, &mut bounds);
    let predicted = &bounds[..n];

    // Cobertura total, teto da janela e só a cauda pode ser curta.
    assert_eq!(*predicted.last().expect("segmentos"), eval.len());
    let mut start = 0usize;
    for &end in predicted {
        let len = end - start;
        assert!(len <= 12, "segmento {len}");
        assert!(len >= 2 || end == eval.len(), "segmento {len} curto demais");
        start = end;
    }

    // Basal: mesmo número de segmentos, comprimento fixo, cobertura total.
    let fixed_len = (eval.len() / predicted.len().max(1)).max(2);
    let mut fixed: Vec<usize> = (fixed_len..eval.len()).step_by(fixed_len).collect();
    fixed.push(eval.len());

    let learned_rate = exact_rate(&codec, &eval, predicted);
    let fixed_rate = exact_rate(&codec, &eval, &fixed);
    println!(
        "C aprendida: exatos={learned_rate:.3} ({} segmentos) | fixo {fixed_len}: {fixed_rate:.3} ({} segmentos)",
        predicted.len(),
        fixed.len()
    );
    assert!(
        learned_rate >= 0.9,
        "decodificacao exata aprendida {learned_rate:.3} < 0,9"
    );

    // Determinismo: mesmo treino, mesmos pesos, mesmos cortes.
    let mut again = LearnedSegmenter::new(0.3, 12);
    again.train(&codec, &train);
    assert_eq!(learned.weights(), again.weights());
    assert_eq!(learned.bias(), again.bias());
    let mut bounds2 = [0usize; 256];
    let n2 = again.segment_into(&codec, &eval, 2, 12, &mut bounds2);
    assert_eq!(n, n2);
    assert_eq!(predicted, &bounds2[..n2]);
}
