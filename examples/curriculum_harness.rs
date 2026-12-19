//! Harness de currículo "quase QI" endurecido.
//!
//! Famílias: 3-SAT plantado (sintética, com split UNSAT garantido por um bloco
//! de 8 cláusulas sobre 3 variáveis) e coloração de grafo 3 cores (real, CNF
//! nativa). Para cada instância held-out, quatro braços: DPLL plano, +
//! biblioteca da família, + biblioteca **yoked** (mesmo tamanho, conhecimento
//! irrelevante) e + **sondagem fresca** da própria instância (sem biblioteca
//! durável).
//!
//! Mede mediana/média/p90, deltas pareados por instância e custo separado de
//! busca vs verificação de leis. O veredito é estrito: empate com yoked ou
//! fresh é NO-GO para aprendizado durável (plano I1.1). O custo de treino da
//! biblioteca é amortizado e fica fora da conta por instância.
//!
//! Artefato: `target/aether_curriculum.json`.
//!
//! ```text
//! cargo run --release --example curriculum_harness
//! ```

use aether_engine::agent::{search_nodes, LawLibrary, LawStat, LAW_NODE_CAP, LAW_SUPPORT_MIN};
use aether_engine::core::canonical::{digest_hex, CanonicalHasher};
use aether_engine::core::law_acceptance::LawCandidate;
use aether_engine::core::logic_pipeline::Clause3;

// ---------------------------------------------------------------------------
// Famílias
// ---------------------------------------------------------------------------

const PLANTED_N: usize = 24;
const PLANTED_M: usize = 200; // alta densidade: solução plantada única, biblioteca cheia
const PLANTED_COUNT: usize = 60;
const UNSAT_COUNT: usize = 12;
const PLANTED_TRAIN: usize = 15;

const COLOR_NODES: usize = 12;
const COLOR_EDGES: usize = 6;
const COLOR_COUNT: usize = 24;
const COLOR_TRAIN: usize = 12;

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

/// Torna cada instância UNSAT: as 8 cláusulas sobre três variáveis cobrem
/// todas as atribuições possíveis delas.
fn blocked(instances: &mut [Vec<Clause3>]) {
    for q in instances.iter_mut() {
        for bits in 0..8u8 {
            let s0 = if bits & 1 == 0 { 1 } else { -1 };
            let s1 = if bits & 2 == 0 { 1 } else { -1 };
            let s2 = if bits & 4 == 0 { 1 } else { -1 };
            q.push(Clause3::new3(0, s0, 1, s1, 2, s2));
        }
    }
}

/// Coloração de grafo com 3 cores: cada nó tem exatamente uma cor e arestas
/// exigem cores diferentes. A coloração oculta é `nó % 3`, ancorada no nó 0.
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
        q.push(Clause3::new2(hidden[0], 1, hidden[0], 1));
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

// ---------------------------------------------------------------------------
// Braços e métricas
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    Plain,
    Law,
    Yoked,
    Fresh,
}

