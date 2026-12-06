//! `CapGate` — política server-authored de capacidades (Tomada 1 ∩ Tomada 4).
//!
//! Regra dura: **o cliente nunca declara o que pode**. Não existe parâmetro de
//! máscara nesta API — a resolução parte de três coisas que só o servidor
//! conhece:
//!
//! 1. **sujeito autenticado** (`Option<Subject>`): anônimo ou autenticado;
//! 2. **escada de autoridade** ([`AUTH_QUARANTINE`] `96` < [`AUTH_TETHERED`]
//!    `120` < [`AUTH_CORROBORATED`] `128` < [`AUTH_VERIFIED`] `200` <
//!    [`AUTH_HITL`] `255`);
//! 3. **postura do sistema** ([`SystemPosture`]) derivada do contrato S0.
//!
//! Daí saem as capacidades efetivas. Um pedido que traga `caps=`, `mask=` ou
//! `authority=255` na query HTTP **não entra na conta** — a borda `api` nem lê
//! esses parâmetros (ver `tests/s0_product_gate.rs`).
//!
//! # Invariantes
//!
//! * `NIX_WRITE` e `IRREVERSIBLE` exigem `authority == 255` (HITL) — não existe
//!   caminho de escrita em NixOS sem sanção humana;
//! * `IdentityAlert` revoga `wasm_net`, `wasm_write`, `nix_write`, `hitl_reset`;
//! * `DegradedLocked` deixa **só** `read_s0` + `oracle_ask`;
//! * anônimo recebe `read_s0` e nada mais;
//! * `authority` abaixo de [`AUTH_QUARANTINE`] é negado por inteiro.
//!
//! Zero alocação: tudo é `Copy`, sem `String`/`Vec`.

#![deny(unsafe_code)]

use crate::core::system_posture::SystemPosture;

/// Re-export da fonte única de verdade (`core::authority`).
///
/// Mantém os nomes `AUTH_*` para compatibilidade; a definição vive em
/// `core::authority` (single source of truth, unificado na Wave 2).
pub use crate::core::authority::{
    CORROBORATED as AUTH_CORROBORATED,
    HITL as AUTH_HITL,
    QUARANTINE as AUTH_QUARANTINE,
    TETHERED as AUTH_TETHERED,
    VERIFIED as AUTH_VERIFIED,
};

/// Capacidade concreta que uma tomada pode exercer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capability {
    /// Ler o contrato `S0Snapshot`/postura.
    ReadS0,
    /// Consultar a tomada de decisão (`OracleSocket`).
    OracleAsk,
    /// Abrir rede a partir de sandbox WASM.
    WasmNet,
    /// Escrever estado local a partir de sandbox WASM.
    WasmWrite,
    /// Mutar o anel declarativo NixOS.
    NixWrite,
    /// Resetar o latch de degradação.
    HitlReset,
    /// Efeito irreversível no mundo real.
    Irreversible,
}

impl Capability {
    /// Todas as capacidades, na ordem canônica (uso: JSON e auditoria).
    pub const ALL: [Capability; 7] = [
        Capability::ReadS0,
        Capability::OracleAsk,
        Capability::WasmNet,
        Capability::WasmWrite,
        Capability::NixWrite,
        Capability::HitlReset,
        Capability::Irreversible,
    ];

    /// Bit correspondente.
    pub const fn bit(self) -> u32 {
        match self {
            Capability::ReadS0 => 1 << 0,
            Capability::OracleAsk => 1 << 1,
            Capability::WasmNet => 1 << 2,
            Capability::WasmWrite => 1 << 3,
            Capability::NixWrite => 1 << 4,
            Capability::HitlReset => 1 << 5,
            Capability::Irreversible => 1 << 6,
        }
    }

    /// Nome de contrato (chave do JSON `capabilities`).
    pub const fn name(self) -> &'static str {
        match self {
            Capability::ReadS0 => "read_s0",
            Capability::OracleAsk => "oracle_ask",
            Capability::WasmNet => "wasm_net",
            Capability::WasmWrite => "wasm_write",
            Capability::NixWrite => "nix_write",
            Capability::HitlReset => "hitl_reset",
            Capability::Irreversible => "irreversible",
        }
    }

    /// Capacidade que uma postura de alerta revoga.
    pub const fn revoked_by_alert(self) -> bool {
        matches!(
            self,
            Capability::WasmNet
                | Capability::WasmWrite
                | Capability::NixWrite
                | Capability::HitlReset
        )
    }

    /// Capacidade que exige sanção humana (`authority == 255`).
    pub const fn requires_hitl(self) -> bool {
        matches!(
            self,
            Capability::NixWrite | Capability::HitlReset | Capability::Irreversible
        )
    }

    /// Menor nível da escada que concede a capacidade.
    pub const fn min_authority(self) -> u8 {
        match self {
            Capability::ReadS0 | Capability::OracleAsk => AUTH_QUARANTINE,
            Capability::WasmWrite => AUTH_CORROBORATED,
            Capability::WasmNet => AUTH_VERIFIED,
            Capability::NixWrite | Capability::HitlReset | Capability::Irreversible => AUTH_HITL,
        }
    }
}

