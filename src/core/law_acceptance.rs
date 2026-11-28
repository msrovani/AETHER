//! F3 / G-LAW — critério de aceitação de uma lei causal destilada.
//!
//! Uma equação que ajusta os dados de treino não é uma lei: é uma interpolação.
//! Para entrar no ledger como lei, a candidata precisa passar em **três**
//! condições conjuntas:
//!
//! 1. **Predição held-out** — erro de `dx/dt` em episódios inéditos `< 0,04`;
//! 2. **MDL em duas partes** — `bits(modelo) + bits(resíduo)` estritamente
//!    menor que os episódios brutos substituídos, medidos contra uma
//!    **linguagem de descrição fixa e versionada** ([`LAW_DESCRIPTION_LANGUAGE`]);
//! 3. **Não-regressão** — leis novas entram com `auth ≤ 120`; conflito com lei
//!    existente gera `contradicts` (sem sobrescrever, sem LWW) e escala para
//!    HITL quando a lei existente tem `auth ≥ 200`.
//!
//! A condição 3 não é resolvida aqui por escolha: este módulo devolve a
//! **política** ([`LawMerge`]); quem grava `Claim { relação: "contradicts" }` é
//! o chamador (`coherence.rs` decide `Cite` ou `Abstain`).

/// Linguagem de descrição versionada usada no MDL (mudar ⇒ nova versão).
pub const LAW_DESCRIPTION_LANGUAGE: &str = "aether-law-desc/1";
/// Versão numérica da mesma linguagem (cabeçalho do modelo).
pub const LAW_DESCRIPTION_VERSION: u8 = 1;
/// Teto de autoridade de uma lei destilada (nunca promove a si mesma).
pub const LAW_AUTH_CAP: u8 = 120;
/// Lei existente a partir daqui: conflito exige sanção humana.
pub const LAW_HITL_TRIGGER: u8 = 200;
/// Erro máximo de `dx/dt` em held-out.
pub const LAW_HELD_OUT_MAX_ERR: f64 = 0.04;

/// Por que a lei foi **recusada**.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LawReject {
    /// Erro held-out acima do teto.
    HeldOut,
    /// `modelo + resíduo` não é menor que os dados brutos.
    Mdl,
    /// Entrada não finita (lei não é número quebrado).
    NonFinite,
}

impl LawReject {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::HeldOut => "held_out",
            Self::Mdl => "mdl",
            Self::NonFinite => "non_finite",
        }
    }
}

/// Candidata a lei, com a metrologia que decide a aceitação.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LawCandidate {
    /// Erro médio de `dx/dt` em episódios **não** usados no ajuste.
    pub held_out_err: f64,
    /// Termos ativos (coeficientes não nulos) da equação.
    pub active_terms: u32,
    /// Episódios (amostras) que a lei pretende substituir.
    pub samples: u32,
    /// Erro relativo do ajuste nos dados de treino (`0..=1`).
    pub residual: f64,
}

impl LawCandidate {
    /// Bits do modelo: cabeçalho (versão + `k` + `n`) e 32 bits por coeficiente.
    ///
    /// Cabeçalho = 8 (versão) + 8 (`k`) + 16 (`n_samples`) = 32 bits. Só termos
    /// ativos são descritos: a linguagem não paga por coeficiente zerado.
    pub fn model_bits(&self) -> f64 {
        32.0 + 32.0 * f64::from(self.active_terms)
    }

    /// Bits do resíduo, medidos na mesma escala dos dados brutos.
    ///
    /// `residual` é o erro relativo do ajuste; codificar o resíduo custa
    /// aproximadamente essa fração dos bits brutos (não é um compressor, é um
    /// limite inferior honesto para a comparação de duas partes).
    pub fn residual_bits(&self) -> f64 {
        self.residual.clamp(0.0, 1.0) * self.raw_bits()
    }

    /// Bits dos episódios brutos substituídos (`n × 2 estados × 32 bits`).
    pub fn raw_bits(&self) -> f64 {
        f64::from(self.samples) * 2.0 * 32.0
    }

    /// Comprimento total em duas partes.
    pub fn mdl_bits(&self) -> f64 {
        self.model_bits() + self.residual_bits()
    }

    /// As três condições estão satisfeitas?
    ///
    /// Falha **fechada**: qualquer entrada não finita, `residual` fora de
    /// `[0, 1]` ou contagem zero recusa.
    pub fn accept(&self) -> Result<(), LawReject> {
        if !(self.held_out_err.is_finite()
            && self.residual.is_finite()
            && (0.0..=1.0).contains(&self.residual))
        {
            return Err(LawReject::NonFinite);
        }
        if self.samples == 0 || self.active_terms == 0 {
            return Err(LawReject::NonFinite);
        }
        if self.held_out_err < 0.0 || self.held_out_err >= LAW_HELD_OUT_MAX_ERR {
            return Err(LawReject::HeldOut);
        }
        // Estritamente menor: empate não substitui episódios.
        if self.mdl_bits() >= self.raw_bits() {
            return Err(LawReject::Mdl);
        }
        Ok(())
    }

