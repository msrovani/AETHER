//! Transferência G-ISO com controles: estrutura de A reusada em B held-out.
//!
//! Aprende leis na metade de treino de A, projeta por uma permutação conhecida
//! em B (instâncias held-out de A, nunca vistas), e compara quatro braços por
//! instância de B: DPLL plano, biblioteca transferida, yoked (mesmo tamanho,
//! permutação diferente e sinais sorteados) e fresh (sondagem da própria B).
//!
//! Mede se transferência supera o controle irrelevante e a sondagem fresca em
//! busca, e quanto custa em verificação. O custo de treino de A é amortizado.
//!
//! Artefato: `target/aether_transfer_arms.json`.
//!
//! ```text
//! cargo run --release --example transfer_arms_probe
//! ```

use aether_engine::agent::{search_nodes, LawLibrary, LawStat, LAW_NODE_CAP, LAW_SUPPORT_MIN};
use aether_engine::core::logic_pipeline::Clause3;

const N: usize = 20;
const M: usize = 200;
const COUNT: usize = 20;
const TRAIN: usize = 10;

#[derive(Clone, Debug, Default)]
struct Arm {
    search: Vec<usize>,
    probe: Vec<usize>,
    verify: Vec<usize>,
    checks: usize,
    verified: usize,
    solved: usize,
    unsound: usize,
}

