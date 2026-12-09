//! Fase 1 do harness de currículo "quase QI".
//!
//! Duas famílias: 3-SAT plantado (sintética) e **coloração de grafo 3 cores**
//! (real, CNF nativa). Para cada uma, três braços por instância held-out:
//! DPLL plano, + biblioteca da família e + biblioteca **yoked** (as mesmas leis
//! com variáveis permutadas: mesmo tamanho, conhecimento irrelevante).
//!
//! Artefato: `target/aether_curriculum.json` (uma seção por família).
//!
//! Braço LLM: vive no instrumento de linguagem (`tools/hybrid_ablation.py`),
//! não neste harness CNF.
//!
//! ```text
//! cargo run --release --example curriculum_harness
//! ```

use aether_engine::agent::{search_nodes, LawLibrary, LAW_NODE_CAP, LAW_SUPPORT_MIN};
use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::core::law_acceptance::LawCandidate;
use aether_engine::core::logic_pipeline::Clause3;

fn unit(v: usize, s: i8) -> Clause3 {
    Clause3::new2(v, s, v, s)
}

fn rng(seed: u64) -> impl FnMut() -> u64 {
    let mut x = seed | 1;
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    }
}

fn planted_family(n: usize, m: usize, star: &[i8], count: usize, seed: u64) -> Vec<Vec<Clause3>> {
    let mut next = rng(seed);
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

/// Coloração de grafo com 3 cores: cada nó tem exatamente uma cor e arestas
/// exigem cores diferentes. A coloração oculta é `nó % 3`, ancorada no nó 0
/// (sem âncora, a simetria de permutação de cores impede qualquer unidade).
fn coloring_family(
    n_nodes: usize,
    edges_per_node: usize,
    count: usize,
    seed: u64,
) -> (usize, Vec<Vec<Clause3>>) {
    const COLORS: usize = 3;
    let n = n_nodes * COLORS;
    let hidden: Vec<usize> = (0..n_nodes).map(|i| i % COLORS).collect();
    let mut next = rng(seed);
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let mut q = Vec::new();
        // âncora: nó 0 na cor oculta
        q.push(unit(hidden[0], 1));
        for v in 0..n_nodes {
            let (a, b, c) = (COLORS * v, COLORS * v + 1, COLORS * v + 2);
            q.push(Clause3::new3(a, 1, b, 1, c, 1));
            q.push(Clause3::new2(a, -1, b, -1));
            q.push(Clause3::new2(a, -1, c, -1));
            q.push(Clause3::new2(b, -1, c, -1));
        }
        let mut added = 0usize;
        let want = n_nodes * edges_per_node / 2;
        while added < want {
            let u = (next() as usize) % n_nodes;
            let v = (next() as usize) % n_nodes;
            if u == v || hidden[u] == hidden[v] {
                continue;
            }
            for c in 0..COLORS {
                q.push(Clause3::new2(COLORS * u + c, -1, COLORS * v + c, -1));
            }
            added += 1;
        }
        out.push(q);
    }
    (n, out)
}

fn stats(v: &[usize]) -> (f64, f64) {
    let mut s = v.to_vec();
    s.sort_unstable();
    (
        s[s.len() / 2] as f64,
        s[(s.len() * 95 / 100).min(s.len() - 1)] as f64,
    )
}

