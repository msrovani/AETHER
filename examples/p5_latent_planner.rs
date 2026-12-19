//! P5 — sucesso de planejamento vs fidelidade de predição (JEPA) e abstenção.
//!
//! Ambiente "real" = dinâmica latente `z' = tanh(A z + B u)` com descompasso
//! controlado (rotação em `A`). O modelo é o nominal (`A = 0,5·I`, `B = I`).
//! Planeja-se no modelo e **executa-se no real**, comparando dois planejadores:
//!
//! * `macro`: hierarquia por macro-ação repetida (desenho antigo);
//! * `subgoal`: hierarquia por subgoal contínuo na reta `z + t·(goal − z)`.
//!
//! * fidelidade = `||z_modelo_H − z_real_H||²`;
//! * sucesso = distância final ao objetivo abaixo do raio;
//! * abstenção = limiar em erro previsto, escolhido na metade de calibração com
//!   0 falhas, medido na metade de teste.
//!
//! Grava `data/aether_p5_planner.json`. T2 apenas.

use aether_engine::agent::latent_world::LatentWorld;

const HORIZON: usize = 16;
const STRIDE: usize = 4;
const GRID: [f32; 3] = [-1.0, 0.0, 1.0];
const SUBGOAL_STEPS: [f32; 5] = [0.2, 0.4, 0.6, 0.8, 1.0];
const LAMBDA: f32 = 0.001;
const SUCCESS_RADIUS2: f32 = 0.09; // 0,3²
const TASKS_PER_LEVEL: usize = 200;
const LEVELS: [f32; 5] = [0.0, 0.5, 1.0, 1.5, 2.0];

fn next(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])
}

fn real_step(a: [[f32; 2]; 2], z: [f32; 2], u: [f32; 2]) -> [f32; 2] {
    let x = a[0][0] * z[0] + a[0][1] * z[1] + u[0];
    let y = a[1][0] * z[0] + a[1][1] * z[1] + u[1];
    [x.tanh(), y.tanh()]
}

fn real_rollout(a: [[f32; 2]; 2], z0: [f32; 2], plan: &[Vec<f32>]) -> [f32; 2] {
    let mut z = z0;
    for u in plan {
        z = real_step(
            a,
            z,
            [
                u.first().copied().unwrap_or(0.0),
                u.get(1).copied().unwrap_or(0.0),
            ],
        );
    }
    z
}

fn model_final(model: &LatentWorld, z0: [f32; 2], plan: &[Vec<f32>]) -> [f32; 2] {
    let out = model.rollout(&z0, plan);
    [out[0], out[1]]
}

#[derive(Clone, Copy)]
enum Planner {
    Macro,
    Subgoal,
}

impl Planner {
    fn plan(self, model: &LatentWorld, z0: [f32; 2], goal: [f32; 2]) -> Option<Vec<Vec<f32>>> {
        match self {
            Planner::Macro => model.plan_hierarchical(&z0, &goal, HORIZON, STRIDE, &GRID, LAMBDA),
            Planner::Subgoal => model.plan_hierarchical_subgoal(
                &z0,
                &goal,
                HORIZON,
                STRIDE,
                &GRID,
                LAMBDA,
                &SUBGOAL_STEPS,
            ),
        }
    }
}

struct Level {
    mismatch: f32,
    mean_fidelity: f64,
    mean_pred: f64,
    success: f64,
}

struct Eval {
    levels: Vec<Level>,
    ece: f64,
    tau: Option<f32>,
    coverage: f64,
    failures: usize,
    answered: usize,
    failure_rate: f64,
}

/// ECE de `p` (probabilidade declarada de sucesso) contra `y`.
fn ece(p: &[f64], y: &[bool]) -> f64 {
    let n = p.len();
    if n == 0 {
        return 0.0;
    }
    let mut total = 0.0;
    for bin in 0..10 {
        let lo = bin as f64 / 10.0;
        let hi = (bin + 1) as f64 / 10.0;
        let mut count = 0usize;
        let mut p_sum = 0.0;
        let mut y_sum = 0.0;
        for (pi, yi) in p.iter().zip(y) {
            let inside = if bin == 9 {
                *pi >= lo && *pi <= hi
            } else {
                *pi >= lo && *pi < hi
            };
            if inside {
                count += 1;
                p_sum += *pi;
                y_sum += if *yi { 1.0 } else { 0.0 };
            }
        }
        if count > 0 {
            total +=
                (count as f64 / n as f64) * (p_sum / count as f64 - y_sum / count as f64).abs();
        }
    }
    total
}