    /// Artefato JSON de uma linha (auditoria do gate).
    pub fn to_json(&self) -> String {
        format!(
            "{{\"lang\":{:?},\"version\":{},\"held_out_err\":{:.6},\"residual\":{:.6},\"active_terms\":{},\"samples\":{},\"model_bits\":{:.1},\"residual_bits\":{:.1},\"mdl_bits\":{:.1},\"raw_bits\":{:.1},\"accepted\":{}}}",
            LAW_DESCRIPTION_LANGUAGE,
            LAW_DESCRIPTION_VERSION,
            self.held_out_err,
            self.residual,
            self.active_terms,
            self.samples,
            self.model_bits(),
            self.residual_bits(),
            self.mdl_bits(),
            self.raw_bits(),
            self.accept().is_ok()
        )
    }
}

/// Política de fusão de uma lei nova com uma lei já existente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LawMerge {
    /// Lei nova não conflita: entra com `auth ≤ 120`.
    Independent,
    /// Conflito: registra `contradicts` (nunca sobrescreve).
    Contradicts {
        /// A lei existente tem `auth ≥ 200`: exige HITL.
        escalate_hitl: bool,
    },
}

/// Política canônica de conflito (condição 3).
///
/// `existing_auth` é a autoridade da lei já no ledger. Não existe caminho de
/// sobrescrita: retorna sempre [`LawMerge::Contradicts`], com escalada quando a
/// lei existente já é verificada (`≥ 200`). A autoridade da lei nova é fixada em
/// [`LAW_AUTH_CAP`] por quem grava.
pub fn on_conflict(existing_auth: u8) -> LawMerge {
    LawMerge::Contradicts {
        escalate_hitl: existing_auth >= LAW_HITL_TRIGGER,
    }
}

/// Quantum de deduplicação de coeficientes (`1e-3`).
///
/// Dois nós que descobrem a mesma lei por caminhos numéricos diferentes não
/// chegam aos mesmos bits: o que os torna a **mesma** lei é o coeficiente na
/// resolução em que ela é reportada.
pub const LAW_COEF_QUANTUM: f64 = 1_000.0;

/// Chave canônica de identidade de uma lei (dedup entre nós).
///
/// Cobre a linguagem versionada, os termos ativos `(índice, coeficiente
/// quantizado)` — na ordem dada — e o número de amostras que a sustentam.
/// Métricas de ajuste (`held_out_err`, `residual`) **não** entram: duas
/// medições da mesma equação são a mesma lei, com quality diferente.
pub fn law_identity_digest(terms: &[(u8, f64)], samples: u32) -> [u8; 32] {
    let mut h = crate::core::canonical::CanonicalHasher::new();
    h.feed_str("aether-law-id/1");
    h.feed_str(LAW_DESCRIPTION_LANGUAGE);
    h.feed_u8(LAW_DESCRIPTION_VERSION);
    h.feed_u32(samples);
    h.feed_u32(terms.len() as u32);
    for (idx, coef) in terms {
        h.feed_u8(*idx);
        h.feed_i64(if coef.is_finite() {
            (coef * LAW_COEF_QUANTUM).round() as i64
        } else {
            i64::MIN
        });
    }
    h.finish()
}

/// Autoridade de gravação de uma lei destilada (sempre `≤ 120`).
pub const fn law_authority(requested: u8) -> u8 {
    if requested > LAW_AUTH_CAP {
        LAW_AUTH_CAP
    } else {
        requested
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> LawCandidate {
        LawCandidate {
            held_out_err: 0.01,
            active_terms: 4,
            samples: 128,
            residual: 0.05,
        }
    }

    #[test]
    fn aceita_lei_que_prediz_e_comprime() {
        assert_eq!(good().accept(), Ok(()));
        assert!(good().mdl_bits() < good().raw_bits());
    }

    #[test]
    fn recusa_held_out_ruim_e_mdl_negativo() {
        let mut c = good();
        c.held_out_err = LAW_HELD_OUT_MAX_ERR;
        assert_eq!(c.accept(), Err(LawReject::HeldOut));
        let mut c = good();
        c.residual = 1.0;
        assert_eq!(c.accept(), Err(LawReject::Mdl));
        let mut c = good();
        c.residual = f64::NAN;
        assert_eq!(c.accept(), Err(LawReject::NonFinite));
    }

    #[test]
    fn identidade_de_lei_dedupa_ruido_numerico() {
        let a = law_identity_digest(&[(2, 0.999_81), (1, -0.249_63)], 128);
        let b = law_identity_digest(&[(2, 0.999_84), (1, -0.249_61)], 128);
        assert_eq!(a, b, "mesma equacao em 1e-3 = mesma lei");
        let c = law_identity_digest(&[(2, 0.999_81), (1, -0.249_63)], 256);
        assert_ne!(a, c, "amostras diferentes = evidencia diferente");
    }

    #[test]
    fn conflito_escala_para_hitl_so_com_lei_verificada() {
        assert_eq!(
            on_conflict(120),
            LawMerge::Contradicts {
                escalate_hitl: false
            }
        );
        assert_eq!(
            on_conflict(200),
            LawMerge::Contradicts {
                escalate_hitl: true
            }
        );
        assert_eq!(law_authority(255), LAW_AUTH_CAP);
        assert_eq!(law_authority(96), 96);
    }
}
