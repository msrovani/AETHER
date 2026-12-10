//! I1.4 — roda um corpus DIMACS externo e grava o artefato durável.
//!
//! ```text
//! cargo run --release --example dimacs_bench -- data/external/satlib
//! ```
//!
//! O corpus não é gerado pelo projeto: são instâncias públicas do SATLIB
//! (`uf20-91`), baixadas e versionadas com README + hash. O artefato fica em
//! `data/aether_dimacs_external.json`.

use std::path::{Path, PathBuf};

use aether_engine::agent::{search_nodes, LAW_NODE_CAP};
use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::quasi_qi::dimacs::{parse_file, run_corpus, Dimacs};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "data/external/satlib".to_string());
    let dir = Path::new(&dir);
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("diretório {dir:?}: {e}"))
        .filter_map(|e| {
            let p = e.ok()?.path();
            (p.extension().and_then(|s| s.to_str()) == Some("cnf")).then_some(p)
        })
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "nenhum .cnf em {dir:?}");

    let mut parsed: Vec<Dimacs> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for p in &paths {
        let d = parse_file(p).unwrap_or_else(|e| panic!("{p:?}: {e:?}"));
        let (r, nodes) = search_nodes(&d.clauses, d.n, LAW_NODE_CAP);
        let verdict = match r {
            Some(true) => "sat",
            Some(false) => "unsat",
            None => "unknown",
        };
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?");
        lines.push(format!(
            "    {{\"file\": \"{name}\", \"n\": {}, \"clauses\": {}, \"verdict\": \"{verdict}\", \"nodes\": {nodes}}}",
            d.n,
            d.clauses.len()
        ));
        parsed.push(d);
    }
    let rep = run_corpus(&parsed, LAW_NODE_CAP);

    let mut h = CanonicalHasher::new();
    h.feed_str("aether-dimacs-external/1");
    h.feed_u64(rep.instances as u64);
    h.feed_u64(rep.sat as u64);
    h.feed_u64(rep.nodes as u64);
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());
    let json = format!(
        "{{\n  \"schema\": \"aether.dimacs_external/1\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"source\": \"SATLIB uf20-91 via github.com/mitchellh/go-sat\",\n  \"node_cap\": {LAW_NODE_CAP},\n  \"files\": [\n{}\n  ],\n  \"summary\": {{\"files\": {}, \"instances\": {}, \"sat\": {}, \"unsat\": {}, \"unknown\": {}, \"nodes\": {}}}\n}}\n",
        lines.join(",\n"),
        paths.len(),
        rep.instances,
        rep.sat,
        rep.unsat,
        rep.unknown,
        rep.nodes
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write("data/aether_dimacs_external.json", json).expect("artefato");
    println!(
        "DIMACS externo: {} arquivos · SAT {} · UNSAT {} · unknown {} · nós {}",
        paths.len(),
        rep.sat,
        rep.unsat,
        rep.unknown,
        rep.nodes
    );
    println!("artefato: data/aether_dimacs_external.json (run {run_id})");
}
