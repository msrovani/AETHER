//! I3.4 — curva de currículo comprimido com três braços.
//!
//! Emite `data/aether_curriculum_curve.json` com as séries por episódio
//! (com biblioteca, sem biblioteca, yoked), o tamanho acumulado da biblioteca,
//! as médias de cauda e o veredito.
//!
//! ```text
//! cargo run --release --example curriculum_curve
//! ```

use aether_engine::agent::{measure_curriculum_yoked, LAW_NODE_CAP};
use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::core::logic_pipeline::Clause3;

fn planted_family(n: usize, m: usize, count: usize, seed: u64) -> Vec<Vec<Clause3>> {
    let star: Vec<i8> = vec![-1; n];
    let mut x = seed | 1;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    (0..count)
        .map(|_| {
            let mut q = Vec::with_capacity(m);
            while q.len() < m {
                let a = (next() as usize) % n;
                let b = (next() as usize) % n;
                let c = (next() as usize) % n;
                let sa = if next() & 1 == 1 { 1 } else { -1 };
                let sb = if next() & 1 == 1 { 1 } else { -1 };
                let sc = if next() & 1 == 1 { 1 } else { -1 };
                let clause = Clause3::new3(a, sa, b, sb, c, sc);
                if clause.satisfied(&star) {
                    q.push(clause);
                }
            }
            q
        })
        .collect()
}

fn arr(v: &[usize]) -> String {
    v.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn main() {
    let n = 20usize;
    let warmup = 5usize;
    let instances = planted_family(n, 200, 20, 0x5EED_1234);
    let curve = measure_curriculum_yoked(&instances, n, warmup, LAW_NODE_CAP);
    let (with, without, yoked) = curve.tail_means();
    let go = curve.go();

    let mut h = CanonicalHasher::new();
    h.feed_str("aether-curriculum-curve/1");
    h.feed_u64(instances.len() as u64);
    h.feed_u64(with.to_bits());
    h.feed_u64(without.to_bits());
    h.feed_u64(yoked.to_bits());
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());

    let json = format!(
        "{{\n  \"schema\": \"aether.curriculum_curve/1\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"seed\": 0,\n  \"family\": \"3sat_plantado\",\n  \"n\": {n},\n  \"instances\": {},\n  \"warmup\": {warmup},\n  \"series\": {{\n    \"with_library\": [{}],\n    \"without_library\": [{}],\n    \"yoked\": [{}],\n    \"library_size\": [{}]\n  }},\n  \"tail_means\": {{\"with\": {with:.4}, \"without\": {without:.4}, \"yoked\": {yoked:.4}}},\n  \"solved\": {{\"with\": {}, \"without\": {}, \"yoked\": {}}},\n  \"answer_flips\": {},\n  \"verdict\": \"{}\"\n}}\n",
        instances.len(),
        arr(&curve.with_library),
        arr(&curve.without_library),
        arr(&curve.yoked),
        arr(&curve.library_size),
        curve.solved_with,
        curve.solved_without,
        curve.solved_yoked,
        curve.answer_flips,
        if go { "GO" } else { "NO-GO" }
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write("data/aether_curriculum_curve.json", json).expect("artefato");
    println!(
        "I3.4: cauda com={with:.2} sem={without:.2} yoked={yoked:.2} · inversões={} · {}",
        curve.answer_flips,
        if go { "GO" } else { "NO-GO" }
    );
    println!("artefato: data/aether_curriculum_curve.json (run {run_id})");
}
