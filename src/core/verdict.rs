//! Veredito 2D da borda: `Act | Cite | Propose | Abstain`.
//!
//! O `nosd` consulta o AETHER **antes** de disparar uma skill ou ação no
//! sistema. A resposta não é prosa: é uma das quatro posições, com motivo,
//! tomada a partir de três fontes que não se substituem:
//!
//! 1. **postura** (`SystemPosture`, server-authored pelo governador): manda
//!    mais que tudo. Em `IdentityAlert`/`DegradedLocked` não se atua nem se
//!    propõe — só se cita.
//! 2. **estado epistêmico**: `livelock_streak >=` [`LATCH_STREAK`] ou latch
//!    travado. Só `authority == 255` (HITL) reabre a atuação, e mesmo assim
//!    como `Propose` — a sanção humana autoriza *propor*, não executar sozinho.
//! 3. **certificado + escada**: sem certificado ou com violações, `Abstain`.
//!    Com certificado, a autoridade decide `Act`/`Propose`/`Cite`.
//!
//! Regra que não se dobra: **o LLM gera; o AETHER cita, certifica ou se
//! abstém**. Nenhuma hipótese de LLM vira ação por conta de confiança — só
//! autoridade corroborada (128, efeito reversível) ou verificada (200) atuam.
//!
//! Tudo aqui é `Copy` e livre de alocação: é caminho de borda, mas o custo é
//! de um `match` (dezenas de ns), não de uma inferência.

use crate::core::capgate::{Effect, AUTH_CORROBORATED, AUTH_HITL};
use crate::core::system_posture::SystemPosture;

/// Mesmo número do `agent::abd::ABD_LIVELOCK_STREAK` (3 falhas sustentadas).
/// Repetido aqui para o núcleo `core` não depender da feature `agent`.
pub const LATCH_STREAK: u32 = 3;

/// O que o chamador pediu: consulta ou ação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Query = 0,
    Action = 1,
}

impl Intent {
    pub const fn as_str(self) -> &'static str {
        match self {
            Intent::Query => "query",
            Intent::Action => "action",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "query" | "cite" => Some(Intent::Query),
            "action" | "act" => Some(Intent::Action),
            _ => None,
        }
    }
}

/// A posição. A ordem é a do contrato (`code` estável no JSON).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Certificado e autoridade suficientes: pode executar.
    Act = 0,
    /// Conhecimento certificado, sem permissão de atuar: cite com o digest.
    Cite = 1,
    /// Hipótese/evidência em quarentena: devolva para verificação humana ou
    /// sonda; nunca execute.
    Propose = 2,
    /// Sem base ou travado: não responda, não aja, não invente.
    Abstain = 3,
}

impl Verdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Verdict::Act => "Act",
            Verdict::Cite => "Cite",
            Verdict::Propose => "Propose",
            Verdict::Abstain => "Abstain",
        }
    }

    pub const fn code(self) -> u8 {
        self as u8
    }

    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Verdict::Act),
            1 => Some(Verdict::Cite),
            2 => Some(Verdict::Propose),
            3 => Some(Verdict::Abstain),
            _ => None,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "act" => Some(Verdict::Act),
            "cite" => Some(Verdict::Cite),
            "propose" => Some(Verdict::Propose),
            "abstain" => Some(Verdict::Abstain),
            _ => None,
        }
    }

    /// Só `Act` autoriza efeito no host.
    pub const fn allows_action(self) -> bool {
        matches!(self, Verdict::Act)
    }
}

/// Por que essa posição, e não outra. Tipado: o chamador decide por ele.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerdictReason {
    /// Autoridade verificada (>= 200) com certificado sem violações.
    Certified,
    /// Consulta sobre fato certificado.
    Citation,
    /// Evidência existe mas está em quarentena (<= 120): proponha.
    Quarantined,
    /// Atuação só com sanção humana; o certificado vale, a ação não.
    NeedsHitl,
    /// Latch epistêmico: `Act`/`Propose` travados até HITL.
    Latch,
    /// Postura do sistema veta atuação (`IdentityAlert`/`DegradedLocked`).
    Posture,
    /// Certificado com violações abertas.
    Violations,
    /// Sem certificado/evidência: abstenção honesta.
    NoEvidence,
}

