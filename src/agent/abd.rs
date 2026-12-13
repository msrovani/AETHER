//! F1 / G-ABD — abdução ativa: sonda epistêmica **limitada** (camada `T2`).
//!
//! O `SelfField` decide **quando** o organismo deve calar
//! ([`crate::core::self_field::SelfField::should_abstain`]). Calar sem tentar
//! nada é seguro, mas é combinatorialmente cego: a dúvida pode ser resolvida
//! por **uma** observação barata. Este módulo transforma a abstenção em
//! investigação, com três limites duros:
//!
//! 1. **Orçamento** — cada sonda consome uma unidade de
//!    [`crate::agent::epistemic_budget`] (`TOOL_PROBE_BUDGET_DEFAULT = 16`);
//!    esgotado o orçamento, o agente volta a [`AbdDecision::Abstain`].
//! 2. **Anti-recursão** — pedidos idênticos são **coalescidos**: o mesmo
//!    `(sujeito, relação)` nunca abre duas sondas no mesmo turno, e o turno tem
//!    um teto de sondas (3). Sem isso, `falha → sonda → falha` gasta o
//!    orçamento em um laço.
//! 3. **Autoridade** — a resposta de uma sonda entra como
//!    [`Provenance::Observed`] com autoridade **≤ 120** (`LEARN_AUTH_CAP` /
//!    `PREDICT_AUTH_CAP`). Uma sonda pode reduzir incerteza ou mudar a resposta
//!    proposta; **nunca** sobe para `≥ 128` (`AUTHORITY_CORROBORATED`), que é
//!    piso de corroboração independente, nem para `200`/`255`.
//!
//! Consequência direta da matriz 2D ([`crate::core::certificate`]): uma
//! resposta de sonda é fisicamente coerente (`violations == 0`, `gap > 0`) e
//! socialmente fraca, portanto [`crate::agent::Action::Propose`] — **não**
//! `Act`. [`probe_action`] materializa essa regra e nunca devolve `Act`.

use crate::agent::epistemic_budget;
use crate::agent::tool::{AUTHORITY_CORROBORATED, AUTHORITY_QUARANTINE};
use crate::agent::{Action, Claim, ExpertId};
use crate::core::certificate::{Certificate, Decision, Provenance};

/// Teto de autoridade de qualquer resposta de sonda (`= LEARN_AUTH_CAP`).
pub const ABD_PROBE_AUTH_CAP: u8 = 120;

/// Sondas máximas por turno (independente do orçamento de processo).
pub const ABD_MAX_PROBES_PER_TURN: u64 = 3;

/// Piso de confiança para considerar a sonda fisicamente coerente.
pub const ABD_GAP_MIN: f64 = 0.50;

/// Turnos consecutivos sem resolução que caracterizam livelock.
///
/// Três ciclos seguidos de sonda sem reduzir incerteza (ou de vetos mútuos por
/// coalescing) não são investigação: são o mesmo loop com outro nome. O
/// chamador converte esse contador em golpes do `DegradationLatch`.
pub const ABD_LIVELOCK_STREAK: u32 = 3;

/// Pedido de sonda — a chave de coalescing é `(sujeito, relação)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeRequest {
    /// Entidade investigada.
    pub subject: String,
    /// Relação/atributo investigado.
    pub relation: String,
}

impl ProbeRequest {
    /// Constrói o pedido.
    pub fn new(subject: impl Into<String>, relation: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            relation: relation.into(),
        }
    }

    /// Chave normalizada de coalescing.
    pub fn key(&self) -> (String, String) {
        (
            self.subject.trim().to_lowercase(),
            self.relation.trim().to_lowercase(),
        )
    }
}

/// Por que a sonda **não** produziu resposta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbdReason {
    /// `epistemic_budget` esgotado (ou teto de sondas do turno atingido).
    BudgetExhausted,
    /// O mesmo pedido já foi sondado neste turno sem resolução.
    Coalesced,
    /// A sonda rodou e não devolveu evidência.
    ProbeFailed,
}

impl AbdReason {
    /// Rótulo estável (log/telemetria).
    pub const fn label(self) -> &'static str {
        match self {
            Self::BudgetExhausted => "budget_exhausted",
            Self::Coalesced => "coalesced",
            Self::ProbeFailed => "probe_failed",
        }
    }
}

/// Decisão da sonda.
#[derive(Clone, Debug, PartialEq)]
pub enum AbdDecision {
    /// Sonda devolveu uma claim observada com autoridade ≤ 120.
    Answer(Claim),
    /// Nenhuma resposta nova: abster-se é a saída válida e auditável.
    Abstain(AbdReason),
}