impl Arm {
    fn search_total(&self) -> usize {
        self.search.iter().sum()
    }
    fn probe_total(&self) -> usize {
        self.probe.iter().sum()
    }
    fn verify_total(&self) -> usize {
        self.verify.iter().sum()
    }
    fn total(&self) -> usize {
        self.search_total() + self.probe_total() + self.verify_total()
    }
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

fn family(n: usize, m: usize, star: &[i8], count: usize, seed: u64) -> Vec<Vec<Clause3>> {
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

fn permute(q: &[Clause3], perm: &[usize]) -> Vec<Clause3> {
    q.iter()
        .map(|c| {
            if c.k == usize::MAX {
                Clause3::new2(perm[c.i], c.si, perm[c.j], c.sj)
            } else {
                Clause3::new3(perm[c.i], c.si, perm[c.j], c.sj, perm[c.k], c.sk)
            }
        })
        .collect()
}

/// Mede um braço: verifica a biblioteca na instância, resolve com as leis confirmadas.
fn measure(
    arm: &mut Arm,
    lib: &LawLibrary,
    q: &[Clause3],
    n: usize,
    cap: usize,
    plain: Option<bool>,
) {
    let (laws, cost) = lib.verified_on_counted(q, n, cap);
    let mut q2 = q.to_vec();
    q2.extend_from_slice(&laws);
    let (r1, n1) = search_nodes(&q2, n, cap);
    arm.search.push(n1);
    arm.verify.push(cost.nodes);
    arm.checks += cost.checks;
    arm.verified += cost.verified;
    arm.solved += usize::from(r1 == Some(true));
    if r1 != plain {
        arm.unsound += 1;
    }
}

fn median(v: &[usize]) -> f64 {
    let mut s = v.to_vec();
    s.sort_unstable();
    s[s.len() / 2] as f64
}

fn mean(v: &[usize]) -> f64 {
    v.iter().sum::<usize>() as f64 / v.len().max(1) as f64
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

fn line(name: &str, arm: &Arm) {
    println!(
        "  {name:<12}: mediana={:.1} média={:.1} · busca={} sonda={} verif={} total={} · checagens={} confirmadas={} resolvidas={} unsound={}",
        median(&arm.search),
        mean(&arm.search),
        arm.search_total(),
        arm.probe_total(),
        arm.verify_total(),
        arm.total(),
        arm.checks,
        arm.verified,
        arm.solved,
        arm.unsound
    );
}

fn main() {
    let cap = LAW_NODE_CAP;
    let star: Vec<i8> = vec![-1; N];
    let a = family(N, M, &star, COUNT, 0x1111_2222);

    let mut lib = LawLibrary::new();
    let mut train_probe = 0usize;
    for q in &a[..TRAIN] {
        train_probe += lib.observe_counted(q, N, cap).nodes;
    }
    lib.retain_supported(TRAIN as u32, LAW_SUPPORT_MIN);

    // B = imagens held-out de A sob a permutação real.
    let perm: Vec<usize> = (0..N).map(|v| (v * 7 + 3) % N).collect();
    let b: Vec<Vec<Clause3>> = a[TRAIN..].iter().map(|q| permute(q, &perm)).collect();

    let transferred = LawLibrary::from_stats(
        lib.laws()
            .iter()
            .map(|l| LawStat {
                var: perm[l.var],
                sign: l.sign,
                support: l.support,
            })
            .collect(),
    );
    let perm_y: Vec<usize> = (0..N).map(|v| (v * 11 + 5) % N).collect();
    let mut ynext = rng(0x7017_EDD1);
    let yoked = LawLibrary::from_stats(
        lib.laws()
            .iter()
            .map(|l| LawStat {
                var: perm_y[l.var],
                sign: if ynext() & 1 == 1 { 1 } else { -1 },
                support: l.support,
            })
            .collect(),
    );

    let mut plain = Arm::default();
    let mut trans = Arm::default();
    let mut yoke = Arm::default();
    let mut fresh = Arm::default();
    for q in &b {
        let (r0, n0) = search_nodes(q, N, cap);
        plain.search.push(n0);
        plain.solved += usize::from(r0 == Some(true));

        measure(&mut trans, &transferred, q, N, cap, r0);
        measure(&mut yoke, &yoked, q, N, cap, r0);

        let mut fl = LawLibrary::new();
        let oc = fl.observe_counted(q, N, cap);
        let (flaws, fcost) = fl.verified_on_counted(q, N, cap);
        let mut q4 = q.to_vec();
        q4.extend_from_slice(&flaws);
        let (r3, n3) = search_nodes(&q4, N, cap);
        fresh.search.push(n3);
        fresh.probe.push(oc.nodes);
        fresh.verify.push(fcost.nodes);
        fresh.checks += fcost.checks;
        fresh.verified += fcost.verified;
        fresh.solved += usize::from(r3 == Some(true));
        if r3 != r0 {
            fresh.unsound += 1;
        }
    }

    println!(
        "transferência G-ISO · A n={N} m={M} treino={TRAIN} · B held-out={} · biblioteca={} · sonda de treino={train_probe} nós (amortizada)",
        b.len(),
        lib.len()
    );
    line("plano", &plain);
    line("transferida", &trans);
    line("yoked", &yoke);
    line("fresh", &fresh);
    for (x, y, name) in [
        (&trans.search, &yoke.search, "transf×yoked"),
        (&trans.search, &fresh.search, "transf×fresh"),
    ] {
        let (w, t, l) = paired(x, y);
        println!("  pareado busca {name}: W/T/L={w}/{t}/{l}");
    }
    let go = trans.search_total() < plain.search_total()
        && trans.search_total() < yoke.search_total()
        && trans.search_total() < fresh.search_total();
    let total_go = trans.total() < yoke.total() && trans.total() < fresh.total();
    println!(
        "  veredito: busca estrita = {} · custo total = {}",
        if go { "GO" } else { "NO-GO" },
        if total_go { "GO" } else { "NO-GO" }
    );

    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"schema\": \"aether.transfer_arms/1\",\n  \"n\": {N}, \"m\": {M}, \"train\": {TRAIN}, \"held_out\": {}, \"library\": {},\n  \"train_probe_nodes\": {train_probe},\n  \"arms\": {{\n    \"plain\": {{\"search\": {}, \"total\": {}}},\n    \"transferred\": {{\"search\": {}, \"verify\": {}, \"total\": {}, \"verified\": {}, \"unsound\": {}}},\n    \"yoked\": {{\"search\": {}, \"verify\": {}, \"total\": {}, \"verified\": {}, \"unsound\": {}}},\n    \"fresh\": {{\"search\": {}, \"probe\": {}, \"verify\": {}, \"total\": {}, \"verified\": {}, \"unsound\": {}}}\n  }},\n  \"verdict_search_strict\": {go},\n  \"verdict_total\": {total_go}\n}}\n",
        b.len(),
        lib.len(),
        plain.search_total(),
        plain.total(),
        trans.search_total(),
        trans.verify_total(),
        trans.total(),
        trans.verified,
        trans.unsound,
        yoke.search_total(),
        yoke.verify_total(),
        yoke.total(),
        yoke.verified,
        yoke.unsound,
        fresh.search_total(),
        fresh.probe_total(),
        fresh.verify_total(),
        fresh.total(),
        fresh.verified,
        fresh.unsound
    );
    std::fs::write("target/aether_transfer_arms.json", json).expect("artefato");
    println!("artefato: target/aether_transfer_arms.json");
}
