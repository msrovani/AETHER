//! P5 — sucesso de planejamento vs fidelidade de predição (JEPA) e abstenção.
//!
//! Ambiente "real" = dinâmica latente `z' = tanh(A z + B u)` com descompasso
//! controlado (rotação em `A`). O modelo é o nominal (`A = 0,5·I`, `B = I`).
//! Planeja-se no modelo e **executa-se no real**, comparando dois planejadores:
//!
//! * `macro`: hierarquia por macro-ação repetida (desenho antigo);
//! * `subgoal`: hierarquia por subgoal contínuo na reta `z + t·(goal − z)`.
//!
//! Calibração: o erro previsto pelo modelo é ~0 mesmo quando o real degrada, então
//! ele não pode ser o escore. O escore novo é o **resíduo online do prefixo**
//! (`||z_modelo − z_real||²` nos primeiros passos), que é observável em
//! implantação e cresce com o descompasso. A confiança é ajustada por isotônica
//! na metade de calibração e avaliada na metade de teste; a abstenção escolhe o
//! limiar só na calibração.
//!
//! Grava `data/aether_p5_planner.json`. T2 apenas.

use aether_engine::agent::latent_world::LatentWorld;

const HORIZON: usize = 16;
const STRIDE: usize = 4;
const GRID: [f32; 3] = [-1.0, 0.0, 1.0];
const SUBGOAL_STEPS: [f32; 5] = [0.2, 0.4, 0.6, 0.8, 1.0];
const LAMBDA: f32 = 0.001;
const SUCCESS_RADIUS2: f32 = 0.09; // 0,3²
const PROBE_STEPS: usize = 4;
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

