//! R10/A10 (Sprint A) — orçamento de sondagem epístéo (G-ABD, A10).
//!
//! Estado processo-local (statics atômicos; nenhum efeito fora do processo):
//! `try_probe()` devolve `false` quando o orçamento esgota; o planner usa
//! [`has_probe_budget`] para cortar candidatos de sonda; [`reset_budget`]
//! reabre o orçamento (turno novo). O default é pequeno (16) e cresce apenas
//! via [`set_budget`] (gate Sprint B p/ phenomeno de anomalia).

use std::sync::atomic::{AtomicU64, Ordering};

pub const TOOL_PROBE_BUDGET_DEFAULT: u64 = 16;

static BUDGET: AtomicU64 = AtomicU64::new(TOOL_PROBE_BUDGET_DEFAULT);
static USED: AtomicU64 = AtomicU64::new(0);

/// Define o orçamento de sondas (zera a contabilidade).
pub fn set_budget(n: u64) {
    BUDGET.store(n.min(10_000), Ordering::Relaxed);
    USED.store(0, Ordering::Relaxed);
}

/// Reabre o orçamento (zera o usado).
pub fn reset_budget() {
    USED.store(0, Ordering::Relaxed);
}

/// Orçamento total corrente.
pub fn budget() -> u64 {
    BUDGET.load(Ordering::Relaxed)
}

/// Usado esta janela.
pub fn used() -> u64 {
    USED.load(Ordering::Relaxed)
}

/// Orçamento restante.
pub fn remaining() -> u64 {
    BUDGET
        .load(Ordering::Relaxed)
        .saturating_sub(USED.load(Ordering::Relaxed))
}

#[cfg(feature = "ablation-hooks")]
fn gabd_ablation_off() -> bool {
    std::env::var("AETHER_ABL_GABD")
        .map(|v| v == "off")
        .unwrap_or(false)
}

#[cfg(not(feature = "ablation-hooks"))]
const fn gabd_ablation_off() -> bool {
    false
}

/// True se há orçamento para uma sonda nova.
pub fn has_probe_budget() -> bool {
    // Hook de ablação (GI-03/W-27): compilado apenas com `--features ablation-hooks`.
    if gabd_ablation_off() {
        return false;
    }
    remaining() > 0
}

/// Tenta consumir uma sonda; `false` quando esgotado.
///
/// A reserva é atômica: uma tentativa recusada **não** consome orçamento (o
/// contador não pode passar do teto, mesmo com concorrência).
pub fn try_probe() -> bool {
    let mut used = USED.load(Ordering::Relaxed);
    loop {
        if used >= BUDGET.load(Ordering::Relaxed) {
            return false;
        }
        match USED.compare_exchange_weak(used, used + 1, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return true,
            Err(current) => used = current,
        }
    }
}
