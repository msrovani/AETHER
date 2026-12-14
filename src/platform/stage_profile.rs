//! Perfil por estágio do governador (`UG-01`).
//!
//! Mede o trabalho interno do `aether-governor` dividido em cinco estágios:
//! drenagem de sensores (`SPSC`), hierarquia `RG`, `Koopman/SINDy`,
//! `ActiveInference` + CBF e publicação de estado. Os buffers são
//! pré-alocados no construtor; `mark` só empilha até a capacidade.
//!
//! Os percentis são descritivos: o p50 é o número robusto, o p99/p99.9 são
//! caudas sensíveis a preempção (a mesma ressalva da metrologia de período).

use std::time::Instant;

/// Nomes estáveis dos estágios (ordem dos índices).
pub const STAGES: [&str; 5] = ["spsc", "rg", "koopman_sindy", "active_inference", "publish"];

/// Índice do estágio de drenagem de sensores.
pub const STAGE_SPSC: usize = 0;
/// Índice do estágio de renormalização.
pub const STAGE_RG: usize = 1;
/// Índice do estágio Koopman/SINDy.
pub const STAGE_KOOPMAN: usize = 2;
/// Índice do estágio de inferência ativa + CBF.
pub const STAGE_INFERENCE: usize = 3;
/// Índice do estágio de publicação de estado.
pub const STAGE_PUBLISH: usize = 4;

fn percentile(sorted: &[u32], q: f64) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Coletor de tempos por estágio.
pub struct StageProfiler {
    samples: [Vec<u32>; 5],
    cap: usize,
    last: Instant,
    frames: u64,
}

impl std::fmt::Debug for StageProfiler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StageProfiler")
            .field("frames", &self.frames)
            .field("cap", &self.cap)
            .finish()
    }
}

impl StageProfiler {
    /// Coletor com capacidade `cap` por estágio (pré-alocado).
    pub fn new(cap: usize) -> Self {
        Self {
            samples: std::array::from_fn(|_| Vec::with_capacity(cap)),
            cap,
            last: Instant::now(),
            frames: 0,
        }
    }

    /// Reinicia o relógio do quadro (chamar no topo do laço).
    pub fn restart(&mut self) {
        self.last = Instant::now();
    }

    /// Fecha o segmento corrente no estágio `stage` (µs saturados em `u32`).
    pub fn mark(&mut self, stage: usize) {
        if stage >= self.samples.len() {
            return;
        }
        let now = Instant::now();
        let us = now
            .duration_since(self.last)
            .as_micros()
            .min(u32::MAX as u128) as u32;
        if self.samples[stage].len() < self.cap {
            self.samples[stage].push(us);
        }
        self.last = now;
    }

    /// Conta um quadro completo.
    pub fn frame_done(&mut self) {
        self.frames += 1;
    }

    /// Quadros coletados.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Amostras de um estágio.
    pub fn samples(&self, stage: usize) -> &[u32] {
        self.samples.get(stage).map_or(&[], Vec::as_slice)
    }

    /// JSON do breakdown (`total_work_us` = soma dos p50 por estágio).
    pub fn json(&self, period_us: &[u32], cbf_violations: u64) -> String {
        let mut stages = Vec::new();
        let mut total = 0u32;
        for (i, name) in STAGES.iter().enumerate() {
            let mut v: Vec<u32> = self.samples[i].clone();
            v.sort_unstable();
            let p50 = percentile(&v, 0.50);
            total = total.saturating_add(p50);
            let mean = if v.is_empty() {
                0.0
            } else {
                v.iter().map(|x| f64::from(*x)).sum::<f64>() / v.len() as f64
            };
            stages.push(format!(
                "\"{name}\":{{\"n\":{},\"p50_us\":{p50},\"p99_us\":{},\"p99_9_us\":{},\"mean_us\":{mean:.3}}}",
                v.len(),
                percentile(&v, 0.99),
                percentile(&v, 0.999),
            ));
        }
        let mut p: Vec<u32> = period_us.to_vec();
        p.sort_unstable();
        format!(
            "{{\n  \"n_frames\":{},\n  \"total_work_us\":{total},\n  \"stages\":{{{}}},\n  \"period_us\":{{\"n\":{},\"p50\":{},\"p99\":{},\"p99_9\":{},\"max\":{}}},\n  \"cbf_violations\":{cbf_violations}\n}}\n",
            self.frames,
            stages.join(","),
            p.len(),
            percentile(&p, 0.50),
            percentile(&p, 0.99),
            percentile(&p, 0.999),
            p.last().copied().unwrap_or(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentis_e_soma() {
        let mut prof = StageProfiler::new(8);
        for _ in 0..4 {
            prof.restart();
            prof.mark(STAGE_SPSC);
            prof.mark(STAGE_RG);
            prof.frame_done();
        }
        assert_eq!(prof.frames(), 4);
        assert_eq!(prof.samples(STAGE_SPSC).len(), 4);
        let json = prof.json(&[10_000, 10_001], 0);
        assert!(json.contains("\"spsc\""));
        assert!(json.contains("\"cbf_violations\":0"));
    }
}
