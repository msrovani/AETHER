//! E1 — curva de candidatos do currículo de leis, com controles.
//!
//! Família 3-SAT plantada com solução oculta (o backbone emerge da razão alta).
//! Quatro braços por episódio: DPLL plano, biblioteca de leis acumulada,
//! biblioteca **yoked** (mesmo tamanho, conhecimento irrelevante) e **fresh**
//! (sondagem da própria instância, sem biblioteca durável).
//!
//! Emite `target/aether_e1_abd.json` para o `tools/expiry_report.py`.
//!
//! ```text
//! cargo run --release --example law_curriculum_probe
//! ```

use aether_engine::agent::{measure_curriculum_arms, LAW_NODE_CAP};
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
    let rep = measure_curriculum_arms(&instances, n, 5, LAW_NODE_CAP);
    let (plain, law, yoked, fresh) = rep.tail_means();
    let total = instances.len() as f64;
    let acc = |s: usize| s as f64 / total;
    let sum = |v: &[usize]| v.iter().sum::<usize>();
    let go = rep.go();

    println!(
        "E1: cauda plano {plain:.2} -> lei {law:.2} · yoked {yoked:.2} · fresh {fresh:.2} · acerto {:.3}/{:.3}/{:.3}/{:.3} · leis {}",
        acc(rep.solved_plain),
        acc(rep.solved_law),
        acc(rep.solved_yoked),
        acc(rep.solved_fresh),
        rep.library_size.last().copied().unwrap_or(0)
    );
    println!(
        "  custo: verif lei {} · verif yoked {} · sonda fresh {} + verif {} · inversões lei/yoked/fresh {}/{}/{}",
        sum(&rep.law_verify_nodes),
        sum(&rep.yoked_verify_nodes),
        sum(&rep.fresh_probe_nodes),
        sum(&rep.fresh_verify_nodes),
        rep.answer_flips,
        rep.yoked_flips,
        rep.fresh_flips
    );
    let (pt, lt, yt, ft) = rep.tail_totals();
    println!("  custo cauda (busca+verif): plano {pt} · lei {lt} · yoked {yt} · fresh {ft}");
    println!(
        "  veredito: busca estrita (lei < yoked e < fresh) = {} · custo total (lei < yoked e < fresh) = {}",
        if go { "GO" } else { "NO-GO" },
        if rep.total_go() { "GO" } else { "NO-GO" }
    );

    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"source\": \"law_curriculum\",\n  \"instances\": {},\n  \"candidates_before\": {plain:.4},\n  \"candidates_after\": {law:.4},\n  \"yoked_candidates\": {yoked:.4},\n  \"fresh_candidates\": {fresh:.4},\n  \"accuracy_before\": {:.4},\n  \"accuracy_after\": {:.4},\n  \"accuracy_yoked\": {:.4},\n  \"accuracy_fresh\": {:.4},\n  \"laws\": {},\n  \"law_verify_nodes\": {},\n  \"yoked_verify_nodes\": {},\n  \"fresh_probe_nodes\": {},\n  \"fresh_verify_nodes\": {},\n  \"answer_flips\": {},\n  \"yoked_flips\": {},\n  \"fresh_flips\": {},\n  \"tail_totals\": {{\"plain\": {pt}, \"law\": {lt}, \"yoked\": {yt}, \"fresh\": {ft}}},\n  \"total_go\": {},\n  \"strict_go\": {}\n}}\n",
        instances.len(),
        acc(rep.solved_plain),
        acc(rep.solved_law),
        acc(rep.solved_yoked),
        acc(rep.solved_fresh),
        rep.library_size.last().copied().unwrap_or(0),
        sum(&rep.law_verify_nodes),
        sum(&rep.yoked_verify_nodes),
        sum(&rep.fresh_probe_nodes),
        sum(&rep.fresh_verify_nodes),
        rep.answer_flips,
        rep.yoked_flips,
        rep.fresh_flips,
        rep.total_go(),
        go
    );
    std::fs::write("target/aether_e1_abd.json", json).expect("artefato E1");
    println!("artefato: target/aether_e1_abd.json");
}
