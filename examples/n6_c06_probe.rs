//! C-06 — macros em depth 3 vs primitivas podadas em depth 3 a 6.
//!
//! Critério em `docs/W31c06_PREREG_MACROS_VS_PROFUNDIDADE_2026-12-23.md`.
//! `AETHER_N6_C06_SMOKE=1` roda só a seed `0x51` e não grava artefato.

use std::time::Instant;

use aether_engine::quasi_qi::arena::{Task, Transform};
use aether_engine::quasi_qi::n6_ood::{
    apply_chain, extract_macros, ramp_tasks, search_n6_obs_equiv_capped, N6Op, SearchStop,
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
const TASKS: usize = 50;
const PERIOD: usize = 10;
const TRAIN: usize = 8;
const VAL: usize = 3;
const MACRO_DEPTH: usize = 3;
const PRIM_DEPTH: usize = 6;
const CAP_BYTES: usize = 3 << 29; // 1,5 GiB lógicos
const OUT: &str = "data/n6_c06_macros_vs_depth_2026-12-23.json";

type Atoms = Vec<Vec<N6Op>>;

/// Uma busca medida. `stop = None` = teto de memória.
#[derive(Clone, Copy, Default)]
struct Cell {
    generated: usize,
    us: u128,
    peak: usize,
    stop: Option<SearchStop>,
    correct: bool,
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
            "{{\"gen\":{},\"us\":{},\"peak\":{},\"stop\":\"{stop}\",\"correct\":{}}}",
            self.generated, self.us, self.peak, self.correct
        )
    }
}

fn measure(task: &Task, atoms: &Atoms, depth: usize) -> (Cell, Option<Vec<N6Op>>) {
    let start = Instant::now();
    let run = search_n6_obs_equiv_capped(task, atoms, depth, CAP_BYTES);
    let us = start.elapsed().as_micros();
    let correct = run
        .winner
        .as_ref()
        .is_some_and(|p| apply_chain(p, &task.test.0) == task.test.1);
    let cell = Cell {
        generated: run.generated,
        us,
        peak: run.peak_bytes,
        stop: run.stop,
        correct,
    };
    (cell, run.winner)
}

/// Aprofundamento iterativo: menor depth cuja parada não é `Exhausted`.
fn iterative(cells: &[Cell]) -> Cell {
    *cells
        .iter()
        .find(|c| c.stop != Some(SearchStop::Exhausted))
        .unwrap_or(&cells[cells.len() - 1])
}

/// Linha por tarefa: M e P por depth (índice 0 = depth 1), mais Y.
struct Row {
    macros: usize,
    m: Vec<Cell>,
    p: Vec<Cell>,
    y: Cell,
}

/// Braço M: devolve células por tarefa e os átomos usados em cada tarefa.
fn run_macro_arm(tasks: &[Task], prims: &Atoms) -> (Vec<Vec<Cell>>, Vec<Atoms>) {
    let (mut proofs, mut atoms) = (Vec::new(), prims.clone());
    let (mut cells, mut used) = (Vec::new(), Vec::new());
    for (index, task) in tasks.iter().enumerate() {
        if index > 0 && index % PERIOD == 0 {
            atoms = prims.clone();
            for m in extract_macros(&proofs) {
                if !atoms.contains(&m.body) {
                    atoms.push(m.body);
                }
            }
        }
        let mut per_depth = Vec::new();
        let mut winner = None;
        for depth in 1..=MACRO_DEPTH {
            let (cell, w) = measure(task, &atoms, depth);
            per_depth.push(cell);
            winner = w;
        }
        proofs.extend(winner);
        cells.push(per_depth);
        used.push(atoms.clone());
    }
    (cells, used)
}

fn sum(rows: &[Row], f: impl Fn(&Row) -> u128) -> u128 {
    rows.iter().map(f).sum()
}

fn count(rows: &[Row], f: impl Fn(&Row) -> bool) -> usize {
    rows.iter().filter(|r| f(r)).count()
}