impl VerdictReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            VerdictReason::Certified => "certified",
            VerdictReason::Citation => "citation",
            VerdictReason::Quarantined => "quarantined",
            VerdictReason::NeedsHitl => "needs_hitl",
            VerdictReason::Latch => "latch",
            VerdictReason::Posture => "posture",
            VerdictReason::Violations => "violations",
            VerdictReason::NoEvidence => "no_evidence",
        }
    }
}

/// Entrada do veredito. `posture` vem do governador (nunca do cliente);
/// `authority`/`violations`/`cert_digest` vêm do certificado consultado.
#[derive(Debug, Clone, Copy)]
pub struct VerdictInput {
    pub intent: Intent,
    /// Autoridade da evidência consultada (escada 96/120/128/200/255).
    pub authority: u8,
    pub effect: Effect,
    pub violations: u32,
    /// Se há certificado aceito para a evidência (`cert_digest` presente).
    pub has_certificate: bool,
    /// Falhas sustentadas do ciclo de abdução (`ABD_LIVELOCK_STREAK`).
    pub livelock_streak: u32,
    /// `DegradationLatch` já travado (monotônico, só HITL reseta).
    pub latch_tripped: bool,
    pub posture: SystemPosture,
}

impl VerdictInput {
    /// Consulta anônima e sem evidência: base para `Default`-like em testes.
    pub const fn quiet() -> Self {
        Self {
            intent: Intent::Query,
            authority: 0,
            effect: Effect::Reversible,
            violations: 0,
            has_certificate: false,
            livelock_streak: 0,
            latch_tripped: false,
            posture: SystemPosture::Normal,
        }
    }

    /// Latch epistêmico ativo (travado ou streak no limite).
    pub const fn latched(&self) -> bool {
        self.latch_tripped || self.livelock_streak >= LATCH_STREAK
    }

    /// A postura veta atuação? (identidade em alerta ou sistema degradado)
    pub const fn posture_vetoes_action(&self) -> bool {
        matches!(
            self.posture,
            SystemPosture::IdentityAlert | SystemPosture::DegradedLocked
        )
    }
}

/// Deriva a posição **e** o motivo de uma só vez — impossível divergirem.
///
/// Precedência: latch (só 255 reabre, e como `Propose`) > postura > violações >
/// ausência de certificado > intenção/escada. Efeito irreversível é privilégio
/// de `AUTH_HITL`: `128` e `200` propõem, nunca agem — assim `Act` implica
/// sempre [`effect_allowed`].
///
/// `HighThermalLoad` e `DeepFocus` **não** mudam o veredito: são posturas de
/// recurso (fila de inferência, HUD), não de permissão — quem revoga capacidade
/// por elas é o [`CapGate`](crate::core::capgate::CapGate).
pub fn derive(input: &VerdictInput) -> (Verdict, VerdictReason) {
    if input.latched() {
        return match (input.intent, input.authority == AUTH_HITL) {
            // HITL reabre a proposta, nunca a execução autônoma.
            (Intent::Action, true) => (Verdict::Propose, VerdictReason::NeedsHitl),
            (Intent::Action, false) => (Verdict::Abstain, VerdictReason::Latch),
            (Intent::Query, _) => (Verdict::Cite, VerdictReason::Latch),
        };
    }
    if input.posture_vetoes_action() {
        return match input.intent {
            Intent::Action => (Verdict::Abstain, VerdictReason::Posture),
            Intent::Query => (Verdict::Cite, VerdictReason::Posture),
        };
    }
    if input.violations > 0 {
        return (Verdict::Abstain, VerdictReason::Violations);
    }
    if !input.has_certificate {
        return (Verdict::Abstain, VerdictReason::NoEvidence);
    }
    match input.intent {
        Intent::Query => (Verdict::Cite, VerdictReason::Citation),
        Intent::Action => {
            if input.authority < AUTH_CORROBORATED {
                // 96/120: quarentena. Sonda/verificação humana, nunca execução.
                (Verdict::Propose, VerdictReason::Quarantined)
            } else if input.effect == Effect::Irreversible && input.authority < AUTH_HITL {
                // Irreversível é privilégio de HITL: 128 e 200 propõem, nunca
                // agem. `Act` com `effect_allowed: false` seria um estado
                // dividido (o eixo diria "execute" e a escada "bloqueado").
                (Verdict::Propose, VerdictReason::NeedsHitl)
            } else {
                (Verdict::Act, VerdictReason::Certified)
            }
        }
    }
}

