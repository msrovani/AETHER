//! Laço-sombra T2 do RG (I2.1, caminho B).
//!
//! A cada `every` quadros, lê o estado binário do organismo, codifica em 64
//! fases (0 / π), roda a hierarquia `64 → 16 → 4` e publica ordem macro,
//! alinhamento e assinatura. A decisão é **no máximo `Cite`** (autoridade 120);
//! nunca `Act`. O custo é medido separadamente do `frame_cost_us` do T0.
//!
//! O consumidor G-ISO é [`RgShadow::macro_signature_for_iso`], que entrega a
//! [`MacroSignature`] sem IDs de domínio.

use std::time::Instant;

use crate::core::active_inference::LyapunovCbf;
use crate::core::iso_transfer::MacroSignature;
use crate::core::renormalization::RenormalizationHierarchy;
use crate::error::Result;
use crate::quasi_qi::giso::{decide_episode, GisoAbstain, GisoDecision, TransferEpisode};

/// Canais micro do RG no organismo.
pub const RG_MICRO: usize = 64;
/// Cadência default: a cada 6 quadros (10 Hz a 60 Hz).
pub const RG_EVERY: u32 = 6;
/// Ordem macro mínima para citar.
pub const RG_ORDER_MIN: f32 = 0.80;
/// Teto de autoridade do que a sombra publica.
pub const RG_AUTH_CAP: u8 = 120;

/// O que a sombra autoriza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RgDecision {
    /// Assinatura coerente: pode citar (nunca acionar).
    Cite,
    /// Ordem baixa: abster.
    Abstain,
}

impl RgDecision {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cite => "cite",
            Self::Abstain => "abstain",
        }
    }
}

/// Leitura publicada pela sombra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RgObservation {
    /// Quadro do organismo em que foi observada.
    pub frame: u64,
    /// Parâmetro de ordem macro `0..=1`.
    pub macro_order: f32,
    /// Alinhamento micro↔macro.
    pub alignment: f32,
    /// Assinatura macro de 4 palavras.
    pub signature: [u16; 4],
    /// Decisão permitida.
    pub decision: RgDecision,
    /// Autoridade (≤120).
    pub authority: u8,
    /// Custo da passada de RG em µs.
    pub cost_us: f64,
}

/// Laço-sombra reutilizável, sem alocação por observação.
#[derive(Clone, Debug)]
pub struct RgShadow {
    rg: RenormalizationHierarchy,
    phases: Vec<f32>,
    every: u32,
    calls: u64,
    runs: u64,
    total_ns: u64,
    cites: u64,
    abstains: u64,
    flips: u64,
    last: Option<RgObservation>,
}

impl RgShadow {
    /// Sombra com cadência `every` (0 desliga).
    pub fn new(every: u32) -> Result<Self> {
        Ok(Self {
            rg: RenormalizationHierarchy::new(RG_MICRO)?,
            phases: vec![0.0; RG_MICRO],
            every,
            calls: 0,
            runs: 0,
            total_ns: 0,
            cites: 0,
            abstains: 0,
            flips: 0,
            last: None,
        })
    }

    /// Cadência efetiva.
    pub fn every(&self) -> u32 {
        self.every
    }

    /// Última leitura, se houve.
    pub fn last(&self) -> Option<RgObservation> {
        self.last
    }

    /// Execuções do RG.
    pub fn runs(&self) -> u64 {
        self.runs
    }

    /// Custo médio por execução (µs).
    pub fn mean_run_us(&self) -> f64 {
        if self.runs == 0 {
            0.0
        } else {
            self.total_ns as f64 / self.runs as f64 / 1000.0
        }
    }

    /// Custo amortizado por quadro do organismo (µs).
    pub fn amortized_frame_us(&self) -> f64 {
        if self.calls == 0 {
            0.0
        } else {
            self.total_ns as f64 / self.calls as f64 / 1000.0
        }
    }