fn main() {
    let smoke = std::env::var("AETHER_N6_C06_SMOKE").ok().as_deref() == Some("1");
    let seeds: Vec<u64> = if smoke {
        vec![0x51]
    } else {
        (0x4E36_0011..=0x4E36_0015).collect()
    };
    assert!(
        smoke || !std::path::Path::new(OUT).exists(),
        "artefato ja existe: {OUT}"
    );
    let prims: Atoms = LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect();
    let tasks: Vec<Vec<Task>> = seeds
        .iter()
        .map(|s| ramp_tasks(TASKS, *s, &LIB, TRAIN, VAL))
        .collect();
    let arms: Vec<_> = tasks.iter().map(|t| run_macro_arm(t, &prims)).collect();

    let mut all: Vec<Vec<Row>> = Vec::new();
    for (s, seed_tasks) in tasks.iter().enumerate() {
        let yoked = &arms[(s + 1) % arms.len()].1;
        let mut rows = Vec::new();
        for (i, task) in seed_tasks.iter().enumerate() {
            rows.push(Row {
                macros: arms[s].1[i].len() - prims.len(),
                m: arms[s].0[i].clone(),
                p: (1..=PRIM_DEPTH)
                    .map(|d| measure(task, &prims, d).0)
                    .collect(),
                y: measure(task, &yoked[i], MACRO_DEPTH).0,
            });
        }
        eprintln!("seed 0x{:X} pronta", seeds[s]);
        all.push(rows);
    }

    let last_m = MACRO_DEPTH - 1;
    let total = |f: &dyn Fn(&Row) -> bool| all.iter().map(|r| count(r, f)).sum::<usize>();
    let hits_m = total(&|r| r.m[last_m].hit());
    let hits_p: Vec<usize> = (0..PRIM_DEPTH).map(|d| total(&|r| r.p[d].hit())).collect();
    let reached = (3..=PRIM_DEPTH).find(|d| hits_p[d - 1] >= hits_m);
    let d_star = reached.unwrap_or(PRIM_DEPTH);
    let hits_y = total(&|r| r.y.hit());
    let hits_id_m = total(&|r| iterative(&r.m).hit());
    let hits_id_p = total(&|r| iterative(&r.p).hit());
    let false_m = total(&|r| r.m[last_m].false_act());
    let false_id_m = total(&|r| iterative(&r.m).false_act());
    let false_id_p = total(&|r| iterative(&r.p).false_act());
    let false_y = total(&|r| r.y.false_act());
    let false_p: Vec<usize> = (0..PRIM_DEPTH)
        .map(|d| total(&|r| r.p[d].false_act()))
        .collect();
    let over = total(&|r| r.p.iter().chain(&r.m).any(|c| c.stop.is_none()));

    let (mut g1, mut g2, mut g4) = (0usize, 0usize, 0usize);
    let (mut seed_rows, mut json_rows) = (Vec::new(), Vec::new());
    for (seed, rows) in seeds.iter().zip(&all) {
        let gen_m = sum(rows, |r| r.m[last_m].generated as u128);
        let gen_p = sum(rows, |r| r.p[d_star - 1].generated as u128);
        let id_m = sum(rows, |r| iterative(&r.m).generated as u128);
        let id_p = sum(rows, |r| iterative(&r.p).generated as u128);
        let us_m = sum(rows, |r| r.m[last_m].us);
        let us_p = sum(rows, |r| r.p[d_star - 1].us);
        let (r1, r2) = (gen_m as f64 / gen_p as f64, id_m as f64 / id_p as f64);
        g1 += usize::from(r1 <= 0.50);
        g2 += usize::from(r2 < 1.00);
        g4 += usize::from(us_m <= us_p);
        let hits: Vec<String> = (0..PRIM_DEPTH)
            .map(|d| count(rows, |r| r.p[d].hit()).to_string())
            .collect();
        let peak = |f: &dyn Fn(&Row) -> usize| rows.iter().map(f).max().unwrap_or(0);
        seed_rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"gen_m\":{gen_m},\"gen_p_dstar\":{gen_p},\"razao_g1\":{r1:.6},\"gen_id_m\":{id_m},\"gen_id_p\":{id_p},\"razao_g2\":{r2:.6},\"us_m\":{us_m},\"us_p_dstar\":{us_p},\"acertos_m\":{},\"acertos_y\":{},\"acertos_p_d1a6\":[{}],\"pico_m\":{},\"pico_p_dstar\":{},\"pico_p6\":{}}}",
            count(rows, |r| r.m[last_m].hit()),
            count(rows, |r| r.y.hit()),
            hits.join(","),
            peak(&|r| r.m[last_m].peak),
            peak(&|r| r.p[d_star - 1].peak),
            peak(&|r| r.p[PRIM_DEPTH - 1].peak),
        ));
        for (i, r) in rows.iter().enumerate() {
            let list = |c: &[Cell]| c.iter().map(Cell::json).collect::<Vec<_>>().join(",");
            json_rows.push(format!(
                "{{\"seed\":\"0x{seed:X}\",\"task\":{i},\"macros\":{},\"m\":[{}],\"p\":[{}],\"y\":{}}}",
                r.macros,
                list(&r.m),
                list(&r.p),
                r.y.json()
            ));
        }
    }
    let go =
        g1 >= 4 && g2 >= 4 && hits_id_m >= hits_id_p && false_m == 0 && false_id_m == 0 && g4 >= 4;
    let decisao = if go { "GO" } else { "NOGO" };
    let resumo = format!(
        "d_star={d_star} alcancou={} g1={g1}/5 g2={g2}/5 g4={g4}/5 acertos_m={hits_m} acertos_p={hits_p:?} acertos_y={hits_y} acertos_id_m={hits_id_m} acertos_id_p={hits_id_p} falso_m={false_m} falso_id_m={false_id_m} falso_id_p={false_id_p} falso_y={false_y} falso_p={false_p:?} over_budget={over}",
        reached.is_some()
    );
    println!("c06: decisao={decisao} {resumo}");
    println!("{}", seed_rows.join("\n"));
    if smoke {
        return;
    }
    let json = format!(
        "{{\n\"schema\":\"aether.n6_curriculum/1\",\n\"probe\":\"n6_c06_macros_vs_depth\",\n\"pergunta\":\"O alcance das macros vem da biblioteca ou basta buscar primitivas mais fundo?\",\n\"hipotese\":\"C-06 pre-registrado md/L3/mcp/1798062480955014\",\n\"medida\":\"candidatos gerados, tempo de parede, pico logico de bytes e acertos\",\n\"artefato\":\"{OUT}\",\n\"host\":\"msrov Windows UTC-3\",\n\"seed\":\"0x4E360011..0x4E360015\",\n\"versao\":\"0.9.x\",\n\"decisao\":\"{decisao}\",\n\"justificativa\":\"{resumo}; nao promove E1/N6\",\n\"autoridade\":120,\n\"config\":{{\"macro_depth\":{MACRO_DEPTH},\"prim_depth\":{PRIM_DEPTH},\"train_pairs\":{TRAIN},\"val_pairs\":{VAL},\"tasks_per_seed\":{TASKS},\"period\":{PERIOD},\"cap_bytes\":{CAP_BYTES}}},\n\"seeds\":[\n{}\n],\n\"rows\":[\n{}\n]\n}}\n",
        seed_rows.join(",\n"),
        json_rows.join(",\n")
    );
    std::fs::write(OUT, json).expect("c06");
}
