//! G-LAW sob demanda: episódios → SINDy → `LawCandidate` → `Claim`/`Contradicts`.
//!
//! O aceite da lei é do [`crate::core::law_acceptance`] (held-out `< 0,04` +
//! MDL em duas partes + linguagem versionada). Este módulo é só o encanamento:
//!
//! 1. ajusta `Ξ` com [`SindyEquationDiscoverer`] sobre a série de treino;
//! 2. mede o erro de `dx/dt` em amostras **held-out** (nunca usadas no ajuste);
//! 3. monta a identidade canônica da lei;
//! 4. decide contra o que já existe, **sem LWW**: duplicata mantém a existente,
//!    conflito estrutural vira `Claim { relation: "contradicts" }` com
//!    autoridade `≤ 120` e escalada HITL quando a existente é `≥ 200`.
//!
//! Nada aqui toca o `T0`; é `T2` e aloca apenas os buffers da descoberta.

use crate::core::canonical::CanonicalHasher;
use crate::core::certificate::Provenance;
use crate::core::koopman_sindy::SindyEquationDiscoverer;
use crate::core::law_acceptance::{
    law_authority, law_identity_digest, on_conflict, LawCandidate, LawMerge, LawReject,
};

use super::{Claim, ExpertId};

/// Lei já existente no ledger (o mínimo para decidir conflito sem LWW).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExistingLaw {
    /// Autoridade da lei existente (nunca é alterada por esta decisão).
    pub authority: u8,
    /// Identidade canônica (termos + amostras).
    pub identity: [u8; 32],
    /// Assinatura estrutural (só os termos ativos).
    pub structure: [u8; 32],
    /// Assinatura dos coeficientes quantizados.
    pub coefficients: [u8; 32],
}

/// Lei ajustada e metrologizada.
#[derive(Clone, Debug, PartialEq)]
pub struct DistilledLaw {
    /// Metrologia do aceite (held-out, MDL, amostras).
    pub candidate: LawCandidate,
    /// Identidade canônica (`law_identity_digest`).
    pub identity: [u8; 32],
    /// Assinatura estrutural (máscara de termos ativos).
    pub structure: [u8; 32],
    /// Assinatura dos coeficientes quantizados.
    pub coefficients: [u8; 32],
    /// Termos ativos `(índice, coeficiente)`.
    pub terms: Vec<(u8, f64)>,
}

/// Decisão do G-LAW.
#[derive(Clone, Debug, PartialEq)]
pub enum DistillDecision {
    /// Lei nova aceita, com `Claim` de autoridade `≤ 120`.
    Accepted {
        /// Lei destilada.
        law: DistilledLaw,
        /// Claim gravável (`relation = "accepted"`).
        claim: Claim,
    },
    /// A lei não venceu held-out ou MDL.
    Rejected {
        /// Metrologia recusada.
        candidate: LawCandidate,
        /// Motivo tipado.
        reason: LawReject,
    },
    /// Já existe a mesma lei (mesma estrutura e coeficientes): nada sobrescreve.
    Duplicate {
        /// Lei nova.
        law: DistilledLaw,
        /// Autoridade preservada da existente.
        existing_authority: u8,
    },
    /// Mesma estrutura, coeficientes diferentes: contradição explícita.
    Contradicts {
        /// Lei nova.
        law: DistilledLaw,
        /// Autoridade da existente (não muda).
        existing_authority: u8,
        /// Conflito com lei verificada exige HITL.
        escalate_hitl: bool,
        /// Claim `relation = "contradicts"`.
        claim: Claim,
    },
}

impl DistillDecision {
    /// Rótulo estável para telemetria.
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Accepted { .. } => "accepted",
            Self::Rejected { .. } => "rejected",
            Self::Duplicate { .. } => "duplicate",
            Self::Contradicts { .. } => "contradicts",
        }
    }
}

/// Assinatura estrutural: máscara dos índices de termos ativos.
///
/// Independe da ordem de descoberta e não inclui coeficientes: duas leis com a
/// mesma máscara falam das mesmas variáveis.
pub fn structure_digest(terms: &[(u8, f64)]) -> [u8; 32] {
    let mut mask = 0u32;
    for (idx, _) in terms {
        if *idx < 32 {
            mask |= 1u32 << idx;
        }
    }
    let mut h = CanonicalHasher::new();
    h.feed_str("aether-law-structure/1");
    h.feed_u32(mask);
    h.finish()
}

/// Assinatura dos coeficientes quantizados (`1e-3`, igual à identidade).
///
/// Independe da ordem de descoberta: percorre os índices em ordem crescente.
pub fn coefficient_digest(terms: &[(u8, f64)]) -> [u8; 32] {
    let mut h = CanonicalHasher::new();
    h.feed_str("aether-law-coef/1");
    h.feed_u32(terms.len() as u32);
    let max = terms.iter().map(|(idx, _)| *idx).max().unwrap_or(0);
    for idx in 0..=max {
        if let Some((_, coef)) = terms.iter().find(|(i, _)| *i == idx) {
            h.feed_u8(idx);
            h.feed_i64(if coef.is_finite() {
                (coef * 1_000.0).round() as i64
            } else {
                i64::MIN
            });
        }
    }
    h.finish()
}

