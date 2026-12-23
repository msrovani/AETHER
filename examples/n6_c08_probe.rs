//! C-08 — extrator de macros por equivalência observacional vs literal.
//!
//! Critério em `docs/W31c08_PREREG_EXTRATOR_EQUIV_2026-12-23.md`.
//! `AETHER_N6_C08_SMOKE=1` roda só as seeds `0x54`/`0x55` e não grava artefato.

use aether_engine::quasi_qi::arena::{Task, Transform};
use aether_engine::quasi_qi::n6_ood::{
    apply_chain, default_macro_probes, extract_macros, extract_macros_equiv,
    search_n6_obs_equiv_capped, task_from_chain, N6Op, SearchStop,
};

const LIB: [Transform; 12] = [
    Transform::Identity,
    Transform::HFlip,
    Transform::VFlip,
    Transform::Rot90,
    Transform::Rot180,
    Transform::GravityDown,
    Transform::MajorityNeighbor,
    Transform::KeepLargest,
    Transform::CropToContent,
    Transform::Tile2x2,
    Transform::ColorSwap(0, 2),
    Transform::FillEnclosed(1),
];
const MOTIFS: usize = 4;
const PER_MOTIF: usize = 5;
const MIN_HARD: usize = 8;
const MAX_TRIES: usize = 200;
const TRAIN: usize = 8;
const VAL: usize = 3;
const CAP_BYTES: usize = 1 << 30;
const OUT: &str = "data/n6_c08_equiv_extractor_2026-12-23.json";

type Chain = Vec<N6Op>;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn op(&mut self) -> N6Op {
        N6Op::N5(LIB[1 + (self.next() as usize) % (LIB.len() - 1)])
    }
}

#[derive(Clone)]
struct Cell {
    generated: usize,
    depth: usize,
    stop: Option<SearchStop>,
    correct: bool,
    winner: Option<Chain>,
}

impl Cell {
    fn hit(&self) -> bool {
        self.stop == Some(SearchStop::Certified) && self.correct
    }
    fn false_act(&self) -> bool {
        self.stop == Some(SearchStop::Certified) && !self.correct
    }
    fn json(&self) -> String {
        let stop = self
            .stop
            .map_or("OverBudget".to_string(), |s| format!("{s:?}"));
        format!(
            "{{\"gen\":{},\"depth\":{},\"stop\":\"{stop}\",\"correct\":{}}}",
            self.generated, self.depth, self.correct
        )
    }
}

/// Aprofundamento iterativo; `generated` soma todas as profundidades visitadas.
fn iterative(task: &Task, atoms: &[Chain], max_depth: usize) -> Cell {
    let mut spent = 0;
    let mut depth = 1;
    loop {
        let run = search_n6_obs_equiv_capped(task, atoms, depth, CAP_BYTES);
        spent += run.generated;
        if run.stop != Some(SearchStop::Exhausted) || depth == max_depth {
            let correct = run
                .winner
                .as_ref()
                .is_some_and(|p| apply_chain(p, &task.test.0) == task.test.1);
            return Cell {
                generated: spent,
                depth,
                stop: run.stop,
                correct,
                winner: run.winner,
            };
        }
        depth += 1;
    }
}

struct Suite {
    tries: usize,
    motifs: Vec<Chain>,
    train: Vec<Task>,
    test: Vec<Task>,
}

fn unsolved(chain: &[N6Op], prims: &[Chain], depth: usize, seed: u64) -> Option<Task> {
    let task = task_from_chain(chain, TRAIN, VAL, seed);
    let run = search_n6_obs_equiv_capped(&task, prims, depth, CAP_BYTES);
    (run.stop == Some(SearchStop::Exhausted)).then_some(task)
}

