//! Oráculo CPU determinístico para o futuro kernel de Langevin em lote (T4).
//!
//! O kernel WGSL ainda não foi implementado/validado nesta máquina. O que existe
//! aqui é o **oráculo de referência**: cada partícula tem seu próprio RNG
//! derivado de `(seed, índice)`, então o resultado da partícula `k` é idêntico
//! com 1 ou com 10.000 partículas no lote. É exatamente essa invariante que um
//! kernel GPU precisa preservar antes de qualquer comparação de velocidade.
//!
//! Nada aqui é T0: aloca vetores por partícula e roda offline.

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Constante de mistura da semente por partícula.
pub const PARTICLE_GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// Configuração do lote de Langevin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BatchConfig {
    /// Número de spins.
    pub n: usize,
    /// Passos de integração.
    pub steps: usize,
    /// Passo de tempo.
    pub dt: f64,
    /// Temperatura (0 = descida determinística).
    pub temp: f64,
    /// Semente base.
    pub seed: u64,
    /// Rigidez da bifurcação.
    pub a0: f64,
    /// Amortecimento.
    pub gamma: f64,
}

impl Default for BatchConfig {
    fn default() -> Self {
        Self {
            n: 64,
            steps: 200,
            dt: 0.05,
            temp: 0.45,
            seed: 0xA37E_0002,
            a0: 1.0,
            gamma: 0.35,
        }
    }
}

/// Resultado de uma partícula.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleOut {
    /// Estado binário final.
    pub state: Vec<i8>,
    /// Energia do estado inicial.
    pub energy_start: f64,
    /// Energia do estado final.
    pub energy_end: f64,
}

/// Energia de Ising `−½ sᵀJs − hᵀs`.
pub fn energy(j: &[f64], h: &[f64], s: &[i8]) -> f64 {
    let n = h.len();
    let mut e = 0.0;
    for (i, &hi) in h.iter().enumerate() {
        let si = f64::from(s[i]);
        e -= hi * si;
        let row = &j[i * n..(i + 1) * n];
        for (&jik, &sk) in row.iter().zip(s.iter()) {
            e -= 0.5 * jik * si * f64::from(sk);
        }
    }
    e
}

