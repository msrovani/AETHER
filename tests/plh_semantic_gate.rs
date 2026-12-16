//! Gate do A2: o codebook do PLH vem das fases externas.
//!
//! Prova comportamental: com fases distintas o `PlhIndex` recupera cada objeto;
//! quando dois objetos recebem **fases idênticas**, o cleanup não os distingue
//! (devolve o primeiro índice) — algo que o codebook aleatório não faria.

#![cfg(feature = "agent")]

use aether_engine::agent::plh::PlhIndex;
use aether_engine::core::phase_language::{D, SHARD_CAP};

fn phases_of(id: usize) -> [f32; D] {
    // Fases pseudoaleatórias determinísticas (átomos quase ortogonais).
    let mut x = (id as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    std::array::from_fn(|_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 40) as f32 / (1u64 << 24) as f32 * std::f32::consts::TAU
    })
}

fn facts() -> Vec<(String, String, String)> {
    (0..12)
        .map(|i| {
            (
                format!("s{i}"),
                if i % 2 == 0 { "r1" } else { "r2" }.to_string(),
                format!("o{i}"),
            )
        })
        .collect()
}

fn entity_phases() -> Vec<(String, [f32; D])> {
    let mut out = Vec::new();
    for i in 0..12 {
        out.push((format!("s{i}"), phases_of(i)));
        out.push((format!("o{i}"), phases_of(100 + i)));
    }
    out
}

fn verb_phases() -> Vec<(String, [f32; D])> {
    vec![
        ("r1".to_string(), phases_of(200)),
        ("r2".to_string(), phases_of(201)),
    ]
}

#[test]
fn codebook_semantico_vem_das_fases() {
    let facts = facts();
    let entities = entity_phases();
    let verbs = verb_phases();
    let mut index = PlhIndex::from_phases(&facts, &entities, &verbs);
    assert_eq!(index.dropped(), 0);
    assert!(index.max_load() <= SHARD_CAP);
    for i in 0..12usize {
        let relation = if i % 2 == 0 { "r1" } else { "r2" };
        let (value, sim) = index.query(&format!("s{i}"), relation).expect("recall");
        assert_eq!(value, format!("o{i}"));
        assert!(sim > 0.0);
    }

    // Fases idênticas para o3 e o4 => o cleanup não distingue (primeiro vence).
    let mut confusable = entities.clone();
    let o3 = confusable
        .iter()
        .find(|(label, _)| label == "o3")
        .map(|(_, p)| *p)
        .expect("o3");
    for (label, phases) in confusable.iter_mut() {
        if label == "o4" {
            *phases = o3;
        }
    }
    let mut semantic = PlhIndex::from_phases(&facts, &confusable, &verbs);
    let (value, _) = semantic.query("s4", "r1").expect("recall s4");
    assert_eq!(value, "o3", "átomos idênticos deveriam colidir no cleanup");

    // O codebook aleatório (baseline) distingue os dois.
    let mut random = PlhIndex::new(&facts);
    let (value, _) = random.query("s4", "r1").expect("recall aleatório");
    assert_eq!(value, "o4", "codebook aleatório não deveria colidir");
}