    /// Observa um quadro; só roda o RG quando a cadência casa.
    pub fn observe(&mut self, frame: u64, states: &[i8]) -> Option<RgObservation> {
        self.calls += 1;
        if self.every == 0 || frame % u64::from(self.every) != 0 {
            return None;
        }
        if states.len() != self.phases.len() {
            return None;
        }
        for (p, &s) in self.phases.iter_mut().zip(states.iter()) {
            *p = if s > 0 { 0.0 } else { std::f32::consts::PI };
        }
        let t = Instant::now();
        self.rg.forward(&self.phases).ok()?;
        let cost_ns = t.elapsed().as_nanos() as u64;
        self.total_ns += cost_ns;
        self.runs += 1;
        let macro_order = self.rg.macro_order();
        let alignment = self.rg.alignment();
        let signature = self.rg.macro_signature();
        let decision = if macro_order >= RG_ORDER_MIN {
            RgDecision::Cite
        } else {
            RgDecision::Abstain
        };
        match decision {
            RgDecision::Cite => self.cites += 1,
            RgDecision::Abstain => self.abstains += 1,
        }
        if let Some(prev) = self.last {
            if prev.decision != decision {
                self.flips += 1;
            }
        }
        let obs = RgObservation {
            frame,
            macro_order,
            alignment,
            signature,
            decision,
            authority: if decision == RgDecision::Cite {
                RG_AUTH_CAP
            } else {
                96
            },
            cost_us: cost_ns as f64 / 1000.0,
        };
        self.last = Some(obs);
        Some(obs)
    }

    /// Assinatura para o G-ISO, se há leitura.
    pub fn macro_signature_for_iso(&self, coupling: f32) -> Option<MacroSignature> {
        self.last
            .map(|_| MacroSignature::from_hierarchy(&self.rg, coupling))
    }

    /// Resumo de uma linha para o painel/relatório.
    pub fn summary(&self) -> String {
        let last = match self.last {
            Some(o) => format!(
                "ordem={:.3} align={:.3} sig={:?} decisao={} auth={}",
                o.macro_order,
                o.alignment,
                o.signature,
                o.decision.label(),
                o.authority
            ),
            None => "sem observacao".to_string(),
        };
        format!(
            "rg-sombra: runs={} cite={} abstain={} flips={} custo_medio={:.2}us amortizado={:.2}us | {last}",
            self.runs,
            self.cites,
            self.abstains,
            self.flips,
            self.mean_run_us(),
            self.amortized_frame_us()
        )
    }
}

/// Orçamento T2 declarado do laço-sombra (µs amortizados por quadro).
pub const RG_T2_BUDGET_US: f64 = 100.0;

/// Barreira de Lyapunov sobre o custo amortizado da sombra.
///
/// `V = (custo / orçamento)²` com teto `1`: violação significa que a sombra
/// passou de [`RG_T2_BUDGET_US`] por quadro amortizado. O T0 não é tocado.
#[derive(Clone, Debug)]
pub struct RgCbf {
    cbf: LyapunovCbf,
    samples: u64,
    violations: u64,
    max_us: f64,
}

impl RgCbf {
    /// Barreira com o orçamento declarado.
    pub fn new() -> Result<Self> {
        Ok(Self {
            cbf: LyapunovCbf::new(1, 1.0)?,
            samples: 0,
            violations: 0,
            max_us: 0.0,
        })
    }

    /// Observa um custo amortizado; devolve `true` se dentro da barreira.
    pub fn observe(&mut self, amortized_us: f64) -> bool {
        let us = amortized_us.max(0.0);
        let z = [(us / RG_T2_BUDGET_US) as f32];
        let v = self.cbf.value(&z);
        self.samples += 1;
        self.max_us = self.max_us.max(us);
        if v > self.cbf.v_max {
            self.violations += 1;
            false
        } else {
            true
        }
    }

    /// Amostras observadas.
    pub fn samples(&self) -> u64 {
        self.samples
    }

    /// Violações da barreira.
    pub fn violations(&self) -> u64 {
        self.violations
    }

    /// Maior custo amortizado visto (µs).
    pub fn max_us(&self) -> f64 {
        self.max_us
    }
}

/// Teto do banco de fontes verificadas do G-ISO.
pub const GISO_SOURCE_BANK: usize = 4;

