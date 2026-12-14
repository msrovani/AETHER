//! Escalada vertical `RG` com guarda de resíduo, `G-ISO` e neurogênese Fast-J.
//!
//! Camada `T2` do agente: nada aqui entra no `T0`.
//!
//! * [`ascend_guarded`] sobe `64 → 16 → 4` na [`RenormalizationHierarchy`] e
//!   **para** quando a compressão perde informação discriminativa
//!   ([`MAX_RESIDUAL`]): o resultado é `Aborted`, que o chamador trata como
//!   `Abstain` (nunca `Act`).
//! * [`law_phase_vector`] codifica a **estrutura** de uma lei (índices ativos),
//!   não os coeficientes: dois domínios com a mesma estrutura produzem a mesma
//!   assinatura macro, que é o que o `G-ISO` compara.
//! * [`SpecialistRegistry`] guarda até 16 padrões de fase (imprint em
//!   [`ComplexPhaseMemory`]) e gera o vetor de ganho do `Fast-J Gating` em uma
//!   passada, sem alocar.

use crate::core::iso_transfer::{transfer, IsoOutcome, MacroSignature};
use crate::core::law_acceptance::LawCandidate;
use crate::core::renormalization::RenormalizationHierarchy;
use crate::error::Result;
use crate::phase_memory::ComplexPhaseMemory;

/// Resíduo máximo aceito em cada degrau da escalada.
pub const MAX_RESIDUAL: f32 = 0.04;
/// Dimensão do registro de especialistas (4 unidades por especialista).
pub const SPECIALIST_DIM: usize = 64;
/// Especialistas máximos (capacidade fixa, pré-alocada).
pub const MAX_SPECIALISTS: usize = 16;

/// Resultado da escalada vertical.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ascent {
    /// Compressão preservou informação: assinatura macro disponível.
    Reached {
        /// Assinatura invariante de domínio.
        signature: MacroSignature,
    },
    /// A compressão perdeu demais: abster.
    Aborted {
        /// Degrau onde parou (`"64->16"` ou `"16->4"`).
        level: &'static str,
        /// Resíduo medido.
        residual: f32,
    },
}

/// Resíduo de compressão por nível a partir das fases micro.
///
/// `r1` = média de `1 − |média e^{iθ}|` por bloco de 4 micro (64 → 16);
/// `r2` = o mesmo nos blocos de 4 meso (16 → 4), com as fases meso
/// reconstruídas como no [`RenormalizationHierarchy::forward`].
pub fn compression_residual(h: &RenormalizationHierarchy) -> (f32, f32) {
    let micro = h.micro_phases();
    let mut meso_re = [0.0f32; 16];
    let mut meso_im = [0.0f32; 16];
    for (j, (re, im)) in meso_re.iter_mut().zip(meso_im.iter_mut()).enumerate() {
        for l in 0..4 {
            let (s, c) = micro[j * 4 + l].sin_cos();
            *re += c;
            *im += s;
        }
    }
    let mut r1 = 0.0f32;
    for j in 0..16 {
        r1 += 1.0 - meso_re[j].hypot(meso_im[j]) / 4.0;
    }
    r1 /= 16.0;

    let mut r2 = 0.0f32;
    for k in 0..4 {
        let mut re = 0.0f32;
        let mut im = 0.0f32;
        for l in 0..4 {
            let j = k * 4 + l;
            let mag = meso_re[j].hypot(meso_im[j]).max(1e-12);
            re += meso_re[j] / mag;
            im += meso_im[j] / mag;
        }
        r2 += 1.0 - re.hypot(im) / 4.0;
    }
    r2 /= 4.0;
    (r1, r2)
}

/// Sobe a hierarquia com guarda de resíduo.
///
/// `micro` tem de ter 64 fases. Retorna [`Ascent::Aborted`] no primeiro degrau
/// cujo resíduo ultrapasse [`MAX_RESIDUAL`]; o chamador deve abster.
pub fn ascend_guarded(micro: &[f32; 64], coupling: f32) -> Result<Ascent> {
    let mut hierarchy = RenormalizationHierarchy::new(64)?;
    hierarchy.forward(micro)?;
    let (r1, r2) = compression_residual(&hierarchy);
    if !r1.is_finite() || r1 > MAX_RESIDUAL {
        return Ok(Ascent::Aborted {
            level: "64->16",
            residual: r1,
        });
    }
    if !r2.is_finite() || r2 > MAX_RESIDUAL {
        return Ok(Ascent::Aborted {
            level: "16->4",
            residual: r2,
        });
    }
    Ok(Ascent::Reached {
        signature: MacroSignature::from_hierarchy(&hierarchy, coupling),
    })
}

/// 64 fases que codificam apenas a **estrutura ativa** de uma lei.
///
/// Posições inativas ficam em 0; cada termo ativo recebe uma fase determinística
/// do índice. Coeficientes não entram: a mesma estrutura em outro domínio tem o
/// mesmo vetor.
pub fn law_phase_vector(terms: &[(u8, f64)]) -> [f32; 64] {
    let mut v = [0.0f32; 64];
    for (idx, _) in terms {
        let i = *idx as usize;
        if i < 64 {
            v[i] = (i as f32 + 1.0) * std::f32::consts::TAU / 64.0;
        }
    }
    v
}

