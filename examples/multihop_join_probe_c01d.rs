//! C-01d/C-01h — Free Join (B) vs braço cleanup do gate (gateB), com
//! isolamento de ordem: o braço B nunca vê o gate em runtime.
//!
//! SPEC:   docs/spikes/SPEC_C01H_ISOLAMENTO_B_2026-12-19.md
//! PREREG: docs/spikes/PREREG_C01D_FREEJOIN_VS_GATE_2026-12-19.md
//! Saída:  target/multihop_join_probe_c01d.json (schema aether.multihop_join_c01d/1)
//!
//! Não toca src/, T0, gate nem pisos. Não promove G6. W34 continua NO-GO 20/40.
//! NÃO edita nem substitui examples/multihop_join_probe.rs (commit ab564d9).

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use aether_engine::agent::experts::symbol_phases;
use aether_engine::core::fhrr::FhrrStore;
use aether_engine::core::sha256::sha256_hex;
use aether_engine::knowledge::multihop::{build, Corpus, QuestionKind, R1, R2};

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

/// Mesma agregação do gate: melhor similaridade por nome, `(melhor, score, margem)`.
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

#[derive(Clone)]
struct Query {
    qid: String,
    subject: String,
    kind: String,
}

struct ARow {
    a: String,
    tuples: usize,
}

struct BRow {
    b: Option<String>,
    tuples: usize,
}