/// Efeito permitido nesta combinação (autoridade × efeito × postura).
///
/// Espelha a regra do `CapGate`: irreversível exige 255; postura de alerta
/// revoga tudo.
pub const fn effect_allowed(authority: u8, effect: Effect, posture: SystemPosture) -> bool {
    if matches!(
        posture,
        SystemPosture::IdentityAlert | SystemPosture::DegradedLocked
    ) {
        return false;
    }
    match effect {
        Effect::Reversible => true,
        Effect::Irreversible => authority == AUTH_HITL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::capgate::{AUTH_QUARANTINE, AUTH_TETHERED};
    // Usado só nos testes: `AUTH_VERIFIED` (200) é verificada, efeito real.
    use crate::core::capgate::AUTH_VERIFIED;

    fn action(authority: u8) -> VerdictInput {
        VerdictInput {
            intent: Intent::Action,
            authority,
            has_certificate: true,
            ..VerdictInput::quiet()
        }
    }

    #[test]
    fn escada_decide_atuacao() {
        for (authority, esperado) in [
            (AUTH_HITL, Verdict::Act),
            (AUTH_VERIFIED, Verdict::Act),
            (AUTH_CORROBORATED, Verdict::Act),
            (AUTH_TETHERED, Verdict::Propose),
            (AUTH_QUARANTINE, Verdict::Propose),
        ] {
            assert_eq!(derive(&action(authority)).0, esperado, "auth {authority}");
        }
        assert_eq!(
            derive(&action(AUTH_TETHERED)).1,
            VerdictReason::Quarantined,
            "quarentena propõe, não age"
        );
        assert_eq!(derive(&action(AUTH_VERIFIED)).1, VerdictReason::Certified);
    }

    #[test]
    fn irreversivel_abaixo_de_hitl_vira_proposta() {
        // 128 e 200 são simétricos sob irreversível: a escada reserva o efeito
        // para 255, e o eixo não pode dizer "execute" onde a escada bloqueia.
        for authority in [AUTH_CORROBORATED, AUTH_VERIFIED] {
            let mut input = action(authority);
            input.effect = Effect::Irreversible;
            assert_eq!(
                derive(&input),
                (Verdict::Propose, VerdictReason::NeedsHitl),
                "auth {authority} irreversível propõe HITL"
            );
        }
        let mut hitl = action(AUTH_HITL);
        hitl.effect = Effect::Irreversible;
        assert_eq!(derive(&hitl), (Verdict::Act, VerdictReason::Certified));
        // Quarentena continua citando motivo próprio, não "needs_hitl".
        let mut quarantined = action(AUTH_TETHERED);
        quarantined.effect = Effect::Irreversible;
        assert_eq!(
            derive(&quarantined),
            (Verdict::Propose, VerdictReason::Quarantined)
        );
    }

    #[test]
    fn act_implica_efeito_permitido() {
        // Invariante da borda: `Act` nunca sai com efeito bloqueado.
        for authority in [
            AUTH_QUARANTINE,
            AUTH_TETHERED,
            AUTH_CORROBORATED,
            AUTH_VERIFIED,
            AUTH_HITL,
        ] {
            for effect in [Effect::Reversible, Effect::Irreversible] {
                for posture in [
                    SystemPosture::Normal,
                    SystemPosture::DeepFocus,
                    SystemPosture::HighThermalLoad,
                    SystemPosture::IdentityAlert,
                    SystemPosture::DegradedLocked,
                ] {
                    let mut input = action(authority);
                    input.effect = effect;
                    input.posture = posture;
                    let (verdict, _) = derive(&input);
                    if verdict == Verdict::Act {
                        assert!(
                            effect_allowed(authority, effect, posture),
                            "auth {authority}, {effect:?}, {posture:?}: Act com efeito bloqueado"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn consulta_certificada_cita_nunca_age() {
        let mut input = action(AUTH_VERIFIED);
        input.intent = Intent::Query;
        assert_eq!(
            derive(&input),
            (Verdict::Cite, VerdictReason::Citation),
            "consulta não executa mesmo com autoridade máxima"
        );
    }

    #[test]
    fn postura_vence_certificado() {
        for posture in [SystemPosture::IdentityAlert, SystemPosture::DegradedLocked] {
            let mut input = action(AUTH_HITL);
            input.posture = posture;
            assert_eq!(
                derive(&input),
                (Verdict::Abstain, VerdictReason::Posture),
                "{posture:?} veta atuação"
            );
            input.intent = Intent::Query;
            assert_eq!(derive(&input).0, Verdict::Cite, "{posture:?} ainda cita");
        }
        // Posturas de recurso não mexem no veredito.
        for posture in [SystemPosture::DeepFocus, SystemPosture::HighThermalLoad] {
            let mut input = action(AUTH_VERIFIED);
            input.posture = posture;
            assert_eq!(derive(&input).0, Verdict::Act, "{posture:?} não é veto");
        }
    }

    #[test]
    fn latch_trava_atuacao_ate_hitl() {
        let mut input = action(AUTH_VERIFIED);
        input.livelock_streak = LATCH_STREAK;
        assert_eq!(derive(&input), (Verdict::Abstain, VerdictReason::Latch));
        input.livelock_streak = 0;
        input.latch_tripped = true;
        assert_eq!(derive(&input), (Verdict::Abstain, VerdictReason::Latch));

        // HITL reabre a proposta (não a execução autônoma).
        input.authority = AUTH_HITL;
        assert_eq!(derive(&input), (Verdict::Propose, VerdictReason::NeedsHitl));
        // Consulta segue citando mesmo travada.
        input.intent = Intent::Query;
        assert_eq!(derive(&input).0, Verdict::Cite);
    }

    #[test]
    fn sem_certificado_ou_com_violacao_abstem() {
        let mut input = action(AUTH_VERIFIED);
        input.has_certificate = false;
        assert_eq!(
            derive(&input),
            (Verdict::Abstain, VerdictReason::NoEvidence)
        );
        input.has_certificate = true;
        input.violations = 1;
        assert_eq!(
            derive(&input),
            (Verdict::Abstain, VerdictReason::Violations)
        );
        assert_eq!(
            derive(&VerdictInput::quiet()),
            (Verdict::Abstain, VerdictReason::NoEvidence)
        );
    }

    #[test]
    fn effect_allowed_espelha_o_capgate() {
        assert!(effect_allowed(
            AUTH_VERIFIED,
            Effect::Reversible,
            SystemPosture::Normal
        ));
        assert!(!effect_allowed(
            AUTH_VERIFIED,
            Effect::Irreversible,
            SystemPosture::Normal
        ));
        assert!(effect_allowed(
            AUTH_HITL,
            Effect::Irreversible,
            SystemPosture::Normal
        ));
        assert!(!effect_allowed(
            AUTH_HITL,
            Effect::Reversible,
            SystemPosture::IdentityAlert
        ));
        assert!(!effect_allowed(
            AUTH_HITL,
            Effect::Irreversible,
            SystemPosture::DegradedLocked
        ));
    }

    #[test]
    fn codigos_e_nomes_sao_estaveis() {
        for (code, name) in [(0, "Act"), (1, "Cite"), (2, "Propose"), (3, "Abstain")] {
            let v = Verdict::from_code(code).expect("code válido");
            assert_eq!(v.as_str(), name);
            assert_eq!(v.code(), code);
            assert_eq!(Verdict::from_name(name), Some(v));
            assert_eq!(Verdict::from_name(&name.to_ascii_lowercase()), Some(v));
        }
        assert_eq!(Verdict::from_code(4), None);
        assert_eq!(Verdict::from_name("talvez"), None);
        assert_eq!(Intent::from_name("action"), Some(Intent::Action));
        assert_eq!(Intent::from_name("QUERY"), None, "nomes são minúsculos");
    }
}