/// Sessão de sondagem de um turno.
#[derive(Clone, Debug)]
pub struct AbdSession {
    seen: Vec<(String, String)>,
    probes: u64,
    max_probes: u64,
    authority_cap: u8,
    unresolved_streak: u32,
    /// Orçamento de sondas do turno (UD-04): estado da sessão, não `static`
    /// global. `reset_turn` devolve o orçamento cheio sem interferir em outra
    /// sessão concorrente.
    budget: u64,
    used: u64,
}

impl Default for AbdSession {
    fn default() -> Self {
        Self::new()
    }
}

impl AbdSession {
    /// Sessão com os limites canônicos (3 sondas/turno, teto 120).
    pub fn new() -> Self {
        Self::with_limits(ABD_MAX_PROBES_PER_TURN, ABD_PROBE_AUTH_CAP)
    }

    /// Sessão com limites explícitos. O teto nunca passa de 120 (invariante).
    pub fn with_limits(max_probes: u64, authority_cap: u8) -> Self {
        Self {
            seen: Vec::new(),
            probes: 0,
            max_probes: max_probes.max(1),
            authority_cap: authority_cap.min(ABD_PROBE_AUTH_CAP),
            unresolved_streak: 0,
            budget: epistemic_budget::TOOL_PROBE_BUDGET_DEFAULT,
            used: 0,
        }
    }

    /// Orçamento corrente do turno.
    pub fn budget(&self) -> u64 {
        self.budget
    }

    /// Sondas consumidas neste turno.
    pub fn used(&self) -> u64 {
        self.used
    }

    /// Orçamento restante.
    pub fn remaining(&self) -> u64 {
        self.budget.saturating_sub(self.used)
    }

    /// Define o orçamento do turno (zera o consumo).
    pub fn set_budget(&mut self, n: u64) {
        self.budget = n.min(10_000);
        self.used = 0;
    }

    /// Consome uma sonda; `false` quando o orçamento do turno esgotou.
    fn try_probe(&mut self) -> bool {
        if self.used >= self.budget {
            return false;
        }
        self.used += 1;
        true
    }

    /// Turnos consecutivos terminados sem resolução.
    pub fn unresolved_streak(&self) -> u32 {
        self.unresolved_streak
    }

    /// Zera a sequência sem resolução (uma sonda funcionou, ou o supervisor já
    /// foi acionado — não se conta duas vezes o mesmo livelock).
    pub fn note_resolution(&mut self) {
        self.unresolved_streak = 0;
    }

    /// Sondas abertas neste turno.
    pub fn probes(&self) -> u64 {
        self.probes
    }

    /// Teto de autoridade em vigor (≤ 120).
    pub fn authority_cap(&self) -> u8 {
        self.authority_cap
    }

    /// Reinicia o turno: zera o coalescing, o teto de sondas e o orçamento.
    pub fn reset_turn(&mut self) {
        self.seen.clear();
        self.probes = 0;
        self.used = 0;
    }

    /// Investiga a dúvida com **uma** sonda, se os limites permitirem.
    ///
    /// A claim devolvida por `probe` é sanitizada: `authority` é rebaixada para
    /// `≤ 120` e a proveniência vira [`Provenance::Observed`]. Autoridade nunca
    /// sobe — só desce.
    pub fn investigate<F>(&mut self, req: &ProbeRequest, mut probe: F) -> AbdDecision
    where
        F: FnMut(&ProbeRequest) -> Option<Claim>,
    {
        let key = req.key();
        if self.seen.contains(&key) {
            // Veto mútuo: o mesmo pedido já falhou neste turno.
            self.unresolved_streak = self.unresolved_streak.saturating_add(1);
            return AbdDecision::Abstain(AbdReason::Coalesced);
        }
        if self.probes >= self.max_probes || !self.try_probe() {
            return AbdDecision::Abstain(AbdReason::BudgetExhausted);
        }
        self.probes += 1;
        self.seen.push(key);
        match probe(req) {
            Some(mut claim) => {
                sanitize_probe_claim(&mut claim, self.authority_cap);
                self.unresolved_streak = 0;
                AbdDecision::Answer(claim)
            }
            None => {
                self.unresolved_streak = self.unresolved_streak.saturating_add(1);
                AbdDecision::Abstain(AbdReason::ProbeFailed)
            }
        }
    }
}

