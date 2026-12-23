//! Consolidação de experiência em leis (`G-LAW → G-ISO → G-MORPH`), em `T2`.
//!
//! O laço de ócio drena episódios de uma [`EpisodeSource`], ajusta uma lei com
//! [`fit_law`], aceita-a pelo critério de [`crate::core::law_acceptance`]
//! (held-out `< 0,04` + MDL em duas partes), mede a assinatura macro
//! (`64 → 16 → 4` com guarda de resíduo) e cristaliza especialistas recorrentes.
//!
//! Regras de autoridade:
//! * toda `Claim` nasce com `authority <= 120` ([`CONSOLIDATION_AUTH_CAP`]);
//! * lei nova compatível refina a janela; incompatível gera
//!   `Claim { relation: "contradicts" }` e **nunca** sobrescreve (sem LWW);
//! * o worker não devolve `Act`: a promoção é do HITL/certificado.

use std::collections::BTreeMap;

use crate::core::certificate::Provenance;
use crate::core::iso_transfer::MacroSignature;
use crate::core::knowledge_bridge_f1::ScopeId;
use crate::json::Json;
use crate::knowledge::sgdb::{SgdbClient, Transport};

use super::law_distill::fit_law;
use super::vertical::{
    ascend_guarded, law_phase_vector, Ascent, SpecialistRegistry, SPECIALIST_DIM,
};
use super::{Claim, ExpertId};

/// Passo de integração dos episódios.
pub const CONSOLIDATION_DT: f32 = 0.1;
/// Teto de autoridade de qualquer claim do worker.
pub const CONSOLIDATION_AUTH_CAP: u8 = 120;
/// Episódios mínimos para ajustar uma lei.
pub const CONSOLIDATION_MIN_SAMPLES: usize = 180;

/// Episódio de experiência.
#[derive(Clone, Debug, PartialEq)]
pub struct Episode {
    /// Família/domínio de origem (não entra na assinatura de transferência).
    pub family: u16,
    /// Trajetória `[x, v]`.
    pub series: Vec<[f32; 2]>,
    /// Surpresa que justificou reter o episódio (`0..=1`).
    pub surprise: f32,
    /// Chave de fase da tarefa que originou o episódio (auto-semeadura do
    /// `SleepCycle`). `None` para episódios vindos de texto externo.
    pub origin_key: Option<[f32; crate::quasi_qi::m5_dense::SHOP_DIM]>,
}

/// Fonte de episódios (SGDB, outbox ou fixture de gate).
pub trait EpisodeSource {
    /// Drena até `max` episódios para `out`; devolve quantos entrou.
    fn drain(&mut self, max: usize, out: &mut Vec<Episode>) -> usize;
}

/// Episódios em memória (gate e replay).
#[derive(Debug, Default)]
pub struct FixtureEpisodeSource {
    episodes: Vec<Episode>,
    pos: usize,
}

impl FixtureEpisodeSource {
    /// Fonte a partir de uma lista.
    pub fn new(episodes: Vec<Episode>) -> Self {
        Self { episodes, pos: 0 }
    }
}

impl EpisodeSource for FixtureEpisodeSource {
    fn drain(&mut self, max: usize, out: &mut Vec<Episode>) -> usize {
        let end = (self.pos + max).min(self.episodes.len());
        out.extend_from_slice(&self.episodes[self.pos..end]);
        let n = end - self.pos;
        self.pos = end;
        n
    }
}

/// Lê episódios textuais do `neural-sgdb` no escopo dado.
///
/// O texto de cada memória é um JSON `{"family":N,"surprise":F,"series":[[x,v],…]}`.
#[derive(Debug)]
pub struct SgdbEpisodeSource<T: Transport> {
    client: SgdbClient<T>,
    scope: ScopeId,
    query: String,
    k: usize,
}

impl<T: Transport> SgdbEpisodeSource<T> {
    /// Fonte sobre um cliente já aberto.
    pub fn new(client: SgdbClient<T>, scope: ScopeId, query: impl Into<String>, k: usize) -> Self {
        Self {
            client,
            scope,
            query: query.into(),
            k: k.max(1),
        }
    }
}

