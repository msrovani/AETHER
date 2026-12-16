//! Gate da espinha **A**: sidecar de embedding + ponte de fases.
//!
//! Prova o contrato de processo (sem shell, JSON por stdin/stdout) com um
//! stub, e a projeção/vizinho mais próximo com um projetor de teste. A projeção
//! real (`SemanticEdge`) já tem gate próprio em E1–E3.

#![cfg(feature = "agent")]

use std::path::Path;

use aether_engine::agent::embed_sidecar::{
    parse_batch, EmbedSidecar, PhaseProjector, SemanticBridge,
};
use aether_engine::quasi_qi::m5_dense::SHOP_DIM;

/// Projetor de teste: embedding de `320` dims (re, im) → fases.
struct Stub;

impl PhaseProjector for Stub {
    fn project(&self, embedding: &[f32], out: &mut [f32; SHOP_DIM]) -> bool {
        if embedding.len() != 2 * SHOP_DIM {
            return false;
        }
        for (j, phase) in out.iter_mut().enumerate() {
            *phase = embedding[2 * j + 1].atan2(embedding[2 * j]);
        }
        true
    }
}

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn sidecar_fala_o_contrato_json() {
    let sidecar = EmbedSidecar::new(fixture("embed_echo.py"));
    let batch = sidecar
        .encode(&["a".into(), "b".into()], None, None)
        .expect("sidecar");
    assert_eq!(batch.dim, 4);
    assert_eq!(batch.vectors.len(), 2);
    assert_eq!(batch.vectors[0], vec![0.1, 0.2, 0.3, 0.4]);

    // Lados negativos do parser.
    assert!(parse_batch("nope").is_err());
    assert!(parse_batch(r#"{"ok":false,"error":"x"}"#).is_err());
    assert!(parse_batch(r#"{"ok":true,"dim":3,"vectors":[[1,2]]}"#).is_err());
}

#[test]
fn ponte_projeta_e_acha_o_vizinho() {
    let mut items = Vec::new();
    for c in 0..8 {
        let mut emb = vec![0.0f32; 2 * SHOP_DIM];
        for j in 0..SHOP_DIM {
            let (s, co) = ((c as f32 * 0.7 + j as f32 * 0.11).sin_cos());
            emb[2 * j] = co;
            emb[2 * j + 1] = s;
        }
        items.push((format!("conceito-{c}"), emb));
    }
    let bridge = SemanticBridge::from_embeddings(&Stub, &items);
    assert_eq!(bridge.len(), 8);

    let mut query = [0.0f32; SHOP_DIM];
    assert!(Stub.project(&items[5].1, &mut query));
    let (idx, score, margin) = bridge.nearest(&query).expect("vizinho");
    assert_eq!(idx, 5);
    assert!(score > 0.9, "score={score}");
    assert!(margin > 0.1, "margin={margin}");
    assert!(bridge.phases("conceito-5").is_some());
    assert!(bridge.phases("ausente").is_none());
}
