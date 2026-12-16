//! `SleepCycle` determinístico (`T2`): consolida episódios em ócio.
//!
//! O gatilho é por **estado**, nunca por *wall-clock*: energia livre abaixo do
//! limiar, episódios pendentes e cooldown em turnos. O ciclo drena o buffer do
//! agente, roda o [`ConsolidationWorker`] (held-out + MDL, sem LWW) e semeia a
//! [`WorkingMemory`] com a chave de origem dos episódios consolidados.
//!
//! Invariantes:
//! * autoridade de tudo que nasce aqui `<= 120`;
//! * contradição **preserva** a lei anterior e a entrada já consolidada;
//! * roda no chamador (sem thread de fundo), então é determinístico e não toca
//!   o `T0`.

use std::collections::BTreeMap;

use super::consolidation::{ConsolidationWorker, Episode, FixtureEpisodeSource};
use super::working::WorkingMemory;

/// Política do ciclo de sono.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SleepConfig {
    /// Energia livre máxima para dormir.
    pub free_energy_threshold: f32,
    /// Episódios pendentes mínimos.
    pub min_episodes: usize,
    /// Turnos mínimos entre duas consolidações.
    pub cooldown_turns: u64,
    /// Episódios máximos drenados por ciclo.
    pub max_episodes: usize,
}

impl Default for SleepConfig {
    fn default() -> Self {
        Self {
            free_energy_threshold: 0.15,
            min_episodes: 1,
            cooldown_turns: 2,
            max_episodes: 32,
        }
    }
}

impl SleepConfig {
    /// Aplica a política sobre a base (`env` fica no chamador, se existir).
    pub fn from_policy(base: Self, policy: &super::policy::PolicyMemory) -> Self {
        Self {
            free_energy_threshold: policy.effective_f64(
                "sleep.free_energy_threshold",
                None,
                f64::from(base.free_energy_threshold),
            ) as f32,
            min_episodes: policy.effective_u64("sleep.min_episodes", None, base.min_episodes as u64)
                as usize,
            cooldown_turns: policy.effective_u64("sleep.cooldown_turns", None, base.cooldown_turns),
            max_episodes: policy.effective_u64("sleep.max_episodes", None, base.max_episodes as u64)
                as usize,
        }
    }
}

/// Telemetria auditável de um ciclo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SleepReport {
    /// O ciclo disparou?
    pub triggered: bool,
    /// Episódios drenados do buffer.
    pub episodes_drained: usize,
    /// Leis aceitas/refinadas.
    pub laws_accepted: usize,
    /// Entradas semeadas na memória de trabalho.
    pub working_seeded: usize,
    /// Contradições preservadas (sem sobrescrita).
    pub contradictions_preserved: usize,
    /// Especialistas cristalizados.
    pub specialists_crystallized: usize,
    /// Maior autoridade emitida (nunca acima de 120).
    pub max_authority: u8,
}

/// Controlador determinístico de consolidação.
#[derive(Debug)]
pub struct SleepCycle {
    cfg: SleepConfig,
    worker: ConsolidationWorker,
    last_turn: u64,
    runs: u64,
}

impl Default for SleepCycle {
    fn default() -> Self {
        Self::new(SleepConfig::default())
    }
}

impl SleepCycle {
    /// Controlador com a política dada.
    pub fn new(cfg: SleepConfig) -> Self {
        Self {
            cfg,
            worker: ConsolidationWorker::new(),
            last_turn: 0,
            runs: 0,
        }
    }

    /// Política em vigor.
    pub fn config(&self) -> SleepConfig {
        self.cfg
    }

    /// Worker interno (leitura para gates).
    pub fn worker(&self) -> &ConsolidationWorker {
        &self.worker
    }

    /// Ciclos executados.
    pub fn runs(&self) -> u64 {
        self.runs
    }

    /// Decide por estado (sem relógio de parede).
    pub fn should_run(&self, free_energy: f32, episodes: usize, turn: u64) -> bool {
        free_energy.is_finite()
            && free_energy <= self.cfg.free_energy_threshold
            && episodes >= self.cfg.min_episodes.max(1)
            && turn.saturating_sub(self.last_turn) >= self.cfg.cooldown_turns
    }

    /// Executa o ciclo se o estado permitir.
    ///
    /// Drena até `max_episodes` de `episodes`; o que sobrar continua no buffer
    /// do chamador. Semeia `working` com a chave de origem de cada família
    /// consolidada (autoridade `120`).
    pub fn run(
        &mut self,
        free_energy: f32,
        turn: u64,
        episodes: &mut Vec<Episode>,
        working: &mut WorkingMemory,
    ) -> SleepReport {
        let mut report = SleepReport::default();
        if !self.should_run(free_energy, episodes.len(), turn) {
            return report;
        }
        report.triggered = true;
        self.last_turn = turn;
        self.runs = self.runs.wrapping_add(1);

        let take = episodes.len().min(self.cfg.max_episodes);
        let batch: Vec<Episode> = episodes.drain(..take).collect();
        report.episodes_drained = batch.len();
        // Última chave de origem por família (para auto-semeadura).
        let mut origin: BTreeMap<u16, [f32; crate::quasi_qi::m5_dense::SHOP_DIM]> = BTreeMap::new();
        for ep in &batch {
            if let Some(key) = ep.origin_key {
                origin.insert(ep.family, key);
            }
        }
        let mut source = FixtureEpisodeSource::new(batch);
        let worker = self.worker.run_once(&mut source, self.cfg.max_episodes);
        report.laws_accepted = worker.accepted;
        report.contradictions_preserved = worker.contradictions;
        report.specialists_crystallized = worker.specialists;
        report.max_authority = worker
            .claims
            .iter()
            .map(|c| c.authority)
            .max()
            .unwrap_or(0)
            .min(super::working::WORKING_AUTH_CAP);
        // Só semeia quando o ciclo não registrou contradição: uma família em
        // conflito não deve virar hint de trabalho (preserva a lei anterior).
        if worker.contradictions == 0 {
            for (family, key) in origin {
                if self.worker.window(family).is_some() {
                    working.insert(key, &format!("sleep/law/{family}"), 1.0);
                    report.working_seeded += 1;
                }
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gatilho_e_por_estado_e_respeita_cooldown() {
        let cfg = SleepConfig {
            cooldown_turns: 3,
            ..SleepConfig::default()
        };
        let mut cycle = SleepCycle::new(cfg);
        assert!(!cycle.should_run(0.5, 4, 3), "energia alta");
        assert!(!cycle.should_run(0.1, 0, 3), "sem episodios");
        assert!(cycle.should_run(0.1, 1, 3), "primeiro ciclo");
        let mut episodes = vec![Episode {
            family: 0,
            series: Vec::new(),
            surprise: 0.0,
            origin_key: None,
        }];
        let mut working = WorkingMemory::default();
        let report = cycle.run(0.1, 3, &mut episodes, &mut working);
        assert!(report.triggered);
        assert_eq!(report.episodes_drained, 1);
        assert!(!cycle.should_run(0.1, 1, 5), "cooldown");
        assert!(cycle.should_run(0.1, 1, 6));
    }
}
