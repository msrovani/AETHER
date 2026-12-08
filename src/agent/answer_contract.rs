//! L1 — contrato de resposta e `ε` tipado.
//!
//! O testemunho conjunto de uma escalada abstrativa só autoriza resposta se
//! **reconstruir** a pergunta dentro de uma tolerância declarada. Este módulo
//! formaliza essa comparação no nível de [`Claim`], antes de qualquer integração
//! com `Goal`/`Claim` do laço abstrativo:
//!
//! * valores **discretos** (igualdade tolerante a caixa/espaço);
//! * **numéricos** (`|Δ| ≤ abs + rel·|alvo|`);
//! * **fase** (distância circular ≤ `phase_rad`).
//!
//! Resultado: `Ok`, `Under` (faltou contraparte), `Over` (a resposta já está no
//! testemunho: abstração vácua) ou `Wrong` (valor incompatível). Nada aqui
//! promove autoridade.

use std::f64::consts::TAU;

use crate::agent::Claim;

/// Tipo do valor comparado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
    /// Igualdade textual tolerante (caixa/espaço).
    Discrete,
    /// Número real com tolerância relativa + absoluta.
    Numeric,
    /// Ângulo em radianos com distância circular.
    Phase,
}

/// Tolerâncias por tipo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eps {
    /// Tipo do valor.
    pub kind: ValueKind,
    /// Tolerância relativa (numérico).
    pub rel: f64,
    /// Tolerância absoluta (numérico).
    pub abs: f64,
    /// Tolerância angular (fase), em radianos.
    pub phase_rad: f64,
}

impl Default for Eps {
    fn default() -> Self {
        Self::discrete()
    }
}

impl Eps {
    /// Igualdade textual tolerante.
    pub const fn discrete() -> Self {
        Self {
            kind: ValueKind::Discrete,
            rel: 0.0,
            abs: 0.0,
            phase_rad: 0.0,
        }
    }

    /// Numérico: `|Δ| ≤ abs + rel·|alvo|`.
    pub const fn numeric(rel: f64, abs: f64) -> Self {
        Self {
            kind: ValueKind::Numeric,
            rel,
            abs,
            phase_rad: 0.0,
        }
    }

    /// Fase: distância circular ≤ `rad`.
    pub const fn phase(rad: f64) -> Self {
        Self {
            kind: ValueKind::Phase,
            rel: 0.0,
            abs: 0.0,
            phase_rad: rad,
        }
    }

    /// `got` está dentro de `ε` de `want`?
    ///
    /// Valores não parseáveis como número caem na igualdade textual (nunca
    /// aceitam por acidente).
    pub fn accepts(&self, want: &str, got: &str) -> bool {
        let (w, g) = (want.trim(), got.trim());
        match self.kind {
            ValueKind::Discrete => w.eq_ignore_ascii_case(g),
            ValueKind::Numeric => match (w.parse::<f64>(), g.parse::<f64>()) {
                (Ok(a), Ok(b)) => (a - b).abs() <= self.abs + self.rel * a.abs(),
                _ => w.eq_ignore_ascii_case(g),
            },
            ValueKind::Phase => match (w.parse::<f64>(), g.parse::<f64>()) {
                (Ok(a), Ok(b)) => {
                    let d = (a - b).rem_euclid(TAU);
                    d.min(TAU - d) <= self.phase_rad
                }
                _ => w.eq_ignore_ascii_case(g),
            },
        }
    }
}

/// Resultado da reconstrução de uma pergunta por um testemunho.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReconstructClaim {
    /// Todas as exigências batem dentro de `ε`.
    Ok,
    /// Faltou contraparte no testemunho (fronteira ausente) → `Propose`.
    Under(Vec<String>),
    /// O testemunho já contém a resposta: abstração vácua.
    Over,
    /// Valor incompatível (contradição).
    Wrong(Vec<String>),
}

/// O que a pergunta exige e qual é o alvo (sujeito, relação) da resposta.
#[derive(Clone, Debug, Default)]
pub struct AnswerContract {
    /// Claims que a resposta precisa sustentar.
    pub required: Vec<Claim>,
    /// Par `(sujeito, relação)` que é a resposta procurada.
    pub target: (String, String),
}

impl AnswerContract {
    /// Contrato explícito.
    pub fn new(required: Vec<Claim>, target: (String, String)) -> Self {
        Self { required, target }
    }
}

fn label(c: &Claim) -> String {
    format!("{}|{}", c.subject, c.relation)
}

fn norm(pair: &(String, String)) -> (String, String) {
    (pair.0.trim().to_lowercase(), pair.1.trim().to_lowercase())
}

