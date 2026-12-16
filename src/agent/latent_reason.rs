//! Raciocínio latente iterativo (espinha **B**).
//!
//! O estado é um vetor de fases; o operador de pensamento é o `S-Hop`
//! ([`SHopMemory::recall_state`]); o laço para por **certificado** (predicado do
//! chamador) ou por **orçamento**, nunca por "parece pronto".
//!
//! Invariantes: zero alocação no laço (arrays fixos), determinístico e fora do
//! `T0`. O certificado é do chamador: o laço não se auto-promove.

use std::f32::consts::{PI, TAU};

use crate::quasi_qi::m5_dense::{SHopMemory, SHOP_DIM};

/// Configuração do laço latente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatentConfig {
    /// Passos externos máximos.
    pub max_steps: usize,
    /// Piso do desvio angular médio entre passos para declarar convergência.
    pub converge_eps: f32,
    /// Inverso da temperatura do `S-Hop`.
    pub beta: f32,
}

impl Default for LatentConfig {
    fn default() -> Self {
        Self {
            max_steps: 8,
            converge_eps: 1e-3,
            beta: 32.0,
        }
    }
}

/// Rastro de uma execução de raciocínio latente.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LatentTrace {
    /// Passos externos executados.
    pub steps: usize,
    /// O estado parou de mudar (convergiu) antes do certificado.
    pub converged: bool,
    /// O certificado do chamador aceitou o estado.
    pub certified: bool,
    /// Convergiu para um atrator que o certificado **recusou**.
    pub spurious: bool,
    /// Padrão mais alinhado no último estado.
    pub best: usize,
    /// Alinhamento do vencedor.
    pub best_m: f32,
    /// Margem para o segundo padrão.
    pub margin: f32,
}

/// Fonte externa de certificado. O laço nunca decide sozinho.
pub trait Certify {
    /// `state` final, padrão vencedor e margem observada.
    fn certify(&self, state: &[f32; SHOP_DIM], best: usize, margin: f32) -> bool;
}

/// Qualquer função com a assinatura antiga continua valendo.
impl<F: Fn(&[f32; SHOP_DIM], usize, f32) -> bool> Certify for F {
    fn certify(&self, state: &[f32; SHOP_DIM], best: usize, margin: f32) -> bool {
        self(state, best, margin)
    }
}

/// Certifica apenas o atrator esperado, com margem acima do piso.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpectedFact {
    /// Índice do padrão esperado.
    pub expected: usize,
    /// Margem mínima.
    pub min_margin: f32,
}

impl Certify for ExpectedFact {
    fn certify(&self, _state: &[f32; SHOP_DIM], best: usize, margin: f32) -> bool {
        best == self.expected && margin >= self.min_margin
    }
}

/// Certifica pelo certificado do solver (`violations == 0` e `gap > 0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolverCertificate {
    /// Restrições violadas.
    pub violations: u32,
    /// Gap local.
    pub gap: f32,
}

impl Certify for SolverCertificate {
    fn certify(&self, _state: &[f32; SHOP_DIM], _best: usize, _margin: f32) -> bool {
        self.violations == 0 && self.gap > 0.0
    }
}

/// Certifica por proveniência independente (`>= 2` cadeias).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecondRoot {
    /// Cadeias independentes contadas pelo `chain_digest`.
    pub chains: usize,
}

impl Certify for SecondRoot {
    fn certify(&self, _state: &[f32; SHOP_DIM], _best: usize, _margin: f32) -> bool {
        self.chains >= crate::agent::provenance::MIN_INDEPENDENT_CHAINS
    }
}

/// Razoador latente sobre uma memória associativa fixa.
pub struct LatentReasoner {
    memory: SHopMemory,
    patterns: Vec<[f32; SHOP_DIM]>,
    cfg: LatentConfig,
}

impl std::fmt::Debug for LatentReasoner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LatentReasoner")
            .field("patterns", &self.patterns.len())
            .field("config", &self.cfg)
            .finish()
    }
}

impl LatentReasoner {
    /// Cria com `1..=32` padrões de fase.
    pub fn new(patterns: Vec<[f32; SHOP_DIM]>, cfg: LatentConfig) -> Option<Self> {
        let memory = SHopMemory::new(&patterns, cfg.beta)?;
        Some(Self {
            memory,
            patterns,
            cfg,
        })
    }

    /// Padrões armazenados.
    pub fn patterns(&self) -> usize {
        self.patterns.len()
    }

    /// Configuração em vigor.
    pub fn config(&self) -> LatentConfig {
        self.cfg
    }

    /// Executa o laço: `S-Hop` -> novo estado -> certificado ou orçamento.
    ///
    /// `certify(state, best, margin)` é a única porta de aceite; devolver
    /// `false` sempre termina em orçamento/convergência, nunca em ato.
    pub fn reason(&self, cue: &[f32; SHOP_DIM], certify: impl Certify) -> LatentTrace {
        let mut state = [0.0f32; SHOP_DIM];
        self.reason_state(cue, certify, &mut state)
    }

    /// Como [`Self::reason`], gravando o estado final em `out_state`.
    ///
    /// Permite encadear o raciocínio com outro decodificador (ex.: codec de
    /// bytes) sem alocar.
    pub fn reason_state(
        &self,
        cue: &[f32; SHOP_DIM],
        certify: impl Certify,
        out_state: &mut [f32; SHOP_DIM],
    ) -> LatentTrace {
        let mut state = *cue;
        let mut next = [0.0f32; SHOP_DIM];
        let mut trace = LatentTrace::default();
        for step in 0..self.cfg.max_steps.max(1) {
            let _ = self.memory.recall_state(&state, &mut next);
            let delta = mean_angular(&state, &next);
            state = next;
            let (best, best_m, margin) = self.nearest(&state);
            trace.steps = step + 1;
            trace.best = best;
            trace.best_m = best_m;
            trace.margin = margin;
            if certify.certify(&state, best, margin) {
                trace.certified = true;
                break;
            }
            if delta <= self.cfg.converge_eps {
                trace.converged = true;
                break;
            }
        }
        trace.spurious = trace.converged && !trace.certified;
        *out_state = state;
        trace
    }

    /// `(melhor, alinhamento, margem)` do estado contra os padrões.
    fn nearest(&self, state: &[f32; SHOP_DIM]) -> (usize, f32, f32) {
        let mut best = 0usize;
        let mut first = f32::NEG_INFINITY;
        let mut second = f32::NEG_INFINITY;
        for (i, pattern) in self.patterns.iter().enumerate() {
            let mut acc = 0.0f32;
            for j in 0..SHOP_DIM {
                acc += (state[j] - pattern[j]).cos();
            }
            let m = acc / SHOP_DIM as f32;
            if m > first {
                second = first;
                first = m;
                best = i;
            } else if m > second {
                second = m;
            }
        }
        (best, first, (first - second).max(0.0))
    }
}

/// Desvio angular médio absoluto entre dois estados de fase.
fn mean_angular(a: &[f32; SHOP_DIM], b: &[f32; SHOP_DIM]) -> f32 {
    let mut acc = 0.0f32;
    for j in 0..SHOP_DIM {
        let mut d = (a[j] - b[j]) % TAU;
        if d > PI {
            d -= TAU;
        } else if d < -PI {
            d += TAU;
        }
        acc += d.abs();
    }
    acc / SHOP_DIM as f32
}
