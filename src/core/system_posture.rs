//! `SystemPosture` — produto externo de propriocepção (Tomada 1 / Sentinel).
//!
//! A borda interna conhece `S0Snapshot` (80 B) e o frame operacional de 32 B;
//! **nenhuma aplicação externa** precisa saber disso. Elas recebem apenas uma
//! das cinco posturas de sistema:
//!
//! | Postura | Significado operacional |
//! |---|---|
//! | [`SystemPosture::Normal`] | regime basal, nada a fazer |
//! | [`SystemPosture::DeepFocus`] | regime de foco profundo (não interromper) |
//! | [`SystemPosture::HighThermalLoad`] | energia livre alta / regime crítico: reduzir carga |
//! | [`SystemPosture::IdentityAlert`] | assinatura de cadência não bate: revogar capacidades |
//! | [`SystemPosture::DegradedLocked`] | latch travado ou contradições demais: só leitura |
//!
//! # Derivação (determinística, sem alocação)
//!
//! A precedência é fixa e testada — a primeira condição que casa vence:
//!
//! 1. `DegradedLocked`: `flags & FLAG_DEGRADED_LOCKED != 0` **ou**
//!    `contradictions >= 3`;
//! 2. `IdentityAlert`: `identity_confidence < 0.60` (só quando o frame de 32 B
//!    está disponível — sem ele a identidade é **desconhecida**, e desconhecido
//!    não rebaixa);
//! 3. `HighThermalLoad`: `free_energy > 0.25` **ou** `flow_regime == 3`;
//! 4. `DeepFocus`: `flow_regime == 1`;
//! 5. `Normal`.
//!
//! Fontes: `S0Snapshot` é a autoridade do regime/energia; o frame de 32 B do
//! governador é a autoridade da confiança de identidade. Ambos são publicados
//! pelo próprio processo cognitivo — o cliente externo nunca entra na conta
//! (é o que torna o [`crate::core::capgate::CapGate`] *server-authored*).

#![deny(unsafe_code)]

use crate::core::s0_snapshot::{S0Snapshot, FLAG_DEGRADED_LOCKED};
use crate::platform::state_bridge::GovernorState;

/// Abaixo disto a assinatura de cadência não é reconhecida como a mesma pessoa.
pub const IDENTITY_ALERT_THRESHOLD: f32 = 0.60;
/// Acima disto a energia livre indica carga térmica/computacional alta.
pub const THERMAL_FREE_ENERGY_THRESHOLD: f32 = 0.25;
/// Contradições abertas a partir das quais o sistema trava em degradado.
pub const DEGRADED_CONTRADICTIONS: u32 = 3;
/// `flow_regime` crítico.
pub const REGIME_CRITICAL: u8 = 3;
/// `flow_regime` de foco profundo.
pub const REGIME_DEEP_FOCUS: u8 = 1;

/// Postura de sistema entregue às aplicações externas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemPosture {
    /// Regime basal.
    Normal,
    /// Foco profundo: evitar interrupções.
    DeepFocus,
    /// Carga térmica alta: reduzir camadas GPU (`-ngl`) / adiar trabalho pesado.
    HighThermalLoad,
    /// Identidade em alerta: revogar tokens e capacidades sensíveis.
    IdentityAlert,
    /// Degradado travado: somente leitura e consulta; nenhum efeito.
    DegradedLocked,
}