fn normal(rng: &mut impl Rng) -> f64 {
    let u1 = rng.gen::<f64>().max(1e-12);
    let u2 = rng.gen::<f64>();
    (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

/// Roda uma partícula isolada.
pub fn sample_particle(j: &[f64], h: &[f64], cfg: BatchConfig, particle: u64) -> ParticleOut {
    let n = cfg.n;
    assert_eq!(j.len(), n * n, "J precisa ser n×n");
    assert_eq!(h.len(), n, "h precisa ter n");
    let mut rng = ChaCha8Rng::seed_from_u64(cfg.seed ^ particle.wrapping_mul(PARTICLE_GOLDEN));
    let mut x: Vec<f64> = (0..n).map(|_| rng.gen::<f64>() * 0.2 - 0.1).collect();
    let mut y: Vec<f64> = (0..n).map(|_| rng.gen::<f64>() * 0.2 - 0.1).collect();
    let initial: Vec<i8> = x.iter().map(|v| if *v >= 0.0 { 1 } else { -1 }).collect();
    let energy_start = energy(j, h, &initial);
    let c0 = 0.5 / (n.max(1) as f64).sqrt();
    let noise_scale = (2.0 * cfg.temp.max(0.0) * cfg.dt).sqrt();
    let mut grad = vec![0.0f64; n];
    for step in 0..cfg.steps {
        let a = cfg.a0 * (step as f64 / cfg.steps.max(1) as f64);
        for (i, gi) in grad.iter_mut().enumerate() {
            let row = &j[i * n..(i + 1) * n];
            let mut acc = h[i];
            for (&jik, &xk) in row.iter().zip(x.iter()) {
                acc += jik * xk;
            }
            *gi = acc;
        }
        for ((xi, yi), &gi) in x.iter_mut().zip(y.iter_mut()).zip(grad.iter()) {
            let z = if noise_scale > 0.0 {
                normal(&mut rng) * noise_scale
            } else {
                0.0
            };
            *yi += (-(cfg.a0 - a) * *xi + c0 * gi - cfg.gamma * *yi) * cfg.dt + z;
            *xi += cfg.a0 * *yi * cfg.dt;
            if xi.abs() > 1.0 {
                *xi = xi.signum();
                *yi = 0.0;
            }
        }
    }
    let state: Vec<i8> = x.iter().map(|v| if *v >= 0.0 { 1 } else { -1 }).collect();
    let energy_end = energy(j, h, &state);
    ParticleOut {
        state,
        energy_start,
        energy_end,
    }
}

/// Roda `particles` partículas; a partícula `k` é independente do tamanho do lote.
pub fn sample_batch(j: &[f64], h: &[f64], cfg: BatchConfig, particles: u64) -> Vec<ParticleOut> {
    (0..particles)
        .map(|k| sample_particle(j, h, cfg, k))
        .collect()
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
    fn deterministico() {
        let (j, h) = ferromagnetic(8);
        let cfg = BatchConfig {
            n: 8,
            steps: 40,
            ..BatchConfig::default()
        };
        assert_eq!(
            sample_particle(&j, &h, cfg, 3),
            sample_particle(&j, &h, cfg, 3)
        );
    }

    #[test]
    fn particula_independe_do_tamanho_do_lote() {
        let (j, h) = ferromagnetic(8);
        let cfg = BatchConfig {
            n: 8,
            steps: 40,
            ..BatchConfig::default()
        };
        let batch = sample_batch(&j, &h, cfg, 8);
        for (k, out) in batch.iter().enumerate() {
            assert_eq!(*out, sample_particle(&j, &h, cfg, k as u64));
        }
    }

    #[test]
    fn sementes_diferentes_divergem() {
        let (j, h) = ferromagnetic(12);
        let cfg = BatchConfig {
            n: 12,
            steps: 60,
            ..BatchConfig::default()
        };
        let a = sample_particle(&j, &h, cfg, 0);
        let b = sample_particle(&j, &h, cfg, 1);
        assert_ne!(a.state, b.state);
    }

    #[test]
    fn energia_reportada_confere_com_recalculo() {
        let (j, h) = ferromagnetic(6);
        let cfg = BatchConfig {
            n: 6,
            steps: 30,
            ..BatchConfig::default()
        };
        let out = sample_particle(&j, &h, cfg, 2);
        assert!((energy(&j, &h, &out.state) - out.energy_end).abs() < 1e-12);
        assert!(out.energy_start.is_finite());
    }

    #[test]
    fn estado_tem_dimensao_n() {
        let (j, h) = ferromagnetic(5);
        let cfg = BatchConfig {
            n: 5,
            steps: 10,
            ..BatchConfig::default()
        };
        let out = sample_particle(&j, &h, cfg, 0);
        assert_eq!(out.state.len(), 5);
        assert!(out.state.iter().all(|s| *s == 1 || *s == -1));
    }

    #[test]
    fn n_um_nao_panica() {
        let cfg = BatchConfig {
            n: 1,
            steps: 5,
            ..BatchConfig::default()
        };
        let out = sample_particle(&[0.0], &[0.5], cfg, 0);
        assert_eq!(out.state.len(), 1);
        assert!(out.energy_end.is_finite());
    }

    #[test]
    fn temperatura_zero_nao_explode() {
        let (j, h) = ferromagnetic(8);
        let cfg = BatchConfig {
            n: 8,
            steps: 50,
            temp: 0.0,
            ..BatchConfig::default()
        };
        let out = sample_particle(&j, &h, cfg, 0);
        assert!(out.energy_end.is_finite());
        assert!(out.state.iter().all(|s| *s == 1 || *s == -1));
    }

    #[test]
    fn lote_vazio_devolve_vazio() {
        let (j, h) = ferromagnetic(4);
        let cfg = BatchConfig {
            n: 4,
            steps: 2,
            ..BatchConfig::default()
        };
        assert!(sample_batch(&j, &h, cfg, 0).is_empty());
    }
}
