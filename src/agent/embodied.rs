//! Frente **D** (incorporada): percepção parcial e ruidosa dentro do laço.
//!
//! A semente (`latent_world` + `LyapunovCbf`) planeja sobre o estado
//! verdadeiro. Aqui o agente só vê `y = H z + ruído` (`k < n`): a cada passo ele
//! **prevê** pelo modelo, **corrige** pela observação (descida em
//! `‖y − H z‖²`), planeja sobre a estimativa, projeta a ação no envelope
//! `V(z) ≤ Vmax` e age na planta. Com `gain = 0` o laço é *dead reckoning*
//! (sem percepção): o desvio da planta nunca é visto.
//!
//! Ainda é domínio de brinquedo (integrador amortecido), mas o laço fecha
//! percepção→estimativa→plano→ação; um simulador/robô real é a mesma interface
//! com outra planta.

use super::latent_world::LatentWorld;
use crate::core::active_inference::LyapunovCbf;
use crate::core::silicon_entropy::splitmix64;
use crate::error::{AetherError, Result};

/// Modelo de observação `y = H z + ruído` (`rows = k`, `cols = n`, `k ≤ n`).
#[derive(Clone, Debug)]
pub struct ObservationModel {
    rows: usize,
    cols: usize,
    h: Vec<f32>,
    noise: f32,
    rng: u64,
}

impl ObservationModel {
    /// Valida `H` (`rows×cols`) e o ruído (`>= 0`, finito).
    pub fn new(rows: usize, cols: usize, h: Vec<f32>, noise: f32, seed: u64) -> Option<Self> {
        if rows == 0 || cols == 0 || h.len() != rows * cols {
            return None;
        }
        if !noise.is_finite() || noise < 0.0 || h.iter().any(|v| !v.is_finite()) {
            return None;
        }
        Some(Self {
            rows,
            cols,
            h,
            noise,
            rng: seed | 1,
        })
    }

    /// Observações por medida.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Dimensão do estado observado.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// `H[i][j]`.
    pub fn weight(&self, i: usize, j: usize) -> f32 {
        self.h[i * self.cols + j]
    }

    /// Mede `z` com ruído gaussiano determinístico (Box–Muller).
    pub fn observe(&mut self, z: &[f32], out: &mut [f32]) {
        for i in 0..self.rows {
            let mut acc = 0.0f32;
            for j in 0..self.cols.min(z.len()) {
                acc += self.h[i * self.cols + j] * z[j];
            }
            let u1 = (splitmix64(&mut self.rng) >> 40) as f32 / (1u64 << 24) as f32;
            let u2 = (splitmix64(&mut self.rng) >> 40) as f32 / (1u64 << 24) as f32;
            let gauss =
                (-2.0 * u1.max(f32::MIN_POSITIVE).ln()).sqrt() * (std::f32::consts::TAU * u2).cos();
            out[i] = acc + self.noise * gauss;
        }
    }
}

/// Configuração do planejador e da correção.
#[derive(Clone, Debug)]
pub struct EmbodiedConfig {
    /// Grade de ações por dimensão.
    pub grid: Vec<f32>,
    /// Horizonte do plano.
    pub horizon: usize,
    /// Peso do custo de ação.
    pub lambda: f32,
    /// Ganho da correção pela observação (`0` = sem percepção).
    pub gain: f32,
}

impl Default for EmbodiedConfig {
    fn default() -> Self {
        Self {
            grid: vec![-1.0, 0.0, 1.0],
            horizon: 1,
            lambda: 0.0,
            gain: 0.5,
        }
    }
}

/// Relatório de uma corrida incorporada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmbodiedReport {
    /// Erro final `‖z − alvo‖` no estado verdadeiro.
    pub final_err: f32,
    /// Erro médio ao longo da corrida.
    pub mean_err: f32,
    /// Erro final da estimativa `‖ẑ − z‖`.
    pub final_est_err: f32,
    /// Erro médio da estimativa.
    pub mean_est_err: f32,
    /// Maior `V` devolvido pelo CBF.
    pub max_v: f32,
    /// Passos executados.
    pub steps: usize,
}

/// Laço percepção → estimativa → plano → CBF → ação.
#[derive(Debug)]
pub struct EmbodiedLoop {
    model: LatentWorld,
    plant: LatentWorld,
    obs: ObservationModel,
    cbf: LyapunovCbf,
    cfg: EmbodiedConfig,
    last_action: Vec<f32>,
    predicted: Vec<f32>,
    y: Vec<f32>,
    residual: Vec<f32>,
    safe: Vec<f32>,
    next_truth: Vec<f32>,
}

