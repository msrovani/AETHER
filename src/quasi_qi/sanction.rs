//! Guarda de sanção HITL e estado de capacidade.
//!
//! A memória semântica F4 está **congelada como reprovada** (melhor medida
//! 0,9577 = 136/142 contra o gate 0,974). Uma geração v3 só existe com nova
//! sanção humana de 255; nenhum agente pode se promover. Esta guarda é
//! deliberadamente chata: sem a flag de ambiente e um token fornecido pelo
//! humano, a resposta é [`Sanction::Blocked`].

/// Gate congelado da F4 (`hit@5`).
pub const F4_GATE: f64 = 0.974;
/// Melhor número medido na fila V3 antes do congelamento.
pub const F4_BEST_MEASURED: f64 = 0.9577;

/// Resultado da checagem de sanção.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sanction {
    /// Um humano forneceu a flag e o token no ambiente.
    Granted,
    /// Falta autorização; motivo estável.
    Blocked(&'static str),
}

impl Sanction {
    /// Rótulo estável e seguro para JSON (sem aspas internas).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Granted => "granted",
            Self::Blocked(why) => why,
        }
    }
}

/// Decide se a geração F4 v3 pode ser aberta.
///
/// A flag precisa ser exatamente `"1"` e o token precisa vir preenchido do
/// ambiente do humano. O agente nunca inventa o token nem seta a flag.
pub fn f4_v3_sanction(flag: Option<&str>, token: Option<&str>) -> Sanction {
    match (flag, token) {
        (Some("1"), Some(t)) if !t.trim().is_empty() => Sanction::Granted,
        (Some("1"), _) => Sanction::Blocked("hitl_token_ausente"),
        _ => Sanction::Blocked("sem_sancao_255"),
    }
}

/// Estado das capacidades de memória/capacidade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapacityStatus {
    /// F4 está congelada como reprovada.
    pub f4_frozen: bool,
    /// A5 (Hier MoE) está fora do default.
    pub a5_default: bool,
    /// M5 densa é mecanismo T2.
    pub m5_t2: bool,
}

/// Retrato constante do estado documentado.
pub const fn capacity_status() -> CapacityStatus {
    CapacityStatus {
        f4_frozen: true,
        a5_default: false,
        m5_t2: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sem_flag_bloqueia() {
        assert_eq!(
            f4_v3_sanction(None, Some("qualquer")),
            Sanction::Blocked("sem_sancao_255")
        );
    }

    #[test]
    fn flag_sem_token_bloqueia() {
        assert_eq!(
            f4_v3_sanction(Some("1"), None),
            Sanction::Blocked("hitl_token_ausente")
        );
        assert_eq!(
            f4_v3_sanction(Some("1"), Some("   ")),
            Sanction::Blocked("hitl_token_ausente")
        );
    }

    #[test]
    fn flag_errada_bloqueia() {
        assert_eq!(
            f4_v3_sanction(Some("yes"), Some("token")),
            Sanction::Blocked("sem_sancao_255")
        );
    }

    #[test]
    fn humano_com_flag_e_token_libera() {
        assert_eq!(
            f4_v3_sanction(Some("1"), Some("token-humano")),
            Sanction::Granted
        );
    }

    #[test]
    fn capacidade_nunca_se_liga_sozinha() {
        let s = capacity_status();
        assert!(s.f4_frozen);
        assert!(!s.a5_default);
        assert!(s.m5_t2);
    }

    #[test]
    fn gate_e_melhor_numero_sao_os_documentados() {
        assert!((F4_GATE - 0.974).abs() < 1e-12);
        assert!((F4_BEST_MEASURED - 0.9577).abs() < 1e-12);
        assert!(F4_BEST_MEASURED < F4_GATE);
    }
}
