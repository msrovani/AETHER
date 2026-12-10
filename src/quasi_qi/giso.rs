//! G-ISO como caller auditado (I2.4, caminho B).
//!
//! Envolve [`crate::core::iso_transfer::transfer`] com as regras que o núcleo
//! exige:
//!
//! * **verificação por instância** antes de usar a lei no domínio de destino
//!   (falhou ⇒ `Abstain`, nunca transplanta);
//! * autoridade base **120**; **128** só com ≥2 cadeias de proveniência
//!   independentes; **255 nunca** (é HITL);
//! * abstenção em domínio distante, lei recusada ou entrada não finita.
//!
//! O `GisoMonitor` que consome as leituras do RG vive em
//! [`crate::quasi_qi::rg_shadow`], para este módulo não depender do laço.

use crate::agent::provenance::{corroborate, Witness};
use crate::core::iso_transfer::{transfer, IsoOutcome, IsoReject, MacroSignature};
use crate::core::law_acceptance::LawCandidate;

/// Autoridade de uma transferência com uma cadeia.
pub const GISO_BASE_AUTH: u8 = 120;
/// Teto de uma transferência corroborada por duas cadeias.
pub const GISO_CORROBORATED_AUTH: u8 = 128;

/// Motivo de abstenção.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GisoAbstain {
    /// Assinaturas estruturais distantes.
    DomainTooFar,
    /// Lei não previu held-out.
    HeldOut,
    /// Lei não comprime (MDL).
    Mdl,
    /// Entrada não finita ou sem termos.
    NonFinite,
    /// A lei não se sustentou na instância de destino.
    InstanceVerification,
}

impl GisoAbstain {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::DomainTooFar => "domain_too_far",
            Self::HeldOut => "held_out",
            Self::Mdl => "mdl",
            Self::NonFinite => "non_finite",
            Self::InstanceVerification => "instance_verification",
        }
    }
}

/// Decisão do caller G-ISO.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GisoDecision {
    /// Lei transferida em quarentena.
    Transplant {
        /// Autoridade (≤128; nunca 255).
        authority: u8,
        /// Identidade canônica da lei.
        digest: [u8; 32],
        /// Distância estrutural.
        distance: f32,
        /// Cadeias independentes contadas.
        chains: usize,
    },
    /// Nada transferido.
    Abstain {
        /// Motivo.
        reason: GisoAbstain,
        /// Distância medida.
        distance: f32,
    },
}

impl GisoDecision {
    /// Houve transplante?
    pub const fn transplanted(self) -> bool {
        matches!(self, Self::Transplant { .. })
    }

    /// Autoridade efetiva (`0` quando abstém).
    pub const fn authority(self) -> u8 {
        match self {
            Self::Transplant { authority, .. } => authority,
            Self::Abstain { .. } => 0,
        }
    }
}

fn map_reject(reason: IsoReject) -> GisoAbstain {
    match reason {
        IsoReject::DomainTooFar => GisoAbstain::DomainTooFar,
        IsoReject::HeldOut => GisoAbstain::HeldOut,
        IsoReject::Mdl => GisoAbstain::Mdl,
        IsoReject::NonFinite => GisoAbstain::NonFinite,
    }
}

/// Decide com verificação por instância e escada de autoridade.
///
/// `verify_instance` recebe os termos da lei e deve provar que ela vale na
/// instância concreta de destino. Sem essa prova, o resultado é
/// [`GisoAbstain::InstanceVerification`] mesmo que a distância seja pequena.
pub fn decide_with<F>(
    source: &MacroSignature,
    target: &MacroSignature,
    law: &LawCandidate,
    terms: &[(u8, f64)],
    witnesses: &[Witness],
    verify_instance: F,
) -> GisoDecision
where
    F: FnOnce(&[(u8, f64)]) -> bool,
{
    match transfer(source, target, law, terms) {
        IsoOutcome::Transplanted {
            digest, distance, ..
        } => {
            if !verify_instance(terms) {
                return GisoDecision::Abstain {
                    reason: GisoAbstain::InstanceVerification,
                    distance,
                };
            }
            let corr = corroborate(GISO_BASE_AUTH, witnesses);
            GisoDecision::Transplant {
                authority: corr.authority.min(GISO_CORROBORATED_AUTH),
                digest,
                distance,
                chains: corr.chains,
            }
        }
        IsoOutcome::Rejected { distance, reason } => GisoDecision::Abstain {
            reason: map_reject(reason),
            distance,
        },
    }
}