fn hex(digest: &[u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn confidence(candidate: &LawCandidate) -> f32 {
    (1.0 - candidate.residual.clamp(0.0, 1.0)) as f32
}

/// Resíduos absolutos ponto a ponto `|dx/dt_obs − rhs|` médios por passo.
fn point_abs_residuals(sindy: &SindyEquationDiscoverer, window: &[[f32; 2]], dt: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for pair in window.windows(2) {
        let x = pair[0];
        let observed = [
            f64::from(pair[1][0] - x[0]) / dt,
            f64::from(pair[1][1] - x[1]) / dt,
        ];
        let predicted = sindy.rhs_active([f64::from(x[0]), f64::from(x[1])]);
        out.push(0.5 * ((predicted[0] - observed[0]).abs() + (predicted[1] - observed[1]).abs()));
    }
    out
}

/// Ajusta a lei na série de treino e devolve resíduos ponto a ponto em `window`.
///
/// Usado por split-conformal (cal/test) **sem** bootstrap de linhas — contraste
/// com a Cascata C (E-SINDy resample) que destruiu held-out.
pub fn fit_law_point_residuals(
    train: &[[f32; 2]],
    window: &[[f32; 2]],
    dt: f32,
) -> Option<(DistilledLaw, Vec<f64>)> {
    let mut sindy = SindyEquationDiscoverer::streaming(dt, 0.02).ok()?;
    for sample in train {
        sindy.push(*sample);
    }
    let residual = sindy.fit_window().ok()?;

    let mut terms: Vec<(u8, f64)> = Vec::new();
    for (eq, row) in sindy.coefficients().iter().enumerate() {
        for (term, coef) in row.iter().enumerate() {
            if coef.abs() > 1e-12 {
                terms.push(((eq * row.len() + term) as u8, *coef));
            }
        }
    }
    if terms.is_empty() {
        return None;
    }

    let dt64 = f64::from(dt);
    let residuals = point_abs_residuals(&sindy, window, dt64);
    if residuals.is_empty() {
        return None;
    }
    let held_out_err = residuals.iter().sum::<f64>() / residuals.len() as f64;
    let samples = (train.len() + window.len()) as u32;
    let law = DistilledLaw {
        candidate: LawCandidate {
            held_out_err,
            active_terms: terms.len() as u32,
            samples,
            residual,
        },
        identity: law_identity_digest(&terms, samples),
        structure: structure_digest(&terms),
        coefficients: coefficient_digest(&terms),
        terms,
    };
    Some((law, residuals))
}

/// Ajusta a lei na série de treino e mede o erro em held-out.
///
/// `train` e `held_out` são pares de estado `[x1, x2]` amostrados com o mesmo
/// `dt`. Devolve `None` para série curta, `dt` inválido ou ajuste degenerado.
pub fn fit_law(train: &[[f32; 2]], held_out: &[[f32; 2]], dt: f32) -> Option<DistilledLaw> {
    fit_law_point_residuals(train, held_out, dt).map(|(law, _)| law)
}

/// Decide uma lei destilada contra o ledger existente.
///
/// Ordem: aceite (held-out/MDL) → duplicata → conflito estrutural. Nunca
/// devolve autoridade acima de [`crate::core::law_acceptance::LAW_AUTH_CAP`].
pub fn distill(law: DistilledLaw, existing: &[ExistingLaw]) -> DistillDecision {
    if let Err(reason) = law.candidate.accept() {
        return DistillDecision::Rejected {
            candidate: law.candidate,
            reason,
        };
    }
    // Duplicata: mesma estrutura E mesmos coeficientes. Amostras diferentes
    // são a mesma lei com mais evidência; a existente permanece (sem LWW).
    for old in existing {
        if old.structure == law.structure && old.coefficients == law.coefficients {
            return DistillDecision::Duplicate {
                law,
                existing_authority: old.authority,
            };
        }
    }
    // Conflito: fala das mesmas variáveis com coeficientes diferentes.
    if let Some(old) = existing.iter().find(|o| o.structure == law.structure) {
        let escalate_hitl = matches!(
            on_conflict(old.authority),
            LawMerge::Contradicts {
                escalate_hitl: true
            }
        );
        let claim = Claim::new(
            "law",
            "contradicts",
            hex(&law.identity),
            confidence(&law.candidate),
            law_authority(120),
            ExpertId::Logic,
            Provenance::Inferred,
        );
        return DistillDecision::Contradicts {
            law,
            existing_authority: old.authority,
            escalate_hitl,
            claim,
        };
    }
    let claim = Claim::new(
        "law",
        "accepted",
        hex(&law.identity),
        confidence(&law.candidate),
        law_authority(120),
        ExpertId::Logic,
        Provenance::Inferred,
    );
    DistillDecision::Accepted { law, claim }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assinaturas_ignoram_ordem_e_separam_estrutura_de_coeficiente() {
        let a = [(1u8, 0.5), (4, -0.25)];
        let b = [(4u8, -0.25), (1, 0.5)];
        assert_eq!(structure_digest(&a), structure_digest(&b));
        assert_eq!(coefficient_digest(&a), coefficient_digest(&b));
        let c = [(1u8, 0.6), (4, -0.25)];
        assert_eq!(structure_digest(&a), structure_digest(&c));
        assert_ne!(coefficient_digest(&a), coefficient_digest(&c));
    }
}