/// Consome leituras do RG e aplica o caller G-ISO (I2.4).
///
/// Um banco de até [`GISO_SOURCE_BANK`] domínios observados é mantido para
/// medir distância e diversidade — **não** é prova nem autorização. O veredito
/// só existe com um [`TransferEpisode`] que carregue a CNF de destino: a lei é
/// checada nela (`F ∧ ¬lei` UNSAT), nunca pela ordem macro que já autorizou o
/// gate. Sem episódio, o monitor **abstém**.
#[derive(Clone, Debug, Default)]
pub struct RgGisoMonitor {
    sources: Vec<(MacroSignature, f32)>,
    transplanted: u64,
    abstained: u64,
    instance_rejected: u64,
    last: Option<GisoDecision>,
}

impl RgGisoMonitor {
    /// Monitor vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Última decisão.
    pub fn last(&self) -> Option<GisoDecision> {
        self.last
    }

    /// Transplantes.
    pub fn transplanted(&self) -> u64 {
        self.transplanted
    }

    /// Abstenções.
    pub fn abstained(&self) -> u64 {
        self.abstained
    }

    /// Abstenções especificamente por falha de verificação na instância.
    pub fn instance_rejected(&self) -> u64 {
        self.instance_rejected
    }

    /// Fontes no banco.
    pub fn sources(&self) -> usize {
        self.sources.len()
    }

    fn nearest(&self, target: &MacroSignature) -> Option<(MacroSignature, f32, f32)> {
        self.sources
            .iter()
            .map(|&(s, order)| (s, order, s.distance(target)))
            .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
    }

    /// Processa uma leitura do RG **sem fórmula de destino**: abstém.
    ///
    /// Contrato do I2.4: a verificação não pode ser a mesma ordem macro que
    /// autorizou o gate. Sem prova independente na instância, não há `Act`.
    pub fn observe(&mut self, obs: &RgObservation) -> GisoDecision {
        self.observe_episode(obs, None, 0)
    }

    /// Processa uma leitura do RG com um episódio opcional de destino.
    ///
    /// Com episódio, a lei é verificada na CNF de destino (`F ∧ ¬lei` UNSAT)
    /// por [`decide_episode`]: autoridade 120, 128 só com duas cadeias
    /// independentes, nunca 255. Sem episódio, abstém: a ordem macro não é
    /// prova.
    pub fn observe_episode(
        &mut self,
        obs: &RgObservation,
        episode: Option<&TransferEpisode>,
        node_cap: usize,
    ) -> GisoDecision {
        let target =
            MacroSignature::from_parts(obs.signature, obs.macro_order, obs.alignment.abs());
        let d = match episode {
            Some(ep) => decide_episode(ep, &[], node_cap),
            None => GisoDecision::Abstain {
                reason: GisoAbstain::InstanceVerification,
                distance: self.nearest(&target).map_or(1.0, |(_, _, d)| d),
            },
        };
        // Domínio observado: serve só para distância/diversidade, não autoriza.
        if obs.macro_order >= RG_ORDER_MIN
            && self.sources.len() < GISO_SOURCE_BANK
            && !self.sources.iter().any(|(s, _)| *s == target)
        {
            self.sources.push((target, obs.macro_order));
        }
        match d {
            GisoDecision::Transplant { .. } => self.transplanted += 1,
            GisoDecision::Abstain {
                reason: GisoAbstain::InstanceVerification,
                ..
            } => {
                self.abstained += 1;
                self.instance_rejected += 1;
            }
            GisoDecision::Abstain { .. } => self.abstained += 1,
        }
        self.last = Some(d);
        d
    }

