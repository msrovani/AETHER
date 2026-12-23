//! W-15 — contagem por programa do depth diag N6 (sonda; NÃO promove N5).
//!
//! Reproduz a MESMA suíte N5 de `examples/arc_arena_probe.rs` (12 transformadas
//! × 8 seeds, grade 5×5) e, para cada tarefa, compara o espaço de programas em
//! profundidade 1 vs 2:
//!
//! * grupos = saídas distintas no input de teste dos programas que explicam
//!   treino+validação;
//! * programas extras do depth 2 são classificados pelo que fazem no teste:
//!   (a) mesma saída do vencedor depth 1 (só massa MDL),
//!   (b) saída nova e ERRADA vs gabarito (ambiguidade pura),
//!   (c) saída nova e CORRETA (o depth 1 estava errado).
//!
//! Saída: JSON em stdout (copiado para `data/aether_n6_ood_depth_diag.json`).

use aether_engine::quasi_qi::arena::{
    generate_task, program_space, Grid, Program, Task, Transform,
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

/// Grupos de saída validados (treino+validação) com massa MDL `Σ 2^{−custo}`.
fn ranked(space: &[Program], task: &Task) -> Vec<(Grid, f64)> {
    let mut groups: Vec<(Grid, f64)> = Vec::new();
    for p in space {
        let ok = task.train.iter().all(|(i, o)| p.apply(i) == *o)
            && task.validation.iter().all(|(i, o)| p.apply(i) == *o);
        if !ok {
            continue;
        }
        let out = p.apply(&task.test.0);
        let weight = 2f64.powi(-(p.cost() as i32));
        match groups.iter_mut().find(|(g, _)| *g == out) {
            Some((_, w)) => *w += weight,
            None => groups.push((out, weight)),
        }
    }
    groups.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    groups
}

fn main() {
    let tasks = suite();
    let (mut g1_total, mut g2_total) = (0usize, 0usize);
    let (mut progs1, mut progs2) = (0usize, 0usize);
    let (mut class_a, mut class_b, mut class_c) = (0usize, 0usize, 0usize);
    let (mut mass_a, mut mass_b, mut mass_c) = (0.0f64, 0.0f64, 0.0f64);
    let mut tasks_extra = 0usize;
    let mut winner_wrong = 0usize;

    for task in &tasks {
        let space1 = program_space(task, 1);
        let space2 = program_space(task, 2);
        let groups1 = ranked(&space1, task);
        let groups2 = ranked(&space2, task);
        g1_total += groups1.len();
        g2_total += groups2.len();
        progs1 += groups1.len();
        progs2 += groups2.len();
        let winner = groups1.first().map(|(g, _)| g.clone());
        if winner.as_ref() != Some(&task.test.1) {
            winner_wrong += 1;
        }
        let mut had_extra = false;
        for (out, w) in &groups2 {
            if Some(out) == winner.as_ref() {
                continue; // já contava no depth 1 (massa pode ter mudado)
            }
            had_extra = true;
            if *out == task.test.1 {
                class_c += 1;
                mass_c += w;
            } else {
                class_b += 1;
                mass_b += w;
            }
        }
        // Massa que o depth 2 adiciona ao grupo vencedor do depth 1.
        if let Some((_, w2)) = groups2.iter().find(|(g, _)| Some(g) == winner.as_ref()) {
            let w1 = groups1.first().map(|(_, w)| *w).unwrap_or(0.0);
            if *w2 > w1 {
                mass_a += w2 - w1;
                class_a += usize::from(*w2 > w1);
            }
        }
        if had_extra {
            tasks_extra += 1;
        }
    }

    let n = tasks.len();
    println!("{{\"schema\":\"aether.n6_ood_depth_diag/1\",\"tasks\":{n},\"depth1_groups\":{g1_total},\"depth2_groups\":{g2_total},\"depth1_mean\":{:.6},\"depth2_mean\":{:.6},\"tasks_with_extra_group\":{tasks_extra},\"class_a_mass_programs\":{class_a},\"class_b_wrong_new\":{class_b},\"class_c_correct_new\":{class_c},\"mass_a\":{mass_a:.6},\"mass_b\":{mass_b:.6},\"mass_c\":{mass_c:.6},\"depth1_winner_wrong\":{winner_wrong}}}",
        g1_total as f64 / n as f64,
        g2_total as f64 / n as f64,
    );
    let _ = (progs1, progs2);
}
