//! Prioridade de thread do governador (`B8`).
//!
//! O `p99.9` do `period_us` sob carga é dominado por preempção do SO, não pelo
//! motor. Elevar a prioridade da thread do laço é a alavanca em user-space;
//! no NixOS o equivalente durável é `CPUSchedulingPolicy=fifo` no unit.
//!
//! Best-effort: sem privilégio, a chamada falha e o laço continua normal.

#![allow(unsafe_code)] // FFI de prioridade; nenhuma memória é tocada.

/// Eleva a thread atual à maior prioridade disponível. `true` se o SO aceitou.
pub fn raise_current_thread_priority() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentThread() -> isize;
            fn SetThreadPriority(handle: isize, priority: i32) -> i32;
        }
        // THREAD_PRIORITY_HIGHEST = 2.
        const THREAD_PRIORITY_HIGHEST: i32 = 2;
        // SAFETY: pseudo-handle da thread atual é sempre válido; a chamada só
        // altera a prioridade de agendamento.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) != 0 }
    }
    #[cfg(not(windows))]
    {
        // Em Unix a prioridade de tempo real vem do systemd (`SCHED_FIFO`),
        // não de uma chamada não privilegiada dentro do processo.
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chamada_e_best_effort_sem_panico() {
        // Sem privilégio pode devolver false; o contrato é não falhar.
        let _ = raise_current_thread_priority();
    }
}
