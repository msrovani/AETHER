//! Fio 3 — **espinha cognitiva ponta a ponta**:
//! `G-ABD → G-LAW → G-ISO → G-MORPH → T-MOE → ATMS-lite`.
//!
//! O que existia antes deste módulo era uma cadeia de vizinhos de gate:
//! `abd.rs`, `law_acceptance.rs`, `iso_transfer.rs`, `morph_crystallize.rs`,
//! `provenance.rs` e `retraction.rs` tinham APIs prontas, mas **nenhum código
//! de produção as encadeava**. Este módulo é o fio único, com as regras da
//! diretriz Onda 3:
//!
//! 1. **G-ABD** — a sonda da abstenção entra sanitizada (`Observed`, autoridade
//!    `≤ 120` — [`ABD_PROBE_AUTH_CAP`]) e **nunca** prescreve `Act`.
//! 2. **G-LAW** — episódios acumulados viram lei só com `held_out_err < 0.04`
//!    ([`LAW_HELD_OUT_MAX_ERR`]) e MDL duas partes contra `aether-law-desc/1`;
//!    conflito com lei existente é [`LawMerge::Contradicts`] (**sem LWW**), com
//!    escalada HITL quando a lei existente é `≥ 200`.
//! 3. **G-ISO** — a lei aceita transpõe por assinatura macro para escopos
//!    distintos **em quarentena** (`96..=120`, `Provenance::Transplanted`),
//!    sujeita ao mesmo crivo MDL.
//! 4. **G-MORPH** — bacia estabilizada grava em `ComplexPhaseMemory::imprint`
//!    respeitando o piso `0.15` ([`MIN_DENSITY_FLOOR`], sem tocar
//!    `homeostatic_density`) e registra o especialista na tomada `T-MOE`.
//! 5. **ATMS-lite** — promoção para `AUTHORITY_CORROBORATED = 128` acontece
//!    **exclusivamente** via [`provenance::corroborate`] com `≥ 2` cadeias
//!    disjuntas; invalidação axiomática aciona [`retraction::RetractionLedger`]
//!    **localmente ao `ScopeId`**.
//!
//! Nada aqui roda no quadro de 60 Hz: é camada `T2` (drenagem/agente).

use crate::agent::abd::{sanitize_probe_claim, ABD_PROBE_AUTH_CAP};
use crate::agent::identity::claim_digest;
use crate::agent::provenance::{corroborate, Witness, MIN_INDEPENDENT_CHAINS};
use crate::agent::retraction::{Retraction, RetractionLedger};
use crate::agent::{Action, Claim, ExpertId};
use crate::core::certificate::Provenance;
use crate::core::iso_transfer::{transfer, IsoOutcome, MacroSignature};
use crate::core::knowledge_bridge_f1::ScopeId;
use crate::core::law_acceptance::{
    law_authority, law_identity_digest, on_conflict, LawCandidate, LawMerge,
};

#[cfg(feature = "m7")]
use crate::core::morph_crystallize::{crystallize_basin, Crystallized};

/// Especialistas `T-MOE` registrados no teto do barramento.
pub const T_MOE_EXPERTS_CAP: usize = 64;

/// Episódio consolidado de drenagem — a entrada da espinha.
#[derive(Clone, Debug)]
pub struct Episode {
    /// Escopo (organismo/run/app) do episódio.
    pub scope: ScopeId,
    /// Entidade investigada.
    pub subject: String,
    /// Relação investigada.
    pub relation: String,
    /// Valor observado pela sonda (G-ABD).
    pub value: String,
    /// Confiança da sonda (`0..=1`).
    pub confidence: f32,
    /// Metrologia da lei destilada dos episódios (G-LAW).
    pub law: LawCandidate,
    /// Termos ativos `(índice, coeficiente)` da lei.
    pub terms: Vec<(u8, f64)>,
    /// Assinatura macro de origem (G-ISO).
    pub source: MacroSignature,
    /// Assinatura macro de destino (G-ISO).
    pub target: MacroSignature,
    /// Testemunha de sonda (cadeia 1 de corroboração).
    pub probe_witness: Witness,
    /// Testemunha de inferência independente (cadeia 2).
    pub infer_witness: Witness,
}

