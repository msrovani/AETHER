//! P5 real: world model latente identificado do host e planejamento no hardware.
//!
//! Não é o mundo 2×2 de brinquedo com `A`/`B` dados: o estado vem do
//! [`HostTransducer`] real desta máquina (carga de CPU e jitter de
//! escalonador), a ação é o número de threads ocupadas mantidas pelo pool, e o
//! modelo `z' = A z + B u` é **identificado por mínimos quadrados** das
//! transições medidas. O plano é enumerado no modelo, **executado no host** e
//! comparado com um baseline estático.
//!
//! Limites honestos: é uma **sonda** de hardware real (ruidosa, não bit-a-bit);
//! a análise é determinística a partir das amostras gravadas em
//! `data/aether_jepa_planner_samples.csv`. O artefato
//! `data/aether_jepa_planner.json` guarda coeficientes, planos, medidos e o
//! hash das amostras.
//!
//! ```text
//! cargo run --release --example jepa_planner_probe
//! ```

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use aether_engine::core::sha256::sha256_hex;
use aether_engine::platform::host_transducer::{HostTransducer, WAVE_CHANNELS};

const ACTIONS: [usize; 5] = [0, 8, 16, 24, 32];
const STEPS: usize = 180;
const STEP: Duration = Duration::from_millis(30);
const HORIZON: usize = 3;
const SUCCESS_TOL: f64 = 0.10;
const REPS: usize = 3;
const RESET: Duration = Duration::from_millis(120);

/// Pool de threads ocupadas: a thread `i` gira enquanto `i < active`.
struct Pool {
    active: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    handles: Vec<std::thread::JoinHandle<()>>,
}

impl Pool {
    fn new(max: usize) -> Self {
        let active = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let mut handles = Vec::with_capacity(max);
        for i in 0..max {
            let active = Arc::clone(&active);
            let stop = Arc::clone(&stop);
            handles.push(std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    if i < active.load(Ordering::Relaxed) {
                        let mut x = (i as u64) | 1;
                        for _ in 0..1_000 {
                            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                        }
                        std::hint::black_box(x);
                    } else {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                }
            }));
        }
        Self {
            active,
            stop,
            handles,
        }
    }

    fn set(&self, k: usize) {
        self.active.store(k, Ordering::Relaxed);
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

/// Amostra do host: `[carga, jitter normalizado em ms]`, média de 3 leituras.
fn sample(tr: &mut HostTransducer) -> [f64; 2] {
    const K: usize = 3;
    let mut acc = [0.0f64; 2];
    for _ in 0..K {
        let mut wave = [0.0f32; WAVE_CHANNELS];
        tr.sample_wave_into(&mut wave).expect("amostra do host");
        let s = tr.sample();
        acc[0] += f64::from(s.load) / K as f64;
        acc[1] += f64::from(s.jitter_ns) / 1.0e6 / K as f64;
    }
    acc
}

/// Resolve `M x = I` por Gauss–Jordan (3×3).
fn invert3(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut a = [[0.0f64; 6]; 3];
    for i in 0..3 {
        for j in 0..3 {
            a[i][j] = m[i][j];
        }
        a[i][3 + i] = 1.0;
    }
    for col in 0..3 {
        let mut piv = col;
        for r in col + 1..3 {
            if a[r][col].abs() > a[piv][col].abs() {
                piv = r;
            }
        }
        a.swap(col, piv);
        let d = a[col][col];
        if d.abs() < 1e-12 {
            return [[0.0; 3]; 3];
        }
        for j in 0..6 {
            a[col][j] /= d;
        }
        for r in 0..3 {
            if r != col {
                let f = a[r][col];
                for j in 0..6 {
                    a[r][j] -= f * a[col][j];
                }
            }
        }
    }
    let mut out = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = a[i][3 + j];
        }
    }
    out
}

type Transition = ([f64; 2], usize, [f64; 2]);

/// Modelo identificado com centragem (equivale a um termo de viés).
#[derive(Clone, Copy)]
struct World {
    ab: [[f64; 3]; 2],
    fm: [f64; 3],
    om: [f64; 2],
}

