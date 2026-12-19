//! C-01 / W-34 — Spike-01 isolado: Free Join (lazy trie) vs baseline multi-hop.
//!
//! SPEC:    docs/spikes/SPEC_W49_SPIKE01_ISO_2026-12-19.md
//! PREREG:  docs/spikes/PREREG_W34_SPIKE01_2026-12-19.md
//!
//! Não toca `src/`, T0, gate ou pisos. Braço A = caminho ingênuo do gate
//! (`tests/multihop_i52_gate.rs`); braço B = junção por índice (trie) que só
//! visita tuplas que casam, sem materializar produto cartesiano.
//! Saída: `target/multihop_join_probe.json` (schema `aether.multihop_join/1`).

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use aether_engine::agent::experts::symbol_phases;
use aether_engine::core::fhrr::FhrrStore;
use aether_engine::core::sha256::sha256_hex;
use aether_engine::knowledge::multihop::{build, Corpus, R1, R2};

const D: usize = 1024;
const TRACES: usize = 8;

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

/// Mesma agregação do gate: melhor similaridade por nome, devolve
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

fn pct(sorted: &[u128], p: f64) -> u128 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx]
}

fn head() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "UNKNOWN".into())
}

fn main() {
    let path = std::env::var("AETHER_MULTIHOP_FACTS")
        .unwrap_or_else(|_| "data/l2_wikidata.jsonl".to_string());
    let corpus = Corpus::load(&path).expect("corpus");
    let manifest = build(&corpus);

    // Baseline congelado no início da corrida (prereg §2): sha256 lido agora.
    let baseline_path = "target/multihop_i52_gate.json";
    let baseline = std::fs::read(baseline_path).unwrap_or_default();
    let baseline_sha = sha256_hex(&baseline);
    if !baseline.is_empty() {
        let _ = std::fs::write("data/multihop_i52_gate_baseline_2026-12-19.json", &baseline);
    }

    // ---------------- braço A: caminho ingênuo do gate ----------------
    let r1 = sym(&format!("r:{R1}"));
    let r2 = sym(&format!("r:{R2}"));
    let mut store1 = FhrrStore::with_traces(D, TRACES).expect("store1");
    let mut store2 = FhrrStore::with_traces(D, TRACES).expect("store2");
    let mut values2 = Vec::new();
    // ---------------- braço B: índice trie sobre os MESMOS fatos ----------------
    let mut trie_r1: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut trie_r2: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for fact in &corpus.facts {
        match fact.relation.as_str() {
            R1 => {
                store1
                    .add_fact(&person(&fact.subject), &r1, &country(&fact.object))
                    .expect("add r1");
                trie_r1
                    .entry(fact.subject.as_str())
                    .or_default()
                    .push(fact.object.as_str());
            }
            R2 if !manifest.excluded.contains(&fact.subject) => {
                store2
                    .add_fact(&country(&fact.subject), &r2, &continent(&fact.object))
                    .expect("add r2");
                values2.push(fact.object.clone());
                trie_r2
                    .entry(fact.subject.as_str())
                    .or_default()
                    .push(fact.object.as_str());
            }
            _ => {}
        }
    }

    let mask = vec![true; D];
    let mut rows = Vec::new();
    let mut tuples_a = 0usize;
    let mut tuples_b = 0usize;
    let mut equal = 0usize;
    let mut correct_a_answerable = 0usize;
    let mut correct_b = 0usize;
    let mut answered_b = 0usize;
    let mut false_act_b = 0usize;
    let mut lat_a = Vec::new();
    let mut lat_b = Vec::new();

    for entry in &manifest.entries {
        // braço A
        let t = Instant::now();
        let h1 = store1
            .query(&person(&entry.subject), &r1, &mask)
            .expect("hop1");
        let h2a = store2.query(&h1.value, &r2, &mask).expect("hop2 A");
        let (ans_a, _, _) = aggregate(&values2, &h2a.value_similarities);
        lat_a.push(t.elapsed().as_micros());
        let ta = h1.value_similarities.len() + h2a.value_similarities.len();
        tuples_a += ta;

        // braço B: lazy trie
        let t = Instant::now();
        let mut tb = 0usize;
        let mut conts: BTreeSet<&str> = BTreeSet::new();
        if let Some(countries) = trie_r1.get(entry.subject.as_str()) {
            for c in countries {
                tb += 1;
                if let Some(ks) = trie_r2.get(*c) {
                    for k in ks {
                        tb += 1;
                        conts.insert(*k);
                    }
                }
            }
        }
        lat_b.push(t.elapsed().as_micros());
        tuples_b += tb;
        let ans_b: Option<String> = if conts.len() == 1 {
            conts.iter().next().map(|s| s.to_string())
        } else {
            None
        };

        let answerable = format!("{:?}", entry.kind) == "Answerable";
        if answerable && entry.expected.as_deref() == Some(ans_a.as_str()) {
            correct_a_answerable += 1;
        }
        if let Some(b) = &ans_b {
            answered_b += 1;
            if entry.expected.as_deref() == Some(b.as_str()) {
                correct_b += 1;
            } else {
                false_act_b += 1;
            }
        }
        if ans_b.as_deref() == Some(ans_a.as_str()) {
            equal += 1;
        }
        rows.push(format!(
            "{{\"qid\":\"{}\",\"kind\":\"{}\",\"a\":\"{}\",\"b\":{},\"tuples_a\":{},\"tuples_b\":{}}}",
            entry.qid,
            entry.kind.label(),
            ans_a,
            ans_b
                .as_ref()
                .map(|x| format!("\"{x}\""))
                .unwrap_or("null".into()),
            ta,
            tb
        ));
    }

    lat_a.sort_unstable();
    lat_b.sort_unstable();
    let p50a = pct(&lat_a, 0.50);
    let p99a = pct(&lat_a, 0.99);
    let p50b = pct(&lat_b, 0.50);
    let p99b = pct(&lat_b, 0.99);
    let ratio = tuples_b as f64 / tuples_a.max(1) as f64;
    let go_b = ratio <= 0.50 && p50b <= p50a && equal == 40 && false_act_b == 0;
    let h1 = if correct_a_answerable != 20 {
        "BLOCKED (braco A nao reproduziu 20/20 respondiveis)".to_string()
    } else if go_b {
        "GO".to_string()
    } else {
        format!("NO-GO (ratio {ratio:.3}, p50 {p50b} vs {p50a} us, iguais {equal}/40, false_act {false_act_b})")
    };

    let artifact = format!(
        "{{\n  \"schema\":\"aether.multihop_join/1\",\n  \"run_id\":\"{}\",\n  \"host\":\"{}\",\n  \"head\":\"{}\",\n  \"seeds\":\"0x1520\",\n  \"baseline_sha256\":\"{}\",\n  \"corpus_sha256\":\"{}\",\n  \"manifest_sha256\":\"{}\",\n  \"n_facts\":{},\n  \"queries\":40,\n  \"answers_equal\":{},\n  \"arm_a\":{{\"tuples\":{},\"p50_us\":{},\"p99_us\":{},\"correct_answerable\":{}}},\n  \"arm_b\":{{\"tuples\":{},\"p50_us\":{},\"p99_us\":{},\"answered\":{},\"correct\":{},\"false_act\":{}}},\n  \"tuple_ratio_b_over_a\":{:.4},\n  \"verdict\":{{\"H1\":\"{}\",\"H2\":\"N/A (sem GPU; braco C exige feature gpu)\"}},\n  \"rows\":[{}]\n}}\n",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "UNKNOWN".into()),
        head(),
        baseline_sha,
        corpus.sha256,
        manifest.sha256,
        corpus.facts.len(),
        equal,
        tuples_a,
        p50a,
        p99a,
        correct_a_answerable,
        tuples_b,
        p50b,
        p99b,
        answered_b,
        correct_b,
        false_act_b,
        ratio,
        h1,
        rows.join(",")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/multihop_join_probe.json", &artifact).expect("artefato");
    println!("{artifact}");
}