    /// Resumo de uma linha.
    pub fn summary(&self) -> String {
        let last = match self.last {
            Some(GisoDecision::Transplant {
                authority,
                distance,
                chains,
                ..
            }) => format!("transplant auth={authority} dist={distance:.3} chains={chains}"),
            Some(GisoDecision::Abstain { reason, distance }) => {
                format!("abstain {} dist={distance:.3}", reason.label())
            }
            None => "sem leitura".to_string(),
        };
        format!(
            "giso: transplant={} abstain={} (instancia={}) fontes={} | {last}",
            self.transplanted,
            self.abstained,
            self.instance_rejected,
            self.sources.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uniform(n: usize) -> Vec<i8> {
        vec![1; n]
    }

    /// Blocos de 16 com sinal alternado: os vetores macro não se alinham.
    fn incoherent(n: usize) -> Vec<i8> {
        (0..n)
            .map(|i| if (i / 16) % 2 == 0 { 1 } else { -1 })
            .collect()
    }

    #[test]
    fn observa_a_cada_n_quadros() {
        let mut s = RgShadow::new(3).expect("sombra");
        let st = uniform(RG_MICRO);
        assert!(s.observe(1, &st).is_none());
        assert!(s.observe(2, &st).is_none());
        assert!(s.observe(3, &st).is_some());
        assert!(s.observe(4, &st).is_none());
        assert!(s.observe(6, &st).is_some());
        assert_eq!(s.runs(), 2);
    }

    #[test]
    fn uniforme_cita_e_incoerente_abstem() {
        let mut s = RgShadow::new(1).expect("sombra");
        let up = s.observe(1, &uniform(RG_MICRO)).expect("obs");
        assert_eq!(up.decision, RgDecision::Cite);
        assert!(up.macro_order >= RG_ORDER_MIN);
        let alt = s.observe(2, &incoherent(RG_MICRO)).expect("obs");
        assert_eq!(alt.decision, RgDecision::Abstain);
        assert!(alt.macro_order < RG_ORDER_MIN);
    }

    #[test]
    fn flips_conta_mudanca_de_decisao() {
        let mut s = RgShadow::new(1).expect("sombra");
        s.observe(1, &uniform(RG_MICRO));
        s.observe(2, &incoherent(RG_MICRO));
        s.observe(3, &uniform(RG_MICRO));
        assert!(s.flips >= 2);
    }

    #[test]
    fn deterministico() {
        let run = || {
            let mut s = RgShadow::new(2).expect("sombra");
            for f in 1..=8 {
                s.observe(f, &incoherent(RG_MICRO));
            }
            (
                s.last().map(|o| {
                    (
                        o.frame,
                        o.macro_order,
                        o.signature,
                        o.decision,
                        o.authority,
                    )
                }),
                s.runs(),
                s.flips,
            )
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn assinatura_iso_e_estavel() {
        let mut s = RgShadow::new(1).expect("sombra");
        s.observe(1, &uniform(RG_MICRO));
        let a = s.macro_signature_for_iso(0.5).expect("assinatura");
        let b = s.macro_signature_for_iso(0.5).expect("assinatura");
        assert_eq!(a, b);
    }

    #[test]
    fn sem_leitura_nao_ha_assinatura_iso() {
        let s = RgShadow::new(1).expect("sombra");
        assert!(s.macro_signature_for_iso(0.5).is_none());
    }

    #[test]
    fn custo_amortizado_e_finito() {
        let mut s = RgShadow::new(2).expect("sombra");
        for f in 1..=10 {
            s.observe(f, &uniform(RG_MICRO));
        }
        assert!(s.mean_run_us().is_finite());
        assert!(s.amortized_frame_us().is_finite());
        assert!(s.amortized_frame_us() <= s.mean_run_us() + 1e-9);
    }

    #[test]
    fn nunca_promove_acima_de_120() {
        let mut s = RgShadow::new(1).expect("sombra");
        let o = s.observe(1, &uniform(RG_MICRO)).expect("obs");
        assert!(o.authority <= RG_AUTH_CAP);
        assert!(matches!(o.decision, RgDecision::Cite | RgDecision::Abstain));
    }

    #[test]
    fn estado_de_tamanho_errado_e_ignorado() {
        let mut s = RgShadow::new(1).expect("sombra");
        assert!(s.observe(1, &[1, -1, 1]).is_none());
        assert_eq!(s.runs(), 0);
    }

    #[test]
    fn cadencia_zero_desliga() {
        let mut s = RgShadow::new(0).expect("sombra");
        assert!(s.observe(1, &uniform(RG_MICRO)).is_none());
    }

    #[test]
    fn giso_sem_formula_abstem_e_conta() {
        let mut m = RgGisoMonitor::new();
        let mut s = RgShadow::new(1).expect("sombra");
        for f in 1..=6 {
            let o = s.observe(f, &uniform(RG_MICRO)).expect("obs");
            let d = m.observe(&o);
            assert!(!d.transplanted(), "sem CNF de destino não transplanta");
            assert_eq!(d.authority(), 0);
        }
        assert_eq!(m.transplanted(), 0);
        assert_eq!(m.abstained(), 6);
        assert_eq!(m.instance_rejected(), 6);
        // O banco de domínios observados continua limitado e sem autoridade.
        assert!(m.sources() >= 1);
    }

    #[test]
    fn giso_com_episodio_transplanta_em_120() {
        use crate::core::logic_pipeline::Clause3;

        let law = crate::core::law_acceptance::LawCandidate {
            held_out_err: 0.01,
            active_terms: 2,
            samples: 128,
            residual: 0.02,
        };
        let ep = TransferEpisode {
            source: MacroSignature::from_parts([1, 0, 0, 0], 0.98, 0.0),
            target: MacroSignature::from_parts([1, 0, 0, 0], 0.98, 0.0),
            law,
            terms: vec![(0, 1.0), (1, 1.0)],
            rhs: 1,
            // x0 ∧ ¬x1 implica x0 + x1 = 1.
            target_clauses: vec![Clause3::new2(0, 1, 0, 1), Clause3::new2(1, -1, 1, -1)],
            n: 2,
        };
        let mut m = RgGisoMonitor::new();
        let d = m.observe_episode(&obs_with(1, 0.98), Some(&ep), 20_000);
        assert_eq!(d.authority(), 120);
        assert_eq!(m.transplanted(), 1);

        // Invariante não implicada pela CNF: abstém, nunca transplanta.
        let bad = TransferEpisode {
            rhs: 1,
            // x0 ∧ x1: o único modelo viola x0 + x1 = 1.
            target_clauses: vec![Clause3::new2(0, 1, 0, 1), Clause3::new2(1, 1, 1, 1)],
            ..ep
        };
        let d = m.observe_episode(&obs_with(1, 0.98), Some(&bad), 20_000);
        assert!(!d.transplanted());
        assert_eq!(m.instance_rejected(), 1);
    }

    #[test]
    fn cbf_aceita_dentro_do_orcamento_e_reprova_acima() {
        let mut c = RgCbf::new().expect("cbf");
        assert!(c.observe(50.0));
        assert!(!c.observe(150.0));
        assert!(c.observe(100.0));
        assert_eq!(c.samples(), 3);
        assert_eq!(c.violations(), 1);
        assert!((c.max_us() - 150.0).abs() < 1e-9);
    }

    #[test]
    fn cbf_custo_negativo_e_tratado_como_zero() {
        let mut c = RgCbf::new().expect("cbf");
        assert!(c.observe(-5.0));
        assert_eq!(c.max_us(), 0.0);
    }

    fn obs_with(sig_word: u16, order: f32) -> RgObservation {
        RgObservation {
            frame: 1,
            macro_order: order,
            alignment: 0.0,
            signature: [sig_word, 0, 0, 0],
            decision: RgDecision::Cite,
            authority: RG_AUTH_CAP,
            cost_us: 1.0,
        }
    }

    #[test]
    fn sem_formula_abstem_mesmo_com_ordem_alta() {
        // O contrato novo: ordem macro não é prova de instância.
        let mut m = RgGisoMonitor::new();
        let d = m.observe(&obs_with(1, 0.98));
        assert!(matches!(
            d,
            GisoDecision::Abstain {
                reason: GisoAbstain::InstanceVerification,
                ..
            }
        ));
        assert_eq!(d.authority(), 0);
    }

    #[test]
    fn banco_de_fontes_respeita_o_teto() {
        let mut m = RgGisoMonitor::new();
        for k in 0..10u16 {
            let _ = m.observe(&obs_with(k + 1, 0.9));
        }
        assert_eq!(m.sources(), GISO_SOURCE_BANK);
    }

    #[test]
    fn giso_resumo_e_deterministico() {
        let run = || {
            let mut m = RgGisoMonitor::new();
            let mut s = RgShadow::new(1).expect("sombra");
            for (f, st) in [uniform(RG_MICRO), incoherent(RG_MICRO), uniform(RG_MICRO)]
                .iter()
                .enumerate()
            {
                let o = s.observe(f as u64 + 1, st).expect("obs");
                let _ = m.observe(&o);
            }
            (
                m.transplanted(),
                m.abstained(),
                m.instance_rejected(),
                m.summary(),
            )
        };
        assert_eq!(run(), run());
    }
}
