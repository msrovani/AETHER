//! Cadência híbrida de tempo real: `sleep` grosso + `spin_loop` fino.
//!
//! `thread::sleep` no Windows acorda tarde (overshoot de milissegundos no
//! timer do SO) e é a causa medida do tail de `period_us` do governador
//! (`target/governor_metrology.json`: `sleep` p99.9 ≈ 38 ms para um alvo de
//! 10 ms). A espera híbrida dorme até faltarem [`DEFAULT_SPIN_WINDOW`] e
//! **gira** (`std::hint::spin_loop`, 100% seguro) nos últimos milissegundos,
//! alinhando o início do próximo quadro ao deadline.
//!
//! # Custo declarado
//!
//! Girar consome CPU: uma janela de 2 ms em um quadro de 10 ms é ~20% de um
//! núcleo. É troca explícita de energia por determinismo de *timing* — o
//! chamador escolhe a janela e pode medir o efeito nos contadores
//! ([`HybridCadence::stats`]).
//!
//! Nenhum `unsafe`, nenhuma alocação em [`HybridCadence::wait_until`].

use std::time::{Duration, Instant};

/// Janela canônica de spin (últimos 2 ms até o deadline).
pub const DEFAULT_SPIN_WINDOW: Duration = Duration::from_millis(2);

/// Contadores de uma cadência.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CadenceStats {
    /// Quantas vezes dormiu.
    pub sleeps: u64,
    /// Quantas vezes entrou direto no spin (já dentro da janela).
    pub spins: u64,
    /// Quantas vezes o deadline já tinha passado ao chamar.
    pub late: u64,
}

/// Espera híbrida até um deadline absoluto.
#[derive(Clone, Debug)]
pub struct HybridCadence {
    spin_window: Duration,
    stats: CadenceStats,
}

impl Default for HybridCadence {
    fn default() -> Self {
        Self::new()
    }
}

impl HybridCadence {
    /// Cadência com a janela canônica de 2 ms.
    pub fn new() -> Self {
        Self::with_spin_window(DEFAULT_SPIN_WINDOW)
    }

    /// Cadência com janela explícita (`0` = só `sleep`, sem spin).
    pub fn with_spin_window(spin_window: Duration) -> Self {
        Self {
            spin_window,
            stats: CadenceStats::default(),
        }
    }

    /// Janela de spin em vigor.
    pub fn spin_window(&self) -> Duration {
        self.spin_window
    }

    /// Contadores acumulados.
    pub fn stats(&self) -> CadenceStats {
        self.stats
    }

    /// Espera até `deadline`, dormindo o grosso e girando o resto.
    ///
    /// Se o deadline já passou, retorna imediatamente e conta `late` (o quadro
    /// seguinte herda o atraso — não se "recupera" dormindo negativo).
    pub fn wait_until(&mut self, deadline: Instant) {
        let now = Instant::now();
        if now >= deadline {
            self.stats.late += 1;
            return;
        }
        let remaining = deadline - now;
        if remaining > self.spin_window {
            self.stats.sleeps += 1;
            std::thread::sleep(remaining - self.spin_window);
        } else {
            self.stats.spins += 1;
        }
        // Alinhamento fino: sem `unsafe`, com `spin_loop` (hint de CPU).
        while Instant::now() < deadline {
            std::hint::spin_loop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadline_vencido_retorna_imediato() {
        let mut cadence = HybridCadence::new();
        let t0 = Instant::now();
        cadence.wait_until(t0 - Duration::from_millis(1));
        assert!(t0.elapsed() < Duration::from_millis(5));
        assert_eq!(cadence.stats().late, 1);
    }

    #[test]
    fn espera_curta_usa_spin_e_respeita_deadline() {
        let mut cadence = HybridCadence::new();
        let t0 = Instant::now();
        // 1 ms cabe dentro da janela de spin de 2 ms: caminho de spin puro.
        let deadline = t0 + Duration::from_millis(1);
        cadence.wait_until(deadline);
        assert!(Instant::now() >= deadline, "acordou antes do deadline");
        assert_eq!(cadence.stats().spins, 1);
        assert_eq!(cadence.stats().sleeps, 0);
    }

    #[test]
    fn espera_longa_dorme_o_grosso_e_gira_o_final() {
        let mut cadence = HybridCadence::with_spin_window(Duration::from_millis(2));
        let t0 = Instant::now();
        cadence.wait_until(t0 + Duration::from_millis(10));
        assert!(Instant::now() >= t0 + Duration::from_millis(10));
        assert_eq!(cadence.stats().sleeps, 1);
    }
}
