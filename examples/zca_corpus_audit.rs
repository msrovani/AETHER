//! I5.0 — auditoria do corpus para o ZCA e estado do doador.
//!
//! Conta os fatos disponíveis e verifica o critério `n_fatos ≥ dim` (768). Não
//! inventa embedding: se o doador não estiver disponível, o artefato declara o
//! bloqueio em vez de simular vetores semânticos.
//!
//! ```text
//! cargo run --release --example zca_corpus_audit
//! ```

use std::path::Path;

use aether_engine::core::canonical::{digest_hex, CanonicalHasher};

fn count_lines(path: &Path) -> Option<usize> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(text.lines().filter(|l| !l.trim().is_empty()).count())
}

fn main() {
    let corpora = [
        ("l2_wikidata", Path::new("data/l2_wikidata.jsonl")),
        ("facts", Path::new("data/facts.jsonl")),
        ("agent_facts", Path::new("data/agent_facts.jsonl")),
    ];
    let dim = 768usize;
    let mut rows = Vec::new();
    let mut best = 0usize;
    for (name, path) in corpora {
        let facts = count_lines(path).unwrap_or(0);
        best = best.max(facts);
        rows.push(format!(
            "    {{\"corpus\": \"{name}\", \"path\": \"{}\", \"facts\": {facts}, \"meets_768\": {}}}",
            path.display().to_string().replace('\\', "/"),
            facts >= dim
        ));
    }
    let corpus_ok = best >= dim;
    // O modelo doador de embedding não está em `.vega/models` (só os Vega).
    let donor_blocked = true;
    let status = if corpus_ok && donor_blocked {
        "corpus_ok_donor_blocked"
    } else if corpus_ok {
        "corpus_ok"
    } else {
        "corpus_insufficient"
    };

    let mut h = CanonicalHasher::new();
    h.feed_str("aether-zca-corpus/1");
    h.feed_u64(best as u64);
    h.feed_u64(dim as u64);
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());

    let json = format!(
        "{{\n  \"schema\": \"aether.zca_corpus/1\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"dim\": {dim},\n  \"corpora\": [\n{}\n  ],\n  \"status\": \"{status}\",\n  \"donor_available\": {},\n  \"note\": \"ZCA implementado e testado em src/quasi_qi/zca.rs; a re-medição semântica (AUC vs doador 0,6909) exige o modelo doador de embedding, ausente em .vega/models.\"\n}}\n",
        rows.join(",\n"),
        !donor_blocked
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write("data/aether_zca_corpus.json", json).expect("artefato");
    println!(
        "I5.0: maior corpus = {best} fatos (critério {dim}) · doador disponível: {} · {status}",
        !donor_blocked
    );
    println!("artefato: data/aether_zca_corpus.json (run {run_id})");
}
