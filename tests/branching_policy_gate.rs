//! Gate P4: política de ramificação aprendida como ferramenta.
//!
//! Treina a meta-seleção nas primeiras instâncias e mede em held-out.
//! Invariantes: vereditos idênticos, testemunhos válidos, 0 unsound e
//! determinismo. A eficácia é registrada no artefato.
#![cfg(feature = "agent")]

use aether_engine::core::canonical::CanonicalHasher;
use aether_engine::core::logic_pipeline::Clause3;
use aether_engine::quasi_qi::branching_policy::{evaluate, select_policy};
use aether_engine::quasi_qi::dimacs;

const NODE_CAP: usize = 20_000;
const TRAIN: usize = 5;

fn corpus() -> Vec<(Vec<Clause3>, usize)> {
    let mut files: Vec<_> = std::fs::read_dir("data/external/satlib")
        .expect("corpus SATLIB")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("cnf"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| {
            let inst = dimacs::parse_file(p).expect("dimacs");
            (inst.clauses, inst.n)
        })
        .collect()
}

#[test]
fn gate_p4_politica_aprendida_e_ferramenta() {
    let all = corpus();
    assert!(all.len() > TRAIN, "corpus pequeno demais");
    let (train, held) = all.split_at(TRAIN);

    let sel = select_policy(train, NODE_CAP);
    let rep = evaluate(sel.chosen, held, NODE_CAP);
    let reduction = rep.reduction();
    println!(
        "P4 escolhida={} totais={:?} held-out {} -> {} nos (reducao {:.1}%) unsound={} agree={}",
        sel.chosen.label(),
        sel.totals,
        rep.nodes_natural,
        rep.nodes_chosen,
        reduction * 100.0,
        rep.unsound,
        rep.all_agree
    );

    assert_eq!(rep.unsound, 0, "testemunho inválido");
    assert!(rep.all_agree, "vereditos divergiram");
    assert_eq!(
        rep,
        evaluate(sel.chosen, held, NODE_CAP),
        "não determinístico"
    );

    let verdict = if reduction >= 0.20 { "GO" } else { "NO-GO" };
    let totals: Vec<String> = sel
        .totals
        .iter()
        .map(|(p, n)| format!("{{\"policy\":\"{}\",\"nodes\":{n}}}", p.label()))
        .collect();
    let artifact = format!(
        "{{\n  \"schema\":\"aether.branching_policy_gate/1\",\n  \"train_instances\":{TRAIN},\n  \"held_out_instances\":{},\n  \"chosen\":\"{}\",\n  \"selection_totals\":[\n    {}\n  ],\n  \"nodes_natural\":{},\n  \"nodes_chosen\":{},\n  \"reduction\":{reduction:.6},\n  \"unsound\":{},\n  \"all_agree\":{},\n  \"verdict\":\"{verdict}\"\n}}\n",
        rep.instances,
        sel.chosen.label(),
        totals.join(",\n    "),
        rep.nodes_natural,
        rep.nodes_chosen,
        rep.unsound,
        rep.all_agree
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/branching_policy_gate.json", artifact).expect("artefato");
    // GO registrado em 2026-12-16: 32,5% de redução em held-out com vereditos
    // idênticos. O gate trava o medido; se cair, atualize aqui e no documento.
    assert_eq!(verdict, "GO", "P4 mudou de veredito: reveja o gate");
}

/// Sonda da ressalva "held-out pequeno": repete a seleção num corpus maior
/// (os `uf20-*.cnf` extraídos em `target/`) e reporta com hash do corpus.
///
/// Não promove: o gate versionado continua sendo o de 9 instâncias. Se a
/// sonda confirmar o ganho, o número entra no relatório como evidência
/// complementar; se não, o limite fica registrado.
#[test]
fn sonda_p4_corpus_ampliado() {
    let mut files: Vec<_> = std::fs::read_dir("target")
        .expect("target")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("uf20-") && name.ends_with(".cnf")
        })
        .collect();
    files.sort();
    if files.len() < 100 {
        println!(
            "sonda P4: corpus ampliado ausente ({} arquivos)",
            files.len()
        );
        return;
    }
    let mut hasher = CanonicalHasher::new();
    hasher.feed_str("p4-corpus/1");
    let mut corpus: Vec<(Vec<Clause3>, usize)> = Vec::with_capacity(files.len());
    for path in &files {
        let bytes = std::fs::read(path).expect("arquivo SATLIB");
        hasher.feed_u64(bytes.len() as u64);
        for b in &bytes {
            hasher.feed_u32(u32::from(*b));
        }
        let inst = dimacs::parse_file(path).expect("dimacs");
        corpus.push((inst.clauses, inst.n));
    }
    let manifest: String = hasher.finish().iter().map(|b| format!("{b:02x}")).collect();
    // Treino fixo em 200; o resto é held-out.
    let train_n = 200.min(corpus.len() / 2);
    let (train, held) = corpus.split_at(train_n);
    let sel = select_policy(train, NODE_CAP);
    let rep = evaluate(sel.chosen, held, NODE_CAP);
    let reduction = rep.reduction();
    println!(
        "sonda P4 ampliada: corpus={} manifest={} treino={} held={} escolhida={} nos {} -> {} (reducao {:.1}%) unsound={} agree={}",
        corpus.len(),
        manifest,
        train_n,
        held.len(),
        sel.chosen.label(),
        rep.nodes_natural,
        rep.nodes_chosen,
        reduction * 100.0,
        rep.unsound,
        rep.all_agree
    );
    assert_eq!(rep.unsound, 0, "testemunho inválido na sonda");
    assert!(rep.all_agree, "vereditos divergiram na sonda");
    let totals: Vec<String> = sel
        .totals
        .iter()
        .map(|(p, n)| format!("{{\"policy\":\"{}\",\"nodes\":{n}}}", p.label()))
        .collect();
    let artifact = format!(
        "{{\n  \"schema\":\"aether.branching_policy_probe/1\",\n  \"corpus_manifest\":\"{manifest}\",\n  \"corpus_size\":{},\n  \"train_instances\":{train_n},\n  \"held_out_instances\":{},\n  \"chosen\":\"{}\",\n  \"selection_totals\":[\n    {}\n  ],\n  \"nodes_natural\":{},\n  \"nodes_chosen\":{},\n  \"reduction\":{reduction:.6},\n  \"unsound\":{},\n  \"all_agree\":{}\n}}\n",
        corpus.len(),
        held.len(),
        sel.chosen.label(),
        totals.join(",\n    "),
        rep.nodes_natural,
        rep.nodes_chosen,
        rep.unsound,
        rep.all_agree
    );
    std::fs::write("target/branching_policy_probe.json", artifact).expect("artefato da sonda");
}
