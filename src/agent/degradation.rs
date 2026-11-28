//! Supervisor / latch monotônico de degradação (camada `T2`).
//!
//! Três sinais independentes dizem que o organismo perdeu o direito de **agir**
//! no mundo: contradição sustentada de alta confiança, erro de auto-predição do
//! `SelfField` alto, e `gap` de certificado abaixo do piso. Um deles sozinho é
//! ruído; `DEGRADATION_STRIKES` deles é degradação.
//!
//! # Comportamento
//!
//! Ao entrar em [`Mode::Degraded`] a atuação externa **falha fechada**:
//! [`DegradationLatch::gate`] rebaixa `Act`/`Propose` para `Cite`. Observação e
//! registro no ledger continuam (o organismo segue vendo e aprendendo — só não
//! toca no mundo).
//!
//! # Histerese e reset
//!
//! A transição é **monotônica na sessão**: nenhum sinal "bom" desfaz a
//! degradação, e não existe decaimento por tempo. Só sanção humana explícita
//! (`AUTHORITY_HITL == 255`) reabre o latch; tentativas autônomas com
//! autoridade `≤ 120` são recusadas e **não** mudam o estado.

use crate::agent::tool::AUTHORITY_HITL;
use crate::agent::Action;

/// Sinais de degradação observados pelo supervisor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DegradationSignal {
    /// Contradiçoes de alta confiança sustentadas entre fontes.
    SustainedContradiction,
    /// Erro de auto-predição do `SelfField` acima do limiar.
    HighSelfPredictionError,
    /// `gap` do certificado abaixo do piso (`is_coherent() == false`).
    LowCertificateGap,
}

/// Modo do organismo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Atuação permitida (sujeita à matriz 2D).
    Nominal,
    /// Atuação bloqueada; só `Cite`/`Abstain`.
    Degraded,
}

impl Mode {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nominal => "nominal",
            Self::Degraded => "degraded",
        }
    }
}

/// Golpes consecutivos para travar. Menos que isso é ruído aceitável.
pub const DEGRADATION_STRIKES: u32 = 3;

/// Latch monotônico de degradação.
#[derive(Clone, Debug)]
pub struct DegradationLatch {
    mode: Mode,
    strikes: u32,
    threshold: u32,
    trips: u64,
    resets: u64,
    refused_resets: u64,
}

impl Default for DegradationLatch {
    fn default() -> Self {
        Self::new()
    }
}

impl DegradationLatch {
    /// Latch com histerese canônica (`3` golpes).
    pub fn new() -> Self {
        Self::with_threshold(DEGRADATION_STRIKES)
    }

    /// Latch com limiar explícito (`≥ 1`).
    pub fn with_threshold(threshold: u32) -> Self {
        Self {
            mode: Mode::Nominal,
            strikes: 0,
            threshold: threshold.max(1),
            trips: 0,
            resets: 0,
            refused_resets: 0,
        }
    }

    /// Modo corrente.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Golpes acumulados.
    pub fn strikes(&self) -> u32 {
        self.strikes
    }

    /// Quantas vezes travou (telemetria).
    pub fn trips(&self) -> u64 {
        self.trips
    }

    /// Resets aceitos e recusados.
    pub fn reset_counts(&self) -> (u64, u64) {
        (self.resets, self.refused_resets)
    }

    /// Observa um sinal. Uma vez degradado, permanece degradado.
    ///
    /// Devolve o modo resultante (o mesmo de [`Self::mode`], devolvido aqui para
    /// encadear sem uma segunda leitura).
    pub fn observe(&mut self, signal: DegradationSignal) -> Mode {
        if self.mode == Mode::Degraded {
            return self.mode;
        }
        debug_assert!(matches!(
            signal,
            DegradationSignal::SustainedContradiction
                | DegradationSignal::HighSelfPredictionError
                | DegradationSignal::LowCertificateGap
        ));
        self.strikes = self.strikes.saturating_add(1);
        if self.strikes >= self.threshold {
            self.mode = Mode::Degraded;
            self.trips += 1;
        }
        self.mode
    }

    /// Reset **só** por sanção humana (`AUTHORITY_HITL == 255`).
    ///
    /// Qualquer outra autoridade (inclusive 120/200) é recusada: o latch não
    /// aceita autoabsolvição. Devolve `true` apenas quando reabriu.
    pub fn hitl_reset(&mut self, authority: u8) -> bool {
        if authority < AUTHORITY_HITL {
            self.refused_resets += 1;
            // Tentar resetar não é sinal novo: não conta golpe.
            return false;
        }
        self.mode = Mode::Nominal;
        self.strikes = 0;
        self.resets += 1;
        true
    }

    /// A ação é permitida no modo corrente?
    pub fn allows(&self, action: Action) -> bool {
        self.mode == Mode::Nominal || matches!(action, Action::Cite | Action::Abstain)
    }

    /// Ação permitida (fail-closed): degradado rebaixa `Act`/`Propose` para `Cite`.
    pub fn gate(&self, action: Action) -> Action {
        if self.allows(action) {
            action
        } else {
            Action::Cite
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latch_e_monotonico_e_so_hitl_reabre() {
        let mut latch = DegradationLatch::new();
        for _ in 0..DEGRADATION_STRIKES - 1 {
            assert_eq!(
                latch.observe(DegradationSignal::SustainedContradiction),
                Mode::Nominal
            );
        }
        assert_eq!(
            latch.observe(DegradationSignal::LowCertificateGap),
            Mode::Degraded
        );
        assert_eq!(latch.gate(Action::Act), Action::Cite);
        // Tentativas autônomas não reabrem, nem com autoridade 200.
        assert!(!latch.hitl_reset(200));
        assert_eq!(latch.mode(), Mode::Degraded);
        // HITL reabre.
        assert!(latch.hitl_reset(AUTHORITY_HITL));
        assert_eq!(latch.mode(), Mode::Nominal);
        assert_eq!(latch.gate(Action::Act), Action::Act);
    }
}
