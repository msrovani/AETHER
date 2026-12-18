//! Motor de conceito latente recorrente (P2, T2).
//!
//! Refina um estado contínuo por descida na energia até a **norma do
//! gradiente** cair abaixo de uma tolerância (parada antecipada), no espírito
//! dos Energy-Based Reasoners: mais profundidade efetiva por passo, sem
//! gradiente no núcleo. A saída **nunca** é autoridade: ela só propõe uma
//! ordem de ramificação, e o DPLL certifica o veredito.
//!
//! Duas paisagens: [`IsingEnergy`] (a mesma forma que o Dreamer amostra) e
//! [`CnfEnergy`] (penalidade suave de cláusulas, usada para gerar a ordem).
//! Nada aqui roda no `T0`; alocações são permitidas porque é `T2`.

use crate::agent::abstract_backtrack::{satisfies, Dpll, Search};
use crate::core::logic_pipeline::Clause3;

/// Configuração declarada da descida.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatentConfig {
    /// Passos máximos.
    pub steps: usize,
    /// Taxa de aprendizado.
    pub lr: f32,
    /// Tolerância da norma do gradiente (parada antecipada).
    pub tol: f32,
}

impl Default for LatentConfig {
    fn default() -> Self {
        Self {
            steps: 64,
            lr: 0.05,
            tol: 1e-3,
        }
    }
}

/// Rastro de uma descida.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatentTrace {
    /// Passos executados.
    pub steps_run: usize,
    /// Norma do gradiente no estado final.
    pub grad_norm: f32,
    /// Energia final.
    pub energy: f32,
}

/// Paisagem de energia diferenciável que o motor consome.
pub trait EnergyLandscape {
    /// Dimensão do estado.
    fn dim(&self) -> usize;
    /// Energia no estado.
    fn energy(&self, state: &[f32]) -> f32;
    /// Gradiente da energia em `out` (mesma dimensão do estado).
    fn gradient_into(&self, state: &[f32], out: &mut [f32]);
}

/// Energia de Ising quadrática `E(s) = −½ sᵀJs − hᵀs`.
#[derive(Clone, Debug, PartialEq)]
pub struct IsingEnergy {
    j: Vec<f32>,
    h: Vec<f32>,
    n: usize,
}

impl IsingEnergy {
    /// Valida e constrói (`j` em ordem C, `n×n`; `h` com `n`).
    pub fn new(j: Vec<f32>, h: Vec<f32>, n: usize) -> Option<Self> {
        if n == 0 || j.len() != n * n || h.len() != n {
            return None;
        }
        Some(Self { j, h, n })
    }
}

impl EnergyLandscape for IsingEnergy {
    fn dim(&self) -> usize {
        self.n
    }

    fn energy(&self, s: &[f32]) -> f32 {
        let mut acc = 0.0f32;
        for i in 0..self.n {
            let mut row = 0.0f32;
            for k in 0..self.n {
                row += self.j[i * self.n + k] * s[k];
            }
            acc -= 0.5 * s[i] * row + self.h[i] * s[i];
        }
        acc
    }

    fn gradient_into(&self, s: &[f32], out: &mut [f32]) {
        for i in 0..self.n {
            let mut row = 0.0f32;
            for k in 0..self.n {
                row += self.j[i * self.n + k] * s[k];
            }
            out[i] = -(row + self.h[i]);
        }
    }
}

/// Penalidade suave de CNF: `Σ_cláusulas Π_literais (1 − ℓ)/2`.
///
/// `ℓ = sinal · x_v` é o spin do literal. No limite booleano vale `0` para
/// cláusula satisfeita e cresce com o número de literais falsos.
#[derive(Clone, Debug)]
pub struct CnfEnergy {
    clauses: Vec<Clause3>,
    n: usize,
}

impl CnfEnergy {
    /// Energia suave das cláusulas em `n` variáveis.
    pub fn new(clauses: &[Clause3], n: usize) -> Self {
        Self {
            clauses: clauses.to_vec(),
            n,
        }
    }

    /// Produto dos `(1 − ℓ)/2` da cláusula (até 3 literais).
    fn clause_products(c: &Clause3, x: &[f32]) -> ([f32; 3], [i8; 3], [usize; 3], usize) {
        let mut u = [0.0f32; 3];
        let mut sign = [0i8; 3];
        let mut var = [0usize; 3];
        let len = c.len().min(3);
        for idx in 0..len {
            let (v, s) = c.lit(idx);
            var[idx] = v;
            sign[idx] = s;
            u[idx] = (1.0 - f32::from(s) * x[v]) * 0.5;
        }
        (u, sign, var, len)
    }
}

