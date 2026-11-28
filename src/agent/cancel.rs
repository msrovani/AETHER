//! Cancelamento cooperativo entre passos do agente (`CancelToken`).
//!
//! O laço agêntico é curto, mas uma tool lenta (rede, arquivo) não deveria
//! segurar o turno: um evento reflexivo de alta prioridade precisa poder
//! interromper **entre** passos, de forma determinística. O contrato é o de
//! `tokio_util::sync::CancellationToken`, sem dependência nova e sem `unsafe`:
//!
//! * `cancel(reason)` marca e lembra o motivo;
//! * `check()` devolve `Err(reason)` se marcado **ou** se o `step_deadline`
//!   venceu (nesse caso a própria consulta marca o token — o próximo passo vê);
//! * nada é abortado no meio de uma tool: o ponto de verificação fica entre
//!   passos, então o efeito de um passo já iniciado termina e é classificado.
//!
//! `AtomicBool`/`AtomicU64`: leitura sem lock no caminho de decisão.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const REASON_NONE: u8 = 0;
const REASON_REFLECTIVE: u8 = 1;
const REASON_DEADLINE: u8 = 2;
const REASON_EXTERNAL: u8 = 3;

/// Por que o laço foi interrompido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelReason {
    /// Evento reflexivo de alta prioridade (dor/erro/contradição).
    Reflective,
    /// `step_deadline` do turno venceu.
    Deadline,
    /// Pedido externo (operador/HITL).
    External,
}

impl CancelReason {
    /// Código estável de 1 byte.
    pub const fn code(self) -> u8 {
        match self {
            Self::Reflective => REASON_REFLECTIVE,
            Self::Deadline => REASON_DEADLINE,
            Self::External => REASON_EXTERNAL,
        }
    }

    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Reflective => "reflective",
            Self::Deadline => "deadline",
            Self::External => "external",
        }
    }

    fn from_code(code: u8) -> Option<Self> {
        match code {
            REASON_REFLECTIVE => Some(Self::Reflective),
            REASON_DEADLINE => Some(Self::Deadline),
            REASON_EXTERNAL => Some(Self::External),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct Shared {
    cancelled: AtomicBool,
    reason: AtomicU8,
    /// Deadline em ns desde `created`; `0` = sem deadline.
    deadline_ns: AtomicU64,
}

/// Token compartilhável de cancelamento (clone = mesma decisão).
#[derive(Clone, Debug)]
pub struct CancelToken {
    shared: Arc<Shared>,
    created: Instant,
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancelToken {
    /// Token que nunca cancela sozinho.
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Shared {
                cancelled: AtomicBool::new(false),
                reason: AtomicU8::new(REASON_NONE),
                deadline_ns: AtomicU64::new(0),
            }),
            created: Instant::now(),
        }
    }

    /// Token com prazo total para o turno.
    pub fn with_deadline(budget: Duration) -> Self {
        let token = Self::new();
        token.shared.deadline_ns.store(
            budget.as_nanos().min(u64::MAX as u128) as u64,
            Ordering::Relaxed,
        );
        token
    }

    /// Marca o cancelamento (idempotente; o primeiro motivo vence).
    pub fn cancel(&self, reason: CancelReason) {
        self.shared
            .reason
            .compare_exchange(
                REASON_NONE,
                reason.code(),
                Ordering::AcqRel,
                Ordering::Relaxed,
            )
            .ok();
        self.shared.cancelled.store(true, Ordering::Release);
    }

    /// Já cancelado (não avalia deadline).
    pub fn is_cancelled(&self) -> bool {
        self.shared.cancelled.load(Ordering::Acquire)
    }

    /// Motivo, quando houver.
    pub fn reason(&self) -> Option<CancelReason> {
        CancelReason::from_code(self.shared.reason.load(Ordering::Acquire))
    }

    /// Ponto de verificação entre passos.
    ///
    /// Devolve `Err` quando marcado **ou** quando o deadline venceu; no segundo
    /// caso marca o token como `Deadline`, para que a decisão seja auditável.
    pub fn check(&self) -> Result<(), CancelReason> {
        if self.is_cancelled() {
            return Err(self.reason().unwrap_or(CancelReason::External));
        }
        let ns = self.shared.deadline_ns.load(Ordering::Relaxed);
        if ns != 0 && self.created.elapsed() >= Duration::from_nanos(ns) {
            self.cancel(CancelReason::Deadline);
            return Err(CancelReason::Deadline);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sem_cancelamento_check_passa() {
        let token = CancelToken::new();
        assert_eq!(token.check(), Ok(()));
        assert!(!token.is_cancelled());
        assert_eq!(token.reason(), None);
    }

    #[test]
    fn motivo_do_primeiro_cancelamento_vence() {
        let token = CancelToken::new();
        token.cancel(CancelReason::Reflective);
        token.cancel(CancelReason::External);
        assert_eq!(token.check(), Err(CancelReason::Reflective));
        let clone = token.clone();
        assert_eq!(clone.reason(), Some(CancelReason::Reflective));
    }

    #[test]
    fn deadline_vence_e_marca_o_token() {
        let token = CancelToken::with_deadline(Duration::from_millis(1));
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(token.check(), Err(CancelReason::Deadline));
        assert!(token.is_cancelled());
        assert_eq!(token.reason(), Some(CancelReason::Deadline));
    }
}
