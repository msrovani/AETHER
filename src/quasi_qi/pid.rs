//! Controlador PID da temperatura de Langevin (I4.2), validado no oráculo CPU.
//!
//! A planta térmica é o lote de partículas: mede-se a energia média de uma
//! época e o PID decide a temperatura da época seguinte. O integrador é
//! limitado à faixa de saída ([`PidConfig::min`]..[`PidConfig::max`]) para não
//! acumular erro durante saturação (*anti-windup*).
//!
//! Nada aqui é T0: o controlador só roda no laboratório T2.

use crate::quasi_qi::batch::{sample_batch, BatchConfig, ParticleOut, PARTICLE_GOLDEN};

/// Ganhos, alvo e limites do PID.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PidConfig {
    /// Ganho proporcional.
    pub kp: f64,
    /// Ganho integral.
    pub ki: f64,
    /// Ganho derivativo.
    pub kd: f64,
    /// Energia média desejada.
    pub setpoint: f64,
    /// Saída mínima (temperatura).
    pub min: f64,
    /// Saída máxima (temperatura).
    pub max: f64,
}

impl Default for PidConfig {
    fn default() -> Self {
        Self {
            kp: 0.25,
            ki: 0.02,
            kd: 0.02,
            setpoint: -8.0,
            min: 0.01,
            max: 2.0,
        }
    }
}

/// Estado do controlador PID.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pid {
    cfg: PidConfig,
    integral: f64,
    prev_error: f64,
    primed: bool,
}

impl Pid {
    /// Controlador novo, com integrador zerado.
    pub fn new(cfg: PidConfig) -> Self {
        Self {
            cfg,
            integral: 0.0,
            prev_error: 0.0,
            primed: false,
        }
    }

    /// Zera o histórico (mantém os ganhos).
    pub fn reset(&mut self) {
        self.integral = 0.0;
        self.prev_error = 0.0;
        self.primed = false;
    }

    /// Integrador corrente (auditoria de anti-windup).
    pub fn integral(&self) -> f64 {
        self.integral
    }

    /// Uma atualização: devolve a saída já limitada.
    pub fn update(&mut self, measurement: f64, dt: f64) -> f64 {
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 1.0 };
        let error = self.cfg.setpoint - measurement;
        let raw_integral = self.integral + error * dt;
        self.integral = raw_integral.clamp(self.cfg.min, self.cfg.max);
        let derivative = if self.primed {
            (error - self.prev_error) / dt
        } else {
            0.0
        };
        self.prev_error = error;
        self.primed = true;
        let out = self.cfg.kp * error + self.cfg.ki * self.integral + self.cfg.kd * derivative;
        if out.is_finite() {
            out.clamp(self.cfg.min, self.cfg.max)
        } else {
            self.cfg.min
        }
    }
}

/// Histórico de uma corrida adaptativa.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PidTrace {
    /// Temperatura usada em cada época.
    pub temps: Vec<f64>,
    /// Energia média observada em cada época.
    pub energies: Vec<f64>,
}