/// Conjunto de capacidades concedidas (bitmask imutável, `Copy`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CapSet(u32);

impl CapSet {
    /// Conjunto vazio.
    pub const EMPTY: CapSet = CapSet(0);

    /// Adiciona uma capacidade.
    pub const fn with(self, cap: Capability) -> Self {
        Self(self.0 | cap.bit())
    }

    /// Remove uma capacidade.
    pub const fn without(self, cap: Capability) -> Self {
        Self(self.0 & !cap.bit())
    }

    /// A capacidade está concedida?
    pub const fn contains(self, cap: Capability) -> bool {
        self.0 & cap.bit() != 0
    }

    /// União de dois conjuntos.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Bits crus (auditoria/depuração).
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Quantas capacidades concedidas.
    pub const fn count(self) -> usize {
        self.0.count_ones() as usize
    }
}

/// Efeito pretendido por uma ação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Reversível: pode ser desfeito pelo próprio sistema.
    Reversible,
    /// Irreversível: exige `authority == 255`.
    Irreversible,
}

/// Sujeito autenticado (nunca vem de máscara do cliente).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subject {
    /// Autenticado de fato?
    pub authenticated: bool,
    /// Nível na escada de autoridade (`0..=255`).
    pub authority: u8,
}

impl Subject {
    /// Visitante sem token.
    pub const fn anonymous() -> Self {
        Self {
            authenticated: false,
            authority: 0,
        }
    }

    /// Sujeito autenticado no nível dado.
    pub const fn authenticated(authority: u8) -> Self {
        Self {
            authenticated: true,
            authority,
        }
    }
}

/// Motivo tipado de negação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DenyReason {
    /// Sem token / não autenticado (para capacidades além de leitura).
    NoToken,
    /// Autoridade abaixo do necessário (inclui tudo que exige HITL).
    AuthorityTooLow,
    /// A postura do sistema revoga a capacidade agora.
    Posture,
}

impl DenyReason {
    /// Nome de contrato (JSON `denied_reason`).
    pub const fn as_str(&self) -> &'static str {
        match self {
            DenyReason::NoToken => "no_token",
            DenyReason::AuthorityTooLow => "authority_too_low",
            DenyReason::Posture => "posture",
        }
    }
}

/// Decisão do gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Capacidades efetivas concedidas.
    Allow(CapSet),
    /// Negado com motivo tipado.
    Denied(DenyReason),
}

impl Decision {
    /// Conjunto concedido (vazio quando negado).
    pub const fn caps(&self) -> CapSet {
        match self {
            Decision::Allow(caps) => *caps,
            Decision::Denied(_) => CapSet::EMPTY,
        }
    }

    /// A decisão concede a capacidade?
    pub const fn allows(&self, cap: Capability) -> bool {
        match self {
            Decision::Allow(caps) => caps.contains(cap),
            Decision::Denied(_) => false,
        }
    }

    /// Motivo da negação, quando houver.
    pub const fn reason(&self) -> Option<DenyReason> {
        match self {
            Decision::Allow(_) => None,
            Decision::Denied(reason) => Some(*reason),
        }
    }
}

/// Gate de capacidades.
#[derive(Debug)]
pub struct CapGate;