fn measure(model: &LatentWorld, planner: Planner) -> Eval {
    let mut seed = 0x5EED_2026u64;
    // (fidelidade, erro previsto, sucesso) de todas as tarefas.
    let mut pooled: Vec<(f32, f32, bool)> = Vec::new();
    let mut levels = Vec::new();
    for mismatch in LEVELS {
        let rot = 0.2 * mismatch;
        let a_real = [[0.5, -rot], [rot, 0.5]];
        // Tarefas geradas ANTES de planejar: os dois planejadores veem as mesmas.
        let tasks: Vec<([f32; 2], [f32; 2])> = (0..TASKS_PER_LEVEL)
            .map(|_| {
                let z0 = [next(&mut seed) - 0.5, next(&mut seed) - 0.5];
                let goal = [next(&mut seed) * 1.4 - 0.7, next(&mut seed) * 1.4 - 0.7];
                (z0, goal)
            })
            .collect();
        let (mut fid, mut pred, mut wins) = (0.0f64, 0.0f64, 0usize);
        for &(z0, goal) in &tasks {
            let Some(plan) = planner.plan(model, z0, goal) else {
                continue;
            };
            let mf = model_final(model, z0, &plan);
            let rf = real_rollout(a_real, z0, &plan);
            let pred_err = dist2(mf, goal);
            let fidelity = dist2(mf, rf);
            let ok = dist2(rf, goal) < SUCCESS_RADIUS2;
            fid += f64::from(fidelity);
            pred += f64::from(pred_err);
            wins += usize::from(ok);
            pooled.push((fidelity, pred_err, ok));
        }
        let n = TASKS_PER_LEVEL as f64;
        levels.push(Level {
            mismatch,
            mean_fidelity: fid / n,
            mean_pred: pred / n,
            success: wins as f64 / n,
        });
    }

    // Calibração: p_sucesso = 1/(1 + erro previsto), declarado antes de medir.
    let p: Vec<f64> = pooled
        .iter()
        .map(|(_, e, _)| 1.0 / (1.0 + f64::from(*e)))
        .collect();
    let y: Vec<bool> = pooled.iter().map(|(_, _, ok)| *ok).collect();
    let ece_all = ece(&p, &y);

    // Abstenção: maior limiar de erro previsto com ≤5% de falhas e ≥20 respostas
    // na metade de calibração (par); medido na metade ímpar.
    let cal: Vec<(f32, f32, bool)> = pooled.iter().copied().step_by(2).collect();
    let test: Vec<(f32, f32, bool)> = pooled.iter().copied().skip(1).step_by(2).collect();
    let mut candidates: Vec<f32> = cal.iter().map(|(_, e, _)| *e).collect();
    candidates.sort_by(f32::total_cmp);
    let mut tau = f32::NEG_INFINITY;
    for t in candidates {
        let answered_cal = cal.iter().filter(|(_, e, _)| *e <= t).count();
        let fails_cal = cal.iter().filter(|(_, e, ok)| *e <= t && !*ok).count();
        if answered_cal >= 20 && fails_cal as f64 / answered_cal as f64 <= 0.05 {
            tau = t;
        }
    }
    let mut answered = 0usize;
    let mut failures = 0usize;
    for (_, e, ok) in &test {
        if *e <= tau {
            answered += 1;
            if !*ok {
                failures += 1;
            }
        }
    }
    Eval {
        levels,
        ece: ece_all,
        tau: tau.is_finite().then_some(tau),
        coverage: answered as f64 / test.len().max(1) as f64,
        failures,
        answered,
        failure_rate: failures as f64 / answered.max(1) as f64,
    }
}

fn eval_json(e: &Eval) -> String {
    let levels: Vec<String> = e
        .levels
        .iter()
        .map(|l| {
            format!(
                "{{\"mismatch\":{},\"mean_fidelity\":{:.6},\"mean_predicted_err\":{:.6},\"success_rate\":{:.4}}}",
                l.mismatch, l.mean_fidelity, l.mean_pred, l.success
            )
        })
        .collect();
    let tau = e
        .tau
        .map(|t| format!("{t:.6}"))
        .unwrap_or_else(|| "null".to_string());
    format!(
        "{{\n      \"levels\":[\n        {}\n      ],\n      \"calibration\":{{\"model\":\"p=1/(1+erro_previsto)\",\"ece\":{:.6}}},\n      \"abstention\":{{\"tau\":{tau},\"coverage\":{:.6},\"failures\":{},\"answered\":{},\"failure_rate\":{:.6}}}\n    }}",
        levels.join(",\n        "),
        e.ece,
        e.coverage,
        e.failures,
        e.answered,
        e.failure_rate
    )
}

fn main() {
    let model =
        LatentWorld::new(2, 2, vec![0.5, 0.0, 0.0, 0.5], vec![1.0, 0.0, 0.0, 1.0]).expect("modelo");

    let macro_eval = measure(&model, Planner::Macro);
    let subgoal_eval = measure(&model, Planner::Subgoal);
    for (m, s) in macro_eval.levels.iter().zip(&subgoal_eval.levels) {
        println!(
            "descompasso {:.1}: sucesso macro {:.1}% · subgoal {:.1}% · fidelidade {:.4} / {:.4}",
            m.mismatch,
            100.0 * m.success,
            100.0 * s.success,
            m.mean_fidelity,
            s.mean_fidelity
        );
    }
    println!(
        "calibração ECE: macro {:.4} · subgoal {:.4}",
        macro_eval.ece, subgoal_eval.ece
    );
    for (name, e) in [("macro", &macro_eval), ("subgoal", &subgoal_eval)] {
        println!(
            "abstenção {name}: τ={:?} · cobertura {:.1}% · falhas {}/{} · ECE {:.4}",
            e.tau,
            100.0 * e.coverage,
            e.failures,
            e.answered,
            e.ece
        );
    }

    let json = format!(
        "{{\n  \"schema\":\"aether.p5_planner/2\",\n  \"tier\":\"T2\",\n  \"horizon\":{HORIZON},\n  \"tasks_per_level\":{TASKS_PER_LEVEL},\n  \"subgoal_steps\":{SUBGOAL_STEPS:?},\n  \"planners\":{{\n    \"macro\": {},\n    \"subgoal\": {}\n  }}\n}}\n",
        eval_json(&macro_eval),
        eval_json(&subgoal_eval)
    );
    std::fs::write("data/aether_p5_planner.json", json).expect("artefato");
    println!("artefato: data/aether_p5_planner.json");
}
