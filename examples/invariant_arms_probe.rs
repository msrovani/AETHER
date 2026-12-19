//! Invariantes lineares com controles: biblioteca durável × yoked × fresh.
//!
//! Família "exatamente um de três" por grupo (CNF explícita) + ruído. A
//! biblioteca aprende invariantes dos testemunhos de treino; o yoked usa o
//! mesmo número com variáveis permutadas; o fresh descobre no testemunho da
//! própria instância held-out. Separa aprendizado durável de verificação
//! genérica e mede custo de descoberta/verificação separado da busca.
//!
//! Artefato: `target/aether_invariant_arms.json`.
//!
//! ```text
//! cargo run --release --example invariant_arms_probe
//! ```

use aether_engine::agent::{measure_invariant_arms, InvariantArm, LAW_NODE_CAP};
use aether_engine::core::logic_pipeline::Clause3;

const GROUPS: usize = 8;
const EXTRA: usize = 30;
const COUNT: usize = 12;
const TRAIN: usize = 6;
const MAX_TERMS: usize = 3;

fn exactly_one_family(groups: usize, extra: usize, count: usize) -> Vec<Vec<Clause3>> {
    let n = groups * 3;
    let mut x = 0x1234_5678_9ABCu64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let mut q = Vec::new();
        let mut star = vec![-1i8; n];
        for g in 0..groups {
            let (a, b, c) = (3 * g, 3 * g + 1, 3 * g + 2);
            let pick = (next() as usize) % 3;
            star[a + pick] = 1;
            q.push(Clause3::new3(a, 1, b, 1, c, 1));
            q.push(Clause3::new2(a, -1, b, -1));
            q.push(Clause3::new2(a, -1, c, -1));
            q.push(Clause3::new2(b, -1, c, -1));
        }
        let target = q.len() + extra;
        while q.len() < target {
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
            if clause.satisfied(&star) {
                q.push(clause);
            }
        }
        out.push(q);
    }
    out
}

fn median(v: &[usize]) -> f64 {
    let mut s = v.to_vec();
    s.sort_unstable();
    s[s.len() / 2] as f64
}

fn mean(v: &[usize]) -> f64 {
    v.iter().sum::<usize>() as f64 / v.len().max(1) as f64
}

fn p90(v: &[usize]) -> f64 {
    let mut s = v.to_vec();
    s.sort_unstable();
    s[(s.len() * 9 / 10).min(s.len() - 1)] as f64
}

fn paired(a: &[usize], b: &[usize]) -> (usize, usize, usize) {
    let (mut w, mut t, mut l) = (0, 0, 0);
    for (&x, &y) in a.iter().zip(b.iter()) {
        if x < y {
            w += 1;
        } else if x == y {
            t += 1;
        } else {
            l += 1;
        }
    }
    (w, t, l)
}

fn line(name: &str, arm: &InvariantArm) {
    println!(
        "  {name:<8}: mediana={:.1} média={:.1} p90={:.1} · busca={} verif={} total={} · checagens={} confirmados={} resolvidas={} unsound={}",
        median(&arm.search),
        mean(&arm.search),
        p90(&arm.search),
        arm.search_total(),
        arm.verify_total(),
        arm.total(),
        arm.checks,
        arm.verified,
        arm.solved,
        arm.unsound
    );
}

fn arm_json(arm: &InvariantArm) -> String {
    format!(
        "{{\"median\": {:.2}, \"mean\": {:.2}, \"p90\": {:.2}, \"search\": {}, \"verify\": {}, \"total\": {}, \"checks\": {}, \"verified\": {}, \"solved\": {}, \"unsound\": {}}}",
        median(&arm.search),
        mean(&arm.search),
        p90(&arm.search),
        arm.search_total(),
        arm.verify_total(),
        arm.total(),
        arm.checks,
        arm.verified,
        arm.solved,
        arm.unsound
    )
}

fn pair_json(a: &[usize], b: &[usize]) -> String {
    let (w, t, l) = paired(a, b);
    format!("[{w}, {t}, {l}]")
}

fn main() {
    let n = GROUPS * 3;
    let fam = exactly_one_family(GROUPS, EXTRA, COUNT);
    let rep = measure_invariant_arms(&fam, n, TRAIN, LAW_NODE_CAP, MAX_TERMS);

    println!(
        "invariantes · família exatamente-um (grupos={GROUPS}, n={n}, treino={TRAIN}, held-out={}) · biblioteca={}",
        COUNT - TRAIN,
        rep.library_size
    );
    line("plano", &rep.plain);
    line("lei", &rep.library);
    line("yoked", &rep.yoked);
    line("fresh", &rep.fresh);
    for (a, b, name) in [
        (&rep.library.search, &rep.yoked.search, "lei×yoked"),
        (&rep.library.search, &rep.fresh.search, "lei×fresh"),
    ] {
        let (w, t, l) = paired(a, b);
        println!("  pareado busca {name}: W/T/L={w}/{t}/{l}");
    }
    println!(
        "  veredito: busca estrita = {} · custo total = {}",
        if rep.go() { "GO" } else { "NO-GO" },
        if rep.total_go() { "GO" } else { "NO-GO" }
    );

    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"schema\": \"aether.invariant_arms/1\",\n  \"family\": \"exactly_one_3\",\n  \"groups\": {GROUPS}, \"n\": {n}, \"train\": {TRAIN}, \"held_out\": {}, \"max_terms\": {MAX_TERMS},\n  \"library_size\": {},\n  \"arms\": {{\n    \"plain\": {},\n    \"law\": {},\n    \"yoked\": {},\n    \"fresh\": {}\n  }},\n  \"paired_search_law_vs_yoked\": {},\n  \"paired_search_law_vs_fresh\": {},\n  \"verdict_search_strict\": {},\n  \"verdict_total\": {}\n}}\n",
        COUNT - TRAIN,
        rep.library_size,
        arm_json(&rep.plain),
        arm_json(&rep.library),
        arm_json(&rep.yoked),
        arm_json(&rep.fresh),
        pair_json(&rep.library.search, &rep.yoked.search),
        pair_json(&rep.library.search, &rep.fresh.search),
        rep.go(),
        rep.total_go()
    );
    std::fs::write("target/aether_invariant_arms.json", json).expect("artefato");
    println!("artefato: target/aether_invariant_arms.json");
}