/// Transfere uma lei se a assinatura macro do destino for indistinguível.
pub fn transfer_law(
    source: &MacroSignature,
    target: &MacroSignature,
    law: &LawCandidate,
    terms: &[(u8, f64)],
) -> IsoOutcome {
    transfer(source, target, law, terms)
}

/// Registro de especialistas de capacidade fixa + ganho Fast-J.
pub struct SpecialistRegistry {
    patterns: [[f32; SPECIALIST_DIM]; MAX_SPECIALISTS],
    len: usize,
    active: Option<usize>,
    memory: ComplexPhaseMemory,
}

impl std::fmt::Debug for SpecialistRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpecialistRegistry")
            .field("len", &self.len)
            .field("active", &self.active)
            .finish()
    }
}

impl Default for SpecialistRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SpecialistRegistry {
    /// Registro vazio com a memória de fase pré-alocada.
    pub fn new() -> Self {
        Self {
            patterns: [[0.0; SPECIALIST_DIM]; MAX_SPECIALISTS],
            len: 0,
            active: None,
            memory: ComplexPhaseMemory::new(SPECIALIST_DIM),
        }
    }

    /// Especialistas registrados.
    pub fn len(&self) -> usize {
        self.len
    }

    /// `true` sem especialistas.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Especialista ativo.
    pub fn active(&self) -> Option<usize> {
        self.active
    }

    /// Padrão de um especialista registrado.
    pub fn pattern(&self, idx: usize) -> Option<&[f32; SPECIALIST_DIM]> {
        if idx < self.len {
            Some(&self.patterns[idx])
        } else {
            None
        }
    }

    /// Cristaliza um padrão (imprint) no próximo slot. `None` com o registro cheio.
    ///
    /// Padrão já registrado devolve o índice existente (não duplica bacias
    /// isomórficas).
    pub fn register(&mut self, pattern: &[f32; SPECIALIST_DIM]) -> Option<usize> {
        if let Some(existing) = self.patterns[..self.len]
            .iter()
            .position(|p| p == pattern)
        {
            return Some(existing);
        }
        if self.len >= MAX_SPECIALISTS {
            return None;
        }
        self.memory.imprint(pattern, 1);
        self.patterns[self.len] = *pattern;
        self.len += 1;
        Some(self.len - 1)
    }

    /// Ativa um especialista em um passo. `false` se o índice não existe.
    pub fn activate(&mut self, idx: usize) -> bool {
        if idx < self.len {
            self.active = Some(idx);
            true
        } else {
            false
        }
    }

    /// Ganho Fast-J do especialista ativo em `out` (uma passada, sem alocar).
    ///
    /// Cada especialista governa 4 unidades (`idx*4 .. idx*4+4`): ativo recebe
    /// `1,5`, os demais `0,5`. Sem especialista ativo, identidade `1,0`.
    pub fn fast_j_gain_into(&self, out: &mut [f32; SPECIALIST_DIM]) {
        let Some(active) = self.active else {
            out.fill(1.0);
            return;
        };
        out.fill(0.5);
        let base = (active * 4) % SPECIALIST_DIM;
        for slot in out.iter_mut().skip(base).take(4) {
            *slot = 1.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escalada_aborta_quando_macro_perde_coerencia() {
        // Blocos micro coerentes (r1 = 0), mas 4 meso em quadratura (r2 alto).
        let mut micro = [0.0f32; 64];
        for j in 0..16 {
            let phase = (j % 4) as f32 * std::f32::consts::FRAC_PI_2;
            for l in 0..4 {
                micro[j * 4 + l] = phase;
            }
        }
        let (r1, r2) = {
            let mut h = RenormalizationHierarchy::new(64).expect("rg");
            h.forward(&micro).expect("forward");
            compression_residual(&h)
        };
        assert!(r1 <= MAX_RESIDUAL, "r1={r1}");
        assert!(r2 > MAX_RESIDUAL, "r2={r2}");
        assert!(matches!(
            ascend_guarded(&micro, 0.5).expect("asc"),
            Ascent::Aborted { level: "16->4", .. }
        ));
    }

    #[test]
    fn registro_troca_ganho_em_um_passo_sem_alocar() {
        let mut reg = SpecialistRegistry::new();
        let a = [0.1f32; SPECIALIST_DIM];
        let b = [0.2f32; SPECIALIST_DIM];
        assert_eq!(reg.register(&a), Some(0));
        assert_eq!(reg.register(&b), Some(1));
        let mut g0 = [0.0f32; SPECIALIST_DIM];
        let mut g1 = [0.0f32; SPECIALIST_DIM];
        assert!(reg.activate(0));
        reg.fast_j_gain_into(&mut g0);
        assert!(reg.activate(1));
        reg.fast_j_gain_into(&mut g1);
        assert_ne!(g0, g1);
        assert_eq!(g1[4], 1.5);
        assert_eq!(g1[0], 0.5);
    }
}