/// Teto da calibração de τ: acima disso a transferência deixa de ser estrutural.
pub const TAU_CALIBRATION_MAX: f32 = 0.50;

/// Um ponto da varredura de τ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TauPoint {
    /// τ avaliado.
    pub tau: f32,
    /// Pares com distância < τ.
    pub attempted: usize,
    /// Pares aceitos que passaram na verificação de destino.
    pub verified: usize,
    /// Pares aceitos que falharam (tem de ser 0 para o τ valer).
    pub false_attempts: usize,
}

/// Resultado da calibração.
#[derive(Clone, Debug, PartialEq)]
pub struct TauReport {
    /// Varredura de 0,05 a [`TAU_CALIBRATION_MAX`].
    pub points: Vec<TauPoint>,
    /// Maior τ com 0 falsos e tentativas mínimas (`0` = nenhum).
    pub chosen: f32,
    /// `no_go`, `kept`, `calibrated_above_default` ou `calibrated_below_default`.
    pub status: &'static str,
}

/// Calibra τ a partir de pares `(distância, verificado_no_destino)`.
///
/// O maior τ com **zero** tentativas falsas e pelo menos `min_attempts` pares
/// é o escolhido. Não muda o default: o relatório é uma medida.
pub fn calibrate_tau(pairs: &[(f32, bool)], min_attempts: usize) -> TauReport {
    let mut points = Vec::new();
    let steps = (TAU_CALIBRATION_MAX / 0.05).round() as usize;
    for k in 1..=steps {
        let tau = 0.05 * k as f32;
        let mut attempted = 0usize;
        let mut verified = 0usize;
        for &(d, ok) in pairs {
            if d.is_finite() && d < tau {
                attempted += 1;
                if ok {
                    verified += 1;
                }
            }
        }
        points.push(TauPoint {
            tau,
            attempted,
            verified,
            false_attempts: attempted - verified,
        });
    }
    let mut chosen = 0.0f32;
    for p in &points {
        if p.false_attempts == 0 && p.attempted >= min_attempts {
            chosen = p.tau;
        }
    }
    let default = crate::core::iso_transfer::TAU_ISO;
    let status = if chosen == 0.0 {
        "no_go"
    } else if chosen > default {
        "calibrated_above_default"
    } else if (chosen - default).abs() < 1e-6 {
        "kept"
    } else {
        "calibrated_below_default"
    };
    TauReport {
        points,
        chosen,
        status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::provenance::Witness;

    fn law() -> LawCandidate {
        LawCandidate {
            held_out_err: 0.01,
            active_terms: 2,
            samples: 128,
            residual: 0.02,
        }
    }

    fn near() -> (MacroSignature, MacroSignature) {
        let a = MacroSignature::from_parts([10, 20, 30, 40], 0.9, 0.5);
        let b = MacroSignature::from_parts([10, 20, 30, 40], 0.88, 0.52);
        (a, b)
    }

    fn witness(root: u64) -> Witness {
        Witness::inference(
            crate::agent::ExpertId::Logic,
            root,
            "aether",
            "macro",
        )
    }

    #[test]
    fn dominio_longe_abstem() {
        let a = MacroSignature::from_parts([1, 2, 3, 4], 0.9, 0.5);
        let far = MacroSignature::from_parts([0xF0F0, 0, 0xF0F0, 0], 0.1, 0.9);
        let d = decide_with(&a, &far, &law(), &[(1, 0.5)], &[], |_| true);
        assert!(matches!(
            d,
            GisoDecision::Abstain {
                reason: GisoAbstain::DomainTooFar,
                ..
            }
        ));
    }

    #[test]
    fn perto_com_lei_boa_transplanta_em_120() {
        let (a, b) = near();
        let d = decide_with(&a, &b, &law(), &[(1, 0.5)], &[], |_| true);
        match d {
            GisoDecision::Transplant {
                authority, chains, ..
            } => {
                assert_eq!(authority, GISO_BASE_AUTH);
                assert_eq!(chains, 0);
            }
            other => panic!("esperava transplante, veio {other:?}"),
        }
    }

    #[test]
    fn falha_de_verificacao_abstem_antes_de_agir() {
        let (a, b) = near();
        let d = decide_with(&a, &b, &law(), &[(1, 0.5)], &[], |_| false);
        assert!(matches!(
            d,
            GisoDecision::Abstain {
                reason: GisoAbstain::InstanceVerification,
                ..
            }
        ));
        assert_eq!(d.authority(), 0);
    }

    #[test]
    fn duas_cadeias_promovem_a_128() {
        let (a, b) = near();
        let ws = [witness(1), witness(2)];
        let d = decide_with(&a, &b, &law(), &[(1, 0.5)], &ws, |_| true);
        assert_eq!(d.authority(), GISO_CORROBORATED_AUTH);
    }

    #[test]
    fn uma_cadeia_nao_promove() {
        let (a, b) = near();
        let d = decide_with(&a, &b, &law(), &[(1, 0.5)], &[witness(1)], |_| true);
        assert_eq!(d.authority(), GISO_BASE_AUTH);
    }

    #[test]
    fn mesma_cadeia_repetida_nao_promove() {
        let (a, b) = near();
        let w = witness(7);
        let d = decide_with(&a, &b, &law(), &[(1, 0.5)], &[w, w], |_| true);
        assert_eq!(d.authority(), GISO_BASE_AUTH);
    }

    #[test]
    fn lei_ruim_abstem() {
        let (a, b) = near();
        let mut bad = law();
        bad.held_out_err = 0.5;
        let d = decide_with(&a, &b, &bad, &[(1, 0.5)], &[], |_| true);
        assert!(matches!(
            d,
            GisoDecision::Abstain {
                reason: GisoAbstain::HeldOut,
                ..
            }
        ));
    }

    #[test]
    fn sem_termos_abstem() {
        let (a, b) = near();
        let d = decide_with(&a, &b, &law(), &[], &[], |_| true);
        assert!(matches!(
            d,
            GisoDecision::Abstain {
                reason: GisoAbstain::DomainTooFar,
                ..
            }
        ));
    }

    #[test]
    fn autoridade_nunca_chega_a_255() {
        let (a, b) = near();
        let ws = [witness(1), witness(2), witness(3)];
        let d = decide_with(&a, &b, &law(), &[(1, 0.5)], &ws, |_| true);
        assert!(d.authority() <= GISO_CORROBORATED_AUTH);
    }

    #[test]
    fn deterministico() {
        let (a, b) = near();
        let run = || decide_with(&a, &b, &law(), &[(0, 1.0), (1, -0.25)], &[witness(9)], |_| true);
        assert_eq!(run(), run());
    }

    #[test]
    fn calibra_acima_do_default_sem_falso() {
        let pairs: Vec<(f32, bool)> = (0..20).map(|i| (0.10 + 0.01 * i as f32, true)).collect();
        let r = calibrate_tau(&pairs, 5);
        assert!((r.chosen - TAU_CALIBRATION_MAX).abs() < 1e-5);
        assert_eq!(r.status, "calibrated_above_default");
    }

    #[test]
    fn falso_candidato_limita_o_tau() {
        let mut pairs: Vec<(f32, bool)> = (0..20).map(|i| (0.10 + 0.01 * i as f32, true)).collect();
        pairs.push((0.32, false));
        let r = calibrate_tau(&pairs, 5);
        assert!(r.chosen < 0.32, "τ escolhido {}", r.chosen);
        assert!(r
            .points
            .iter()
            .all(|p| p.tau > 0.32 || p.false_attempts == 0));
    }

    #[test]
    fn sem_pares_ou_poucas_tentativas_e_no_go() {
        assert_eq!(calibrate_tau(&[], 5).status, "no_go");
        assert_eq!(calibrate_tau(&[(0.1, true)], 5).status, "no_go");
    }

    #[test]
    fn calibracao_e_deterministica() {
        let pairs = vec![(0.1, true), (0.2, false), (0.3, true)];
        assert_eq!(calibrate_tau(&pairs, 1), calibrate_tau(&pairs, 1));
    }
}
