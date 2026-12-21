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

    /// Planeja em dois níveis: macro-ações repetem uma ação primitiva
    /// `stride` vezes; o nível fino planeja cada segmento até o subgoal
    /// previsto pelo nível grosseiro.
    ///
    /// O orçamento de enumeração é o mesmo teto de [`Self::plan`], aplicado
    /// **por nível**: o grosseiro enumera `per_step^segmentos` e cada segmento
    /// fino enumera `per_step^passos`. Devolve `None` se qualquer nível
    /// estourar o teto ou se faltar estado.
    pub fn plan_hierarchical(
        &self,
        z0: &[f32],
        goal: &[f32],
        horizon: usize,
        stride: usize,
        grid: &[f32],
        lambda: f32,
    ) -> Option<Vec<Vec<f32>>> {
        if horizon == 0
            || stride == 0
            || stride > horizon
            || grid.is_empty()
            || z0.len() != self.n
            || goal.len() != self.n
        {
            return None;
        }
        let segments = horizon.div_ceil(stride);
        let per_step = grid.len().checked_pow(self.m as u32)?;
        let coarse_total = per_step.checked_pow(segments as u32)?;
        if coarse_total > 1_000_000 {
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
        let mut best_coarse: Option<Vec<usize>> = None;
        let mut z = vec![0.0f32; self.n];
        let mut next = vec![0.0f32; self.n];
        for code in 0..coarse_total {
            let mut c = code;
            z.copy_from_slice(z0);
            let mut cost = 0.0f32;
            let mut seq = Vec::with_capacity(segments);
            for seg in 0..segments {
                let ai = c % per_step;
                c /= per_step;
                seq.push(ai);
                let steps = stride.min(horizon - seg * stride);
                for _ in 0..steps {
                    self.step(&z, &actions[ai], &mut next);
                    z.copy_from_slice(&next);
                    cost += lambda * actions[ai].iter().map(|x| x * x).sum::<f32>();
                }
            }
            let err: f32 = z.iter().zip(goal).map(|(a, b)| (a - b) * (a - b)).sum();
            let score = err + cost;
            if score < best_score {
                best_score = score;
                best_coarse = Some(seq);
            }
        }
        let coarse = best_coarse?;
        let mut out = Vec::with_capacity(horizon);
        let mut z = z0.to_vec();
        for (seg, &ai) in coarse.iter().enumerate() {
            let steps = stride.min(horizon - seg * stride);
            let mut waypoint = z.clone();
            for _ in 0..steps {
                self.step(&waypoint, &actions[ai], &mut next);
                waypoint.copy_from_slice(&next);
            }
            let fine = self.plan(&z, &waypoint, steps, grid, lambda)?;
            for action in &fine {
                self.step(&z, action, &mut next);
                z.copy_from_slice(&next);
            }
            out.extend(fine);
        }
        Some(out)
    }

    /// Planeja em dois níveis com **subgoal contínuo**: o nível grosseiro não
    /// escolhe macro-ações repetidas, e sim um ponto na reta
    /// `z + t·(goal − z)` para `t` em `subgoal_steps`; o fino planeja até esse
    /// ponto e vence o `t` que deixa o estado final mais perto do goal.
    ///
    /// Dosa valores intermediários (ex.: `t = 0,5`) em vez de saturar em uma
    /// macro-ação repetida. Determinístico; empate mantém o primeiro `t`.
    pub fn plan_hierarchical_subgoal(
        &self,
        z0: &[f32],
        goal: &[f32],
        horizon: usize,
        stride: usize,
        grid: &[f32],
        lambda: f32,
        subgoal_steps: &[f32],
    ) -> Option<Vec<Vec<f32>>> {
        if horizon == 0
            || stride == 0
            || stride > horizon
            || grid.is_empty()
            || subgoal_steps.is_empty()
            || z0.len() != self.n
            || goal.len() != self.n
        {
            return None;
        }
        let segments = horizon.div_ceil(stride);
        let mut z = z0.to_vec();
        let mut out = Vec::with_capacity(horizon);
        for seg in 0..segments {
            let steps = stride.min(horizon - seg * stride);
            let mut best: Option<(f32, Vec<Vec<f32>>, Vec<f32>)> = None;
            for &t in subgoal_steps {
                if !(t.is_finite() && t > 0.0 && t <= 1.0) {
                    continue;
                }
                let waypoint: Vec<f32> = z.iter().zip(goal).map(|(a, b)| a + t * (b - a)).collect();
                let Some(fine) = self.plan(&z, &waypoint, steps, grid, lambda) else {
                    continue;
                };
                let end = self.rollout(&z, &fine);
                let err: f32 = end.iter().zip(goal).map(|(a, b)| (a - b) * (a - b)).sum();
                let effort: f32 = lambda
                    * fine
                        .iter()
                        .flat_map(|u| u.iter())
                        .map(|x| x * x)
                        .sum::<f32>();
                let score = err + effort;
                if best.as_ref().map_or(true, |(s, _, _)| score < *s) {
                    best = Some((score, fine, end));
                }
            }
            let (_, fine, end) = best?;
            out.extend(fine);
            z = end;
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> LatentWorld {
        // n = 2, m = 1, A = 0,5·I, B = [1, −1]: uma ação move x e −y.
        LatentWorld::new(2, 1, vec![0.5, 0.0, 0.0, 0.5], vec![1.0, -1.0]).expect("mundo")
    }

    fn dist2(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
    }

    #[test]
    fn hierarquico_estende_o_horizonte_que_o_plano_estoura() {
        let w = world();
        let z0 = [0.0f32, 0.0];
        let goal = [0.5f32, -0.5];
        let grid = [-1.0f32, 0.0, 1.0];
        // 3^15 = 14,3M > teto de 1e6: o plano exaustivo recusa.
        assert!(w.plan(&z0, &goal, 15, &grid, 0.01).is_none());
        // Hierárquico: grosseiro 3^5 = 243 e fino 5 × 3^3 = 27.
        let plan = w
            .plan_hierarchical(&z0, &goal, 15, 3, &grid, 0.01)
            .expect("hierárquico cabe no teto");
        assert_eq!(plan.len(), 15);
    }

    #[test]
    fn hierarquico_aproxima_do_objetivo() {
        let w = world();
        let z0 = [0.0f32, 0.0];
        let goal = [0.5f32, -0.5];
        let grid = [-1.0f32, 0.0, 1.0];
        let plan = w
            .plan_hierarchical(&z0, &goal, 15, 3, &grid, 0.01)
            .expect("plano");
        let end = w.rollout(&z0, &plan);
        assert!(
            dist2(&end, &goal) < dist2(&z0, &goal),
            "não aproximou: {end:?} vs {goal:?}"
        );
    }

    #[test]
    fn hierarquico_e_deterministico() {
        let w = world();
        let run = || w.plan_hierarchical(&[0.1, -0.2], &[0.4, -0.4], 9, 3, &[-1.0, 1.0], 0.01);
        assert_eq!(run(), run());
        assert!(run().is_some());
    }

    #[test]
    fn hierarquico_rejeita_entrada_invalida() {
        let w = world();
        let grid = [-1.0f32, 1.0];
        assert!(w
            .plan_hierarchical(&[0.0, 0.0], &[0.1, 0.1], 6, 0, &grid, 0.0)
            .is_none());
        assert!(w
            .plan_hierarchical(&[0.0, 0.0], &[0.1, 0.1], 6, 7, &grid, 0.0)
            .is_none());
        assert!(w
            .plan_hierarchical(&[0.0], &[0.1, 0.1], 6, 2, &grid, 0.0)
            .is_none());
        assert!(w
            .plan_hierarchical(&[0.0, 0.0], &[0.1, 0.1], 6, 2, &[], 0.0)
            .is_none());
    }

    #[test]
    fn subgoal_continuo_estende_e_aproxima() {
        let w = world();
        let z0 = [0.0f32, 0.0];
        let goal = [0.5f32, -0.5];
        let grid = [-1.0f32, 0.0, 1.0];
        let steps = [0.25f32, 0.5, 0.75, 1.0];
        let plan = w
            .plan_hierarchical_subgoal(&z0, &goal, 15, 3, &grid, 0.01, &steps)
            .expect("subgoal cabe no teto");
        assert_eq!(plan.len(), 15);
        let end = w.rollout(&z0, &plan);
        assert!(
            dist2(&end, &goal) < dist2(&z0, &goal),
            "não aproximou: {end:?} vs {goal:?}"
        );
    }

    #[test]
    fn subgoal_continuo_e_deterministico() {
        let w = world();
        let run = || {
            w.plan_hierarchical_subgoal(
                &[0.1, -0.2],
                &[0.4, -0.4],
                9,
                3,
                &[-1.0, 1.0],
                0.01,
                &[0.3, 0.6, 1.0],
            )
        };
        assert_eq!(run(), run());
        assert!(run().is_some());
    }

    #[test]
    fn subgoal_continuo_rejeita_entrada_invalida() {
        let w = world();
        let grid = [-1.0f32, 1.0];
        let steps = [0.5f32, 1.0];
        assert!(w
            .plan_hierarchical_subgoal(&[0.0, 0.0], &[0.1, 0.1], 6, 2, &grid, 0.0, &[])
            .is_none());
        assert!(w
            .plan_hierarchical_subgoal(&[0.0, 0.0], &[0.1, 0.1], 6, 2, &grid, 0.0, &[0.0])
            .is_none());
        assert!(w
            .plan_hierarchical_subgoal(&[0.0, 0.0], &[0.1, 0.1], 6, 2, &grid, 0.0, &[1.5])
            .is_none());
        assert!(w
            .plan_hierarchical_subgoal(&[0.0], &[0.1, 0.1], 6, 2, &grid, 0.0, &steps)
            .is_none());
    }
}
