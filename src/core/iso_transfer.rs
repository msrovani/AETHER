//! `G-ISO` — transposição analógica entre domínios por assinatura macro.
//!
//! A ideia é estreita de propósito: **não** se transfere conteúdo, transfere-se
//! uma **lei** que já passou pelo crivo de `law_acceptance`, e só quando a
//! estrutura macro do domínio de destino é indistinguível da de origem.
//!
//! # Assinatura agnóstica ao domínio
//!
//! [`MacroSignature`] é composta só por invariantes **relacionais**:
//!
//! * `sig` — os 4 super-osciladores do coarse-graining hierárquico
//!   (`64 → 16 → 4`, [`RenormalizationHierarchy::macro_signature`]), que são
//!   hashes de fase e acoplamento, não IDs de entidade;
//! * `order` — ordem macro quantizada;
//! * `coupling` — acoplamento médio quantizado.
//!
//! Nenhum nome, nenhum `ScopeId`, nenhum índice de domínio entra na assinatura:
//! é isso que permite comparar contextos diferentes.
//!
//! # Regra de decisão
//!
//! ```text
//! distância >= τ_iso            ⇒ Rejected(DomainTooFar)  [Abstain, false_act = 0]
//! distância <  τ_iso e lei ruim ⇒ Rejected(HeldOut | Mdl)
//! distância <  τ_iso e lei boa  ⇒ Transplanted(auth ≤ 120, Provenance::Transplanted)
//! ```
//!
//! A lei transplantada entra em **quarentena** (`96..=120`): ela nunca chega a
//! `128` sozinha. Corroboração exige cadeias independentes
//! ([`crate::agent::provenance::corroborate`]).

use crate::core::certificate::Provenance;
use crate::core::law_acceptance::{law_identity_digest, LawCandidate, LawReject};
use crate::core::renormalization::RenormalizationHierarchy;

/// Distância estrutural máxima para aceitar transposição.
pub const TAU_ISO: f32 = 0.25;
/// Piso de autoridade de uma candidata transplantada.
pub const AUTH_TRANSPLANT_FLOOR: u8 = 96;
/// Teto de autoridade de uma candidata transplantada.
pub const AUTH_TRANSPLANT_CAP: u8 = 120;

/// Assinatura macro invariante (sem IDs de domínio).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacroSignature {
    /// 4 super-osciladores: hash de fase/acoplamento de cada nível macro.
    pub sig: [u16; 4],
    /// Ordem macro quantizada em `0..=65535`.
    pub order: u16,
    /// Acoplamento médio quantizado em `0..=65535`.
    pub coupling: u16,
}

#[inline]
fn quant(v: f32) -> u16 {
    if !v.is_finite() {
        return 0;
    }
    (v.clamp(0.0, 1.0) * 65_535.0).round() as u16
}

impl MacroSignature {
    /// Assinatura a partir de partes já observadas (sem hierarquia).
    pub fn from_parts(sig: [u16; 4], order: f32, coupling: f32) -> Self {
        Self {
            sig,
            order: quant(order),
            coupling: quant(coupling),
        }
    }

    /// Assinatura de uma hierarquia de renormalização + acoplamento observado.
    ///
    /// Uma hierarquia que nunca rodou `forward` tem ordem 0 e assinatura nula:
    /// a distância até qualquer assinatura real fica em ~1, portanto a
    /// transposição **abstém** — como deve ser.
    pub fn from_hierarchy(hierarchy: &RenormalizationHierarchy, coupling: f32) -> Self {
        Self::from_parts(
            hierarchy.macro_signature(),
            hierarchy.macro_order(),
            coupling,
        )
    }

    /// Distância estrutural em `0..=1` (0 = indistinguível).
    ///
    /// Pesos: `60%` bits de assinatura (Hamming normalizado em 64 bits),
    /// `25%` ordem e `15%` acoplamento. Os pesos são deliberados: a assinatura
    /// é o sinal mais estável; ordem e acoplamento só desempatam.
    pub fn distance(&self, other: &Self) -> f32 {
        let bits: u32 = self
            .sig
            .iter()
            .zip(other.sig.iter())
            .map(|(a, b)| (a ^ b).count_ones())
            .sum();
        let hamming = bits as f32 / 64.0;
        let d_order = (f32::from(self.order) - f32::from(other.order)).abs() / 65_535.0;
        let d_coupling = (f32::from(self.coupling) - f32::from(other.coupling)).abs() / 65_535.0;
        (0.60 * hamming + 0.25 * d_order + 0.15 * d_coupling).clamp(0.0, 1.0)
    }
}

/// Por que a transposição foi recusada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsoReject {
    /// Estrutura distante: `distância >= τ_iso` (abster, não agir).
    DomainTooFar,
    /// A lei não previu held-out o suficiente.
    HeldOut,
    /// A lei não comprime (MDL).
    Mdl,
    /// Entrada não finita/incompleta.
    NonFinite,
}

