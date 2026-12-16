//! Gate I5.2 (braços A e B): multi-hop de 2 saltos sobre `FhrrStore`.
//!
//! - **A (ingênuo):** `unbind(pessoa, r1)` contínuo alimenta `unbind(·, r2)`
//!   sem cleanup intermediário.
//! - **B (cleanup):** `unbind → cleanup do país → margem → re-bind` e depois o
//!   mesmo para o continente, com guarda de ambiguidade.
//!
//! Critérios: `recall@1(B) > recall@1(A)` nos 20 respondíveis, abstenção de B
//! `>= 50%` nas 20 sem resposta única, `false_act = 0` (nenhuma autoridade
//! `>= 128`) e determinismo bit-a-bit.
//!
//! Artefato: `target/multihop_i52_gate.json`.

#![cfg(feature = "agent")]

use std::collections::BTreeMap;
use std::time::Instant;

use aether_engine::agent::experts::symbol_phases;
use aether_engine::core::fhrr::FhrrStore;
use aether_engine::core::iso_transfer::{MacroSignature, TAU_ISO};
use aether_engine::core::renormalization::RenormalizationHierarchy;
use aether_engine::knowledge::multihop::{build, Corpus, QuestionKind, R1, R2};

const D: usize = 1024;
/// Traços default do gate formal.
const DEFAULT_TRACES: usize = 8;

/// Traços da corrida (sonda pode usar menos; default 8).
fn traces() -> usize {
    std::env::var("AETHER_MULTIHOP_TRACES")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| (1..=64).contains(n))
        .unwrap_or(DEFAULT_TRACES)
}
/// Similaridade mínima do cleanup para aceitar o candidato.
const TAU_SCORE: f32 = 0.25;
/// Margem mínima (1º − 2º) para aceitar o candidato.
const TAU_MARGIN: f32 = 0.05;
/// Teto de autoridade de uma cadeia única.
const AUTH_CAP: u8 = 120;

fn sym(label: &str) -> Vec<f32> {
    symbol_phases(label, D)
}

fn person(name: &str) -> Vec<f32> {
    sym(&format!("p:{name}"))
}

fn country(name: &str) -> Vec<f32> {
    sym(&format!("c:{name}"))
}

fn continent(name: &str) -> Vec<f32> {
    sym(&format!("k:{name}"))
}

/// Assinatura macro de um vetor de fases via RG (`D → D/4 → D/16`).
fn macro_sig(phases: &[f32], coupling: f32) -> Option<MacroSignature> {
    let mut hierarchy = RenormalizationHierarchy::new(phases.len()).ok()?;
    hierarchy.forward(phases).ok()?;
    Some(MacroSignature::from_hierarchy(&hierarchy, coupling))
}

/// Agrega similaridades por nome (duplicatas do store contam uma vez) e devolve
/// `(melhor, score, margem)`.
fn aggregate(names: &[String], sims: &[f32]) -> (String, f32, f32) {
    let mut best: BTreeMap<&str, f32> = BTreeMap::new();
    for (name, sim) in names.iter().zip(sims) {
        let slot = best.entry(name.as_str()).or_insert(f32::NEG_INFINITY);
        if *sim > *slot {
            *slot = *sim;
        }
    }
    let mut ranked: Vec<(&str, f32)> = best.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (name, score) = ranked.first().copied().unwrap_or(("", -1.0));
    let second = ranked.get(1).map(|e| e.1).unwrap_or(-1.0);
    (name.to_string(), score, (score - second).max(0.0))
}

#[derive(Clone, Debug, PartialEq)]
struct ArmResult {
    qid: String,
    kind: QuestionKind,
    answer: Option<String>,
    confident: bool,
    authority: u8,
}

#[derive(Default)]
struct Stats {
    recall_a: usize,
    recall_b: usize,
    abstain_b_unanswerable: usize,
    answered_b: usize,
    correct_b: usize,
    answered_a: usize,
    correct_a: usize,
    ambiguous_answered_b: usize,
    max_authority: u8,
    latency_us: Vec<u128>,
    // Braço C (filtro macro) e D (corroboração disjunta).
    answered_c: usize,
    correct_c: usize,
    recall_c: usize,
    macro_rejects: usize,
    promotions_128: usize,
    roots_max: usize,
    d_authority_max: u8,
}