/// Entrada de morfogênese (G-MORPH) — só quando há campo/memória vivos.
#[cfg(feature = "m7")]
pub struct MorphInput<'a> {
    /// Campo morfogênico com bacia nascente detectada.
    pub field: &'a crate::morphogenesis::MorphogeneticField,
    /// Memória de fase que receberá o imprint.
    pub memory: &'a mut crate::phase_memory::ComplexPhaseMemory,
    /// Fases do padrão (mesma dimensão da memória).
    pub phases: &'a [f32],
    /// Coerência local (`>= 0.60` cristaliza).
    pub coherence: f32,
    /// Passadas de relaxação do imprint.
    pub cycles: usize,
}

// Os donos (`MorphogeneticField`/`ComplexPhaseMemory`) não são `Debug`:
// o rastro de auditoria da espinha é o `BackboneReport`, não o input.
#[cfg(feature = "m7")]
impl std::fmt::Debug for MorphInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MorphInput")
            .field("phases_len", &self.phases.len())
            .field("coherence", &self.coherence)
            .field("cycles", &self.cycles)
            .finish()
    }
}

/// Relatório da espinha para um episódio (auditoria do gate).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BackboneReport {
    /// G-ABD: sonda sanitizada e sem `Act`.
    pub probe_ok: bool,
    /// G-LAW: lei aceita (held-out + MDL) e gravada.
    pub law_accepted: bool,
    /// G-LAW: conflito com lei existente (`contradicts`, sem sobrescrita).
    pub law_contradicts: bool,
    /// G-LAW: escalada HITL (lei existente `≥ 200`).
    pub hitl_needed: bool,
    /// G-ISO: resultado da transposição (`None` sem lei aceita).
    pub iso: Option<IsoOutcome>,
    /// G-MORPH: bacia cristalizada (quando houve entrada de morfogênese).
    #[cfg(feature = "m7")]
    pub crystallized: Option<Crystallized>,
    /// ATMS: corroboração (`128` só com `≥ 2` cadeias disjuntas).
    pub corroboration: Option<crate::agent::provenance::Corroboration>,
    /// ATMS: retração aplicada neste episódio (quando chamada).
    pub retraction: Option<Retraction>,
    /// Digest da crença corroborada (ou da lei, sem corroboração).
    pub digest: Option<[u8; 32]>,
    /// Autoridade final da crença na espinha.
    pub authority: u8,
}

impl BackboneReport {
    /// A espinha produziu crença utilizável (lei gravada, sem escalada).
    pub fn ok(&self) -> bool {
        self.probe_ok && (self.law_accepted || self.law_contradicts) && !self.hitl_needed
    }
}

/// Métricas acumuladas da espinha (não-gameáveis: contadores, não taxas).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackboneMetrics {
    /// Episódios absorvidos.
    pub episodes: u64,
    /// Leis aceitas e gravadas.
    pub laws_accepted: u64,
    /// Conflitos `contradicts` registrados (sem sobrescrita).
    pub contradicts: u64,
    /// Transposições G-ISO bem-sucedidas.
    pub transplants: u64,
    /// Bacias cristalizadas (G-MORPH).
    pub crystallized: u64,
    /// Crenças promovidas a `128`.
    pub corroborated: u64,
    /// Escaladas HITL (só humano resolve).
    pub hitl: u64,
    /// Crenças retratadas (ATMS, transitivo, local ao escopo).
    pub retracted: u64,
}