/// Decodifica um episódio do texto JSON do SGDB.
pub fn parse_episode(text: &str) -> Option<Episode> {
    let doc = Json::parse(text).ok()?;
    let family = doc.get("family")?.as_u64()? as u16;
    let surprise = doc.get("surprise").and_then(Json::as_f64).unwrap_or(0.0) as f32;
    let series = doc.get("series")?.as_arr()?;
    let mut points = Vec::with_capacity(series.len());
    for point in series {
        let pair = point.as_arr()?;
        points.push([
            pair.first()?.as_f64()? as f32,
            pair.get(1)?.as_f64()? as f32,
        ]);
    }
    if points.is_empty() {
        return None;
    }
    Some(Episode {
        family,
        series: points,
        surprise,
        origin_key: None,
    })
}

impl<T: Transport> EpisodeSource for SgdbEpisodeSource<T> {
    fn drain(&mut self, max: usize, out: &mut Vec<Episode>) -> usize {
        let hits = match self
            .client
            .recall_text(self.scope, &self.query, max.min(self.k))
        {
            Ok(hits) => hits,
            Err(_) => return 0,
        };
        let mut n = 0;
        for hit in hits {
            if let Some(ep) = parse_episode(&hit.text) {
                out.push(ep);
                n += 1;
            }
        }
        n
    }
}

/// Lei consolidada de uma família.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FamilyLaw {
    /// Janela de acoplamento aceita.
    pub window: (f32, f32),
    /// Assinatura macro do último ajuste aceito.
    pub signature: Option<MacroSignature>,
    /// Autoridade da lei (nunca acima de 120).
    pub authority: u8,
    /// Ajustes compatíveis acumulados.
    pub accepted: u32,
    /// Conflitos estruturais registrados.
    pub contradicts: u32,
}

/// Relatório de uma passada do worker.
#[derive(Clone, Debug, Default)]
pub struct ConsolidationReport {
    /// Episódios drenados.
    pub episodes: usize,
    /// Leis aceitas/refinadas.
    pub accepted: usize,
    /// Leis recusadas por held-out/MDL.
    pub rejected: usize,
    /// Conflitos que geraram `contradicts`.
    pub contradictions: usize,
    /// Especialistas registrados nesta passada.
    pub specialists: usize,
    /// Claims emitidas (`accepted`/`contradicts`).
    pub claims: Vec<Claim>,
}

/// Worker de consolidação (estado entre passadas).
#[derive(Debug, Default)]
pub struct ConsolidationWorker {
    families: BTreeMap<u16, FamilyLaw>,
    registry: SpecialistRegistry,
    rounds: u64,
    /// Consumo do ganho Fast-J do registry (opt-in default-off; GI-03).
    fast_j_enabled: bool,
}