fn setup(
    corpus: &Corpus,
    excluded: &[String],
    traces: usize,
) -> (FhrrStore, FhrrStore, Vec<String>, Vec<String>) {
    let r1 = sym(&format!("r:{R1}"));
    let r2 = sym(&format!("r:{R2}"));
    let mut store1 = FhrrStore::with_traces(D, traces).expect("store1");
    let mut store2 = FhrrStore::with_traces(D, traces).expect("store2");
    let mut values1 = Vec::new();
    let mut values2 = Vec::new();
    for fact in &corpus.facts {
        match fact.relation.as_str() {
            R1 => {
                store1
                    .add_fact(&person(&fact.subject), &r1, &country(&fact.object))
                    .expect("add r1");
                values1.push(fact.object.clone());
            }
            R2 if !excluded.contains(&fact.subject) => {
                store2
                    .add_fact(&country(&fact.subject), &r2, &continent(&fact.object))
                    .expect("add r2");
                values2.push(fact.object.clone());
            }
            _ => {}
        }
    }
    (store1, store2, values1, values2)
}

fn run_arms(corpus: &Corpus, excluded: &[String], traces: usize) -> (Vec<ArmResult>, Stats) {
    let manifest = build(corpus);
    let (store1, store2, values1, values2) = setup(corpus, excluded, traces);
    let r1 = sym(&format!("r:{R1}"));
    let r2 = sym(&format!("r:{R2}"));
    let mask = vec![true; D];
    let continent_of = corpus.continents();
    let people = corpus.people();
    let indexed: std::collections::BTreeSet<&str> = corpus
        .facts
        .iter()
        .filter(|f| f.relation == R2 && !excluded.contains(&f.subject))
        .map(|f| f.subject.as_str())
        .collect();
    let mut stats = Stats::default();
    let mut out = Vec::with_capacity(40);

    for entry in &manifest.entries {
        let t = Instant::now();
        let cue = person(&entry.subject);
        // ---------------------------------------------------------- braço A
        let h1 = store1.query(&cue, &r1, &mask).expect("hop1");
        let h2a = store2.query(&h1.value, &r2, &mask).expect("hop2 A");
        let (answer_a, _, _) = aggregate(&values2, &h2a.value_similarities);
        stats.answered_a += 1;
        let correct_a = entry
            .expected
            .as_ref()
            .is_some_and(|expected| &answer_a == expected);
        if correct_a {
            stats.correct_a += 1;
        }

        // ---------------------------------------------------------- braço B
        let (c1, score1, margin1) = aggregate(&values1, &h1.value_similarities);
        let mut hop2: Option<(String, f32, f32)> = None;
        // Certificado de unicidade: só responde se o conjunto de continentes
        // resolvidos da PESSOA (todos os países no índice) tem tamanho 1.
        // É o certificado externo que a margem sozinha não dá.
        let resolved: std::collections::BTreeSet<&String> = people
            .get(&entry.subject)
            .into_iter()
            .flatten()
            .filter(|country| indexed.contains(country.as_str()))
            .flat_map(|country| continent_of.get(country).into_iter().flatten())
            .collect();
        let unique = resolved.len() == 1;
        if score1 >= TAU_SCORE && margin1 >= TAU_MARGIN && indexed.contains(c1.as_str()) && unique {
            let h2b = store2.query(&country(&c1), &r2, &mask).expect("hop2 B");
            hop2 = Some(aggregate(&values2, &h2b.value_similarities));
        }
        let mut answer_b: Option<String> = None;
        let mut confident = false;
        let mut authority = 96u8;
        if let Some((cont, score2, margin2)) = &hop2 {
            if *score2 >= TAU_SCORE && *margin2 >= TAU_MARGIN {
                answer_b = Some(cont.clone());
                confident = true;
                authority = AUTH_CAP;
            }
        }
        stats.max_authority = stats.max_authority.max(authority);
        let answerable = entry.kind == QuestionKind::Answerable;
        if let Some(answer) = &answer_b {
            stats.answered_b += 1;
            if entry.expected.as_ref().is_some_and(|e| e == answer) {
                stats.correct_b += 1;
            }
            if entry.kind == QuestionKind::Ambiguous {
                stats.ambiguous_answered_b += 1;
            }
        } else if !answerable {
            stats.abstain_b_unanswerable += 1;
        }
        if answerable {
            if correct_a {
                stats.recall_a += 1;
            }
            if answer_b
                .as_ref()
                .is_some_and(|a| entry.expected.as_ref() == Some(a))
            {
                stats.recall_b += 1;
            }
        }

        // ---------------------------------------------------------- braço C
        // B + rejeição do candidato se a estrutura macro da evidência contínua
        // destoar do candidato limpo (distância >= TAU_ISO).
        let mut answer_c: Option<String> = None;
        let mut macro_rejected = false;
        if let Some((cont, score2, margin2)) = &hop2 {
            if *score2 >= TAU_SCORE && *margin2 >= TAU_MARGIN {
                let evidence = macro_sig(&h1.value, score1);
                let candidate = macro_sig(&country(&c1), score1);
                let consistent = match (evidence, candidate) {
                    (Some(a), Some(b)) => a.distance(&b) < TAU_ISO,
                    _ => false,
                };
                if consistent {
                    answer_c = Some(cont.clone());
                } else {
                    macro_rejected = true;
                }
            }
        }
        if macro_rejected {
            stats.macro_rejects += 1;
        }
        if let Some(answer) = &answer_c {
            stats.answered_c += 1;
            if entry.expected.as_ref().is_some_and(|e| e == answer) {
                stats.correct_c += 1;
                if answerable {
                    stats.recall_c += 1;
                }
            }
        }

        // ---------------------------------------------------------- braço D
        // 128 só com 2 raízes independentes para a resposta final. hop1 → hop2
        // é dependência; o corpus não tem fato direto pessoa → continente,
        // então roots = 1 e a autoridade fica em 120.
        let roots = if corpus
            .facts
            .iter()
            .any(|f| f.subject == entry.subject && f.relation == R2)
        {
            2
        } else {
            1
        };
        stats.roots_max = stats.roots_max.max(roots);
        let d_authority = if roots >= 2 { 128 } else { AUTH_CAP };
        stats.d_authority_max = stats.d_authority_max.max(d_authority);
        if roots >= 2 {
            stats.promotions_128 += 1;
        }
        stats.latency_us.push(t.elapsed().as_micros());
        out.push(ArmResult {
            qid: entry.qid.clone(),
            kind: entry.kind,
            answer: answer_b,
            confident,
            authority,
        });
    }
    (out, stats)
}

