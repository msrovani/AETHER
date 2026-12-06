//! Autoridade server-authored: um `u8` que só nasce de uma origem conhecida.
//!
//! A escada (`96/120/128/200/255`) só significa algo se quem atribui o valor
//! for o servidor. Texto de memória, delta de peer e linha de fila são dados
//! não confiáveis: eles podem *baixar* a autoridade, nunca *conceder* 200/255.
//!
//! Construtores por origem:
//! * [`Authority::from_untrusted_text`] — documento/JSON vindo do banco: ≤ 120;
//! * [`Authority::from_peer`] — replicação P2P: ≤ 96;
//! * [`Authority::from_server`] — certificado/medida do próprio processo: ≤ 200;
//! * [`Authority::hitl`] — 255 **somente** com segredo humano verificado.
//!
//! O campo é privado: fora deste módulo não existe `Authority(255)`.

/// Quarentena: inferência de LLM/tool, nunca age sozinha.
pub const QUARANTINE: u8 = 96;
/// Teto aprendido (antes de corroboração).
pub const TETHERED: u8 = 120;
/// Corroborado por evidência independente.
pub const CORROBORATED: u8 = 128;
/// Verificado por certificado físico.
pub const VERIFIED: u8 = 200;
/// Sanção humana (HITL).
pub const HITL: u8 = 255;

/// Autoridade tipada, com a origem embutida na construção.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Authority(u8);

impl Authority {
    /// Sem autoridade.
    pub const ANONYMOUS: Self = Self(0);

    /// Valor cru de uma origem **já autenticada** pelo servidor.
    ///
    /// Não use com texto de memória nem com corpo de request.
    pub const fn from_server(value: u8) -> Self {
        Self(if value > VERIFIED { VERIFIED } else { value })
    }

    /// Documento de memória/SGDB: dado não confiável, teto 120.
    pub const fn from_untrusted_text(value: u8) -> Self {
        Self(if value > TETHERED { TETHERED } else { value })
    }

    /// Delta de peer: teto de quarentena.
    pub const fn from_peer(value: u8) -> Self {
        Self(if value > QUARANTINE {
            QUARANTINE
        } else {
            value
        })
    }

    /// Sanção humana: 255 só com o segredo verificado; senão, teto aprendido.
    pub const fn hitl(token_ok: bool) -> Self {
        if token_ok {
            Self(HITL)
        } else {
            Self(TETHERED)
        }
    }

    /// Código numérico para os contratos de fio.
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// É sanção humana?
    pub const fn is_hitl(self) -> bool {
        self.0 == HITL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nenhuma_origem_nao_confiavel_concede_200_ou_255() {
        assert_eq!(Authority::from_untrusted_text(255).raw(), TETHERED);
        assert_eq!(Authority::from_peer(255).raw(), QUARANTINE);
        assert_eq!(Authority::hitl(false).raw(), TETHERED);
        assert_eq!(Authority::hitl(true).raw(), HITL);
        assert_eq!(Authority::from_server(255).raw(), VERIFIED);
    }
}