impl EmbodiedLoop {
    /// Monta o laço; `None` se as dimensões não casarem.
    pub fn new(
        model: LatentWorld,
        plant: LatentWorld,
        obs: ObservationModel,
        cbf: LyapunovCbf,
        cfg: EmbodiedConfig,
    ) -> Option<Self> {
        if model.state_dim() != obs.cols()
            || plant.state_dim() != model.state_dim()
            || plant.action_dim() != model.action_dim()
            || cfg.grid.is_empty()
            || cfg.horizon == 0
        {
            return None;
        }
        let n = model.state_dim();
        let m = model.action_dim();
        Some(Self {
            last_action: vec![0.0; m],
            predicted: vec![0.0; n],
            y: vec![0.0; obs.rows()],
            residual: vec![0.0; obs.rows()],
            safe: vec![0.0; m],
            next_truth: vec![0.0; n],
            model,
            plant,
            obs,
            cbf,
            cfg,
        })
    }

    /// Um passo: mede, corrige, planeja, projeta e age.
    ///
    /// `truth` avança para o próximo estado da planta; `estimate` é
    /// atualizada no lugar. Devolve `V` após a projeção.
    pub fn step(&mut self, truth: &mut [f32], goal: &[f32], estimate: &mut [f32]) -> Result<f32> {
        let Self {
            model,
            plant,
            obs,
            cbf,
            cfg,
            last_action,
            predicted,
            y,
            residual,
            safe,
            next_truth,
        } = self;
        // 1. Previsão pelo modelo com a ação anterior.
        model.step(estimate, last_action, predicted);
        // 2. Correção pela observação (descida normalizada em ‖y − H z‖²:
        //    cada componente anda o resíduo inteiro quando H é ortogonal).
        if cfg.gain > 0.0 {
            obs.observe(truth, y);
            for i in 0..obs.rows() {
                let mut r = y[i];
                for j in 0..obs.cols() {
                    r -= obs.weight(i, j) * predicted[j];
                }
                residual[i] = r;
            }
            for j in 0..obs.cols() {
                let mut num = 0.0f32;
                let mut den = 0.0f32;
                for i in 0..obs.rows() {
                    num += obs.weight(i, j) * residual[i];
                    den += obs.weight(i, j) * obs.weight(i, j);
                }
                if den > 0.0 {
                    predicted[j] += cfg.gain * num / den;
                }
            }
        }
        estimate.copy_from_slice(predicted);
        // 3. Plano sobre a estimativa.
        let plan = model
            .plan(estimate, goal, cfg.horizon, &cfg.grid, cfg.lambda)
            .ok_or_else(|| AetherError::Config("embodied: sem plano".into()))?;
        // 4. Barreira de Lyapunov.
        let v = cbf.project_into(estimate, &plan[0], 0.2, safe)?;
        // 5. Planta.
        plant.step(truth, safe, next_truth);
        truth.copy_from_slice(next_truth);
        last_action.copy_from_slice(safe);
        Ok(v)
    }

    /// Corre `steps` passos a partir de `truth0`/`estimate0` rumo a `goal`.
    pub fn run(
        &mut self,
        truth0: &[f32],
        estimate0: &[f32],
        goal: &[f32],
        steps: usize,
    ) -> Result<EmbodiedReport> {
        let mut truth = truth0.to_vec();
        let mut estimate = estimate0.to_vec();
        let mut max_v = 0.0f32;
        let mut err_sum = 0.0f32;
        let mut est_sum = 0.0f32;
        let mut final_est_err = 0.0f32;
        let mut executed = 0usize;
        for _ in 0..steps {
            // A estimativa vale para o estado ANTES de a planta avançar.
            let before = truth.clone();
            let v = self.step(&mut truth, goal, &mut estimate)?;
            max_v = max_v.max(v);
            err_sum += dist(&truth, goal);
            final_est_err = dist(&estimate, &before);
            est_sum += final_est_err;
            executed += 1;
        }
        Ok(EmbodiedReport {
            final_err: dist(&truth, goal),
            mean_err: err_sum / executed.max(1) as f32,
            final_est_err,
            mean_est_err: est_sum / executed.max(1) as f32,
            max_v,
            steps: executed,
        })
    }
}

/// Distância euclidiana entre dois vetores (até o menor comprimento).
fn dist(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f32>()
        .sqrt()
}
