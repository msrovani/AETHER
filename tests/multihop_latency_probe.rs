//! Sonda exploratória de latência do multihop I5.2 (NÃO promove gate).
//!
//! Mede as seções de `run_arms` do `multihop_i52_gate` para separar custo fixo
//! de custo por traço. O gate congelado não é tocado; isto escreve só em stdout.
//!
//! Rodar:
//! ```text
//! cargo test --features agent --test multihop_latency_probe -- --nocapture
//! ```

#![cfg(feature = "agent")]

use std::time::Instant;

use aether_engine::agent::experts::symbol_phases;
use aether_engine::core::fhrr::FhrrStore;
use aether_engine::core::iso_transfer::MacroSignature;
use aether_engine::core::renormalization::RenormalizationHierarchy;
use aether_engine::knowledge::multihop::{build, Corpus, R1, R2};

const D: usize = 1024;

fn sym(label: &str) -> Vec<f32> {
    symbol_phases(label, D)
}

fn macro_sig(phases: &[f32], coupling: f32) -> Option<MacroSignature> {
    let mut hierarchy = RenormalizationHierarchy::new(phases.len()).ok()?;
    hierarchy.forward(phases).ok()?;
    Some(MacroSignature::from_hierarchy(&hierarchy, coupling))
}

fn time<F: FnMut()>(label: &str, iters: usize, mut f: F) {
    // Aquecimento: uma chamada antes de medir.
    f();
    let t = Instant::now();
    for _ in 0..iters {
        f();
    }
    let us = t.elapsed().as_micros() as f64 / iters as f64;
    println!("{label}: {us:.1} us/call ({iters} iters)");
}

#[test]
#[ignore = "sonda manual de latencia; rodar com --ignored --nocapture"]
fn sonda_latencia_multihop_secoes() {
    let path = std::env::var("AETHER_MULTIHOP_FACTS")
        .unwrap_or_else(|_| "data/l2_wikidata.jsonl".to_string());
    let corpus = Corpus::load(&path).expect("corpus");
    let manifest = build(&corpus);
    let r1 = sym(&format!("r:{R1}"));
    let r2 = sym(&format!("r:{R2}"));
    let mask = vec![true; D];

    for traces in [1usize, 8] {
        let mut store1 = FhrrStore::with_traces(D, traces).expect("store1");
        let mut store2 = FhrrStore::with_traces(D, traces).expect("store2");
        let mut values2 = Vec::new();
        for fact in &corpus.facts {
            match fact.relation.as_str() {
                R1 => {
                    store1
                        .add_fact(
                            &sym(&format!("p:{}", fact.subject)),
                            &r1,
                            &sym(&format!("c:{}", fact.object)),
                        )
                        .expect("add r1");
                }
                R2 if !manifest.excluded.contains(&fact.subject) => {
                    store2
                        .add_fact(
                            &sym(&format!("c:{}", fact.subject)),
                            &r2,
                            &sym(&format!("k:{}", fact.object)),
                        )
                        .expect("add r2");
                    values2.push(fact.object.clone());
                }
                _ => {}
            }
        }
        println!(
            "--- traces={traces}: store1 facts={} store2 facts={} values2={} ---",
            store1.len(),
            store2.len(),
            values2.len()
        );
        let cue = sym(&format!("p:{}", manifest.entries[0].subject));
        time("symbol_phases(D)", 200, || {
            std::hint::black_box(sym(&format!("p:{}", manifest.entries[0].subject)));
        });
        time("store1.query", 50, || {
            std::hint::black_box(store1.query(&cue, &r1, &mask).expect("q1"));
        });
        let h1 = store1.query(&cue, &r1, &mask).expect("h1");
        time("store2.query(h1.value)", 50, || {
            std::hint::black_box(store2.query(&h1.value, &r2, &mask).expect("q2"));
        });
        time("macro_sig(h1.value)", 50, || {
            std::hint::black_box(macro_sig(&h1.value, 0.5));
        });
    }
}