/// Claim de sonda canônica: `Observed`, autoridade no piso de quarentena (96).
///
/// Usar 96 em vez de 120 é deliberado: a sonda **observou**, não corroborou; o
/// chamador pode subir até 120 dentro do teto, nunca além.
pub fn observed_claim(
    subject: impl Into<String>,
    relation: impl Into<String>,
    value: impl Into<String>,
    confidence: f32,
) -> Claim {
    Claim::new(
        subject,
        relation,
        value,
        confidence,
        AUTHORITY_QUARANTINE,
        ExpertId::Memory,
        Provenance::Observed,
    )
}

/// Rebaixa a claim para `Observed` e `authority ≤ cap` (nunca `≥ 128`).
///
/// Devolve `true` se a claim foi rebaixada (autoridade ou proveniência).
pub fn sanitize_probe_claim(claim: &mut Claim, cap: u8) -> bool {
    let cap = cap.min(ABD_PROBE_AUTH_CAP);
    let before = (claim.authority, claim.provenance);
    claim.authority = claim.authority.min(cap);
    claim.provenance = Provenance::Observed;
    before != (claim.authority, claim.provenance)
}

/// Certificado da resposta de sonda (coerência física, não verdade).
///
/// `consensus = 1.0` porque há uma única fonte; isso **não** autoriza agir — a
/// autoridade continua ≤ 120 e `decide` devolve `Propose`.
pub fn probe_certificate(claim: &Claim) -> Certificate {
    Certificate::new(
        0.0,
        f64::from(claim.confidence.clamp(0.0, 1.0)),
        0,
        1.0,
        claim.provenance,
    )
}

/// Ação prescrita para uma resposta de sonda. Nunca `Act`.
pub fn probe_action(claim: &Claim) -> Action {
    match probe_certificate(claim).decide(claim.authority, ABD_GAP_MIN) {
        // Defensivo: com `authority ≤ 120` isto é inalcançável; se alguém
        // afrouxar o teto, a regra continua valendo.
        Decision::Act => Action::Propose,
        Decision::Cite => Action::Cite,
        Decision::Propose => Action::Propose,
        Decision::Abstain => Action::Abstain,
    }
}

/// A escada respeita a invariante? (`96 < 120 < 128 < 200 ≤ 255`)
pub fn ladder_is_consistent(cap: u8) -> bool {
    (AUTHORITY_QUARANTINE..=ABD_PROBE_AUTH_CAP).contains(&cap)
        && ABD_PROBE_AUTH_CAP < AUTHORITY_CORROBORATED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sonda_nunca_passa_do_teto() {
        assert!(ladder_is_consistent(ABD_PROBE_AUTH_CAP));
        let mut claim = Claim::new(
            "Brasil",
            "capital",
            "Brasília",
            0.9,
            crate::agent::tool::AUTHORITY_VERIFIED,
            ExpertId::Memory,
            Provenance::Inferred,
        );
        assert!(sanitize_probe_claim(&mut claim, ABD_PROBE_AUTH_CAP));
        assert_eq!(claim.authority, ABD_PROBE_AUTH_CAP);
        assert_eq!(claim.provenance, Provenance::Observed);
        assert_eq!(probe_action(&claim), Action::Propose);
    }

    #[test]
    fn coalescing_bloqueia_o_mesmo_pedido() {
        let mut session = AbdSession::new();
        session.set_budget(4);
        let req = ProbeRequest::new("Brasil", "capital");
        let first = session.investigate(&req, |_| None);
        assert_eq!(first, AbdDecision::Abstain(AbdReason::ProbeFailed));
        let second = session.investigate(&req, |_| {
            Some(observed_claim("Brasil", "capital", "?", 0.5))
        });
        assert_eq!(second, AbdDecision::Abstain(AbdReason::Coalesced));
        assert_eq!(session.probes(), 1);
    }

    #[test]
    fn orcamento_e_por_sessao_e_reseta_no_turno() {
        let mut a = AbdSession::with_limits(100, ABD_PROBE_AUTH_CAP);
        a.set_budget(16);
        for i in 0..16 {
            assert!(a.try_probe(), "sonda {i} deveria caber");
        }
        assert!(!a.try_probe(), "a 17ª sonda tem de ser recusada");
        assert_eq!(a.used(), 16);
        // Novo turno: orçamento cheio de novo.
        a.reset_turn();
        assert_eq!(a.used(), 0);
        assert!(a.try_probe());
        // Outra sessão não herda o consumo da primeira.
        let mut b = AbdSession::with_limits(100, ABD_PROBE_AUTH_CAP);
        b.set_budget(16);
        assert_eq!(b.used(), 0);
        assert_eq!(b.remaining(), 16);
    }
}