/// Coordenador da espinha cognitiva (camada `T2`).
#[derive(Clone, Debug, Default)]
pub struct CognitiveBackbone {
    ledger: RetractionLedger,
    /// `(digest da lei, autoridade)` gravadas, para conflito tipado.
    laws: Vec<([u8; 32], u8)>,
    /// Grupo `(sujeito, relação)` de cada lei gravada (conflito por chave).
    law_subject: std::collections::HashMap<[u8; 32], (String, String)>,
    /// Especialistas `T-MOE` registrados (rótulos, teto fixo).
    moe_experts: Vec<String>,
    metrics: BackboneMetrics,
}

impl CognitiveBackbone {
    /// Espinha vazia.
    pub fn new() -> Self {
        Self::default()
    }

    /// Métricas acumuladas.
    pub fn metrics(&self) -> BackboneMetrics {
        self.metrics
    }

    /// Especialistas `T-MOE` registrados.
    pub fn moe_experts(&self) -> &[String] {
        &self.moe_experts
    }

    /// Ledger de retração (ATMS-lite) — para auditoria e `retract`.
    pub fn ledger(&self) -> &RetractionLedger {
        &self.ledger
    }

    /// Ledger mutável (registro manual de crenças externas à espinha).
    pub fn ledger_mut(&mut self) -> &mut RetractionLedger {
        &mut self.ledger
    }

    /// Invalidação axiomática **local ao escopo** (ATMS-lite).
    pub fn retract(&mut self, scope: ScopeId, axiom: &[u8; 32]) -> Retraction {
        let r = self.ledger.retract(scope, axiom);
        self.metrics.retracted += r.retracted as u64;
        r
    }

