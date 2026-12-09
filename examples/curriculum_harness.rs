//! Fase 0 do harness de currículo "quase QI".
//!
//! Um instrumento único, sem mecanismo novo:
//! * famílias procedurais com split treino/held-out;
//! * três braços por instância held-out: DPLL plano, + biblioteca da família,
//!   + biblioteca **yoked** (mesmo tamanho, família irrelevante) para eliminar
//!   o confundidor "mais leis = mais tempo";
//! * artefato com `run_id`, host, seed, métricas pareadas e veredito.
//!
//! GO: mediana com biblioteca < plano **e** ≤ yoked, 0 inversão de resposta.
//!
//! ```text
//! cargo run --release --example curriculum_harness
//! ```

use aether_engine::agent::{search_nodes, LawLibrary, LAW_NODE_CAP, LAW_SUPPORT_MIN};
use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::core::law_acceptance::LawCandidate;
use aether_engine::core::logic_pipeline::Clause3;

fn family(n: usize, m: usize, star: &[i8], count: usize, seed: u64) -> Vec<Vec<Clause3>> {
    let mut x = seed | 1;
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

fn stats(v: &[usize]) -> (f64, f64) {
    let mut s = v.to_vec();
    s.sort_unstable();
    let med = s[s.len() / 2] as f64;
    let p95 = s[(s.len() * 95 / 100).min(s.len() - 1)] as f64;
    (med, p95)
}

fn main() {
    let n = 20usize;
    let m = 200usize;
    let cap = LAW_NODE_CAP;
    let train = 10usize;
    let star_a: Vec<i8> = vec![-1; n];
    // Backbone OPOSTO ao de A: mesma quantidade de leis, nenhuma relevante.
    let star_y: Vec<i8> = vec![1; n];
    let a = family(n, m, &star_a, 15, 0x1111_2222);
    let y = family(n, m, &star_y, train, 0x3333_4444);

    let mut lib = LawLibrary::new();
    for q in &a[..train] {
        lib.observe(q, n, cap);
    }
    lib.retain_supported(train as u32, LAW_SUPPORT_MIN);
    let mut lib_y = LawLibrary::new();
    for q in &y {
        lib_y.observe(q, n, cap);
    }
    lib_y.retain_supported(train as u32, LAW_SUPPORT_MIN);

    let mut plain = Vec::new();
    let mut with_law = Vec::new();
    let mut yoked = Vec::new();
    let mut solved = [0usize; 3];
    let mut flips = 0usize;
    let mut verified = 0usize;
    for q in &a[train..] {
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

        let laws_y = lib_y.verified_on(q, n, cap);
        let mut q3 = q.clone();
        q3.extend_from_slice(&laws_y);
        let (r2, n2) = search_nodes(&q3, n, cap);
        yoked.push(n2);
        solved[2] += usize::from(r2 == Some(true));

        if (r0 == Some(true) && r1 == Some(false)) || (r0 == Some(false) && r1 == Some(true)) {
            flips += 1;
        }
    }

    let (med_p, p95_p) = stats(&plain);
    let (med_l, p95_l) = stats(&with_law);
    let (med_y, p95_y) = stats(&yoked);
    let held = a.len() - train;
    let cand = LawCandidate {
        held_out_err: 1.0 - verified as f64 / (lib.len() * held).max(1) as f64,
        active_terms: 1,
        samples: train as u32,
        residual: (med_l / med_p.max(1.0)).clamp(0.0, 1.0),
    };
    let mdl_ok = cand.accept().is_ok();
    let go = med_l < med_p && med_l <= med_y && flips == 0;
    println!("curriculum v0 · held-out={held} · treino={train}");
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

    let mut h = CanonicalHasher::new();
    h.feed_str("curriculum_harness/1");
    h.feed_u64(n as u64);
    h.feed_u64(m as u64);
    h.feed_u64(train as u64);
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());
    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"schema\": \"aether.curriculum/1\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"seed\": 0,\n  \"held_out\": {held},\n  \"arms\": {{\n    \"plain\": {{\"median\": {med_p:.2}, \"p95\": {p95_p:.2}, \"solved\": {}}},\n    \"law\": {{\"median\": {med_l:.2}, \"p95\": {p95_l:.2}, \"solved\": {}}},\n    \"yoked\": {{\"median\": {med_y:.2}, \"p95\": {p95_y:.2}, \"solved\": {}}}\n  }},\n  \"library\": {{\"laws\": {}, \"verified\": {verified}, \"held_out_err\": {:.4}, \"mdl_accepted\": {mdl_ok}}},\n  \"answer_flips\": {flips},\n  \"verdict\": \"{}\"\n}}\n",
        solved[0], solved[1], solved[2], lib.len(), cand.held_out_err,
        if go { "GO" } else { "NO-GO" }
    );
    std::fs::write("target/aether_curriculum.json", json).expect("artefato");
    println!("artefato: target/aether_curriculum.json");
}
