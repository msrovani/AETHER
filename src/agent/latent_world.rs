//! Frente **D** (semente): world model latente linear com ações.
//!
//! `z_{t+1} = tanh(A z_t + B u_t)`. O planejador enumera sequências de ação
//! (pequenas, cap de 1e6) e minimiza `||z_H − goal||² + λ Σ||u||²`. É o núcleo
//! no centro do laço percepção→modelo→plano→ação, num domínio de brinquedo;
//! o domínio incorporado real (simulador/robô) é a etapa seguinte.

/// Modelo latente `n` estados × `m` ações.
#[derive(Clone, Debug)]
pub struct LatentWorld {
    n: usize,
    m: usize,
    a: Vec<f32>,
    b: Vec<f32>,
}

impl LatentWorld {
    /// Valida dimensões e matrizes (`a: n×n`, `b: n×m`).
    pub fn new(n: usize, m: usize, a: Vec<f32>, b: Vec<f32>) -> Option<Self> {
        if n == 0 || m == 0 || a.len() != n * n || b.len() != n * m {
            return None;
        }
        if a.iter().chain(b.iter()).any(|v| !v.is_finite()) {
            return None;
        }
        Some(Self { n, m, a, b })
    }

    /// Dimensão do estado.
    pub fn state_dim(&self) -> usize {
        self.n
    }

    /// Dimensão da ação.
    pub fn action_dim(&self) -> usize {
        self.m
    }

    /// Um passo: `out = tanh(A z + B u)`.
    pub fn step(&self, z: &[f32], u: &[f32], out: &mut [f32]) {
        for i in 0..self.n {
            let mut acc = 0.0f32;
            for j in 0..self.n {
                acc += self.a[i * self.n + j] * z[j];
            }
            for k in 0..self.m {
                acc += self.b[i * self.m + k] * u[k];
            }
            out[i] = acc.tanh();
        }
    }

    /// Melhor sequência de ações por enumeração determinística.
    ///
    /// Cada passo escolhe entre `grid.len()^m` vetores; o horizonte total é
    /// limitado a 1e6 sequências. Empate mantém a primeira em ordem de código.
    pub fn plan(
        &self,
        z0: &[f32],
        goal: &[f32],
        horizon: usize,
        grid: &[f32],
        lambda: f32,
    ) -> Option<Vec<Vec<f32>>> {
        if horizon == 0 || grid.is_empty() || z0.len() != self.n || goal.len() != self.n {
            return None;
        }
        let per_step = grid.len().checked_pow(self.m as u32)?;
        let total = per_step.checked_pow(horizon as u32)?;
        if total > 1_000_000 {
            return None;
        }
        let actions: Vec<Vec<f32>> = (0..per_step)
            .map(|mut code| {
                (0..self.m)
                    .map(|_| {
                        let v = grid[code % grid.len()];
                        code /= grid.len();
                        v
                    })
                    .collect()
            })
            .collect();
        let mut best_score = f32::INFINITY;
        let mut best: Option<Vec<Vec<f32>>> = None;
        let mut z = z0.to_vec();
        let mut next = vec![0.0f32; self.n];
        for code in 0..total {
            let mut c = code;
            z.copy_from_slice(z0);
            let mut cost = 0.0f32;
            for _ in 0..horizon {
                let action = &actions[c % per_step];
                c /= per_step;
                self.step(&z, action, &mut next);
                z.copy_from_slice(&next);
                cost += lambda * action.iter().map(|x| x * x).sum::<f32>();
            }
            let err: f32 = z.iter().zip(goal).map(|(a, b)| (a - b) * (a - b)).sum();
            let score = err + cost;
            if score < best_score {
                best_score = score;
                let mut chosen = Vec::with_capacity(horizon);
                let mut c = code;
                for _ in 0..horizon {
                    chosen.push(actions[c % per_step].clone());
                    c /= per_step;
                }
                best = Some(chosen);
            }
        }
        best
    }

    /// Executa uma sequência a partir de `z0` e devolve o estado final.
    pub fn rollout(&self, z0: &[f32], actions: &[Vec<f32>]) -> Vec<f32> {
        let mut z = z0.to_vec();
        let mut next = vec![0.0f32; self.n];
        for action in actions {
            self.step(&z, action, &mut next);
            z.copy_from_slice(&next);
        }
        z
    }
}
