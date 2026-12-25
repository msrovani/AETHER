//! `SleepCycle` determinístico (`T2`): consolida episódios em ócio.
//!
//! O gatilho é por **estado**, nunca por *wall-clock*: energia livre abaixo do
//! limiar, episódios pendentes e cooldown em turnos. O ciclo drena o buffer do
//! agente, roda o [`ConsolidationWorker`] (held-out + MDL, sem LWW) e semeia a
//! [`WorkingMemory`] **somente** com a `origin_key` do episódio que efetivamente
//! gerou ou refinou uma lei aceita (nunca após rejeição nem no episódio ruidoso
//! de um lote misto).
//!
//! Invariantes:
//! * autoridade de tudo que nasce aqui `<= 120`;
//! * contradição **preserva** a lei anterior e a entrada já consolidada;
//! * `working_seeded > 0` ⇒ `max_authority == 120` (telemetria da escrita na WM);
//! * roda no chamador (sem thread de fundo), então é determinístico e não toca
//!   o `T0`.

use super::consolidation::{ConsolidationWorker, Episode, FixtureEpisodeSource};
use super::working::{WorkingMemory, WORKING_AUTH_CAP};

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
    /// do chamador. Processa **um episódio por vez** e só semeia a `origin_key`
    /// daquele que `run_once` aceitou/refinou (`accepted > 0`), autoridade `120`.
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

        for ep in batch {
            let family = ep.family;
            let origin_key = ep.origin_key;
            let mut source = FixtureEpisodeSource::new(vec![ep]);
            let worker = self.worker.run_once(&mut source, 1);
            report.laws_accepted = report.laws_accepted.saturating_add(worker.accepted);
            report.contradictions_preserved = report
                .contradictions_preserved
                .saturating_add(worker.contradictions);
            report.specialists_crystallized = report
                .specialists_crystallized
                .saturating_add(worker.specialists);
            let claim_auth = worker
                .claims
                .iter()
                .map(|c| c.authority)
                .max()
                .unwrap_or(0)
                .min(WORKING_AUTH_CAP);
            report.max_authority = report.max_authority.max(claim_auth);

            // Invariante anti-aliasing: só a chave do episódio que aceitou lei.
            // Rejeição (held-out/MDL) e Contradicts não semeiam — lote misto
            // [válido, ruído] não cola a origin do ruído em `sleep/law/{family}`.
            if worker.accepted > 0 {
                if let Some(key) = origin_key {
                    if self.worker.window(family).is_some() {
                        working.insert(key, &format!("sleep/law/{family}"), 1.0);
                        report.working_seeded = report.working_seeded.saturating_add(1);
                    }
                }
            }
        }
        // Toda escrita efetiva na WM entra na telemetria com o teto canônico.
        if report.working_seeded > 0 {
            report.max_authority = report.max_authority.max(WORKING_AUTH_CAP);
        }
        report.max_authority = report.max_authority.min(WORKING_AUTH_CAP);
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

    fn trajectory(omega2: f32, n: usize) -> Vec<[f32; 2]> {
        let dt = super::super::consolidation::CONSOLIDATION_DT;
        let (mut x, mut v) = (0.7f32, 0.0f32);
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push([x, v]);
            let nx = x + v * dt;
            let nv = v - omega2 * x * dt;
            x = nx;
            v = nv;
        }
        out
    }

    #[test]
    fn rejeicao_nao_semeia_mesmo_com_janela_preexistente() {
        // Família já com janela + episódio curto rejeitado: working_seeded = 0
        // (não aliasar origin ruidosa no rótulo da lei).
        let mut cycle = SleepCycle::new(SleepConfig {
            cooldown_turns: 0,
            ..SleepConfig::default()
        });
        let mut source = FixtureEpisodeSource::new(vec![Episode {
            family: 0,
            series: trajectory(0.20, 220),
            surprise: 0.9,
            origin_key: None,
        }]);
        let primed = cycle.worker.run_once(&mut source, 1);
        assert!(primed.accepted >= 1, "fixture deve aceitar: {primed:?}");
        assert!(cycle.worker.window(0).is_some());

        let noise_key = [0.42f32; crate::quasi_qi::m5_dense::SHOP_DIM];
        let mut episodes = vec![Episode {
            family: 0,
            series: Vec::new(), // < CONSOLIDATION_MIN_SAMPLES → rejeição
            surprise: 1.0,
            origin_key: Some(noise_key),
        }];
        let mut working = WorkingMemory::default();
        let report = cycle.run(0.1, 1, &mut episodes, &mut working);
        assert!(report.triggered);
        assert_eq!(report.laws_accepted, 0);
        assert_eq!(report.working_seeded, 0);
        assert!(working.is_empty(), "WM nao pode receber chave rejeitada");
    }
}
