//! E1 externo — currículo de leis sobre SATLIB `uf20-91` (100 instâncias).
//!
//! ```text
//! cargo run --release --example dimacs_curriculum -- target
//! ```
//!
//! Lê `uf20-*.cnf` do diretório, ordena, usa as 100 primeiras e mede os três
//! braços (com lei, sem lei, yoked). Grava `data/aether_e1_external.json` com
//! manifesto SHA-256 por arquivo. GO: cauda com lei ≤ 0,7× sem lei, ≤ yoked e
//! 0 inversões.

use std::path::{Path, PathBuf};

use aether_engine::agent::{measure_curriculum_yoked, LAW_NODE_CAP};
use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::core::sha256::sha256_hex;
use aether_engine::quasi_qi::dimacs::parse_file;

const N: usize = 20;
const LIMIT: usize = 100;
const WARMUP: usize = 10;

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target".to_string());
    let dir = Path::new(&dir);
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("diretório {dir:?}: {e}"))
        .filter_map(|e| {
            let p = e.ok()?.path();
            let name = p.file_name()?.to_str()?;
            (name.starts_with("uf20-") && name.ends_with(".cnf")).then_some(p)
        })
        .collect();
    paths.sort();
    paths.truncate(LIMIT);
    assert!(
        paths.len() >= 20,
        "poucas instâncias externas: {}",
        paths.len()
    );

    let mut instances = Vec::with_capacity(paths.len());
    let mut manifest = Vec::with_capacity(paths.len());
    for p in &paths {
        let bytes = std::fs::read(p).expect("leitura");
        let d = parse_file(p).expect("DIMACS válido");
        assert_eq!(d.n, N, "instância fora do n=20");
        instances.push(d.clauses);
        manifest.push(format!(
            "    {{\"file\": \"{}\", \"sha256\": \"{}\"}}",
            p.file_name().and_then(|s| s.to_str()).unwrap_or("?"),
            sha256_hex(&bytes)
        ));
    }

    let curve = measure_curriculum_yoked(&instances, N, WARMUP, LAW_NODE_CAP);
    let (with, without, yoked) = curve.tail_means();
    let go = curve.go();

    let mut h = CanonicalHasher::new();
    h.feed_str("aether-e1-external/1");
    h.feed_u64(instances.len() as u64);
    h.feed_u64(with.to_bits());
    h.feed_u64(without.to_bits());
    h.feed_u64(yoked.to_bits());
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());
    let json = format!(
        "{{\n  \"schema\": \"aether.e1_external/1\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"seed\": 0,\n  \"source\": \"SATLIB uf20-91\",\n  \"n\": {N},\n  \"instances\": {},\n  \"warmup\": {WARMUP},\n  \"tail_means\": {{\"with\": {with:.4}, \"without\": {without:.4}, \"yoked\": {yoked:.4}}},\n  \"solved\": {{\"with\": {}, \"without\": {}, \"yoked\": {}}},\n  \"library_final\": {},\n  \"answer_flips\": {},\n  \"verdict\": \"{}\",\n  \"manifest\": [\n{}\n  ]\n}}\n",
        instances.len(),
        curve.solved_with,
        curve.solved_without,
        curve.solved_yoked,
        curve.library_size.last().copied().unwrap_or(0),
        curve.answer_flips,
        if go { "GO" } else { "NO-GO" },
        manifest.join(",\n")
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write("data/aether_e1_external.json", json).expect("artefato");
    println!(
        "E1 externo SATLIB ({} instâncias): cauda com={with:.2} sem={without:.2} yoked={yoked:.2} · inversões={} · {}",
        instances.len(),
        curve.answer_flips,
        if go { "GO" } else { "NO-GO" }
    );
    println!("artefato: data/aether_e1_external.json (run {run_id})");
}