/// Roda uma família e devolve o fragmento JSON.
fn run_family(
    name: &str,
    n: usize,
    instances: &[Vec<Clause3>],
    train: usize,
    cap: usize,
) -> String {
    let mut lib = LawLibrary::new();
    for q in &instances[..train] {
        lib.observe(q, n, cap);
    }
    lib.retain_supported(train as u32, LAW_SUPPORT_MIN);
    // Yoked rigoroso: mesmo número de leis, variáveis permutadas e sinais
    // aleatórios (≈ metade útil por acaso) — controle conservador.
    let perm: Vec<usize> = (0..n).map(|v| (v * 7 + 3) % n).collect();
    let mut ynext = rng(0x7017_EDD1);
    let yoked = LawLibrary::from_stats(
        lib.laws()
            .iter()
            .map(|l| aether_engine::agent::LawStat {
                var: perm[l.var],
                sign: if ynext() & 1 == 1 { 1 } else { -1 },
                support: l.support,
            })
            .collect(),
    );

    let mut plain = Vec::new();
    let mut with_law = Vec::new();
    let mut yoked_nodes = Vec::new();
    let mut solved = [0usize; 3];
    let mut flips = 0usize;
    let mut verified = 0usize;
    for q in &instances[train..] {
        let (r0, n0) = search_nodes(q, n, cap);
        plain.push(n0);
        solved[0] += usize::from(r0 == Some(true));

        let laws = lib.verified_on(q, n, cap);
        verified += laws.len();
        let mut q2 = q.clone();
        q2.extend_from_slice(&laws);
        let (r1, n1) = search_nodes(&q2, n, cap);
        with_law.push(n1);
        solved[1] += usize::from(r1 == Some(true));

        let laws_y = yoked.verified_on(q, n, cap);
        let mut q3 = q.clone();
        q3.extend_from_slice(&laws_y);
        let (r2, n2) = search_nodes(&q3, n, cap);
        yoked_nodes.push(n2);
        solved[2] += usize::from(r2 == Some(true));

        if (r0 == Some(true) && r1 == Some(false)) || (r0 == Some(false) && r1 == Some(true)) {
            flips += 1;
        }
    }
    let (med_p, p95_p) = stats(&plain);
    let (med_l, p95_l) = stats(&with_law);
    let (med_y, p95_y) = stats(&yoked_nodes);
    let held = instances.len() - train;
    let cand = LawCandidate {
        held_out_err: 1.0 - verified as f64 / (lib.len() * held).max(1) as f64,
        active_terms: 1,
        samples: train as u32,
        residual: (med_l / med_p.max(1.0)).clamp(0.0, 1.0),
    };
    let mdl_ok = cand.accept().is_ok();
    let go = med_l < med_p && med_l <= med_y && flips == 0;
    println!("família {name} · held-out={held} · treino={train}");
    println!(
        "  plano : mediana={med_p:.1} p95={p95_p:.1} resolvidas={}",
        solved[0]
    );
    println!(
        "  +lei  : mediana={med_l:.1} p95={p95_l:.1} resolvidas={}",
        solved[1]
    );
    println!(
        "  yoked : mediana={med_y:.1} p95={p95_y:.1} resolvidas={}",
        solved[2]
    );
    println!(
        "  biblioteca: {} leis · verificadas={verified} · held_out_err={:.3} · MDL={} · inversões={flips}",
        lib.len(),
        cand.held_out_err,
        if mdl_ok { "ok" } else { "rejeitado" }
    );
    println!("  veredito: {}", if go { "GO" } else { "NO-GO" });
    format!(
        "    \"{name}\": {{\n      \"held_out\": {held}, \"train\": {train},\n      \"plain\": {{\"median\": {med_p:.2}, \"p95\": {p95_p:.2}, \"solved\": {}}},\n      \"law\": {{\"median\": {med_l:.2}, \"p95\": {p95_l:.2}, \"solved\": {}}},\n      \"yoked\": {{\"median\": {med_y:.2}, \"p95\": {p95_y:.2}, \"solved\": {}}},\n      \"library\": {{\"laws\": {}, \"verified\": {verified}, \"held_out_err\": {:.4}, \"mdl_accepted\": {mdl_ok}}},\n      \"answer_flips\": {flips}, \"verdict\": \"{}\"\n    }}",
        solved[0], solved[1], solved[2], lib.len(), cand.held_out_err,
        if go { "GO" } else { "NO-GO" }
    )
}

fn main() {
    let cap = LAW_NODE_CAP;
    let star: Vec<i8> = vec![-1; 20];
    let planted = planted_family(20, 200, &star, 15, 0x1111_2222);
    let (cn, coloring) = coloring_family(8, 4, 15, 0x3333_4444);

    let f1 = run_family("3sat_plantado", 20, &planted, 10, cap);
    let f2 = run_family("coloracao_3cores", cn, &coloring, 10, cap);

    let mut h = CanonicalHasher::new();
    h.feed_str("curriculum_harness/2");
    h.feed_u64(20);
    h.feed_u64(cn as u64);
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());
    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"schema\": \"aether.curriculum/2\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"seed\": 0,\n  \"families\": {{\n{f1},\n{f2}\n  }}\n}}\n"
    );
    std::fs::write("target/aether_curriculum.json", json).expect("artefato");
    println!("artefato: target/aether_curriculum.json");
}