impl SystemPosture {
    /// Nome de contrato (estável, usado no JSON `posture`).
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::DeepFocus => "DeepFocus",
            Self::HighThermalLoad => "HighThermalLoad",
            Self::IdentityAlert => "IdentityAlert",
            Self::DegradedLocked => "DegradedLocked",
        }
    }

    /// Código numérico estável (`0..=4`) para clientes binários.
    pub const fn code(&self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::DeepFocus => 1,
            Self::HighThermalLoad => 2,
            Self::IdentityAlert => 3,
            Self::DegradedLocked => 4,
        }
    }

    /// Decodifica o código numérico.
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Normal),
            1 => Some(Self::DeepFocus),
            2 => Some(Self::HighThermalLoad),
            3 => Some(Self::IdentityAlert),
            4 => Some(Self::DegradedLocked),
            _ => None,
        }
    }

    /// Decodifica o nome de contrato.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "Normal" => Some(Self::Normal),
            "DeepFocus" => Some(Self::DeepFocus),
            "HighThermalLoad" => Some(Self::HighThermalLoad),
            "IdentityAlert" => Some(Self::IdentityAlert),
            "DegradedLocked" => Some(Self::DegradedLocked),
            _ => None,
        }
    }

    /// Deriva a postura do contrato S0 e, quando disponível, do frame de 32 B.
    ///
    /// Zero alocação; `state = None` significa "identidade desconhecida" e
    /// **não** rebaixa para `IdentityAlert` (desconhecido não é acusação).
    pub fn derive(s0: &S0Snapshot, state: Option<&GovernorState>) -> Self {
        if s0.flags & FLAG_DEGRADED_LOCKED != 0 || s0.contradictions >= DEGRADED_CONTRADICTIONS {
            return Self::DegradedLocked;
        }
        if let Some(st) = state {
            if st.identity_confidence.is_finite()
                && st.identity_confidence < IDENTITY_ALERT_THRESHOLD
            {
                return Self::IdentityAlert;
            }
        }
        if s0.flow_regime == REGIME_CRITICAL
            || (s0.free_energy.is_finite() && s0.free_energy > THERMAL_FREE_ENERGY_THRESHOLD)
        {
            return Self::HighThermalLoad;
        }
        if s0.flow_regime == REGIME_DEEP_FOCUS {
            return Self::DeepFocus;
        }
        Self::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s0() -> S0Snapshot {
        S0Snapshot::at(1)
    }

    fn state(identity: f32) -> GovernorState {
        GovernorState {
            identity_confidence: identity,
            ..GovernorState::default()
        }
    }

    #[test]
    fn precedencia_das_cinco_posturas() {
        assert_eq!(SystemPosture::derive(&s0(), None), SystemPosture::Normal);

        let mut deep = s0();
        deep.flow_regime = REGIME_DEEP_FOCUS;
        assert_eq!(SystemPosture::derive(&deep, None), SystemPosture::DeepFocus);

        let mut hot = s0();
        hot.free_energy = 0.9;
        assert_eq!(
            SystemPosture::derive(&hot, None),
            SystemPosture::HighThermalLoad
        );

        let mut crit = s0();
        crit.flow_regime = REGIME_CRITICAL;
        assert_eq!(
            SystemPosture::derive(&crit, None),
            SystemPosture::HighThermalLoad
        );

        assert_eq!(
            SystemPosture::derive(&s0(), Some(&state(0.40))),
            SystemPosture::IdentityAlert
        );

        let mut flagged = s0();
        flagged.flags = FLAG_DEGRADED_LOCKED;
        assert_eq!(
            SystemPosture::derive(&flagged, Some(&state(0.10))),
            SystemPosture::DegradedLocked,
            "degradado vence identidade"
        );

        let mut contradictions = s0();
        contradictions.contradictions = DEGRADED_CONTRADICTIONS;
        assert_eq!(
            SystemPosture::derive(&contradictions, None),
            SystemPosture::DegradedLocked
        );

        // Identidade desconhecida não rebaixa.
        let mut marginal = s0();
        marginal.free_energy = 0.01;
        assert_eq!(
            SystemPosture::derive(&marginal, None),
            SystemPosture::Normal
        );
        // Identidade limpa também não.
        assert_eq!(
            SystemPosture::derive(&marginal, Some(&state(0.99))),
            SystemPosture::Normal
        );
    }

    #[test]
    fn codigos_e_nomes_sao_estaveis() {
        for (code, name) in [
            (0u8, "Normal"),
            (1, "DeepFocus"),
            (2, "HighThermalLoad"),
            (3, "IdentityAlert"),
            (4, "DegradedLocked"),
        ] {
            let p = SystemPosture::from_code(code).expect("codigo valido");
            assert_eq!(p.as_str(), name);
            assert_eq!(p.code(), code);
            assert_eq!(SystemPosture::from_name(name), Some(p));
        }
        assert_eq!(SystemPosture::from_code(5), None);
        assert_eq!(SystemPosture::from_name("normal"), None);
    }
}