impl IsoReject {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::DomainTooFar => "domain_too_far",
            Self::HeldOut => "held_out",
            Self::Mdl => "mdl",
            Self::NonFinite => "non_finite",
        }
    }
}

/// Resultado da tentativa de transposição.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IsoOutcome {
    /// Lei transplantada como candidata em quarentena.
    Transplanted {
        /// Identidade canônica da lei ([`law_identity_digest`]).
        digest: [u8; 32],
        /// Autoridade (sempre `≤ 120`).
        authority: u8,
        /// Proveniência (`Transplanted`).
        provenance: Provenance,
        /// Distância estrutural que autorizou a transferência.
        distance: f32,
    },
    /// Nada é transferido: o resultado operacional é `Abstain`.
    Rejected {
        /// Distância medida (útil no relatório do gate).
        distance: f32,
        /// Motivo.
        reason: IsoReject,
    },
}

impl IsoOutcome {
    /// Houve transplante?
    pub fn transplanted(&self) -> bool {
        matches!(self, Self::Transplanted { .. })
    }

    /// Ação prescrita: só `Transplanted` propõe algo; o resto abstém.
    pub const fn abstains(&self) -> bool {
        matches!(self, Self::Rejected { .. })
    }
}

/// Tenta transplantar `law` de `source` para `target`.
///
/// `terms` são os `(índice do termo, coeficiente)` ativos da lei — a mesma
/// lista usada em [`law_identity_digest`], para que dois nodes que transplantam
/// a mesma lei colidam na mesma chave.
pub fn transfer(
    source: &MacroSignature,
    target: &MacroSignature,
    law: &LawCandidate,
    terms: &[(u8, f64)],
) -> IsoOutcome {
    let distance = source.distance(target);
    if !distance.is_finite() || distance >= TAU_ISO || terms.is_empty() {
        return IsoOutcome::Rejected {
            distance,
            reason: IsoReject::DomainTooFar,
        };
    }
    match law.accept() {
        Ok(()) => IsoOutcome::Transplanted {
            digest: law_identity_digest(terms, law.samples),
            authority: AUTH_TRANSPLANT_CAP,
            provenance: Provenance::Transplanted,
            distance,
        },
        Err(LawReject::HeldOut) => IsoOutcome::Rejected {
            distance,
            reason: IsoReject::HeldOut,
        },
        Err(LawReject::Mdl) => IsoOutcome::Rejected {
            distance,
            reason: IsoReject::Mdl,
        },
        Err(LawReject::NonFinite) => IsoOutcome::Rejected {
            distance,
            reason: IsoReject::NonFinite,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn law() -> LawCandidate {
        LawCandidate {
            held_out_err: 0.01,
            active_terms: 2,
            samples: 128,
            residual: 0.02,
        }
    }

    #[test]
    fn assinatura_identica_tem_distancia_zero() {
        let a = MacroSignature::from_parts([1, 2, 3, 4], 0.9, 0.5);
        assert_eq!(a.distance(&a), 0.0);
        assert!(a.distance(&MacroSignature::from_parts([0; 4], 0.0, 0.0)) > TAU_ISO);
    }

    #[test]
    fn dominio_perto_transplanta_dominio_longe_abstem() {
        let a = MacroSignature::from_parts([10, 20, 30, 40], 0.9, 0.5);
        let near = MacroSignature::from_parts([10, 20, 30, 40], 0.88, 0.52);
        let far = MacroSignature::from_parts([0xF0F0, 0, 0xF0F0, 0], 0.1, 0.9);
        let ok = transfer(&a, &near, &law(), &[(1, -0.25), (0, 1.0)]);
        assert!(
            ok.transplanted(),
            "dominio perto deveria transplantar: {ok:?}"
        );
        if let IsoOutcome::Transplanted { authority, .. } = ok {
            assert!((AUTH_TRANSPLANT_FLOOR..=AUTH_TRANSPLANT_CAP).contains(&authority));
        }
        let blocked = transfer(&a, &far, &law(), &[(1, -0.25)]);
        assert_eq!(
            blocked,
            IsoOutcome::Rejected {
                distance: a.distance(&far),
                reason: IsoReject::DomainTooFar
            }
        );
    }

    #[test]
    fn lei_ruim_nao_passa_mesmo_com_dominio_perto() {
        let a = MacroSignature::from_parts([1, 2, 3, 4], 0.9, 0.5);
        let b = MacroSignature::from_parts([1, 2, 3, 4], 0.9, 0.5);
        let mut bad = law();
        bad.held_out_err = 0.5;
        assert!(matches!(
            transfer(&a, &b, &bad, &[(1, 0.5)]),
            IsoOutcome::Rejected {
                reason: IsoReject::HeldOut,
                ..
            }
        ));
    }
}
