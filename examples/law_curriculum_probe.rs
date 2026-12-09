//! E1 — curva de candidatos do currículo de leis.
//!
//! Família 3-SAT plantada com solução oculta (o backbone emerge da razão alta).
//! A biblioteca de leis acumula episódio a episódio; a ablação é o DPLL direto.
//! Emite `target/aether_e1_abd.json` para o `tools/expiry_report.py`.
//!
//! ```text
//! cargo run --release --example law_curriculum_probe
//! ```

use aether_engine::agent::{measure_curriculum, LAW_NODE_CAP};
use aether_engine::core::logic_pipeline::Clause3;

fn family(n: usize, m: usize, star: &[i8], count: usize) -> Vec<Vec<Clause3>> {
    let mut x = 0x5EED_1234_ABCDu64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let mut q = Vec::with_capacity(m);
        while q.len() < m {
            let a = (next() as usize) % n;
            let mut b = (next() as usize) % n;
            let mut c = (next() as usize) % n;
            if a == b {
                b = (b + 1) % n;
            }
            if c == a || c == b {
                c = (c + 1) % n;
                if c == a || c == b {
                    c = (c + 1) % n;
                }
            }
            let sa = if next() & 1 == 1 { 1 } else { -1 };
            let sb = if next() & 1 == 1 { 1 } else { -1 };
            let sc = if next() & 1 == 1 { 1 } else { -1 };
            let clause = Clause3::new3(a, sa, b, sb, c, sc);
            if clause.satisfied(star) {
                q.push(clause);
            }
        }
        out.push(q);
    }
    out
}

fn main() {
    let n = 20usize;
    let star: Vec<i8> = vec![-1; n];
    let instances = family(n, 200, &star, 20);
    let rep = measure_curriculum(&instances, n, 5, LAW_NODE_CAP);
    let (after, before) = rep.tail_means();
    let total = instances.len() as f64;
    let acc_before = rep.solved_without as f64 / total;
    let acc_after = rep.solved_with as f64 / total;
    println!(
        "E1: candidatos (nós, cauda) {before:.2} -> {after:.2} · acerto {acc_before:.3} -> {acc_after:.3} · leis {}",
        rep.laws_after
    );
    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"source\": \"law_curriculum\",\n  \"instances\": {},\n  \"candidates_before\": {before:.4},\n  \"candidates_after\": {after:.4},\n  \"accuracy_before\": {acc_before:.4},\n  \"accuracy_after\": {acc_after:.4},\n  \"laws\": {}\n}}\n",
        instances.len(),
        rep.laws_after
    );
    std::fs::write("target/aether_e1_abd.json", json).expect("artefato E1");
    println!("artefato: target/aether_e1_abd.json");
}