/// Fase 1 — só o índice trie. **Não recebe** o gate.
fn run_b(
    queries: &[Query],
    trie_r1: &BTreeMap<&str, Vec<&str>>,
    trie_r2: &BTreeMap<&str, Vec<&str>>,
) -> (Vec<BRow>, usize, u128, u128) {
    let mut rows = Vec::new();
    let mut tuples = 0usize;
    let mut lat = Vec::new();
    for q in queries {
        let t = Instant::now();
        let mut tb = 0usize;
        let mut conts: BTreeSet<&str> = BTreeSet::new();
        if let Some(countries) = trie_r1.get(q.subject.as_str()) {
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
        lat.push(t.elapsed().as_micros());
        tuples += tb;
        let b = if conts.len() == 1 {
            conts.iter().next().map(|s| s.to_string())
        } else {
            None
        };
        rows.push(BRow { b, tuples: tb });
    }
    lat.sort_unstable();
    (rows, tuples, pct(&lat, 0.50), pct(&lat, 0.99))
}

/// Fase 2 — caminho ingênuo do gate. **Não recebe** o gate.
fn run_a(
    queries: &[Query],
    store1: &mut FhrrStore,
    store2: &mut FhrrStore,
    values2: &[String],
    r1: &[f32],
    r2: &[f32],
    mask: &[bool],
) -> (Vec<ARow>, usize, u128, u128) {
    let mut rows = Vec::new();
    let mut tuples = 0usize;
    let mut lat = Vec::new();
    for q in queries {
        let t = Instant::now();
        let h1 = store1.query(&person(&q.subject), r1, mask).expect("hop1");
        let h2 = store2.query(&h1.value, r2, mask).expect("hop2 A");
        let (a, _, _) = aggregate(values2, &h2.value_similarities);
        lat.push(t.elapsed().as_micros());
        let ta = h1.value_similarities.len() + h2.value_similarities.len();
        tuples += ta;
        rows.push(ARow { a, tuples: ta });
    }
    lat.sort_unstable();
    (rows, tuples, pct(&lat, 0.50), pct(&lat, 0.99))
}

struct Gate {
    sha256: String,
    answers: BTreeMap<String, Option<String>>,
}

/// Fase 3 — única leitura do artefato do gate (depois dos braços).
fn load_gate_answers(path: &str) -> Gate {
    let bytes = std::fs::read(path).unwrap_or_default();
    let sha256 = sha256_hex(&bytes);
    let answers = if bytes.is_empty() {
        BTreeMap::new()
    } else {
        let gate: serde_json::Value =
            serde_json::from_slice(&bytes).expect("gate multihop i52 json");
        gate["answers"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|e| {
                        (
                            e["qid"].as_str().unwrap_or("").to_string(),
                            e["answer"].as_str().map(|s| s.to_string()),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    Gate { sha256, answers }
}

fn main() {
    let path = std::env::var("AETHER_MULTIHOP_FACTS")
        .unwrap_or_else(|_| "data/l2_wikidata.jsonl".to_string());
    let corpus = Corpus::load(&path).expect("corpus");
    let manifest = build(&corpus);
    // Fail-closed (C-01p): o esperado só existe em Answerable, e todo
    // Answerable tem esperado. Espelha a premissa W93M §4 nos dados.
    for e in &manifest.entries {
        let answerable = e.kind == QuestionKind::Answerable;
        assert_eq!(
            answerable,
            e.expected.is_some(),
            "manifesto inconsistente: qid={} kind={:?} expected={:?}",
            e.qid,
            e.kind,
            e.expected
        );
    }
    let queries: Vec<Query> = manifest
        .entries
        .iter()
        .map(|e| Query {
            qid: e.qid.clone(),
            subject: e.subject.clone(),
            kind: e.kind.label().to_string(),
        })
        .collect();
    // Só a fase 4 usa isto; run_b/run_a não recebem expected.
    let expecteds: Vec<Option<String>> = manifest
        .entries
        .iter()
        .map(|e| e.expected.clone())
        .collect();

    // ------------------------------------------------------------------ fase 0
    // Índices e stores dos MESMOS fatos (nenhuma referência ao gate aqui).
    let r1 = sym(&format!("r:{R1}"));
    let r2 = sym(&format!("r:{R2}"));
    let mut store1 = FhrrStore::with_traces(D, TRACES).expect("store1");
    let mut store2 = FhrrStore::with_traces(D, TRACES).expect("store2");
    let mut values2 = Vec::new();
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

    // ------------------------------------------------------------------ fase 1
    let (b_rows, tuples_b, p50b, p99b) = run_b(&queries, &trie_r1, &trie_r2);

    // ------------------------------------------------------------------ fase 2
    let (a_rows, tuples_a, p50a, p99a) = run_a(
        &queries,
        &mut store1,
        &mut store2,
        &values2,
        &r1,
        &r2,
        &mask,
    );

    // ------------------------------------------------------------------ fase 3
    // Só aqui o gate é aberto (isolamento por assinatura: fases 1/2 não o recebem).
    let gate = load_gate_answers("target/multihop_i52_gate.json");

    // ------------------------------------------------------------------ fase 4
    let mut equal_gate = 0usize;
    let mut false_act_gate_b = 0usize;
    let mut answered_b = 0usize;
    let mut correct_b = 0usize;
    let mut correct_answerable = 0usize;
    let mut false_act_expected = 0usize;
    let mut rows = Vec::new();
    for (i, q) in queries.iter().enumerate() {
        let gate_b = gate.answers.get(&q.qid).cloned().flatten();
        let b = &b_rows[i].b;
        let a = &a_rows[i].a;
        if b.is_some() {
            answered_b += 1;
        }
        let equal = *b == gate_b;
        if equal {
            equal_gate += 1;
        }
        let fa = b.is_some() && *b != gate_b;
        if fa {
            false_act_gate_b += 1;
        }
        // false_act do esperado: respondeu fora da resposta esperada da consulta.
        let fa_exp = b.is_some() && expecteds[i].as_deref() != b.as_deref();
        if fa_exp {
            false_act_expected += 1;
        }
        if b == &gate_b && gate_b.is_some() {
            correct_b += 1;
        }
        if q.kind == "answerable" && gate_b.as_deref() == Some(a.as_str()) {
            correct_answerable += 1;
        }
        rows.push(format!(
            "{{\"qid\":\"{}\",\"kind\":\"{}\",\"a\":\"{}\",\"b\":{},\"gate_b\":{},\"equal\":{},\"false_act_b\":{},\"tuples_a\":{},\"tuples_b\":{}}}",
            q.qid,
            q.kind,
            a,
            b.as_ref().map(|x| format!("\"{x}\"")).unwrap_or("null".into()),
            gate_b.as_ref().map(|x| format!("\"{x}\"")).unwrap_or("null".into()),
            equal,
            fa,
            a_rows[i].tuples,
            b_rows[i].tuples
        ));
    }

    let ratio = tuples_b as f64 / tuples_a.max(1) as f64;
    let go_b = ratio <= 0.50
        && p50b <= p50a
        && equal_gate == 40
        && false_act_gate_b == 0
        && false_act_expected == 0;
    let h1 = if correct_answerable != 20 {
        "BLOCKED (braco A nao reproduziu 20/20 respondiveis)".to_string()
    } else if go_b {
        "GO".to_string()
    } else {
        format!(
            "NO-GO (ratio {ratio:.3}, p50 {p50b} vs {p50a} us, iguais_gate {equal_gate}/40, false_act_gate {false_act_gate_b}, false_act_expected {false_act_expected})"
        )
    };

    // `arm_b.false_act` = respondeu (B Some) fora da resposta esperada da consulta;
    // `arm_b.false_act_vs_gate` = respondeu diferente do braço cleanup do gate.
    let artifact = format!(
        "{{\n  \"schema\":\"aether.multihop_join_c01d/1\",\n  \"run_id\":\"{}\",\n  \"host\":\"{}\",\n  \"head\":\"{}\",\n  \"seeds\":\"0x1520\",\n  \"baseline_sha256\":\"{}\",\n  \"corpus_sha256\":\"{}\",\n  \"manifest_sha256\":\"{}\",\n  \"baseline_scope\":\"gate+corpus\",\n  \"gate_read_after_arms\":true,\n  \"n_facts\":{},\n  \"queries\":40,\n  \"answers_equal_gate\":{},\n  \"arm_a\":{{\"tuples\":{},\"p50_us\":{},\"p99_us\":{},\"correct_answerable\":{}}},\n  \"arm_b\":{{\"tuples\":{},\"p50_us\":{},\"p99_us\":{},\"answered\":{},\"correct\":{},\"false_act\":{},\"false_act_vs_gate\":{}}},\n  \"tuple_ratio_b_over_a\":{:.4},\n  \"verdict\":{{\"H1\":\"{}\",\"H2\":\"N/A (sem GPU; braco C exige feature gpu)\"}},\n  \"rows\":[{}]\n}}\n",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "UNKNOWN".into()),
        head(),
        gate.sha256,
        corpus.sha256,
        manifest.sha256,
        corpus.facts.len(),
        equal_gate,
        tuples_a,
        p50a,
        p99a,
        correct_answerable,
        tuples_b,
        p50b,
        p99b,
        answered_b,
        correct_b,
        false_act_expected,
        false_act_gate_b,
        ratio,
        h1,
        rows.join(",")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/multihop_join_probe_c01d.json", &artifact).expect("artefato");
    println!("{artifact}");
}
