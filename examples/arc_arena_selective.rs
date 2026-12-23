//! N5 follow-up: abstenção seletiva por confiança na arena ARC-like.
//!
//! Motivação medida (`examples/arc_arena_failures.rs`): os 2 erros do 1º
//! palpite em 96 tarefas são tarefas **ambíguas por construção** (Identity e
//! FillEnclosed(c) validam em treino+validação) e a confiança posterior do
//! vencedor já é baixa nelas (0,4285). Pergunta: dá para converter esses erros
//! em abstenção sem perder cobertura?
//!
//! Protocolo pré-registrado (antes da corrida):
//! * suíte determinística de 480 tarefas (12 transformadas × 40 seeds, 5×5),
//!   metade A = índice par, metade B = índice ímpar;
//! * confiança = `induce_pass2_over_with_confidence` com `program_space(2)`;
//! * τ escolhido **só em A**: menor τ tal que todas as tarefas respondidas em A
//!   com conf ≥ τ estão corretas (τ = 0 se A não tem erro);
//! * B lida uma vez: abster se conf < τ.
//!
//! Critério: **GO** se falso-act(B) = 0 e cobertura(B) ≥ 0,90; senão NO-GO.
//! A medição basal (sem abstenção) também é reportada.
//!
//! Grava `data/aether_arc_arena_selective.json`. T2 apenas.

use aether_engine::quasi_qi::arena::{
    generate_task, induce_pass2_over_with_confidence, program_space, Transform,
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

const PER_TRANSFORM: usize = 40;
const DEFAULT_PER_TRANSFORM: usize = PER_TRANSFORM;

fn per_transform() -> usize {
    std::env::var("AETHER_ARC_PER")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_PER_TRANSFORM)
}

fn out_path() -> String {
    std::env::var("AETHER_ARC_OUT")
        .unwrap_or_else(|_| "data/aether_arc_arena_selective.json".to_string())
}

fn seed_base() -> u64 {
    std::env::var("AETHER_ARC_SEED_BASE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0xA5A5)
}

struct Measured {
    conf: f64,
    correct: bool,
}

fn main() {
    let per = per_transform();
    let base = seed_base();
    let mut measured: Vec<Measured> = Vec::with_capacity(TRANSFORMS.len() * per);
    for (ti, t) in TRANSFORMS.iter().enumerate() {
        for k in 0..per {
            let seed = base + (ti * 97 + k) as u64;
            let task = generate_task(seed, *t, 5, 5);
            let space = program_space(&task, 2);
            let (outcome, conf) = induce_pass2_over_with_confidence(&task, &space);
            match outcome {
                aether_engine::quasi_qi::arena::Pass2Outcome::Attempts { first, .. } => {
                    measured.push(Measured {
                        conf,
                        correct: first == task.test.1,
                    });
                }
                // Abstenção da própria arena: não entra (cobertura separada).
                _ => {}
            }
        }
    }
    let a: Vec<&Measured> = measured
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == 0)
        .map(|(_, m)| m)
        .collect();
    let b: Vec<&Measured> = measured
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, m)| m)
        .collect();
    let halves: [(&str, Vec<&Measured>); 2] = [("A", a), ("B", b)];

    // τ só em A: menor τ tal que todo respondido com conf >= τ acerta.
    let wrong_a: Vec<f64> = halves[0]
        .1
        .iter()
        .filter(|m| !m.correct)
        .map(|m| m.conf)
        .collect();
    let tau = wrong_a.iter().copied().fold(0.0f64, f64::max);
    let tau = if wrong_a.is_empty() { 0.0 } else { tau + 1e-9 };

    let mut rows = Vec::new();
    let mut lines = Vec::new();
    for (name, v) in &halves {
        let n = v.len();
        let wrong = v.iter().filter(|m| !m.correct).count();
        let answered: Vec<&&Measured> = v.iter().filter(|m| m.conf >= tau).collect();
        let wrong_sel = answered.iter().filter(|m| !m.correct).count();
        let coverage = answered.len() as f64 / n.max(1) as f64;
        let precision = if answered.is_empty() {
            f64::NAN
        } else {
            (answered.len() - wrong_sel) as f64 / answered.len() as f64
        };
        // ECE do braço seletivo (10 bins sobre os respondidos).
        let mut bins = [0usize; 10];
        let mut conf_sum = [0.0f64; 10];
        let mut acc_sum = [0usize; 10];
        for m in &answered {
            let idx = ((m.conf * 10.0) as usize).min(9);
            bins[idx] += 1;
            conf_sum[idx] += m.conf;
            acc_sum[idx] += m.correct as usize;
        }
        let ece: f64 = (0..10)
            .filter(|i| bins[*i] > 0)
            .map(|i| {
                let nn = bins[i] as f64;
                (nn / answered.len().max(1) as f64)
                    * ((conf_sum[i] / nn) - (acc_sum[i] as f64 / nn)).abs()
            })
            .sum();
        lines.push(format!(
            "metade {name}: n={n} · erros {wrong} · τ={tau:.4} · respondidas {} · cobertura {coverage:.3} · falso-act {wrong_sel} · precisão {precision:.3} · ECE {ece:.4}",
            answered.len()
        ));
        rows.push(format!(
            "{{\"half\":\"{name}\",\"n\":{n},\"errors_baseline\":{wrong},\"tau\":{tau:.6},\"answered\":{},\"coverage\":{coverage:.6},\"false_act\":{wrong_sel},\"precision\":{precision:.6},\"ece\":{ece:.6}}}",
            answered.len()
        ));
    }
    for l in &lines {
        println!("{l}");
    }
    // GO avaliado só na metade B (a que não escolheu τ).
    let b_wrong_sel = halves[1]
        .1
        .iter()
        .filter(|m| m.conf >= tau && !m.correct)
        .count();
    let b_cov = halves[1].1.iter().filter(|m| m.conf >= tau).count() as f64
        / halves[1].1.len().max(1) as f64;
    let go = b_wrong_sel == 0 && b_cov >= 0.90;
    println!(
        "veredito N5-seletivo (B): falso-act {b_wrong_sel} · cobertura {b_cov:.3} → {}",
        if go { "GO" } else { "NO-GO" }
    );
    let json = format!(
        "{{\n  \"schema\":\"aether.arc_arena_selective/1\",\n  \"criterion\":\"GO se falso-act(B)=0 e cobertura(B)>=0.90; tau so em A\",\n  \"seed_base\":{base},\n  \"per_transform\":{per},\n  \"tasks\":{},\n  \"tau\":{tau:.6},\n  \"verdict\":\"{}\",\n  \"halves\":[\n    {}\n  ]\n}}\n",
        measured.len(),
        if go { "GO" } else { "NO-GO" },
        rows.join(",\n    ")
    );
    std::fs::write(out_path(), json).expect("artefato");
}