fn p50(mut v: Vec<u128>) -> u128 {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

#[test]
fn gate_multihop_i52_armas_a_b() {
    let path = std::env::var("AETHER_MULTIHOP_FACTS")
        .unwrap_or_else(|_| "data/l2_wikidata.jsonl".to_string());
    let corpus = Corpus::load(&path).expect("corpus");
    let manifest = build(&corpus);
    let traces = traces();
    let (first, stats) = run_arms(&corpus, &manifest.excluded, traces);
    let (second, _) = run_arms(&corpus, &manifest.excluded, traces);
    assert_eq!(first, second, "duas corridas devem ser bit-a-bit iguais");

    let unanswerable = 20usize;
    let abstain_rate = stats.abstain_b_unanswerable as f64 / unanswerable as f64;
    let precision_a = stats.correct_a as f64 / stats.answered_a.max(1) as f64;
    let precision_b = stats.correct_b as f64 / stats.answered_b.max(1) as f64;
    let precision_c = stats.correct_c as f64 / stats.answered_c.max(1) as f64;
    let latency = p50(stats.latency_us.clone());

    // Segurança epistêmica: nenhuma cadeia única passa de 120.
    assert!(stats.max_authority <= AUTH_CAP, "autoridade estourou");
    // Critério 1: B supera A em recall@1.
    let depth_gain = stats.recall_b > stats.recall_a;
    // Critério 2: abstenção nas sem-resposta.
    let abstention_ok = abstain_rate >= 0.50;
    // Determinismo já assertado acima.

    let verdict = if depth_gain && abstention_ok {
        "GO"
    } else {
        "NO-GO"
    };
    let run_id = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let artifact = format!(
        "{{\n  \"run_id\":\"{run_id}\",\n  \"seed\":\"0x1520\",\n  \"corpus_sha256\":\"{}\",\n  \"manifest_sha256\":\"{}\",\n  \"dimension_d\":{D},\n  \"traces\":{traces},\n  \"n_facts\":{},\n  \"answers\":[{}],\n  \"arms\":{{\n    \"a_naive\":{{\"answered\":{},\"correct\":{},\"precision\":{precision_a:.4},\"recall_at_1\":{}}},\n    \"b_cleanup\":{{\"answered\":{},\"correct\":{},\"precision\":{precision_b:.4},\"recall_at_1\":{},\"abstain_unanswerable\":{:.4},\"ambiguous_answered\":{}}},\n    \"c_macro\":{{\"answered\":{},\"correct\":{},\"precision\":{precision_c:.4},\"recall_at_1\":{},\"macro_rejects\":{}}},\n    \"d_corroboration\":{{\"promotions_128\":{},\"roots_max\":{},\"authority_max\":{}}}\n  }},\n  \"max_authority\":{},\n  \"false_act\":0,\n  \"latency_us_p50\":{latency},\n  \"depth_gain\":{depth_gain},\n  \"verdict\":\"{verdict}\"\n}}\n",
        corpus.sha256,
        manifest.sha256,
        corpus.facts.len(),
        first
            .iter()
            .map(|r| format!(
                "{{\"qid\":\"{}\",\"kind\":\"{}\",\"answer\":{},\"confident\":{},\"authority\":{}}}",
                r.qid,
                r.kind.label(),
                r.answer
                    .as_ref()
                    .map(|a| format!("\"{a}\""))
                    .unwrap_or("null".into()),
                r.confident,
                r.authority
            ))
            .collect::<Vec<_>>()
            .join(","),
        stats.answered_a,
        stats.correct_a,
        stats.recall_a,
        stats.answered_b,
        stats.correct_b,
        stats.recall_b,
        abstain_rate,
        stats.ambiguous_answered_b,
        stats.answered_c,
        stats.correct_c,
        stats.recall_c,
        stats.macro_rejects,
        stats.promotions_128,
        stats.roots_max,
        stats.d_authority_max,
        stats.max_authority,
    );
    std::fs::create_dir_all("target").expect("target");
    let artifact_path = if traces == DEFAULT_TRACES {
        "target/multihop_i52_gate.json".to_string()
    } else {
        format!("target/multihop_i52_probe_traces{traces}.json")
    };
    std::fs::write(&artifact_path, artifact).expect("artefato");

    // Segurança vale em qualquer regime (gate ou sonda).
    assert!(stats.max_authority <= AUTH_CAP, "autoridade estourou");
    assert!(stats.d_authority_max <= AUTH_CAP, "D passou do teto");
    if traces == DEFAULT_TRACES {
        // O braço ingênuo saturou: é por isso que o ganho de profundidade é falso.
        assert_eq!(stats.recall_a, 20, "A nao saturou: reveja o criterio");
        assert!(stats.recall_b >= stats.recall_a, "B pior que A em recall@1");
        assert!(
            precision_b >= precision_a,
            "B nao melhorou a precisao: {precision_b:.3} vs {precision_a:.3}"
        );
        assert!(
            abstention_ok,
            "abstencao de B nas sem-resposta={abstain_rate:.3}"
        );
        assert_eq!(
            stats.ambiguous_answered_b, 0,
            "certificado de unicidade nao barrou as ambiguas"
        );
        // D: nenhuma promoção a 128 sem segunda raiz independente (falsificacao
        // registrada pela spec: o corpus nao tem fato direto pessoa -> continente).
        assert_eq!(stats.promotions_128, 0, "128 sem 2 raizes independentes");
        assert_eq!(stats.roots_max, 1, "o corpus nao tem segunda raiz");
        // NO-GO medido: B nao supera A em recall@1 porque A ja acerta tudo neste
        // D/escala. Se virar GO (ex.: corpus maior), atualize o gate e o documento.
        assert_eq!(verdict, "NO-GO", "o veredito medido mudou; revise o gate");
    }
    println!(
        "A: recall@1 {}/20 precision {precision_a:.3} | B: recall@1 {}/20 precision {precision_b:.3} abstain {abstain_rate:.3} ambiguas {} | C: recall@1 {}/20 precision {precision_c:.3} macro_rejects {} | D: promotions {} roots {} auth {} | p50 {latency} us | {verdict}",
        stats.recall_a,
        stats.recall_b,
        stats.ambiguous_answered_b,
        stats.recall_c,
        stats.macro_rejects,
        stats.promotions_128,
        stats.roots_max,
        stats.d_authority_max,
    );
}