impl EnergyLandscape for CnfEnergy {
    fn dim(&self) -> usize {
        self.n
    }

    fn energy(&self, x: &[f32]) -> f32 {
        let mut acc = 0.0f32;
        for c in &self.clauses {
            let (u, _, _, len) = Self::clause_products(c, x);
            acc += (0..len).map(|i| u[i]).product::<f32>();
        }
        acc
    }

    fn gradient_into(&self, x: &[f32], out: &mut [f32]) {
        for o in out.iter_mut() {
            *o = 0.0;
        }
        for c in &self.clauses {
            let (u, sign, var, len) = Self::clause_products(c, x);
            for i in 0..len {
                let mut prod = 1.0f32;
                for k in 0..len {
                    if k != i {
                        prod *= u[k];
                    }
                }
                out[var[i]] += -0.5 * f32::from(sign[i]) * prod;
            }
        }
    }
}

/// Estado inicial determinístico em `[−1, 1]`.
pub fn init_state(n: usize, seed: u64) -> Vec<f32> {
    let mut rng = seed | 1;
    (0..n)
        .map(|_| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            ((rng >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        })
        .collect()
}

/// Zera o gradiente nas variáveis travadas na fronteira do cubo (conjunto
/// ativo): quem está em `+1` só pode descer, quem está em `−1` só pode subir.
fn project_into_box(state: &[f32], grad: &mut [f32]) {
    for (s, g) in state.iter().zip(grad.iter_mut()) {
        if (*s >= 1.0 && *g < 0.0) || (*s <= -1.0 && *g > 0.0) {
            *g = 0.0;
        }
    }
}

fn norm_of(v: &[f32]) -> f32 {
    v.iter().map(|g| g * g).sum::<f32>().sqrt()
}

/// Descida projetada em `[−1, 1]` com parada pela norma do gradiente.
///
/// Determinística e sem estado escondido. A parada acontece quando
/// `‖∇E‖ < cfg.tol` (ou no teto de passos), com o gradiente de conjunto ativo
/// na fronteira do cubo.
pub fn refine<E: EnergyLandscape>(
    cfg: &LatentConfig,
    energy: &E,
    state: &mut [f32],
) -> LatentTrace {
    let n = energy.dim().min(state.len());
    let mut grad = vec![0.0f32; n];
    let mut steps_run = 0usize;
    for step in 0..cfg.steps {
        energy.gradient_into(&state[..n], &mut grad);
        project_into_box(&state[..n], &mut grad);
        steps_run = step + 1;
        if norm_of(&grad) < cfg.tol {
            break;
        }
        for i in 0..n {
            state[i] = (state[i] - cfg.lr * grad[i]).clamp(-1.0, 1.0);
        }
    }
    energy.gradient_into(&state[..n], &mut grad);
    project_into_box(&state[..n], &mut grad);
    LatentTrace {
        steps_run,
        grad_norm: norm_of(&grad),
        energy: energy.energy(&state[..n]),
    }
}

/// Ordem de ramificação: variáveis mais decididas (`|x|` maior) primeiro.
///
/// Empate pelo menor índice (determinismo).
pub fn branch_order(state: &[f32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..state.len()).collect();
    order.sort_by(|&a, &b| {
        state[b]
            .abs()
            .total_cmp(&state[a].abs())
            .then(a.cmp(&b))
    });
    order
}

/// Placar pareado de uma corrida latente→DPLL.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LatentSolve {
    /// Veredito textual do braço guiado (`sat`/`unsat`/`unknown`).
    pub verdict: &'static str,
    /// Os dois braços concordam no veredito.
    pub agree: bool,
    /// Testemunho do braço guiado satisfaz a CNF (quando SAT).
    pub witness_ok: bool,
    /// Nós com a ordem natural.
    pub nodes_baseline: usize,
    /// Nós com a ordem latente.
    pub nodes_guided: usize,
    /// Passos executados na descida.
    pub steps_run: usize,
    /// A descida convergiu para a tolerância?
    pub converged: bool,
}

fn label(r: Search) -> &'static str {
    match r {
        Search::Sat => "sat",
        Search::Unsat => "unsat",
        Search::Unknown => "unknown",
    }
}