fn build_suite(seed: u64, prims: &[Chain]) -> Option<Suite> {
    let mut rng = Rng(seed);
    for tries in 1..=MAX_TRIES {
        let mut motifs: Vec<Chain> = Vec::new();
        while motifs.len() < MOTIFS {
            let m: Chain = (0..3).map(|_| rng.op()).collect();
            if !motifs.contains(&m) && unsolved(&m, prims, 2, rng.next()).is_some() {
                motifs.push(m);
            }
        }
        let mut test = Vec::new();
        for (i, a) in motifs.iter().enumerate() {
            for (j, b) in motifs.iter().enumerate() {
                let task_seed = rng.next();
                if i != j {
                    test.extend(unsolved(&[&a[..], &b[..]].concat(), prims, 4, task_seed));
                }
            }
        }
        if test.len() < MIN_HARD {
            continue;
        }
        let mut train = Vec::new();
        for k in 0..PER_MOTIF * MOTIFS {
            let mut chain = motifs[k % MOTIFS].clone();
            let at = if rng.next() % 2 == 0 { 0 } else { chain.len() };
            chain.insert(at, rng.op());
            train.push(task_from_chain(&chain, TRAIN, VAL, rng.next()));
        }
        return Some(Suite {
            tries,
            motifs,
            train,
            test,
        });
    }
    None
}

fn with_macros(prims: &[Chain], bodies: &[Chain]) -> Vec<Chain> {
    let mut atoms = prims.to_vec();
    for b in bodies {
        if !atoms.contains(b) {
            atoms.push(b.clone());
        }
    }
    atoms
}

fn parallel<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let f = &f;
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..n).map(|i| s.spawn(move || f(i))).collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("thread"))
            .collect()
    })
}

