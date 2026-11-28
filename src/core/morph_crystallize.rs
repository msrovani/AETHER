//! `G-MORPH` — cristalização de bacias nascentes na memória de fase.
//!
//! `MorphogeneticField` já detecta bacia nascente (`new_basin_count`) quando a
//! surpresa é alta **e** a densidade estrutural está acima do piso. Faltava o
//! passo seguinte: transformar a bacia em memória. Este módulo faz esse
//! acoplamento com três guardas:
//!
//! 1. **Bacia de verdade** — `new_basin_count > 0` e `density() > 0.30`;
//! 2. **Coerência local alta** — `coherence >= 0.60`; surpresa sem coerência é
//!    ruído, não atrator;
//! 3. **Piso estrutural** — `density() >= min_density_floor` (`0,15`). Gravar
//!    memória em uma topologia que está dissolvendo seria gravar o próprio ruído.
//!
//! `homeostatic_density` **não** é tocada: ele é teto de quota da morfogênese, e
//! a assinatura de [`crystallize_basin`] recebe o campo por referência imutável
//! — o tipo impede a alteração.

use crate::morphogenesis::MorphogeneticField;
use crate::phase_memory::ComplexPhaseMemory;

/// Densidade mínima para considerar que existe estrutura onde gravar.
pub const BIN_DENSITY_MIN: f32 = 0.30;
/// Coerência local mínima para cristalizar.
pub const CRYSTAL_MIN_COHERENCE: f32 = 0.60;
/// Piso estrutural canônico (`min_density_floor` do `MorphogenesisConfig`).
pub const MIN_DENSITY_FLOOR: f32 = 0.15;

/// Por que a cristalização não aconteceu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrystalReject {
    /// Nenhum evento de bacia nascente desde a última leitura.
    NoBasin,
    /// Estrutura abaixo de [`BIN_DENSITY_MIN`].
    TooSparse,
    /// Densidade abaixo do piso estrutural.
    BelowFloor,
    /// Coerência local insuficiente (surpresa sem atrator).
    LowCoherence,
    /// `phases.len() != mem.n`.
    SizeMismatch,
    /// Padrão com valor não finito.
    NonFinite,
    /// A memória recusou a gravação.
    Imprint,
}

impl CrystalReject {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::NoBasin => "no_basin",
            Self::TooSparse => "too_sparse",
            Self::BelowFloor => "below_floor",
            Self::LowCoherence => "low_coherence",
            Self::SizeMismatch => "size_mismatch",
            Self::NonFinite => "non_finite",
            Self::Imprint => "imprint",
        }
    }
}

/// Relatório de uma cristalização.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crystallized {
    /// Esparsidade do campo no momento (complemento da densidade).
    pub sparsity_ratio: f32,
    /// Densidade estrutural.
    pub density: f32,
    /// Coerência local que autorizou a gravação.
    pub coherence: f32,
    /// Piso estrutural respeitado.
    pub floor: f32,
    /// Pacotes de bacia consumidos.
    pub basins: u64,
}

/// Cristaliza a bacia nascente na memória de fase, se as três guardas passarem.
///
/// `cycles` são as passadas de relaxação do `imprint` (`0` = no-op na memória).
pub fn crystallize_basin(
    field: &MorphogeneticField,
    memory: &mut ComplexPhaseMemory,
    phases: &[f32],
    coherence: f32,
    cycles: usize,
) -> Result<Crystallized, CrystalReject> {
    let basins = field.new_basin_count();
    if basins == 0 {
        return Err(CrystalReject::NoBasin);
    }
    let density = field.density();
    if !density.is_finite() || !coherence.is_finite() {
        return Err(CrystalReject::NonFinite);
    }
    if density < MIN_DENSITY_FLOOR {
        return Err(CrystalReject::BelowFloor);
    }
    if density <= BIN_DENSITY_MIN {
        return Err(CrystalReject::TooSparse);
    }
    if coherence < CRYSTAL_MIN_COHERENCE {
        return Err(CrystalReject::LowCoherence);
    }
    if phases.len() != memory.n {
        return Err(CrystalReject::SizeMismatch);
    }
    if phases.iter().any(|p| !p.is_finite()) {
        return Err(CrystalReject::NonFinite);
    }
    memory
        .try_imprint(phases, cycles)
        .map_err(|_| CrystalReject::Imprint)?;
    Ok(Crystallized {
        sparsity_ratio: field.sparsity_ratio(),
        density,
        coherence,
        floor: MIN_DENSITY_FLOOR,
        basins,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::morphogenesis::MorphogenesisConfig;

    fn field() -> MorphogeneticField {
        let n = 8usize;
        let j0 = vec![0.7f32; n * n];
        MorphogeneticField::new(n, &j0, MorphogenesisConfig::default())
    }

    #[test]
    fn sem_bacia_nao_cristaliza() {
        let f = field();
        let mut mem = ComplexPhaseMemory::new(8);
        let phases = vec![0.1f32; 8];
        assert_eq!(
            crystallize_basin(&f, &mut mem, &phases, 0.9, 2),
            Err(CrystalReject::NoBasin)
        );
    }

    #[test]
    fn coerencia_baixa_nao_cristaliza_mesmo_com_bacia() {
        let mut f = field();
        let spins = vec![1.0f32; 8];
        for _ in 0..4 {
            f.evolve_topology(0.9, &spins, 0.1);
        }
        assert!(f.new_basin_count() > 0, "cenário deveria gerar bacia");
        let mut mem = ComplexPhaseMemory::new(8);
        let phases = vec![0.2f32; 8];
        assert_eq!(
            crystallize_basin(&f, &mut mem, &phases, 0.2, 2),
            Err(CrystalReject::LowCoherence)
        );
    }
}