impl CapGate {
    /// Resolve as capacidades efetivas do sujeito na postura corrente.
    ///
    /// * anônimo/não autenticado ⇒ `Allow(read_s0)`;
    /// * `authority < 96` ⇒ `Denied(AuthorityTooLow)`;
    /// * `authority >= 128` ⇒ `wasm_write`; `>= 200` ⇒ `wasm_net`;
    ///   `== 255` ⇒ `nix_write`, `hitl_reset`, `irreversible`;
    /// * `IdentityAlert` revoga as capacidades sensíveis;
    /// * `DegradedLocked` deixa só `read_s0` + `oracle_ask`.
    pub fn resolve(subject: Option<Subject>, posture: SystemPosture) -> Decision {
        let subject = match subject {
            Some(s) if s.authenticated => s,
            _ => return Decision::Allow(CapSet::EMPTY.with(Capability::ReadS0)),
        };
        if subject.authority < AUTH_QUARANTINE {
            return Decision::Denied(DenyReason::AuthorityTooLow);
        }
        let mut caps = CapSet::EMPTY
            .with(Capability::ReadS0)
            .with(Capability::OracleAsk);
        if subject.authority >= AUTH_CORROBORATED {
            caps = caps.with(Capability::WasmWrite);
        }
        if subject.authority >= AUTH_VERIFIED {
            caps = caps.with(Capability::WasmNet);
        }
        if subject.authority == AUTH_HITL {
            caps = caps
                .with(Capability::NixWrite)
                .with(Capability::HitlReset)
                .with(Capability::Irreversible);
        }
        match posture {
            SystemPosture::DegradedLocked => Decision::Allow(
                CapSet::EMPTY
                    .with(Capability::ReadS0)
                    .with(Capability::OracleAsk),
            ),
            SystemPosture::IdentityAlert => Decision::Allow(
                caps.without(Capability::WasmNet)
                    .without(Capability::WasmWrite)
                    .without(Capability::NixWrite)
                    .without(Capability::HitlReset),
            ),
            SystemPosture::Normal | SystemPosture::DeepFocus | SystemPosture::HighThermalLoad => {
                Decision::Allow(caps)
            }
        }
    }

    /// Verifica uma capacidade/efeito concreto, devolvendo o motivo tipado.
    pub fn check(
        subject: Option<Subject>,
        posture: SystemPosture,
        capability: Capability,
        effect: Effect,
    ) -> Decision {
        let decision = Self::resolve(subject, posture);
        let caps = match decision {
            Decision::Allow(caps) => caps,
            Decision::Denied(reason) => return Decision::Denied(reason),
        };
        let authority = subject
            .filter(|s| s.authenticated)
            .map_or(0, |s| s.authority);
        let irreversible_sem_sancao =
            effect == Effect::Irreversible && !caps.contains(Capability::Irreversible);
        if caps.contains(capability) && !irreversible_sem_sancao {
            return Decision::Allow(caps);
        }
        Decision::Denied(Self::reason(capability, authority, posture, effect))
    }