/// Roda a descida e usa a ordem resultante como dica de ramificação.
///
/// O DPLL é a autoridade: a dica não muda a resposta, só a ordem. Se a
/// descida não convergiu, a ordem natural é mantida (a dica não arrisca).
pub fn solve_with_latent_order(
    clauses: &[Clause3],
    n: usize,
    node_cap: usize,
    cfg: &LatentConfig,
    seed: u64,
) -> LatentSolve {
    let energy = CnfEnergy::new(clauses, n);
    let mut state = init_state(n, seed);
    let trace = refine(cfg, &energy, &mut state);
    let converged = trace.grad_norm <= cfg.tol;
    let order = if converged {
        branch_order(&state)
    } else {
        Vec::new()
    };
    let (r0, _, n0) = Dpll::new(clauses, n, node_cap).solve();
    let (r1, w1, n1) = Dpll::new(clauses, n, node_cap)
        .with_order(&order)
        .solve();
    LatentSolve {
        verdict: label(r1),
        agree: label(r0) == label(r1),
        witness_ok: r1 != Search::Sat || satisfies(clauses, &w1),
        nodes_baseline: n0,
        nodes_guided: n1,
        steps_run: trace.steps_run,
        converged,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ising_identity(n: usize) -> IsingEnergy {
        let mut j = vec![0.0f32; n * n];
        for i in 0..n {
            j[i * n + i] = 1.0;
        }
        IsingEnergy::new(j, vec![0.0; n], n).expect("ising")
    }

    #[test]
    fn descida_reduz_energia_e_converge() {
        let e = ising_identity(4);
        let mut s = vec![0.2f32; 4];
        let e0 = e.energy(&s);
        let tr = refine(&LatentConfig::default(), &e, &mut s);
        assert!(tr.energy < e0);
        assert!(tr.grad_norm.is_finite());
        assert!(s.iter().all(|v| v.abs() <= 1.0));
    }

    #[test]
    fn parada_antecipada_perto_do_ponto_estacionario() {
        // J = −I: E = +½‖s‖², mínimo interior em 0.
        let mut j = vec![0.0f32; 4];
        j[0] = -1.0;
        j[3] = -1.0;
        let e = IsingEnergy::new(j, vec![0.0; 2], 2).expect("ising");
        let cfg = LatentConfig {
            steps: 64,
            lr: 0.5,
            tol: 1e-3,
        };
        let mut s = vec![0.1f32, -0.1];
        let tr = refine(&cfg, &e, &mut s);
        assert!(tr.steps_run < 64, "parou antes do teto: {}", tr.steps_run);
        assert!(tr.grad_norm < 1e-3);
    }

    #[test]
    fn init_e_deterministico_e_limitado() {
        assert_eq!(init_state(8, 7), init_state(8, 7));
        assert_ne!(init_state(8, 7), init_state(8, 8));
        assert!(init_state(64, 3).iter().all(|v| (-1.0..=1.0).contains(v)));
    }

    #[test]
    fn cnf_energia_e_zero_em_atribuicao_satisfatoria() {
        // (x0 ∨ x1) ∧ (x0 ∨ x2): x0 = 1 satisfaz as duas com folga.
        let clauses = vec![
            Clause3::new2(0, 1, 1, 1),
            Clause3::new2(0, 1, 2, 1),
        ];
        let e = CnfEnergy::new(&clauses, 3);
        let x = [1.0f32, 1.0, 1.0];
        assert!(e.energy(&x).abs() < 1e-6);
        let mut grad = [0.0f32; 3];
        e.gradient_into(&x, &mut grad);
        assert!(grad.iter().all(|g| g.abs() < 1e-6));
    }

    #[test]
    fn ordem_prioriza_mais_decididas() {
        let order = branch_order(&[0.1f32, -0.9, 0.5]);
        assert_eq!(order, vec![1, 2, 0]);
    }

    #[test]
    fn resolucao_pareada_e_sound() {
        // 2-SAT pequeno: x0 ∧ ¬x1 não é implicado por (x0 ∨ x1) ∧ (x0 ∨ ¬x1)?
        // Usa uma instância decidível e confere o certificado.
        let clauses = vec![
            Clause3::new2(0, 1, 1, 1),
            Clause3::new2(0, 1, 1, -1),
            Clause3::new2(0, -1, 1, 1),
        ];
        let r = solve_with_latent_order(
            &clauses,
            2,
            20_000,
            &LatentConfig::default(),
            0xCAFE,
        );
        assert!(r.agree);
        assert!(r.witness_ok);
        assert!(r.nodes_guided <= r.nodes_baseline * 2, "dica não pode explodir");
    }
}