/// Reconstrói a pergunta: precedência `Over > Wrong > Under > Ok`.
///
/// `Over` = o alvo aparece entre as **exigências**: o contrato pede a resposta
/// como premissa e não discrimina nada. Decidir pelo testemunho seria sempre
/// `Over`, porque um testemunho completo contém todas as variáveis.
/// `Wrong` vence `Under` porque contradição é evidência mais forte que ausência.
pub fn reconstruct(contract: &AnswerContract, witness: &[Claim], eps: &Eps) -> ReconstructClaim {
    let tgt = norm(&contract.target);
    if contract.required.iter().any(|r| r.group() == tgt) {
        return ReconstructClaim::Over;
    }
    let mut under = Vec::new();
    let mut wrong = Vec::new();
    for r in &contract.required {
        let g = r.group();
        match witness.iter().find(|w| w.group() == g) {
            None => under.push(label(r)),
            Some(w) if !eps.accepts(&r.value, &w.value) => wrong.push(label(r)),
            Some(_) => {}
        }
    }
    if !wrong.is_empty() {
        ReconstructClaim::Wrong(wrong)
    } else if !under.is_empty() {
        ReconstructClaim::Under(under)
    } else {
        ReconstructClaim::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::certificate::Provenance;

    fn claim(s: &str, r: &str, v: &str) -> Claim {
        Claim::new(
            s,
            r,
            v,
            0.8,
            96,
            crate::agent::ExpertId::Memory,
            Provenance::Inferred,
        )
    }

    #[test]
    fn discreto_exato_e_tolerante() {
        let eps = Eps::discrete();
        assert!(eps.accepts("Brasília", "brasília"));
        assert!(eps.accepts("x", " x "));
        assert!(!eps.accepts("gato", "gata"));
    }

    #[test]
    fn numerico_respeita_rel_e_abs() {
        let eps = Eps::numeric(0.01, 0.001);
        assert!(eps.accepts("100", "100.5"));
        assert!(!eps.accepts("100", "102"));
        assert!(eps.accepts("cat", "cat")); // fallback textual
    }

    #[test]
    fn fase_e_circular() {
        let eps = Eps::phase(0.1);
        assert!(eps.accepts("0.01", "6.28")); // cruza 2π
        assert!(!eps.accepts("0.0", "3.14"));
    }

    #[test]
    fn over_tem_precedencia() {
        // Alvo entre as exigências: pedir a resposta como premissa é vacuidade.
        let c = AnswerContract::new(vec![claim("a", "b", "1")], ("a".into(), "b".into()));
        let w = [claim("a", "b", "1")];
        assert_eq!(
            reconstruct(&c, &w, &Eps::discrete()),
            ReconstructClaim::Over
        );

        // Um testemunho completo contendo o alvo NÃO é vacuidade por si só.
        let c = AnswerContract::new(vec![claim("x", "y", "2")], ("a".into(), "b".into()));
        let w = [claim("a", "b", "99"), claim("x", "y", "2")];
        assert_eq!(reconstruct(&c, &w, &Eps::discrete()), ReconstructClaim::Ok);
    }

    #[test]
    fn under_quando_falta_contraparte() {
        let c = AnswerContract::new(
            vec![claim("a", "b", "1"), claim("x", "y", "2")],
            ("z".into(), "w".into()),
        );
        let w = [claim("a", "b", "1")];
        assert_eq!(
            reconstruct(&c, &w, &Eps::discrete()),
            ReconstructClaim::Under(vec!["x|y".into()])
        );
    }

    #[test]
    fn wrong_vence_under() {
        let c = AnswerContract::new(
            vec![claim("a", "b", "1"), claim("x", "y", "2")],
            ("z".into(), "w".into()),
        );
        let w = [claim("a", "b", "9")];
        assert_eq!(
            reconstruct(&c, &w, &Eps::discrete()),
            ReconstructClaim::Wrong(vec!["a|b".into()])
        );
    }

    #[test]
    fn fase_com_multiplas_exigencias() {
        let c = AnswerContract::new(
            vec![claim("p", "q", "0.05"), claim("m", "n", "6.27")],
            ("z".into(), "w".into()),
        );
        let w = [claim("p", "q", "6.25"), claim("m", "n", "0.02")];
        assert_eq!(reconstruct(&c, &w, &Eps::phase(0.1)), ReconstructClaim::Ok);
    }

    #[test]
    fn sem_exigencia_e_alvo_ausente_e_ok() {
        let c = AnswerContract::new(Vec::new(), ("z".into(), "w".into()));
        let w = [claim("a", "b", "1")];
        assert_eq!(reconstruct(&c, &w, &Eps::discrete()), ReconstructClaim::Ok);
    }

    #[test]
    fn numerico_nao_parseavel_cai_no_textual() {
        let c = AnswerContract::new(vec![claim("a", "b", "10")], ("z".into(), "w".into()));
        let w = [claim("a", "b", "dez")];
        assert_eq!(
            reconstruct(&c, &w, &Eps::numeric(0.5, 0.5)),
            ReconstructClaim::Wrong(vec!["a|b".into()])
        );
    }

    #[test]
    fn ok_quando_tudo_bate() {
        let c = AnswerContract::new(
            vec![claim("a", "b", "1.0"), claim("x", "y", "2.0")],
            ("z".into(), "w".into()),
        );
        let w = [claim("a", "b", "1.001"), claim("x", "y", "2.0")];
        assert_eq!(
            reconstruct(&c, &w, &Eps::numeric(0.01, 0.0)),
            ReconstructClaim::Ok
        );
    }
}
