//! N5 (I5.4): arena ARC-like tipada — ECE da abstenção, curva de candidatos e
//! pass@1/pass@2 juntos, num artefato durável.
//!
//! Mede com a API pública da arena (`generate_task`, `run_pass2_suite`,
//! `run_pass2_calibration`, `program_space`, `induce_pass2_over`):
//!
//! * **pass@1 / pass@2 / abstenções** do seletor real (profundidade 2);
//! * **falso-act do 1º palpite** (respondeu e errou — tem de ser 0);
//! * **ECE** da confiança posterior (massa do grupo vencedor, 10 bins);
//! * **grupos médios** por tarefa respondida (candidatos viáveis);
//! * **curva por profundidade** (1 vs 2): tarefas respondidas e pass@1.
//!
//! Critério pré-registrado (N5 do plano QUASI-QI 2026-12-16 §5):
//! GO = ECE ≤ 0,1 · falso-act = 0 · pass@2 ≥ pass@1.
//! A curva é reportada (não crescente com a biblioteca = leitura desejada).
//!
//! Grava `data/aether_arc_arena.json`. T2 apenas; nenhum pixel no T0.

use aether_engine::quasi_qi::arena::{
    generate_task, induce_pass2, induce_pass2_over, program_space, run_pass2_calibration,
    run_pass2_suite, Pass2Outcome, Task, Transform,
};

const TRANSFORMS: [Transform; 12] = [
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

const PER_TRANSFORM: usize = 8;

fn suite() -> Vec<Task> {
    let mut out = Vec::with_capacity(TRANSFORMS.len() * PER_TRANSFORM);
    for (ti, t) in TRANSFORMS.iter().enumerate() {
        for k in 0..PER_TRANSFORM {
            let seed = 0xA5A5 + (ti * 97 + k) as u64;
            out.push(generate_task(seed, *t, 5, 5));
        }
    }
    out
}

fn main() {
    let tasks = suite();
    let n = tasks.len();

    let rep2 = run_pass2_suite(&tasks);
    let cal = run_pass2_calibration(&tasks);

    // Falso-act do 1º palpite e separação acerto/abstenção.
    let mut wrong_first = 0usize;
    let mut right_first = 0usize;
    for task in &tasks {
        match induce_pass2(task) {
            Pass2Outcome::Attempts { first, .. } => {
                if first == task.test.1 {
                    right_first += 1;
                } else {
                    wrong_first += 1;
                }
            }
            Pass2Outcome::Abstain(_) => {}
        }
    }

    // Curva por profundidade do espaço de programas.
    let mut curve = Vec::new();
    for depth in [1usize, 2] {
        let (mut answered, mut correct, mut groups) = (0usize, 0usize, 0usize);
        for task in &tasks {
            let space = program_space(task, depth);
            match induce_pass2_over(task, &space) {
                Pass2Outcome::Attempts { first, second } => {
                    answered += 1;
                    if first == task.test.1 {
                        correct += 1;
                    }
                    groups += usize::from(first != second) + 1;
                }
                Pass2Outcome::Abstain(_) => {}
            }
        }
        curve.push((depth, answered, correct, groups));
    }

    let p1 = rep2.pass1 as f64 / n as f64;
    let p2 = rep2.pass2 as f64 / n as f64;
    println!(
        "arena n={n} · pass@1 {}/{} ({:.3}) · pass@2 {}/{} ({:.3}) · abstenções {} · falso-act {} · ECE {:.4} · grupos médios {:.3}",
        rep2.pass1, n, p1, rep2.pass2, n, p2, rep2.abstained, wrong_first, cal.ece, cal.mean_groups
    );
    for (depth, answered, correct, groups) in &curve {
        println!(
            "  depth={depth}: respondidas {answered} · pass@1 {correct} · grupos/tarefa {:.3}",
            *groups as f64 / (*answered).max(1) as f64
        );
    }
    let go = cal.ece <= 0.1 && wrong_first == 0 && rep2.pass2 >= rep2.pass1;
    println!("veredito N5: {}", if go { "GO" } else { "NO-GO" });

    let curve_rows: Vec<String> = curve
        .iter()
        .map(|(d, a, c, g)| {
            format!(
                "{{\"depth\":{d},\"answered\":{a},\"pass1\":{c},\"mean_groups\":{:.6}}}",
                *g as f64 / (*a).max(1) as f64
            )
        })
        .collect();
    let json = format!(
        "{{\n  \"schema\":\"aether.arc_arena/1\",\n  \"seed\":\"0xA5A5\",\n  \"tasks\":{n},\n  \"per_transform\":{PER_TRANSFORM},\n  \"transforms\":{},\n  \"pass1\":{},\n  \"pass2\":{},\n  \"abstained\":{},\n  \"false_act_first\":{wrong_first},\n  \"correct_first\":{right_first},\n  \"ece\":{:.6},\n  \"mean_groups\":{:.6},\n  \"verdict\":\"{}\",\n  \"depth_curve\":[\n    {}\n  ]\n}}\n",
        TRANSFORMS.len(),
        rep2.pass1,
        rep2.pass2,
        rep2.abstained,
        cal.ece,
        cal.mean_groups,
        if go { "GO" } else { "NO-GO" },
        curve_rows.join(",\n    ")
    );
    std::fs::write("data/aether_arc_arena.json", json).expect("artefato");
}
