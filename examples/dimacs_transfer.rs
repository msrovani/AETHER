//! E2 externo — transferência de leis entre instâncias SATLIB `uf20-91`.
//!
//! ```text
//! cargo run --release --example dimacs_transfer -- target
//! ```
//!
//! A = 20 instâncias externas; B isomórfico = A com permutação de variáveis
//! conhecida; controle = 20 instâncias diferentes. Varre o piso de suporte
//! `{0,9 · 0,5 · 0,0}` e reporta **todos** os resultados: o suporte é heurística
//! de durabilidade, a soundness continua na verificação por instância.
//!
//! GO: algum suporte com mapa exato, redução ≥30% em B e 0 falso-act.
//! Controle: sem mapa e 0 falso-act.

use std::path::{Path, PathBuf};

use aether_engine::agent::{
    measure_transfer_with_support, TransferReport, LAW_NODE_CAP, LAW_SUPPORT_MIN,
};
use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::core::logic_pipeline::Clause3;
use aether_engine::core::sha256::sha256_hex;
use aether_engine::quasi_qi::dimacs::parse_file;

const N: usize = 20;
const GROUP: usize = 20;
const TRAIN: usize = 10;

fn permute(q: &[Clause3], perm: &[usize]) -> Vec<Clause3> {
    q.iter()
        .map(|c| {
            if c.k == usize::MAX {
                Clause3::new2(perm[c.i], c.si, perm[c.j], c.sj)
            } else {
                Clause3::new3(perm[c.i], c.si, perm[c.j], c.sj, perm[c.k], c.sk)
            }
        })
        .collect()
}

fn reduction(rep: &TransferReport) -> f64 {
    if rep.nodes_before == 0 {
        0.0
    } else {
        1.0 - rep.nodes_after as f64 / rep.nodes_before as f64
    }
}

fn fields(rep: &TransferReport) -> String {
    format!(
        "\"permutation_found\": {}, \"permutation_exact\": {}, \"laws\": {}, \"verified\": {}, \"nodes_before\": {}, \"nodes_after\": {}, \"reduction\": {:.4}, \"false_act\": {}",
        rep.permutation_found,
        rep.permutation_exact,
        rep.laws,
        rep.verified,
        rep.nodes_before,
        rep.nodes_after,
        reduction(rep),
        rep.false_act
    )
}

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
    assert!(
        paths.len() >= 2 * GROUP,
        "precisa de {} instâncias, há {}",
        2 * GROUP,
        paths.len()
    );

    let mut families: Vec<Vec<Clause3>> = Vec::with_capacity(2 * GROUP);
    let mut manifest = Vec::with_capacity(2 * GROUP);
    for p in paths.iter().take(2 * GROUP) {
        let bytes = std::fs::read(p).expect("leitura");
        let d = parse_file(p).expect("DIMACS válido");
        assert_eq!(d.n, N);
        families.push(d.clauses);
        manifest.push(format!(
            "    {{\"file\": \"{}\", \"sha256\": \"{}\"}}",
            p.file_name().and_then(|s| s.to_str()).unwrap_or("?"),
            sha256_hex(&bytes)
        ));
    }
    let a: Vec<Vec<Clause3>> = families[..GROUP].to_vec();
    let b_other: Vec<Vec<Clause3>> = families[GROUP..].to_vec();
    let perm: Vec<usize> = (0..N).map(|i| (i * 7 + 3) % N).collect();
    let b_iso: Vec<Vec<Clause3>> = a.iter().map(|q| permute(q, &perm)).collect();

    let supports = [0.9f64, 0.5, 0.0];
    let sweep: Vec<(f64, TransferReport)> = supports
        .iter()
        .map(|&s| {
            (
                s,
                measure_transfer_with_support(
                    &a,
                    &b_iso,
                    N,
                    TRAIN,
                    LAW_NODE_CAP,
                    Some(&perm),
                    s,
                ),
            )
        })
        .collect();
    let control = measure_transfer_with_support(
        &a,
        &b_other,
        N,
        TRAIN,
        LAW_NODE_CAP,
        None,
        LAW_SUPPORT_MIN,
    );

    let iso_go = sweep.iter().any(|(_, r)| {
        r.permutation_found && r.permutation_exact && reduction(r) >= 0.30 && r.false_act == 0
    });
    let ctl_ok = !control.permutation_found && control.false_act == 0;
    let sweep_json: Vec<String> = sweep
        .iter()
        .map(|(s, r)| format!("    {{\"support\": {s}, {}}}", fields(r)))
        .collect();

    let mut h = CanonicalHasher::new();
    h.feed_str("aether-e2-external/2");
    for (_, r) in &sweep {
        h.feed_u64(r.nodes_after as u64);
        h.feed_u64(r.false_act as u64);
    }
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());
    let json = format!(
        "{{\n  \"schema\": \"aether.e2_external/2\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"seed\": 0,\n  \"source\": \"SATLIB uf20-91\",\n  \"n\": {N},\n  \"train\": {TRAIN},\n  \"group\": {GROUP},\n  \"support_sweep\": [\n{}\n  ],\n  \"control\": {{{}}},\n  \"verdict\": {{\"E2_iso\": \"{}\", \"control\": \"{}\"}},\n  \"manifest\": [\n{}\n  ]\n}}\n",
        sweep_json.join(",\n"),
        fields(&control),
        if iso_go { "GO" } else { "NO-GO" },
        if ctl_ok { "OK" } else { "FAIL" },
        manifest.join(",\n")
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write("data/aether_e2_external.json", json).expect("artefato");
    for (s, r) in &sweep {
        println!(
            "E2 externo support={s:.1}: mapa={} exato={} leis={} redução={:.3} falso-act={}",
            r.permutation_found,
            r.permutation_exact,
            r.laws,
            reduction(r),
            r.false_act
        );
    }
    println!(
        "controle: mapa={} falso-act={} → {}",
        control.permutation_found,
        control.false_act,
        if ctl_ok { "OK" } else { "FAIL" }
    );
    println!("artefato: data/aether_e2_external.json (run {run_id})");
}