/// Identifica `z' = A z + B u + c` (viés via centragem) com ridge mínimo.
fn fit(data: &[Transition]) -> World {
    let mut fm = [0.0f64; 3];
    let mut om = [0.0f64; 2];
    for &(z, u, z2) in data {
        fm[0] += z[0];
        fm[1] += z[1];
        fm[2] += u as f64;
        om[0] += z2[0];
        om[1] += z2[1];
    }
    let n = data.len().max(1) as f64;
    for v in &mut fm {
        *v /= n;
    }
    for v in &mut om {
        *v /= n;
    }
    let mut xtx = [[0.0f64; 3]; 3];
    let mut xty = [[0.0f64; 2]; 3];
    for &(z, u, z2) in data {
        let f = [z[0] - fm[0], z[1] - fm[1], u as f64 - fm[2]];
        let y = [z2[0] - om[0], z2[1] - om[1]];
        for i in 0..3 {
            for j in 0..3 {
                xtx[i][j] += f[i] * f[j];
            }
            xty[i][0] += f[i] * y[0];
            xty[i][1] += f[i] * y[1];
        }
    }
    let ridge = 1e-6 * (xtx[0][0] + xtx[1][1] + xtx[2][2]).max(1.0);
    for i in 0..3 {
        xtx[i][i] += ridge;
    }
    let inv = invert3(xtx);
    let mut ab = [[0.0f64; 3]; 2];
    for out in 0..2 {
        for i in 0..3 {
            ab[out][i] = (0..3).map(|j| inv[i][j] * xty[j][out]).sum();
        }
    }
    World { ab, fm, om }
}

fn predict(w: &World, z: [f64; 2], u: usize) -> [f64; 2] {
    let f = [z[0] - w.fm[0], z[1] - w.fm[1], u as f64 - w.fm[2]];
    [
        w.om[0] + w.ab[0][0] * f[0] + w.ab[0][1] * f[1] + w.ab[0][2] * f[2],
        w.om[1] + w.ab[1][0] * f[0] + w.ab[1][1] * f[1] + w.ab[1][2] * f[2],
    ]
}

/// Melhor sequência de ações para chegar perto da carga alvo.
fn plan(w: &World, z: [f64; 2], target: f64) -> (Vec<usize>, f64) {
    let mut best = (vec![0usize; HORIZON], f64::INFINITY);
    for &a in &ACTIONS {
        for &b in &ACTIONS {
            for &c in &ACTIONS {
                let mut zz = z;
                for u in [a, b, c] {
                    zz = predict(w, zz, u);
                }
                let err = (zz[0] - target) * (zz[0] - target);
                if err < best.1 {
                    best = (vec![a, b, c], err);
                }
            }
        }
    }
    let mut zz = z;
    for &u in &best.0 {
        zz = predict(w, zz, u);
    }
    (best.0, zz[0])
}

fn quantile(v: &[f64], q: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[((s.len() - 1) as f64 * q).round() as usize]
}