fn hex(digest: &[u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Padrão de fase de 64 dims derivado da assinatura macro.
fn specialist_pattern(signature: &MacroSignature) -> [f32; SPECIALIST_DIM] {
    let words = signature.sig;
    std::array::from_fn(|i| {
        let w = u32::from(words[i % 4]).wrapping_mul((i as u32).wrapping_add(1) | 1);
        (w % 65_536) as f32 / 65_536.0 * std::f32::consts::TAU
    })
}

/// Aplica o ganho Fast-J do registry à fase da lei (GI-03, opt-in).
///
/// `enabled=false` ou sem especialista ativo ⇒ identidade (a fase fica intacta).
fn apply_fast_j_gain(
    registry: &SpecialistRegistry,
    phase: &mut [f32; SPECIALIST_DIM],
    enabled: bool,
) {
    if !enabled {
        return;
    }
    let mut gain = [1.0f32; SPECIALIST_DIM];
    registry.fast_j_gain_into(&mut gain);
    for (p, g) in phase.iter_mut().zip(gain.iter()) {
        *p *= *g;
    }
}

impl ConsolidationWorker {
    /// Worker vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Passadas executadas.
    pub fn rounds(&self) -> u64 {
        self.rounds
    }

    /// Janela consolidada de uma família.
    pub fn window(&self, family: u16) -> Option<(f32, f32)> {
        self.families.get(&family).map(|f| f.window)
    }

    /// Lei consolidada de uma família.
    pub fn law(&self, family: u16) -> Option<&FamilyLaw> {
        self.families.get(&family)
    }

    /// Especialistas cristalizados.
    pub fn specialists(&self) -> usize {
        self.registry.len()
    }

    /// Registro de especialistas (leitura).
    pub fn registry(&self) -> &SpecialistRegistry {
        &self.registry
    }

    /// Habilita o consumo do ganho Fast-J do registry (default-off; GI-03).
    pub fn set_fast_j_enabled(&mut self, enabled: bool) {
        self.fast_j_enabled = enabled;
    }

    /// Ganho Fast-J do registry está habilitado?
    pub fn fast_j_enabled(&self) -> bool {
        self.fast_j_enabled
    }

    /// Executa uma passada: drena, destila, aceita, transfere e cristaliza.
    pub fn run_once(&mut self, source: &mut dyn EpisodeSource, max: usize) -> ConsolidationReport {
        let mut episodes = Vec::with_capacity(max);
        source.drain(max, &mut episodes);
        let mut report = ConsolidationReport {
            episodes: episodes.len(),
            ..ConsolidationReport::default()
        };
        for ep in &episodes {
            if ep.series.len() < CONSOLIDATION_MIN_SAMPLES {
                report.rejected += 1;
                continue;
            }
            let (train, held) = ep.series.split_at(ep.series.len() * 3 / 4);
            let Some(law) = fit_law(train, held, CONSOLIDATION_DT) else {
                report.rejected += 1;
                continue;
            };
            if law.candidate.accept().is_err() {
                report.rejected += 1;
                continue;
            }
            let Some((_, coef)) = law.terms.iter().find(|(idx, _)| *idx == 11) else {
                report.rejected += 1;
                continue;
            };
            let estimate = -(*coef) as f32;
            let window = (estimate * 0.9, estimate * 1.1);
            let mut phase = law_phase_vector(&law.terms);
            apply_fast_j_gain(&self.registry, &mut phase, self.fast_j_enabled);
            let signature = match ascend_guarded(&phase, 0.5) {
                Ok(Ascent::Reached { signature }) => Some(signature),
                _ => None,
            };
            let confidence = (1.0 - law.candidate.residual.clamp(0.0, 1.0)) as f32;
            match self.families.get_mut(&ep.family) {
                None => {
                    self.families.insert(
                        ep.family,
                        FamilyLaw {
                            window,
                            signature,
                            authority: CONSOLIDATION_AUTH_CAP,
                            accepted: 1,
                            contradicts: 0,
                        },
                    );
                    report.accepted += 1;
                    report.claims.push(Claim::new(
                        "law",
                        "accepted",
                        hex(&law.identity),
                        confidence,
                        CONSOLIDATION_AUTH_CAP,
                        ExpertId::Logic,
                        Provenance::Inferred,
                    ));
                }
                Some(f) => {
                    let compatible = window.0 <= f.window.1 && window.1 >= f.window.0;
                    if compatible {
                        f.window = (f.window.0.min(window.0), f.window.1.max(window.1));
                        f.accepted = f.accepted.saturating_add(1);
                        if let Some(sig) = signature {
                            f.signature = Some(sig);
                        }
                        report.accepted += 1;
                        // Recorrência: a segunda lei compatível cristaliza o
                        // especialista da família (capacidade fixa de 16).
                        if f.accepted >= 2 {
                            if let Some(sig) = f.signature {
                                let pattern = specialist_pattern(&sig);
                                if let Some(idx) = self.registry.register(&pattern) {
                                    let _ = self.registry.activate(idx);
                                    report.specialists += 1;
                                }
                            }
                        }
                    } else {
                        // Conflito: contradiz explicitamente e NÃO sobrescreve.
                        f.contradicts = f.contradicts.saturating_add(1);
                        report.contradictions += 1;
                        report.claims.push(Claim::new(
                            "law",
                            "contradicts",
                            hex(&law.identity),
                            confidence,
                            CONSOLIDATION_AUTH_CAP,
                            ExpertId::Logic,
                            Provenance::Inferred,
                        ));
                    }
                }
            }
        }
        self.rounds = self.rounds.wrapping_add(1);
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trajectory(omega2: f32, damping: f32, n: usize) -> Vec<[f32; 2]> {
        let dt = CONSOLIDATION_DT;
        let (mut x, mut v) = (0.7f32, 0.0f32);
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push([x, v]);
            let nx = x + v * dt;
            let nv = v - omega2 * x * dt - damping * v * dt;
            x = nx;
            v = nv;
        }
        out
    }

    fn episode(family: u16, omega2: f32) -> Episode {
        Episode {
            family,
            series: trajectory(omega2, 0.0, 220),
            surprise: 0.9,
            origin_key: None,
        }
    }

    #[test]
    fn fast_j_gain_identidade_quando_off_ou_sem_ativo() {
        let phase = [1.0f32; SPECIALIST_DIM];
        // Sem especialista ativo: identidade mesmo habilitado.
        let mut reg = SpecialistRegistry::new();
        let mut out = phase;
        apply_fast_j_gain(&reg, &mut out, true);
        assert_eq!(out, phase);
        // Ativo 0 mas desabilitado: identidade.
        let pat = [0.3f32; SPECIALIST_DIM];
        assert_eq!(reg.register(&pat), Some(0));
        assert!(reg.activate(0));
        let mut out = phase;
        apply_fast_j_gain(&reg, &mut out, false);
        assert_eq!(out, phase);
        // Habilitado com ativo 0: bloco 0..4 = 1,5; demais = 0,5.
        let mut out = phase;
        apply_fast_j_gain(&reg, &mut out, true);
        assert_eq!(&out[0..4], &[1.5, 1.5, 1.5, 1.5]);
        assert!(out[4..].iter().all(|v| *v == 0.5));
    }

    #[test]
    fn fast_j_on_off_mesma_stream_guardrail_e_efeito() {
        let run_stream = |enabled: bool| {
            let mut worker = ConsolidationWorker::new();
            worker.set_fast_j_enabled(enabled);
            let (mut accepted, mut contradicts) = (0usize, 0usize);
            for _ in 0..3 {
                let mut source = FixtureEpisodeSource::new(vec![episode(0, 0.20)]);
                let report = worker.run_once(&mut source, 1);
                accepted += report.accepted;
                contradicts += report.contradictions;
            }
            (worker, accepted, contradicts)
        };
        let (off, acc_off, con_off) = run_stream(false);
        let (on, acc_on, con_on) = run_stream(true);
        assert_eq!(acc_off, 3, "fixture: 3 episodios aceitos");
        assert_eq!(acc_on, acc_off, "guardrail F2: accepted inalterado");
        assert_eq!(con_on, con_off, "guardrail F2: contradicts inalterado");
        assert!(off.specialists() >= 1, "fixture: especialista cristalizado");
        let sig_off = off.law(0).and_then(|l| l.signature);
        let sig_on = on.law(0).and_then(|l| l.signature);
        let pat_off = off.registry().pattern(0).map(|p| p.to_vec());
        let pat_on = on.registry().pattern(0).map(|p| p.to_vec());
        // F1: efeito observavel = assinatura, padrao cristalizado ou contagem de
        // especialistas difere (o guardrail F2 cobre apenas accepted/contradicts).
        assert!(
            sig_on != sig_off || pat_on != pat_off || on.specialists() != off.specialists(),
            "F1: ganho ON sem efeito observavel"
        );
    }

    #[test]
    fn parse_episode_le_o_contrato_json() {
        let ep = parse_episode(r#"{"family":3,"surprise":0.8,"series":[[0.1,0.2],[0.3,0.4]]}"#)
            .expect("episodio");
        assert_eq!(ep.family, 3);
        assert_eq!(ep.series.len(), 2);
        assert!(parse_episode("texto livre").is_none());
    }
}