fn main() {
    let smoke = std::env::var("AETHER_N6_C08_SMOKE").ok().as_deref() == Some("1");
    let seeds: Vec<u64> = if smoke {
        vec![0x54, 0x55]
    } else {
        (0x4E36_0031..=0x4E36_003A).collect()
    };
    assert!(
        smoke || !std::path::Path::new(OUT).exists(),
        "artefato ja existe: {OUT}"
    );
    let prims: Vec<Chain> = LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect();
    let probes = default_macro_probes();

    // Fase 1: suíte, provas de treino e bibliotecas congeladas (literal vs equiv).
    let learned = parallel(seeds.len(), |s| {
        let suite = build_suite(seeds[s], &prims)?;
        let train: Vec<Cell> = suite
            .train
            .iter()
            .map(|t| iterative(t, &prims, 4))
            .collect();
        let proofs: Vec<Chain> = train.iter().filter_map(|c| c.winner.clone()).collect();
        let lit: Vec<Chain> = extract_macros(&proofs)
            .into_iter()
            .map(|m| m.body)
            .collect();
        let eq: Vec<Chain> = extract_macros_equiv(&proofs, &probes)
            .into_iter()
            .map(|m| m.body)
            .collect();
        Some((suite, train, lit, eq))
    });
    let valid: Vec<usize> = (0..seeds.len()).filter(|s| learned[*s].is_some()).collect();

    // Fase 2: teste pareado. Ordem: [0]=P, [1]=T_lit, [2]=T_eq, [3]=U_eq, [4]=O.
    let tested: Vec<Vec<[Cell; 5]>> = parallel(valid.len(), |v| {
        let get = |i: usize| learned[valid[i % valid.len()]].as_ref().expect("valida");
        let (suite, _, lit, eq) = get(v);
        let atoms_lit = with_macros(&prims, lit);
        let atoms_eq = with_macros(&prims, eq);
        let atoms_u = with_macros(&prims, &get(v + 1).3);
        let atoms_o = with_macros(&prims, &suite.motifs);
        suite
            .test
            .iter()
            .map(|t| {
                [
                    iterative(t, &prims, 6),
                    iterative(t, &atoms_lit, 3),
                    iterative(t, &atoms_eq, 3),
                    iterative(t, &atoms_u, 3),
                    iterative(t, &atoms_o, 3),
                ]
            })
            .collect()
    });

    let (mut g1, mut g2) = (0usize, 0usize);
    let (mut hits, mut fals) = ([0usize; 5], [0usize; 5]);
    let mut over = 0usize;
    let (mut seed_rows, mut rows) = (Vec::new(), Vec::new());
    for (v, cells) in tested.iter().enumerate() {
        let seed = seeds[valid[v]];
        let (suite, train, lit, eq) = learned[valid[v]].as_ref().expect("valida");
        let sum = |k: usize| cells.iter().map(|c| c[k].generated).sum::<usize>();
        let h: Vec<usize> = (0..5)
            .map(|k| cells.iter().filter(|c| c[k].hit()).count())
            .collect();
        for k in 0..5 {
            hits[k] += h[k];
            fals[k] += cells.iter().filter(|c| c[k].false_act()).count();
        }
        over += cells.iter().flatten().filter(|c| c.stop.is_none()).count()
            + train.iter().filter(|c| c.stop.is_none()).count();
        let gen_train: usize = train.iter().map(|c| c.generated).sum();
        let ratio = (gen_train + sum(2)) as f64 / sum(0) as f64;
        g1 += usize::from(h[2] > h[3]);
        g2 += usize::from(ratio <= 0.50);
        seed_rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"tentativas\":{},\"testes\":{},\"provas_treino\":{},\"macros_lit\":{},\"macros_eq\":{},\"gen_treino\":{gen_train},\"gen_p_lit_eq_u_o\":[{},{},{},{},{}],\"acertos_p_lit_eq_u_o\":{h:?},\"razao_g2\":{ratio:.6}}}",
            suite.tries,
            cells.len(),
            train.iter().filter(|c| c.winner.is_some()).count(),
            lit.len(),
            eq.len(),
            sum(0),
            sum(1),
            sum(2),
            sum(3),
            sum(4),
        ));
        for (i, c) in cells.iter().enumerate() {
            rows.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"i\":{i},\"p\":{},\"t_lit\":{},\"t_eq\":{},\"u_eq\":{},\"o\":{}}}",
                c[0].json(),
                c[1].json(),
                c[2].json(),
                c[3].json(),
                c[4].json()
            ));
        }
    }
    let decisao = if valid.len() < seeds.len() || over > 0 {
        "UNKNOWN"
    } else if g1 >= 8 && g2 >= 8 && hits[2] >= hits[0] && hits[2] > hits[1] && fals[2] == 0 {
        "GO"
    } else {
        "NOGO"
    };
    let resumo = format!(
        "validas={}/{} g1={g1} g2={g2} acertos_p_lit_eq_u_o={hits:?} falsos={fals:?} over_budget={over}",
        valid.len(),
        seeds.len()
    );
    println!("c08: decisao={decisao} {resumo}");
    println!("{}", seed_rows.join("\n"));
    if smoke {
        return;
    }
    let json = format!(
        "{{\n\"schema\":\"aether.n6_curriculum/1\",\n\"probe\":\"n6_c08_equiv_extractor\",\n\"pergunta\":\"Agrupar subcadeias equivalentes antes de contar usos recupera mais motivos e fecha o alcance?\",\n\"hipotese\":\"C-08 pre-registrado md/L3/mcp/1798064172603021\",\n\"medida\":\"acertos e candidatos gerados em aprofundamento iterativo\",\n\"artefato\":\"{OUT}\",\n\"host\":\"msrov Windows UTC-3\",\n\"seed\":\"0x4E360031..0x4E36003A\",\n\"versao\":\"0.9.x\",\n\"decisao\":\"{decisao}\",\n\"justificativa\":\"{resumo}; nao promove E1/N6\",\n\"autoridade\":120,\n\"seeds\":[\n{}\n],\n\"rows\":[\n{}\n]\n}}\n",
        seed_rows.join(",\n"),
        rows.join(",\n")
    );
    std::fs::write(OUT, json).expect("c08");
}