    /// Absorve um episódio da drenagem `T1`/`T2`, atravessando a espinha.
    ///
    /// Cada etapa é **fail-closed**: a sonda que vier com autoridade acima do
    /// teto é rebaixada; a lei ruim **não** é gravada; o transplante em domínio
    /// distante **abstém**; a promoção a `128` exige cadeias disjuntas reais.
    pub fn absorb_episode(
        &mut self,
        ep: &Episode,
        #[cfg(feature = "m7")] morph: Option<MorphInput<'_>>,
    ) -> BackboneReport {
        self.metrics.episodes += 1;
        let mut report = BackboneReport::default();

        // --- 1. G-ABD: sonda sanitizada, nunca `Act` -------------------------
        let mut probe = Claim::new(
            ep.subject.clone(),
            ep.relation.clone(),
            ep.value.clone(),
            ep.confidence,
            ABD_PROBE_AUTH_CAP,
            ExpertId::Memory,
            Provenance::Observed,
        );
        sanitize_probe_claim(&mut probe, ABD_PROBE_AUTH_CAP);
        let probe_ok =
            probe.authority <= ABD_PROBE_AUTH_CAP && probe.provenance == Provenance::Observed;
        report.probe_ok = probe_ok;
        if !probe_ok {
            return report;
        }
        report.authority = probe.authority;

        // --- 2. G-LAW: held-out + MDL, conflito tipado sem LWW ---------------
        let law_digest = law_identity_digest(&ep.terms, ep.law.samples);
        match ep.law.accept() {
            Ok(()) => {
                // Conflito: mesma (sujeito, relação) com digest diferente.
                let existing = self.laws.iter().find_map(|(d, a)| {
                    (self
                        .law_subject
                        .get(d)
                        .map(|k| *k == (group(&ep.subject, &ep.relation)))
                        .unwrap_or(false))
                    .then_some(*a)
                });
                if let Some(existing_auth) = existing {
                    self.metrics.contradicts += 1;
                    report.law_contradicts = true;
                    match on_conflict(existing_auth) {
                        LawMerge::Contradicts {
                            escalate_hitl: true,
                        } => {
                            report.hitl_needed = true;
                            self.metrics.hitl += 1;
                            return report; // só humano resolve; nada sobrescrito
                        }
                        _ => {
                            // Contradição registrada; lei nova entra com teto 120
                            // e o chamador decide citar/abster (coherence.rs).
                        }
                    }
                }
                let auth = law_authority(ABD_PROBE_AUTH_CAP);
                let probe_digest = claim_digest(&probe);
                if self.ledger.insert(
                    law_digest,
                    ep.scope,
                    Provenance::Inferred,
                    auth,
                    vec![probe_digest],
                ) {
                    self.laws.push((law_digest, auth));
                    self.law_subject
                        .insert(law_digest, group(&ep.subject, &ep.relation));
                    report.law_accepted = true;
                    report.digest = Some(law_digest);
                    report.authority = auth;
                    self.metrics.laws_accepted += 1;
                }
            }
            Err(_) => {
                // Lei recusada: nenhum estado muda (fail-closed).
                return report;
            }
        }

        // --- 3. G-ISO: transposição por assinatura macro ---------------------
        let iso = transfer(&ep.source, &ep.target, &ep.law, &ep.terms);
        if let IsoOutcome::Transplanted {
            digest, authority, ..
        } = &iso
        {
            self.metrics.transplants += 1;
            let law_digest = report.digest.expect("lei gravada acima");
            if self.ledger.insert(
                *digest,
                ep.scope,
                Provenance::Inferred,
                (*authority).min(ABD_PROBE_AUTH_CAP),
                vec![law_digest],
            ) {
                report.authority = report.authority.max(*authority);
            }
        }
        report.iso = Some(iso);

        // --- 4. G-MORPH: cristalização de bacia nascente ----------------------
        #[cfg(feature = "m7")]
        if let Some(m) = morph {
            match crystallize_basin(m.field, m.memory, m.phases, m.coherence, m.cycles) {
                Ok(c) => {
                    self.metrics.crystallized += 1;
                    report.crystallized = Some(c);
                    // T-MOE: registra o especialista da bacia (teto fixo).
                    if self.moe_experts.len() < T_MOE_EXPERTS_CAP
                        && !self.moe_experts.iter().any(|e| e == &ep.subject)
                    {
                        self.moe_experts.push(ep.subject.clone());
                    }
                }
                Err(_) => {
                    // Recusa honesta das guardas: nenhum imprint acontece.
                }
            }
        }

        // --- 5. ATMS-lite: corroboração com cadeias disjuntas -----------------
        if ep.probe_witness.chain != ep.infer_witness.chain {
            let cor = corroborate(
                report.authority,
                &[
                    ep.probe_witness,
                    ep.infer_witness.with_authority(report.authority),
                ],
            );
            if cor.chains >= MIN_INDEPENDENT_CHAINS && cor.promoted() {
                self.metrics.corroborated += 1;
                report.authority = cor.authority;
            }
            report.corroboration = Some(cor);
        }
        report
    }

    /// Estado JSON resumido (borda/diagnóstico; sem segredo).
    pub fn status_json(&self) -> crate::json::Json {
        let m = &self.metrics;
        let n = |v: u64| crate::json::Json::num(v as f64);
        crate::json::Json::obj([
            ("episodes", n(m.episodes)),
            ("laws_accepted", n(m.laws_accepted)),
            ("contradicts", n(m.contradicts)),
            ("transplants", n(m.transplants)),
            ("crystallized", n(m.crystallized)),
            ("corroborated", n(m.corroborated)),
            ("hitl", n(m.hitl)),
            ("retracted", n(m.retracted)),
            (
                "moe_experts",
                crate::json::Json::num(f64::from(self.moe_experts.len() as u32)),
            ),
        ])
    }
}

/// Chave de grupo `(sujeito, relação)` normalizada (mesma de `Claim::group`).
fn group(subject: &str, relation: &str) -> (String, String) {
    (
        subject.trim().to_lowercase(),
        relation.trim().to_lowercase(),
    )
}

/// Referência estável da ação da espinha (a sonda nunca prescreve `Act`).
#[must_use]
pub fn probe_never_acts(claim: &Claim) -> bool {
    crate::agent::abd::probe_action(claim) != Action::Act
}