/// Roda `epochs` épocas com temperatura controlada por PID.
///
/// Cada época usa `steps / epochs` passos e semente derivada de
/// `(seed, época)`; a partícula `k` continua determinística. Devolve a melhor
/// energia vista por partícula e o traço do controlador.
pub fn sample_epochs_with_pid(
    j: &[f64],
    h: &[f64],
    cfg: BatchConfig,
    particles: u64,
    epochs: usize,
    pid_cfg: PidConfig,
) -> (Vec<ParticleOut>, PidTrace) {
    let epochs = epochs.max(1);
    let steps = (cfg.steps / epochs).max(1);
    let mut pid = Pid::new(pid_cfg);
    let mut temp = cfg.temp.clamp(pid_cfg.min, pid_cfg.max);
    let mut best: Vec<ParticleOut> = Vec::new();
    let mut trace = PidTrace::default();
    for epoch in 0..epochs {
        let chunk = BatchConfig {
            steps,
            temp,
            seed: cfg.seed ^ (epoch as u64).wrapping_mul(PARTICLE_GOLDEN),
            ..cfg
        };
        let out = sample_batch(j, h, chunk, particles);
        let mean = if out.is_empty() {
            0.0
        } else {
            out.iter().map(|o| o.energy_end).sum::<f64>() / out.len() as f64
        };
        if best.is_empty() {
            best = out;
        } else {
            for (b, o) in best.iter_mut().zip(out.iter()) {
                if o.energy_end < b.energy_end {
                    *b = o.clone();
                }
            }
        }
        trace.temps.push(temp);
        trace.energies.push(mean);
        temp = pid.update(mean, 1.0);
    }
    (best, trace)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ferromagnetic(n: usize) -> (Vec<f64>, Vec<f64>) {
        let mut j = vec![0.0; n * n];
        for (i, row) in j.chunks_mut(n).enumerate() {
            for (k, v) in row.iter_mut().enumerate() {
                if i != k {
                    *v = 1.0 / n as f64;
                }
            }
        }
        (j, vec![0.0; n])
    }

    #[test]
    fn pid_converge_em_planta_de_primeira_ordem() {
        let mut pid = Pid::new(PidConfig {
            kp: 2.0,
            ki: 0.5,
            kd: 0.1,
            setpoint: 1.0,
            min: -10.0,
            max: 10.0,
        });
        let mut y = 0.0;
        let mut hist = Vec::new();
        for _ in 0..200 {
            let u = pid.update(y, 0.1);
            y = 0.9 * y + 0.1 * u;
            hist.push(y);
        }
        let tail = &hist[150..];
        let mean = tail.iter().sum::<f64>() / tail.len() as f64;
        assert!((mean - 1.0).abs() < 0.05, "média da cauda = {mean}");
    }

    #[test]
    fn pid_nao_oscilla_sustentado() {
        let mut pid = Pid::new(PidConfig {
            kp: 0.8,
            ki: 0.1,
            kd: 0.2,
            setpoint: 1.0,
            min: -10.0,
            max: 10.0,
        });
        let mut y = 0.0;
        let mut errs = Vec::new();
        for _ in 0..120 {
            let u = pid.update(y, 0.1);
            y = 0.9 * y + 0.1 * u;
            errs.push((y - 1.0).abs());
        }
        let tail = &errs[60..];
        let sign_changes = tail
            .windows(2)
            .filter(|w| (w[0] - 0.01).signum() != (w[1] - 0.01).signum())
            .count();
        assert!(sign_changes <= 2, "oscilações na cauda = {sign_changes}");
    }

    #[test]
    fn pid_respeita_os_limites() {
        let mut pid = Pid::new(PidConfig {
            kp: 1000.0,
            ki: 0.0,
            kd: 0.0,
            setpoint: 0.0,
            min: 0.1,
            max: 2.0,
        });
        let out = pid.update(-1.0e9, 1.0);
        assert!((0.1..=2.0).contains(&out), "saída fora dos limites: {out}");
    }

    #[test]
    fn anti_windup_limita_o_integrador() {
        let mut pid = Pid::new(PidConfig {
            kp: 0.0,
            ki: 1.0,
            kd: 0.0,
            setpoint: 0.0,
            min: -0.5,
            max: 0.5,
        });
        for _ in 0..1000 {
            let _ = pid.update(-100.0, 1.0);
        }
        assert!(pid.integral() <= 0.5 + 1e-12);
    }

    #[test]
    fn corrida_adaptativa_e_deterministica() {
        let (j, h) = ferromagnetic(6);
        let cfg = BatchConfig {
            n: 6,
            steps: 60,
            ..BatchConfig::default()
        };
        let a = sample_epochs_with_pid(&j, &h, cfg, 4, 3, PidConfig::default());
        let b = sample_epochs_with_pid(&j, &h, cfg, 4, 3, PidConfig::default());
        assert_eq!(a, b);
    }

    #[test]
    fn traco_tem_uma_entrada_por_epoca() {
        let (j, h) = ferromagnetic(4);
        let cfg = BatchConfig {
            n: 4,
            steps: 20,
            ..BatchConfig::default()
        };
        let (best, trace) = sample_epochs_with_pid(&j, &h, cfg, 3, 5, PidConfig::default());
        assert_eq!(best.len(), 3);
        assert_eq!(trace.temps.len(), 5);
        assert_eq!(trace.energies.len(), 5);
        assert!(trace.temps.iter().all(|t| t.is_finite()));
    }

    #[test]
    fn temperatura_adaptativa_nao_e_pior_que_fixa_em_media() {
        let (j, h) = ferromagnetic(8);
        let cfg = BatchConfig {
            n: 8,
            steps: 80,
            temp: 0.45,
            ..BatchConfig::default()
        };
        let (best_pid, _) = sample_epochs_with_pid(&j, &h, cfg, 8, 4, PidConfig::default());
        let fixed = sample_batch(&j, &h, cfg, 8);
        let mean =
            |v: &[ParticleOut]| v.iter().map(|o| o.energy_end).sum::<f64>() / v.len().max(1) as f64;
        assert!(mean(&best_pid) <= mean(&fixed) + 1.0, "PID piorou demais");
    }
}
