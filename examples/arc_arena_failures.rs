//! Diagnóstico dos casos em que o 1º palpite da arena erra (N5 follow-up).
//!
//! Não altera a medição de `examples/arc_arena_probe.rs`: reproduz a mesma
//! suíte e imprime, só nos casos `first != verdade`,
//!
//! * identidade (transformada, seed);
//! * a grade de entrada do teste, a esperada, o 1º e o 2º palpite;
//! * os grupos de saída validados com seus pesos MDL (`Σ 2^{−custo}`), para
//!   dizer se o erro é do prior (peso menor para a verdade) ou da validação
//!   (hipótese espúria aceita no treino+validação).
//!
//! T2 apenas; nenhum pixel no T0.

use aether_engine::quasi_qi::arena::{
    generate_task, induce_pass2, induce_pass2_over_with_confidence, program_space, Grid, Task,
    Transform,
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

fn show(name: &str, g: &Grid) {
    println!("    {name}:");
    for y in 0..g.h {
        let row: String = (0..g.w)
            .map(|x| char::from(b'0' + g.get(x, y).unwrap_or(0).min(9)))
            .collect();
        println!("      {row}");
    }
}

fn main() {
    let mut fails = 0usize;
    for (ti, t) in TRANSFORMS.iter().enumerate() {
        for k in 0..PER_TRANSFORM {
            let seed = 0xA5A5 + (ti * 97 + k) as u64;
            let task: Task = generate_task(seed, *t, 5, 5);
            match induce_pass2(&task) {
                aether_engine::quasi_qi::arena::Pass2Outcome::Attempts { first, second } => {
                    if first == task.test.1 {
                        continue;
                    }
                    fails += 1;
                    println!("ERRO: transformada idx={ti} seed=0x{seed:X}");
                    show("teste entrada", &task.test.0);
                    show("esperada", &task.test.1);
                    show("1o palpite", &first);
                    show("2o palpite", &second);
                    let space = program_space(&task, 2);
                    let (_, conf) = induce_pass2_over_with_confidence(&task, &space);
                    println!("    confiança do vencedor: {conf:.4}");
                    // Grupos validados reproduzidos: consistente em treino+validação.
                    let mut groups: Vec<(Grid, f64)> = Vec::new();
                    for p in &space {
                        let ok = task
                            .train
                            .iter()
                            .chain(&task.validation)
                            .all(|(i, o)| p.apply(i) == *o);
                        if !ok {
                            continue;
                        }
                        let out = p.apply(&task.test.0);
                        let w = 2f64.powi(-(p.cost() as i32));
                        match groups.iter_mut().find(|(g, _)| *g == out) {
                            Some((_, acc)) => *acc += w,
                            None => groups.push((out, w)),
                        }
                    }
                    groups
                        .sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                    for (g, w) in &groups {
                        let label = if *g == task.test.1 {
                            "VERDADE"
                        } else if *g == first {
                            "1o palpite"
                        } else {
                            "outro"
                        };
                        println!("    grupo {label}: peso {w:.6}");
                    }
                }
                _ => {}
            }
        }
    }
    println!("total de erros no 1º palpite: {fails}");
}
