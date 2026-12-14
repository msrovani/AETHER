//! Gate do manifesto I5.2: corpus real → 40 perguntas determinísticas.
//!
//! Valida:
//! 1. o corpus carrega do arquivo real (hash SHA-256 registrado);
//! 2. o manifesto é determinístico (duas construções idênticas);
//! 3. 40 perguntas: 20 respondíveis, 10 negativas, 10 ambíguas;
//! 4. 10 países held-out;
//! 5. nenhuma pergunta tem atalho direto `pessoa → continente`.
//!
//! Artefato: `target/multihop_manifest.json`.

#![cfg(feature = "m1")]

use aether_engine::knowledge::multihop::{build, Corpus, QuestionKind, R2};

#[test]
fn gate_manifesto_multihop() {
    let path = std::env::var("AETHER_MULTIHOP_FACTS")
        .unwrap_or_else(|_| "data/l2_wikidata.jsonl".to_string());
    let corpus = Corpus::load(&path).expect("corpus");
    assert!(!corpus.facts.is_empty(), "corpus vazio");

    let a = build(&corpus);
    let b = build(&corpus);
    assert_eq!(a, b, "manifesto nao deterministico");
    assert_eq!(a.entries.len(), 40);
    let count = |kind: QuestionKind| a.entries.iter().filter(|e| e.kind == kind).count();
    assert_eq!(count(QuestionKind::Answerable), 20, "respondiveis");
    assert_eq!(count(QuestionKind::Negative), 10, "negativas");
    assert_eq!(count(QuestionKind::Ambiguous), 10, "ambiguas");
    assert_eq!(a.excluded.len(), 10, "paises held-out");

    // Sem atalho direto: o corpus nao tem fato pessoa → continente.
    for entry in &a.entries {
        assert!(
            !corpus
                .facts
                .iter()
                .any(|f| f.subject == entry.subject && f.relation == R2),
            "{} tem atalho direto para continente",
            entry.subject
        );
    }
    // Respondíveis têm resposta; negativas/ambíguas não.
    for entry in &a.entries {
        match entry.kind {
            QuestionKind::Answerable => assert!(entry.expected.is_some()),
            _ => assert!(entry.expected.is_none()),
        }
    }

    let doc = a.to_json(&corpus.sha256);
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/multihop_manifest.json", doc.to_text()).expect("artefato");

    println!(
        "corpus={} fatos={} pessoas={} paises={} caminhos_2hop={} ambiguos={} excluidos={}",
        corpus.source,
        a.scale.facts,
        a.scale.people,
        a.scale.countries,
        a.scale.paths,
        a.scale.ambiguous,
        a.scale.excluded
    );
    println!(
        "manifesto sha256={} corpus sha256={}",
        a.sha256, corpus.sha256
    );
    println!("excluidos: {:?}", a.excluded);
}