/// Executa no real e devolve `(final, resíduo² do prefixo)`; o resíduo compara
/// o estado real com o que o modelo previa após cada ação.
fn real_trace(
    a: [[f32; 2]; 2],
    model: &LatentWorld,
    z0: [f32; 2],
    plan: &[Vec<f32>],
    probe: usize,
) -> ([f32; 2], f32) {
    let mut zr = z0;
    let mut zm = z0.to_vec();
    let mut next_z = [0.0f32; 2];
    let mut resid = 0.0f32;
    for (t, u) in plan.iter().enumerate() {
        let uv = [
            u.first().copied().unwrap_or(0.0),
            u.get(1).copied().unwrap_or(0.0),
        ];
        zr = real_step(a, zr, uv);
        model.step(&zm, &uv, &mut next_z);
        zm.copy_from_slice(&next_z);
        if t < probe {
            resid += dist2(zr, [zm[0], zm[1]]);
        }
    }
    (zr, resid)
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

#[derive(Clone, Copy)]
struct TaskSample {
    pred_err: f32,
    prefix_res: f32,
    ok: bool,
}

struct Level {
    mismatch: f32,
    mean_fidelity: f64,
    mean_pred: f64,
    success: f64,
}

struct Calibration {
    ece_old: f64,
    ece_res_cal: f64,
    ece_res_test: f64,
    blocks: usize,
    tau: Option<f64>,
    coverage: f64,
    failures: usize,
    answered: usize,
    failure_rate: f64,
}

struct Eval {
    levels: Vec<Level>,
    cal: Calibration,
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

/// Isotônica (PAV) sobre `(escore, sucesso)`; devolve `(teto_do_bloco, média)`.
fn isotonic_fit(points: &[(f32, bool)]) -> Vec<(f32, f64)> {
    let mut pts: Vec<(f32, f64)> = points
        .iter()
        .map(|&(x, y)| (x, if y { 1.0 } else { 0.0 }))
        .collect();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Blocos: (x_min, x_max, soma_y, contagem).
    let mut blocks: Vec<(f32, f32, f64, usize)> = Vec::new();
    for (x, y) in pts {
        blocks.push((x, x, y, 1));
        while blocks.len() >= 2 {
            let (a, b) = (blocks[blocks.len() - 2], blocks[blocks.len() - 1]);
            if a.2 / a.3 as f64 <= b.2 / b.3 as f64 {
                break;
            }
            blocks.pop();
            blocks.pop();
            blocks.push((a.0, b.1, a.2 + b.2, a.3 + b.3));
        }
    }
    blocks
        .into_iter()
        .map(|(_, hi, sy, c)| (hi, sy / c as f64))
        .collect()
}

fn isotonic_apply(blocks: &[(f32, f64)], x: f32) -> f64 {
    for &(hi, m) in blocks {
        if x <= hi {
            return m;
        }
    }
    blocks.last().map(|b| b.1).unwrap_or(0.0)
}

fn calibrate(samples: &[TaskSample]) -> Calibration {
    let cal: Vec<&TaskSample> = samples.iter().step_by(2).collect();
    let test: Vec<&TaskSample> = samples.iter().skip(1).step_by(2).collect();

    let old_p: Vec<f64> = samples
        .iter()
        .map(|s| 1.0 / (1.0 + f64::from(s.pred_err)))
        .collect();
    let old_y: Vec<bool> = samples.iter().map(|s| s.ok).collect();
    let ece_old = ece(&old_p, &old_y);

    // Escore: menor resíduo = maior confiança (isotônica exige ordem crescente).
    let fit: Vec<(f32, bool)> = cal.iter().map(|s| (-s.prefix_res, s.ok)).collect();
    let blocks = isotonic_fit(&fit);
    let p_cal: Vec<f64> = cal
        .iter()
        .map(|s| isotonic_apply(&blocks, -s.prefix_res))
        .collect();
    let y_cal: Vec<bool> = cal.iter().map(|s| s.ok).collect();
    let p_test: Vec<f64> = test
        .iter()
        .map(|s| isotonic_apply(&blocks, -s.prefix_res))
        .collect();
    let y_test: Vec<bool> = test.iter().map(|s| s.ok).collect();

    let mut cand: Vec<f64> = p_cal.clone();
    cand.sort_by(f64::total_cmp);
    cand.dedup();
    let mut tau = None;
    for t in cand {
        let answered = p_cal.iter().filter(|&&p| p >= t).count();
        let fails = p_cal
            .iter()
            .zip(&y_cal)
            .filter(|(&p, &ok)| p >= t && !ok)
            .count();
        if answered >= 20 && fails as f64 / answered as f64 <= 0.05 {
            tau = Some(t);
            break;
        }
    }
    let (answered, failures) = match tau {
        Some(t) => {
            let answered = p_test.iter().filter(|&&p| p >= t).count();
            let failures = p_test
                .iter()
                .zip(&y_test)
                .filter(|(&p, &ok)| p >= t && !ok)
                .count();
            (answered, failures)
        }
        None => (0, 0),
    };
    Calibration {
        ece_old,
        ece_res_cal: ece(&p_cal, &y_cal),
        ece_res_test: ece(&p_test, &y_test),
        blocks: blocks.len(),
        tau,
        coverage: answered as f64 / test.len().max(1) as f64,
        failures,
        answered,
        failure_rate: failures as f64 / answered.max(1) as f64,
    }
}

fn measure(model: &LatentWorld, planner: Planner) -> Eval {
    let mut seed = 0x5EED_2026u64;
    let mut samples: Vec<TaskSample> = Vec::new();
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
            let (rf, prefix_res) = real_trace(a_real, model, z0, &plan, PROBE_STEPS);
            let pred_err = dist2(mf, goal);
            let fidelity = dist2(mf, rf);
            let ok = dist2(rf, goal) < SUCCESS_RADIUS2;
            fid += f64::from(fidelity);
            pred += f64::from(pred_err);
            wins += usize::from(ok);
            samples.push(TaskSample {
                pred_err,
                prefix_res,
                ok,
            });
        }
        let n = TASKS_PER_LEVEL as f64;
        levels.push(Level {
            mismatch,
            mean_fidelity: fid / n,
            mean_pred: pred / n,
            success: wins as f64 / n,
        });
    }
    Eval {
        levels,
        cal: calibrate(&samples),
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
        .cal
        .tau
        .map(|t| format!("{t:.6}"))
        .unwrap_or_else(|| "null".to_string());
    format!(
        "{{\n      \"levels\":[\n        {}\n      ],\n      \"calibration\":{{\"model\":\"isotônica(resíduo online do prefixo)\",\"ece_old\":{:.6},\"ece_res_cal\":{:.6},\"ece_res_test\":{:.6},\"blocks\":{}}},\n      \"abstention\":{{\"tau\":{tau},\"coverage\":{:.6},\"failures\":{},\"answered\":{},\"failure_rate\":{:.6}}}\n    }}",
        levels.join(",\n        "),
        e.cal.ece_old,
        e.cal.ece_res_cal,
        e.cal.ece_res_test,
        e.cal.blocks,
        e.cal.coverage,
        e.cal.failures,
        e.cal.answered,
        e.cal.failure_rate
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
    for (name, e) in [("macro", &macro_eval), ("subgoal", &subgoal_eval)] {
        println!(
            "calibração {name}: ECE antigo {:.4} · resíduo cal {:.4} · resíduo teste {:.4} · blocos {}",
            e.cal.ece_old, e.cal.ece_res_cal, e.cal.ece_res_test, e.cal.blocks
        );
        println!(
            "abstenção {name}: τ={:?} · cobertura {:.1}% · falhas {}/{} · taxa {:.3}",
            e.cal.tau,
            100.0 * e.cal.coverage,
            e.cal.failures,
            e.cal.answered,
            e.cal.failure_rate
        );
    }

    let json = format!(
        "{{\n  \"schema\":\"aether.p5_planner/3\",\n  \"tier\":\"T2\",\n  \"horizon\":{HORIZON},\n  \"tasks_per_level\":{TASKS_PER_LEVEL},\n  \"subgoal_steps\":{SUBGOAL_STEPS:?},\n  \"probe_steps\":{PROBE_STEPS},\n  \"planners\":{{\n    \"macro\": {},\n    \"subgoal\": {}\n  }}\n}}\n",
        eval_json(&macro_eval),
        eval_json(&subgoal_eval)
    );
    std::fs::write("data/aether_p5_planner.json", json).expect("artefato");
    println!("artefato: data/aether_p5_planner.json");
}