impl Arm {
    fn label(self) -> &'static str {
        match self {
            Arm::Plain => "plano",
            Arm::Law => "+lei",
            Arm::Yoked => "yoked",
            Arm::Fresh => "fresh",
        }
    }

    fn nodes(self, r: &Row) -> usize {
        match self {
            Arm::Plain => r.plain_n,
            Arm::Law => r.law_n,
            Arm::Yoked => r.yoked_n,
            Arm::Fresh => r.fresh_n,
        }
    }

    fn verify(self, r: &Row) -> usize {
        match self {
            Arm::Plain => 0,
            Arm::Law => r.law_verify_n,
            Arm::Yoked => r.yoked_verify_n,
            Arm::Fresh => r.fresh_probe_n + r.fresh_verify_n,
        }
    }

    fn total(self, r: &Row) -> usize {
        self.nodes(r) + self.verify(r)
    }

    fn answer(self, r: &Row) -> Option<bool> {
        match self {
            Arm::Plain => r.plain,
            Arm::Law => r.law,
            Arm::Yoked => r.yoked,
            Arm::Fresh => r.fresh,
        }
    }

    fn checks(self, r: &Row) -> usize {
        match self {
            Arm::Law => r.law_checks,
            Arm::Yoked => r.yoked_checks,
            Arm::Fresh => r.fresh_checks,
            Arm::Plain => 0,
        }
    }

    fn verified(self, r: &Row) -> usize {
        match self {
            Arm::Law => r.law_verified,
            Arm::Yoked => r.yoked_verified,
            Arm::Fresh => r.fresh_verified,
            Arm::Plain => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Row {
    truth: Option<bool>,
    plain: Option<bool>,
    law: Option<bool>,
    yoked: Option<bool>,
    fresh: Option<bool>,
    plain_n: usize,
    law_n: usize,
    yoked_n: usize,
    fresh_n: usize,
    law_verify_n: usize,
    yoked_verify_n: usize,
    fresh_probe_n: usize,
    fresh_verify_n: usize,
    law_checks: usize,
    yoked_checks: usize,
    fresh_checks: usize,
    law_verified: usize,
    yoked_verified: usize,
    fresh_verified: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct Summary {
    median: f64,
    mean: f64,
    p90: f64,
    search: usize,
    verify: usize,
    total: usize,
    checks: usize,
    verified: usize,
    solved: usize,
    false_act: usize,
    unsound: usize,
}

fn median(v: &[usize]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_unstable();
    s[s.len() / 2] as f64
}

fn mean(v: &[usize]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<usize>() as f64 / v.len() as f64
    }
}

fn p90(v: &[usize]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_unstable();
    s[(s.len() * 9 / 10).min(s.len() - 1)] as f64
}

fn summarize(rows: &[Row], arm: Arm) -> Summary {
    let nodes: Vec<usize> = rows.iter().map(|r| arm.nodes(r)).collect();
    let totals: Vec<usize> = rows.iter().map(|r| arm.total(r)).collect();
    let mut out = Summary {
        median: median(&nodes),
        mean: mean(&nodes),
        p90: p90(&nodes),
        search: nodes.iter().sum(),
        total: totals.iter().sum(),
        ..Default::default()
    };
    for r in rows {
        out.verify += arm.verify(r);
        out.checks += arm.checks(r);
        out.verified += arm.verified(r);
        let ans = arm.answer(r);
        if let (Some(a), Some(t)) = (ans, r.truth) {
            if a == t {
                out.solved += 1;
            } else {
                out.unsound += 1;
                if a {
                    out.false_act += 1;
                }
            }
        }
    }
    out
}

/// `(vitórias, empates, derrotas)` de `a` contra `b`.
fn paired(rows: &[Row], a: Arm, b: Arm, total: bool) -> (usize, usize, usize) {
    let mut w = 0;
    let mut t = 0;
    let mut l = 0;
    for r in rows {
        let (x, y) = if total {
            (a.total(r), b.total(r))
        } else {
            (a.nodes(r), b.nodes(r))
        };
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

/// Critério estrito: ganho de busca sobre o plano; nunca pior que yoked ou
/// fresh na busca; **estritamente** mais barato que os dois no custo total
/// (busca + verificação); deltas pareados de total com mais vitórias que
/// derrotas; zero falso-act e zero respostas erradas.
fn go(rows: &[Row]) -> bool {
    let p = summarize(rows, Arm::Plain);
    let l = summarize(rows, Arm::Law);
    let y = summarize(rows, Arm::Yoked);
    let f = summarize(rows, Arm::Fresh);
    let (wy, _, ly) = paired(rows, Arm::Law, Arm::Yoked, true);
    let (wf, _, lf) = paired(rows, Arm::Law, Arm::Fresh, true);
    l.median < p.median
        && l.median <= y.median
        && l.median <= f.median
        && l.total < y.total
        && l.total < f.total
        && wy > ly
        && wf > lf
        && l.false_act == 0
        && l.unsound == 0
}

// ---------------------------------------------------------------------------
// Execução por família
// ---------------------------------------------------------------------------

struct FamilyReport {
    name: &'static str,
    held_sat: usize,
    held_unsat: usize,
    train: usize,
    laws: usize,
    verified: usize,
    held_out_err: f64,
    mdl_ok: bool,
    train_cost: usize,
    rows: Vec<Row>,
}

fn run_family(
    name: &'static str,
    n: usize,
    sat: &[Vec<Clause3>],
    unsat: &[Vec<Clause3>],
    train: usize,
    cap: usize,
) -> FamilyReport {
    assert!(train < sat.len(), "precisa de treino e held-out");
    let mut lib = LawLibrary::new();
    let mut train_cost = 0usize;
    for q in &sat[..train] {
        train_cost += lib.observe_counted(q, n, cap).nodes;
    }
    lib.retain_supported(train as u32, LAW_SUPPORT_MIN);
    let perm: Vec<usize> = (0..n).map(|v| (v * 7 + 3) % n).collect();
    let mut ynext = rng(0x7017_EDD1);
    let yoked = LawLibrary::from_stats(
        lib.laws()
            .iter()
            .map(|l| LawStat {
                var: perm[l.var],
                sign: if ynext() & 1 == 1 { 1 } else { -1 },
                support: l.support,
            })
            .collect(),
    );

    let mut rows = Vec::with_capacity(sat.len() - train + unsat.len());
    let mut cases: Vec<(&[Clause3], bool)> =
        sat[train..].iter().map(|q| (q.as_slice(), true)).collect();
    cases.extend(unsat.iter().map(|q| (q.as_slice(), false)));
    for (q, truth) in cases {
        let (r0, n0) = search_nodes(q, n, cap);
        let (laws, lc) = lib.verified_on_counted(q, n, cap);
        let mut q2 = q.to_vec();
        q2.extend_from_slice(&laws);
        let (r1, n1) = search_nodes(&q2, n, cap);

        let (ylaws, yc) = yoked.verified_on_counted(q, n, cap);
        let mut q3 = q.to_vec();
        q3.extend_from_slice(&ylaws);
        let (r2, n2) = search_nodes(&q3, n, cap);

        let mut fl = LawLibrary::new();
        let oc = fl.observe_counted(q, n, cap);
        let (flaws, fc) = fl.verified_on_counted(q, n, cap);
        let mut q4 = q.to_vec();
        q4.extend_from_slice(&flaws);
        let (r3, n3) = search_nodes(&q4, n, cap);

        rows.push(Row {
            truth: Some(truth),
            plain: r0,
            law: r1,
            yoked: r2,
            fresh: r3,
            plain_n: n0,
            law_n: n1,
            yoked_n: n2,
            fresh_n: n3,
            law_verify_n: lc.nodes,
            yoked_verify_n: yc.nodes,
            fresh_probe_n: oc.nodes,
            fresh_verify_n: fc.nodes,
            law_checks: lc.checks,
            yoked_checks: yc.checks,
            fresh_checks: fc.checks,
            law_verified: lc.verified,
            yoked_verified: yc.verified,
            fresh_verified: fc.verified,
        });
    }

    let held = rows.len();
    let checks = lib.len().saturating_mul(held).max(1);
    let verified: usize = rows.iter().map(|r| r.law_verified).sum();
    let bad = checks.saturating_sub(verified);
    let p = summarize(&rows, Arm::Plain);
    let l = summarize(&rows, Arm::Law);
    let residual = if p.median == 0.0 {
        1.0
    } else {
        (l.median / p.median).clamp(0.0, 1.0)
    };
    let cand = LawCandidate {
        held_out_err: bad as f64 / checks as f64,
        active_terms: 1,
        samples: train as u32,
        residual,
    };
    FamilyReport {
        name,
        held_sat: sat.len() - train,
        held_unsat: unsat.len(),
        train,
        laws: lib.len(),
        verified,
        held_out_err: cand.held_out_err,
        mdl_ok: cand.accept().is_ok(),
        train_cost,
        rows,
    }
}

fn arm_json(name: &str, s: Summary) -> String {
    format!(
        "        \"{name}\": {{\"median\": {:.2}, \"mean\": {:.2}, \"p90\": {:.2}, \"search\": {}, \"verify\": {}, \"total\": {}, \"checks\": {}, \"verified\": {}, \"solved\": {}, \"false_act\": {}, \"unsound\": {}}}",
        s.median, s.mean, s.p90, s.search, s.verify, s.total, s.checks, s.verified, s.solved,
        s.false_act, s.unsound
    )
}

fn print_family(f: &FamilyReport) -> String {
    println!(
        "família {} · SAT treino={} held-out={} · UNSAT held-out={}",
        f.name, f.train, f.held_sat, f.held_unsat
    );
    for arm in [Arm::Plain, Arm::Law, Arm::Yoked, Arm::Fresh] {
        let s = summarize(&f.rows, arm);
        println!(
            "  {:<6}: mediana={:.1} média={:.1} p90={:.1} · busca={} verif={} total={} · resolvidas={} falso-act={} unsound={}",
            arm.label(),
            s.median,
            s.mean,
            s.p90,
            s.search,
            s.verify,
            s.total,
            s.solved,
            s.false_act,
            s.unsound
        );
    }
    for (a, b) in [(Arm::Law, Arm::Yoked), (Arm::Law, Arm::Fresh)] {
        let (ws, ts, ls) = paired(&f.rows, a, b, false);
        let (wt, tt, lt) = paired(&f.rows, a, b, true);
        println!(
            "  pareado {}×{}: busca W/T/L={ws}/{ts}/{ls} · total W/T/L={wt}/{tt}/{lt}",
            a.label(),
            b.label()
        );
    }
    let verdict = if go(&f.rows) { "GO" } else { "NO-GO" };
    let law = summarize(&f.rows, Arm::Law);
    let fresh = summarize(&f.rows, Arm::Fresh);
    let amortized = law.total + f.train_cost;
    let per_instance = (fresh.total as f64 - law.total as f64) / f.rows.len().max(1) as f64;
    let break_even = if per_instance > 0.0 {
        f.train_cost as f64 / per_instance
    } else {
        f64::INFINITY
    };
    println!(
        "  amortização: treino={} nós · total lei amortizado={} · fresh={} · break-even={:.1} instâncias",
        f.train_cost, amortized, fresh.total, break_even
    );
    println!(
        "  biblioteca: {} leis · verificadas={} · held_out_err={:.3} · MDL={}",
        f.laws,
        f.verified,
        f.held_out_err,
        if f.mdl_ok { "ok" } else { "rejeitado" }
    );
    println!("  veredito: {verdict}");

    let arms: Vec<String> = [Arm::Plain, Arm::Law, Arm::Yoked, Arm::Fresh]
        .iter()
        .map(|&a| arm_json(a.label(), summarize(&f.rows, a)))
        .collect();
    let pair = |a: Arm, b: Arm| {
        let (ws, ts, ls) = paired(&f.rows, a, b, false);
        let (wt, tt, lt) = paired(&f.rows, a, b, true);
        format!("{{\"search\": [{ws}, {ts}, {ls}], \"total\": [{wt}, {tt}, {lt}]}}")
    };
    let break_even_json = if break_even.is_finite() {
        format!("{break_even:.1}")
    } else {
        "null".to_string()
    };
    format!(
        "    \"{name}\": {{\n      \"held_out_sat\": {held_sat}, \"held_out_unsat\": {held_unsat}, \"train\": {train},\n      \"arms\": {{\n{arms}\n      }},\n      \"paired_law_vs_yoked\": {py},\n      \"paired_law_vs_fresh\": {pf},\n      \"amortization\": {{\"train_cost\": {tc}, \"law_total_amortized\": {am}, \"fresh_total\": {ft}, \"break_even_instances\": {be}}},\n      \"library\": {{\"laws\": {laws}, \"verified\": {verified}, \"held_out_err\": {err:.4}, \"mdl_accepted\": {mdl}}},\n      \"verdict\": \"{verdict}\"\n    }}",
        arms = arms.join(",\n"),
        py = pair(Arm::Law, Arm::Yoked),
        pf = pair(Arm::Law, Arm::Fresh),
        tc = f.train_cost,
        am = amortized,
        ft = fresh.total,
        be = break_even_json,
        held_sat = f.held_sat,
        held_unsat = f.held_unsat,
        train = f.train,
        laws = f.laws,
        verified = f.verified,
        err = f.held_out_err,
        mdl = f.mdl_ok,
        verdict = verdict,
        name = f.name,
    )
}

fn main() {
    let cap = LAW_NODE_CAP;
    let star: Vec<i8> = vec![-1; PLANTED_N];
    let planted = planted_family(PLANTED_N, PLANTED_M, &star, PLANTED_COUNT, 0x1111_2222);
    let mut unsat = planted_family(PLANTED_N, PLANTED_M, &star, UNSAT_COUNT, 0x5555_6666);
    blocked(&mut unsat);
    let (cn, coloring) = coloring_family(COLOR_NODES, COLOR_EDGES, COLOR_COUNT, 0x3333_4444);

    let f1 = run_family(
        "3sat_plantado",
        PLANTED_N,
        &planted,
        &unsat,
        PLANTED_TRAIN,
        cap,
    );
    let f2 = run_family("coloracao_3cores", cn, &coloring, &[], COLOR_TRAIN, cap);

    let j1 = print_family(&f1);
    let j2 = print_family(&f2);

    let mut h = CanonicalHasher::new();
    h.feed_str("curriculum_harness/4");
    h.feed_u64(PLANTED_N as u64);
    h.feed_u64(PLANTED_M as u64);
    h.feed_u64(cn as u64);
    let run_id = digest_hex(&h.digest());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into());
    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"schema\": \"aether.curriculum/4\",\n  \"run_id\": \"{run_id}\",\n  \"host\": \"{host}\",\n  \"seed\": 0,\n  \"families\": {{\n{j1},\n{j2}\n  }}\n}}\n"
    );
    std::fs::write("target/aether_curriculum.json", json).expect("artefato");
    println!("artefato: target/aether_curriculum.json");
}