fn main() {
    let mut tr = HostTransducer::new(0xA37E_2026).expect("transdutor do host");
    tr.calibrate();
    let pool = Pool::new(*ACTIONS.last().expect("ações"));

    // Excitação determinística: ciclo por todas as ações, depois fora de ordem.
    let schedule = [
        0usize, 1, 2, 3, 4, 5, 6, 3, 1, 5, 0, 4, 2, 6, 5, 2, 4, 0, 3, 6, 1,
    ];
    let mut data: Vec<Transition> = Vec::with_capacity(STEPS);
    let mut z = sample(&mut tr);
    for step in 0..STEPS {
        let u = ACTIONS[schedule[step % schedule.len()] % ACTIONS.len()];
        pool.set(u);
        std::thread::sleep(STEP);
        let z2 = sample(&mut tr);
        data.push((z, u, z2));
        z = z2;
    }
    pool.set(0);
    std::thread::sleep(Duration::from_millis(20));

    let world = fit(&data);
    // Alvos em quantis das cargas medidas: garantem faixa observada.
    let loads: Vec<f64> = data.iter().map(|(_, _, z2)| z2[0]).collect();
    let targets = [
        quantile(&loads, 0.25),
        quantile(&loads, 0.50),
        quantile(&loads, 0.75),
    ];

    // Baseline estático: ação constante com carga média mais próxima do alvo.
    let mut mean_by_action = [0.0f64; ACTIONS.len()];
    let mut count_by_action = [0usize; ACTIONS.len()];
    for &(_, u, z2) in &data {
        let idx = ACTIONS.iter().position(|&a| a == u).expect("ação da grade");
        mean_by_action[idx] += z2[0];
        count_by_action[idx] += 1;
    }
    for i in 0..ACTIONS.len() {
        mean_by_action[i] /= count_by_action[i].max(1) as f64;
    }

    let mut rows = Vec::new();
    let mut hits = 0usize;
    let mut base_hits = 0usize;
    let mut z_now = sample(&mut tr);
    for &target in &targets {
        let (actions, predicted) = plan(&world, z_now, target);
        // Repete plano e baseline a partir de repouso: a média reduz o ruído.
        let mut meas = 0.0f64;
        for _ in 0..REPS {
            pool.set(0);
            std::thread::sleep(RESET);
            z_now = sample(&mut tr);
            for &u in &actions {
                pool.set(u);
                std::thread::sleep(STEP);
                z_now = sample(&mut tr);
            }
            meas += z_now[0];
        }
        let measured = meas / REPS as f64;
        // Baseline: melhor ação constante pela média de treino.
        let (bi, _) = ACTIONS
            .iter()
            .enumerate()
            .map(|(i, _)| (i, (mean_by_action[i] - target).abs()))
            .fold(
                (0, f64::INFINITY),
                |acc, x| if x.1 < acc.1 { x } else { acc },
            );
        let mut bmeas = 0.0f64;
        for _ in 0..REPS {
            pool.set(0);
            std::thread::sleep(RESET);
            z_now = sample(&mut tr);
            for _ in 0..HORIZON {
                pool.set(ACTIONS[bi]);
                std::thread::sleep(STEP);
                z_now = sample(&mut tr);
            }
            bmeas += z_now[0];
        }
        let base_measured = bmeas / REPS as f64;
        let ok = (measured - target).abs() <= SUCCESS_TOL;
        let base_ok = (base_measured - target).abs() <= SUCCESS_TOL;
        hits += usize::from(ok);
        base_hits += usize::from(base_ok);
        println!(
            "alvo {target:.3}: plano {actions:?} previsto {predicted:.3} medido {measured:.3} ({}) · baseline u={} medido {base_measured:.3} ({})",
            if ok { "ok" } else { "falhou" },
            ACTIONS[bi],
            if base_ok { "ok" } else { "falhou" }
        );
        rows.push(format!(
            "{{\"target\":{target:.4},\"planned_actions\":{actions:?},\"predicted_load\":{predicted:.4},\"measured_load\":{measured:.4},\"planner_success\":{ok},\"baseline_action\":{},\"baseline_measured\":{base_measured:.4},\"baseline_success\":{base_ok}}}",
            ACTIONS[bi]
        ));
    }

    let csv: String =
        std::iter::once("z0,z1,u,z0p,z1p\n".to_string())
            .chain(data.iter().map(|(a, u, b)| {
                format!("{:.6},{:.6},{},{:.6},{:.6}\n", a[0], a[1], u, b[0], b[1])
            }))
            .collect();
    std::fs::write("data/aether_jepa_planner_samples.csv", &csv).expect("amostras");
    let digest = sha256_hex(csv.as_bytes());

    let json = format!(
        "{{\n  \"schema\":\"aether.jepa_planner/1\",\n  \"tier\":\"T2-probe (host incorporado)\",\n  \"date\":\"2026-12-19\",\n  \"host\":\"{}\",\n  \"steps\":{STEPS},\n  \"step_ms\":{},\n  \"actions\":{ACTIONS:?},\n  \"horizon\":{HORIZON},\n  \"samples_sha256\":\"{}\",\n  \"model\":{{\"form\":\"z' = A z + B u + c (viés por centragem)\",\"z\":[\"carga\",\"jitter_ms\"],\"A\":[[{:.6},{:.6}],[{:.6},{:.6}]],\"B\":[{:.6},{:.6}]}},\n  \"targets\":[\n    {}\n  ],\n  \"summary\":{{\"planner_hits\":{hits},\"baseline_hits\":{base_hits},\"targets\":{},\"reps\":{REPS}}},\n  \"limitations\":[\"sonda de hardware real: ruidosa e nao bit-a-bit\",\"analise deterministica a partir das amostras gravadas\",\"acao = threads ocupadas; estado = carga e jitter do transdutor\"]\n}}\n",
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "local".into()),
        STEP.as_millis(),
        digest,
        world.ab[0][0], world.ab[0][1], world.ab[1][0], world.ab[1][1], world.ab[0][2], world.ab[1][2],
        rows.join(",\n    "),
        targets.len()
    );
    std::fs::write("data/aether_jepa_planner.json", json).expect("artefato");
    println!(
        "A=[{:.4} {:.4}; {:.4} {:.4}] B=[{:.4} {:.4}] · plano {hits}/{} · baseline {base_hits}/{} · sha {}",
        world.ab[0][0], world.ab[0][1], world.ab[1][0], world.ab[1][1], world.ab[0][2], world.ab[1][2],
        targets.len(), targets.len(), &digest[..12]
    );
    println!("artefato: data/aether_jepa_planner.json");
}