    /// Motivo determinístico da negação (postura vence escada; depois escada).
    fn reason(
        capability: Capability,
        authority: u8,
        posture: SystemPosture,
        effect: Effect,
    ) -> DenyReason {
        let alerta = matches!(
            posture,
            SystemPosture::IdentityAlert | SystemPosture::DegradedLocked
        );
        if alerta && capability.revoked_by_alert() {
            return DenyReason::Posture;
        }
        if authority == 0 {
            return DenyReason::NoToken;
        }
        // Efeito irreversível nunca desce de 255, independente da capacidade.
        let exigido = if effect == Effect::Irreversible {
            Capability::Irreversible.min_authority()
        } else {
            capability.min_authority()
        };
        if authority < exigido {
            return DenyReason::AuthorityTooLow;
        }
        DenyReason::Posture
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ESCADA: [u8; 5] = [
        AUTH_QUARANTINE,
        AUTH_TETHERED,
        AUTH_CORROBORATED,
        AUTH_VERIFIED,
        AUTH_HITL,
    ];

    #[test]
    fn anonimo_so_ve_s0() {
        for subject in [None, Some(Subject::anonymous())] {
            let d = CapGate::resolve(subject, SystemPosture::Normal);
            let caps = d.caps();
            assert_eq!(d, Decision::Allow(caps));
            assert!(caps.contains(Capability::ReadS0));
            assert_eq!(caps.count(), 1);
            assert!(!caps.contains(Capability::OracleAsk));
            assert_eq!(
                CapGate::check(
                    subject,
                    SystemPosture::Normal,
                    Capability::OracleAsk,
                    Effect::Reversible
                ),
                Decision::Denied(DenyReason::NoToken)
            );
        }
    }

    #[test]
    fn escada_de_autoridade_e_monotonica() {
        let mut anterior = 0usize;
        for level in ESCADA {
            let caps =
                CapGate::resolve(Some(Subject::authenticated(level)), SystemPosture::Normal).caps();
            assert!(caps.count() >= anterior, "escada {level} retrocedeu");
            anterior = caps.count();
            if level < AUTH_CORROBORATED {
                assert!(!caps.contains(Capability::WasmWrite));
            }
            if level < AUTH_VERIFIED {
                assert!(!caps.contains(Capability::WasmNet));
            }
            if level < AUTH_HITL {
                assert!(!caps.contains(Capability::NixWrite));
                assert!(!caps.contains(Capability::Irreversible));
                assert_eq!(
                    CapGate::check(
                        Some(Subject::authenticated(level)),
                        SystemPosture::Normal,
                        Capability::NixWrite,
                        Effect::Reversible,
                    ),
                    Decision::Denied(DenyReason::AuthorityTooLow)
                );
            } else {
                assert!(caps.contains(Capability::NixWrite));
                assert!(caps.contains(Capability::Irreversible));
            }
        }
        assert_eq!(
            CapGate::resolve(Some(Subject::authenticated(95)), SystemPosture::Normal),
            Decision::Denied(DenyReason::AuthorityTooLow)
        );
    }

    #[test]
    fn efeito_irreversivel_exige_255() {
        for level in [
            AUTH_QUARANTINE,
            AUTH_TETHERED,
            AUTH_CORROBORATED,
            AUTH_VERIFIED,
        ] {
            assert_eq!(
                CapGate::check(
                    Some(Subject::authenticated(level)),
                    SystemPosture::Normal,
                    Capability::WasmWrite,
                    Effect::Irreversible,
                ),
                Decision::Denied(DenyReason::AuthorityTooLow)
            );
        }
        let hitl = Some(Subject::authenticated(AUTH_HITL));
        assert!(CapGate::check(
            hitl,
            SystemPosture::Normal,
            Capability::Irreversible,
            Effect::Irreversible
        )
        .allows(Capability::Irreversible));
    }

    #[test]
    fn identity_alert_revoga_capacidades_sensiveis() {
        let hitl = Some(Subject::authenticated(AUTH_HITL));
        let d = CapGate::resolve(hitl, SystemPosture::IdentityAlert);
        let caps = d.caps();
        assert!(caps.contains(Capability::ReadS0));
        assert!(caps.contains(Capability::OracleAsk));
        for revogada in [
            Capability::WasmNet,
            Capability::WasmWrite,
            Capability::NixWrite,
            Capability::HitlReset,
        ] {
            assert!(
                !caps.contains(revogada),
                "{revogada:?} deveria ser revogada"
            );
            assert_eq!(
                CapGate::check(
                    hitl,
                    SystemPosture::IdentityAlert,
                    revogada,
                    Effect::Reversible
                ),
                Decision::Denied(DenyReason::Posture)
            );
        }
    }

    #[test]
    fn degraded_locked_deixa_so_leitura_e_consulta() {
        let hitl = Some(Subject::authenticated(AUTH_HITL));
        let d = CapGate::resolve(hitl, SystemPosture::DegradedLocked);
        let caps = d.caps();
        assert_eq!(caps.count(), 2);
        assert_eq!(
            caps.bits(),
            CapSet::EMPTY
                .with(Capability::ReadS0)
                .with(Capability::OracleAsk)
                .bits()
        );
        assert_eq!(
            CapGate::check(
                hitl,
                SystemPosture::DegradedLocked,
                Capability::WasmWrite,
                Effect::Reversible
            ),
            Decision::Denied(DenyReason::Posture)
        );
    }

    #[test]
    fn nomes_e_bits_nao_colidem() {
        let mut seen = 0u32;
        for cap in Capability::ALL {
            assert_eq!(seen & cap.bit(), 0, "bit duplicado em {cap:?}");
            seen |= cap.bit();
            assert!(!cap.name().is_empty());
        }
        assert_eq!(CapSet(seen).count(), Capability::ALL.len());
    }
}

/// Paridade das constantes publicadas com a escada do agente (fonte única de
/// verdade hoje em `agent::tool`). Roda só quando a feature `agent` existe.
#[cfg(all(test, feature = "agent"))]
mod agent_parity {
    use super::{AUTH_CORROBORATED, AUTH_HITL, AUTH_QUARANTINE, AUTH_VERIFIED};
    use crate::agent::tool::{
        AUTHORITY_CORROBORATED, AUTHORITY_HITL, AUTHORITY_QUARANTINE, AUTHORITY_VERIFIED,
    };

    #[test]
    fn escada_publicada_igual_a_do_agente() {
        assert_eq!(AUTH_QUARANTINE, AUTHORITY_QUARANTINE);
        assert_eq!(AUTH_CORROBORATED, AUTHORITY_CORROBORATED);
        assert_eq!(AUTH_VERIFIED, AUTHORITY_VERIFIED);
        assert_eq!(AUTH_HITL, AUTHORITY_HITL);
    }
}
