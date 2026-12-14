//! `AetherDecisionPort` — o port real por trás de `POST /v1/aether/decision`.
//!
//! Até aqui a rota rodava `StubPort`: abstenção honesta, mas inútil como
//! tomada. Este port fecha o acoplamento sem inventar um segundo decisor — ele
//! **compõe** peças que já existem e são testadas uma a uma:
//!
//! | Etapa | Fonte da verdade |
//! |---|---|
//! | eixo `Act \| Cite \| Propose \| Abstain` | [`crate::core::verdict::derive`] |
//! | postura (e o veto de identidade) | [`SystemPosture::derive`] sobre S0 80 B + frame 32 B |
//! | latch de degradação (`gate`) | [`DegradationLatch`] |
//! | autoridade efetiva (≥ 2 cadeias para 128) | [`crate::agent::provenance`] |
//! | capacidades | [`CapGate`] — resolvidas do sujeito, nunca do corpo |
//! | digest auditável | [`CanonicalHasher`] (`aether.decision/2`) |
//!
//! # Autoridade: evidência ≠ permissão
//!
//! O corpo do request declara a autoridade **da evidência** (o que o
//! certificado sustenta). A permissão do chamador vem do servidor: token válido
//! vira [`AUTH_QUARANTINE`], o segredo HITL (`x-aether-hitl`) vira
//! [`AUTH_HITL`]. Nenhum campo do corpo concede `cap_mask` — quem resolve
//! capacidade é o [`CapGate`], como manda a doutrina da Tomada 1.
//!
//! # Dois tetos que o `derive` sozinho não cobre
//!
//! 1. **Efeito irreversível**: `derive` libera `Act` em 200 mesmo para efeito
//!    irreversível; a regra dura é `authority == 255` (`risk_policy`,
//!    `CapGate`). Este port rebaixa para `Propose`/`needs_hitl` — nunca `Act`.
//! 2. **128 sem corroboração**: autoridade `128` declarada com menos de
//!    [`MIN_INDEPENDENT_CHAINS`] cadeias distintas cai para `120` (quarentena)
//!    antes de qualquer veredito.
//! 3. **255 no corpo**: `255` é canal humano (`x-aether-hitl`); sem o segredo
//!    do servidor a autoridade efetiva para em `200`, então irreversível fica
//!    em `Propose`/`needs_hitl`.
//!
//! # Formato por pergunta
//!
//! `questions` continua sendo o objeto do contrato `decision/1`; cada valor
//! aceita os campos abaixo (todos opcionais; tipo errado cai no default
//! **conservador**, nunca em erro):
//!
//! ```json
//! {
//!   "subject": "Brasil",
//!   "relation": "capital",
//!   "intent": "action",              // query (default) | action
//!   "effect": "reversible",          // reversible (default) | irreversible
//!   "authority": 200,                // autoridade DA EVIDÊNCIA (default 0)
//!   "cert_digest": "<sha256 hex>",   // presença = há certificado
//!   "certified": true,               // override explícito da presença
//!   "evidence_chains": 2,            // cadeias independentes (default 1 com cert)
//!   "evidence_chains": [             // ou identidades das cadeias: dedup por raiz
//!     {"root": 7, "source": 0},
//!     {"root": 8, "source": 2}
//!   ],
//!   "violations": 0,
//!   "self_field_err": 0.02,
//!   "signal": "contradiction"        // none | contradiction | self_error | cert_gap
//! }
//! ```
//!
//! `signal` é o único campo que **mexe** no latch: três requests com sinal
//! travam o processo (só `reset_degradation` + HITL reabre). Sem `signal` o
//! latch é apenas consultado.
//!
//! O `cert_digest` devolvido não é o do cliente: é o digest canônico da decisão
//! (receita documentada em [`decision_digest`]) — o cliente reproduz o hash e
//! confere que a decisão não mudou no caminho.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use aether_decision::{
    AetherDecision, Answer, DecisionError, DecisionMeta, DecisionPort, DecisionRequest,
    DecisionResponse,
};
use serde_json::Value;

use crate::agent::degradation::{DegradationLatch, DegradationSignal, Mode};
use crate::agent::identity::{chain_digest, NO_ROOT};
use crate::agent::provenance::MIN_INDEPENDENT_CHAINS;
use crate::agent::Action;
use crate::core::canonical::{digest_hex, CanonicalHasher};
use crate::core::certificate::Provenance;
use crate::core::knowledge_bridge_f1::ScopeId;
use crate::core::capgate::{
    CapGate, Effect, Subject, AUTH_CORROBORATED, AUTH_HITL, AUTH_QUARANTINE, AUTH_TETHERED,
    AUTH_VERIFIED,
};
use crate::core::system_posture::SystemPosture;
use crate::core::verdict::{
    derive as verdict_derive, Intent, Verdict, VerdictInput, VerdictReason,
};

/// Identificador do motor no `meta.engine` (contrato estável).
pub const ENGINE_ID: &str = "aether-gate/1";
/// Prefixo do digest canônico da decisão.
pub const DIGEST_RECIPE: &str = "aether.decision/2";
/// Sentinela de `posture_code` no digest quando não há S0 publicado.
pub const NO_POSTURE_CODE: u8 = u8::MAX;

/// Port concreto: avalia cada pergunta com a política AETHER.
#[derive(Debug)]
pub struct AetherDecisionPort {
    /// Sujeito autenticado (do servidor; `None` = anônimo).
    subject: Option<Subject>,
    /// Postura derivada de S0 + frame de 32 B; `None` = sem contrato publicado.
    posture: Option<SystemPosture>,
    /// `tick` do S0 que sustentou a postura (0 quando ausente).
    tick: u64,
    /// Latch do processo — monotônico, só HITL reabre.
    latch: Arc<Mutex<DegradationLatch>>,
    /// O segredo HITL do servidor foi apresentado neste request?
    hitl: bool,
    /// `cert_digest` que o servidor observou no S0 (hex). Só eles contam como
    /// certificado; o corpo nunca declara evidência sozinho.
    fresh_certs: std::collections::HashSet<String>,
}

impl AetherDecisionPort {
    /// Monta o port para um request. Todos os campos vêm do servidor.
    pub fn new(
        subject: Option<Subject>,
        posture: Option<SystemPosture>,
        tick: Option<u64>,
        latch: Arc<Mutex<DegradationLatch>>,
        hitl: bool,
    ) -> Self {
        Self {
            subject,
            posture,
            tick: tick.unwrap_or(0),
            latch,
            hitl,
            fresh_certs: std::collections::HashSet::new(),
        }
    }

    /// Certificados S0 que o servidor viu (a autoridade deles é server-side).
    pub fn with_fresh_certs(mut self, certs: impl IntoIterator<Item = String>) -> Self {
        self.fresh_certs = certs.into_iter().collect();
        self
    }

    /// Reabre o latch — só com o segredo HITL apresentado. `false` = recusado.
    pub fn reset_degradation(&self) -> bool {
        if !self.hitl {
            return false;
        }
        lock_latch(&self.latch).hitl_reset(AUTH_HITL)
    }

    /// Modo/golpes correntes (diagnóstico; usado pelos gates).
    pub fn latch_status(&self) -> (bool, u32) {
        let latch = lock_latch(&self.latch);
        (latch.mode() == Mode::Degraded, latch.strikes())
    }

    fn judge(
        &self,
        question: &str,
        spec: &QuestionSpec,
        latch: &DegradationLatch,
        latched: bool,
        strikes: u32,
    ) -> Answer {
        // Certificado só vale se o servidor o viu no S0; o corpo declara no
        // máximo um digest, nunca a evidência.
        let has_cert = spec
            .cert_digest
            .as_deref()
            .is_some_and(|d| self.fresh_certs.contains(d));
        let (chains, effective) = self.effective_authority(spec, has_cert);
        let (mut verdict, mut reason) = match self.posture {
            None => (Verdict::Abstain, VerdictReason::NoEvidence),
            Some(posture) => {
                let input = VerdictInput {
                    intent: spec.intent,
                    authority: effective,
                    effect: spec.effect,
                    violations: spec.violations,
                    has_certificate: has_cert,
                    livelock_streak: if latched {
                        crate::core::verdict::LATCH_STREAK
                    } else {
                        0
                    },
                    latch_tripped: latched,
                    posture,
                };
                verdict_derive(&input)
            }
        };
        // Teto 1: irreversível nunca sobe de 255, mesmo em 200 verificado.
        if verdict == Verdict::Act && spec.effect == Effect::Irreversible && effective < AUTH_HITL {
            verdict = Verdict::Propose;
            reason = VerdictReason::NeedsHitl;
        }
        // Teto 2 (cinto): o latch rebaixa Act/Propose a Cite via `gate`.
        let gated = from_action(gated_action(latch, verdict));
        if gated != verdict {
            verdict = gated;
            reason = VerdictReason::Latch;
        }

        let posture = self.posture;
        let cap_mask = CapGate::resolve(
            self.subject,
            posture.unwrap_or(SystemPosture::DegradedLocked),
        )
        .caps()
        .bits();
        let digest = decision_digest(
            spec,
            verdict,
            reason,
            posture.map_or(NO_POSTURE_CODE, |p| p.code()),
            self.tick,
            effective,
        );
        let missing = missing_evidence(reason, effective, spec.effect, chains);
        let block = AetherDecision {
            verdict: verdict.as_str().to_string(),
            reason: reason.as_str().to_string(),
            intent: spec.intent.as_str().to_string(),
            effect: effect_name(spec.effect).to_string(),
            effective_authority: effective,
            declared_authority: spec.declared_authority,
            chains,
            posture: posture.map(|p| p.as_str().to_string()),
            posture_code: posture.map(|p| p.code()),
            cap_mask,
            cert_digest: digest,
            declared_cert_digest: spec.cert_digest.clone(),
            rationale: rationale(posture, spec, effective, chains, latched),
            missing_evidence: missing,
            latched,
            strikes,
        };
        debug_assert_eq!(block.verdict, verdict.as_str());
        answer_for(question, verdict, reason, block)
    }

    /// Autoridade efetiva: só o certificado S0 verificado sustenta 200.
    ///
    /// Nada é fabricado a partir do corpo: sem certificado fresco o teto é o
    /// aprendido (120); com ele, o teto é 200 (255 continua exclusivo HITL).
    fn effective_authority(&self, spec: &QuestionSpec, has_cert: bool) -> (usize, u8) {
        if self.hitl {
            return (usize::from(has_cert), AUTH_HITL);
        }
        // Cadeias só contam quando há certificado: o corpo não fabrica
        // evidência. Sem `evidence_chains`, o default é 1 (contrato).
        let chains = if has_cert {
            spec.independent_chains().max(1)
        } else {
            0
        };
        let mut effective = if has_cert {
            spec.declared_authority.min(AUTH_VERIFIED)
        } else {
            spec.declared_authority.min(AUTH_TETHERED)
        };
        // UA-05: 128 é "corroborado" e exige >= 2 cadeias independentes.
        // Com uma só, cai para o teto aprendido (120).
        if effective == AUTH_CORROBORATED && chains < MIN_INDEPENDENT_CHAINS {
            effective = AUTH_TETHERED;
        }
        (chains, effective)
    }
}

impl DecisionPort for AetherDecisionPort {
    fn decide(&self, req: &DecisionRequest) -> Result<DecisionResponse, DecisionError> {
        let started = Instant::now();
        let Some(questions) = req.questions.as_object() else {
            return Err(DecisionError::Contract(
                "questions deve ser um objeto JSON".into(),
            ));
        };
        if questions.is_empty() {
            return Err(DecisionError::Contract("questions vazio".into()));
        }

        // Parse único por pergunta: o mesmo spec alimenta o sinal e o
        // julgamento. Pergunta que não é objeto cai no spec vazio (sem
        // certificado → abstém), nunca em erro de contrato do lote inteiro.
        let specs: Vec<(&str, QuestionSpec)> = questions
            .iter()
            .map(|(q, raw)| {
                (
                    q.as_str(),
                    QuestionSpec::parse(raw).unwrap_or_else(QuestionSpec::empty),
                )
            })
            .collect();

        // Um request = no máximo um golpe no latch. O sinal pode estar em
        // QUALQUER pergunta (antes só a primeira era inspecionada).
        if let Some(sig) = specs.iter().find_map(|(_, s)| s.signal) {
            lock_latch(&self.latch).observe(sig);
        }

        let latch_guard = lock_latch(&self.latch);
        let latched = latch_guard.mode() == Mode::Degraded;
        let strikes = latch_guard.strikes();
        let answers: Vec<Answer> = specs
            .iter()
            .map(|(q, spec)| self.judge(q, spec, &latch_guard, latched, strikes))
            .collect();
        drop(latch_guard);

        Ok(DecisionResponse {
            answers,
            conformal_set: None,
            meta: DecisionMeta {
                latency_ms: started.elapsed().as_secs_f64() * 1000.0,
                engine: ENGINE_ID.into(),
                degraded: latched || self.posture.is_none(),
                vram_used_mb: None,
            },
        })
    }
}

fn lock_latch(latch: &Arc<Mutex<DegradationLatch>>) -> std::sync::MutexGuard<'_, DegradationLatch> {
    match latch.lock() {
        Ok(guard) => guard,
        Err(poison) => poison.into_inner(),
    }
}

fn gated_action(latch: &DegradationLatch, verdict: Verdict) -> Action {
    latch.gate(match verdict {
        Verdict::Act => Action::Act,
        Verdict::Cite => Action::Cite,
        Verdict::Propose => Action::Propose,
        Verdict::Abstain => Action::Abstain,
    })
}

/// Espelho `Action -> Verdict` do rebaixamento do latch.
const fn from_action(action: Action) -> Verdict {
    match action {
        Action::Act => Verdict::Act,
        Action::Cite => Verdict::Cite,
        Action::Propose => Verdict::Propose,
        Action::Abstain => Verdict::Abstain,
    }
}

fn effect_name(effect: Effect) -> &'static str {
    match effect {
        Effect::Reversible => "reversible",
        Effect::Irreversible => "irreversible",
    }
}

fn rationale(
    posture: Option<SystemPosture>,
    spec: &QuestionSpec,
    effective: u8,
    chains: usize,
    latched: bool,
) -> String {
    let postura = posture.map_or("none", |p| p.as_str());
    format!(
        "postura {postura}; autoridade efetiva {effective} (declarada {}); {chains} cadeia(s); latch {}",
        spec.declared_authority,
        if latched { "travado" } else { "nominal" }
    )
}

fn missing_evidence(
    reason: VerdictReason,
    effective: u8,
    effect: Effect,
    chains: usize,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    match reason {
        VerdictReason::NoEvidence => {
            out.push("cert_digest".into());
            if chains == 0 {
                out.push("evidence_chains".into());
            }
        }
        VerdictReason::Quarantined => out.push("verification".into()),
        VerdictReason::NeedsHitl => out.push("hitl_sanction".into()),
        VerdictReason::Latch => out.push("hitl_reset".into()),
        VerdictReason::Posture => out.push("posture_recovery".into()),
        VerdictReason::Violations => out.push("contradiction_resolution".into()),
        VerdictReason::Certified | VerdictReason::Citation => {}
    }
    if effect == Effect::Irreversible
        && effective < AUTH_HITL
        && !out.iter().any(|s| s == "hitl_sanction")
    {
        out.push("hitl_sanction".into());
    }
    out
}

/// Digest canônico da decisão (`aether.decision/2`), reproduzível pelo cliente.
///
/// Sequência exata (tudo prefixado por comprimento, `f32` quantizado em 1e-6,
/// como em [`CanonicalHasher`]):
///
/// 0. `"aether.decision/2"`
/// 1. `subject`
/// 2. `relation`
/// 3. `intent` (`query`/`action`)
/// 4. `effect` (`reversible`/`irreversible`)
/// 5. `effective_authority` (`u8`)
/// 6. `violations` (`u32`)
/// 7. `self_field_err` (`f32`)
/// 8. `posture_code` (`u8`; 255 = sem S0)
/// 9. `tick` (`u64`; 0 = sem S0)
/// 10. `verdict` (`Act`/`Cite`/`Propose`/`Abstain`)
/// 11. `reason` (`certified`/…)
fn decision_digest(
    spec: &QuestionSpec,
    verdict: Verdict,
    reason: VerdictReason,
    posture_code: u8,
    tick: u64,
    effective_authority: u8,
) -> String {
    let mut h = CanonicalHasher::new();
    h.feed_str(DIGEST_RECIPE);
    h.feed_str(&spec.subject);
    h.feed_str(&spec.relation);
    h.feed_str(spec.intent.as_str());
    h.feed_str(effect_name(spec.effect));
    h.feed_u8(effective_authority);
    h.feed_u32(spec.violations);
    h.feed_f32(spec.self_field_err);
    h.feed_u8(posture_code);
    h.feed_u64(tick);
    h.feed_str(verdict.as_str());
    h.feed_str(reason.as_str());
    digest_hex(&h.finish())
}

fn confidence_for(authority: u8) -> f64 {
    match authority {
        AUTH_HITL => 1.0,
        AUTH_VERIFIED => 0.9,
        AUTH_CORROBORATED => 0.75,
        AUTH_TETHERED => 0.5,
        AUTH_QUARANTINE => 0.25,
        _ => 0.0,
    }
}

fn answer_for(
    question: &str,
    verdict: Verdict,
    reason: VerdictReason,
    block: AetherDecision,
) -> Answer {
    Answer {
        question: question.to_string(),
        choice: Some(verdict.as_str().to_string()),
        probs: None,
        abstain: verdict == Verdict::Abstain,
        abstain_reason: (verdict == Verdict::Abstain).then(|| abstain_reason(reason)),
        readout: Some(ENGINE_ID.to_string()),
        confidence: Some(confidence_for(block.effective_authority)),
        conformal_set: None,
        cv_accuracy: None,
        aether: Some(block),
    }
}

/// Motivo tipado do contract `decision/1` para o veredito abstido.
///
/// `unknown` fica reservado a **lacuna de conhecimento** (é a única porta do
/// vetor de pesquisa externa); veto de postura e contradição escalam HITL.
fn abstain_reason(reason: VerdictReason) -> aether_decision::AbstainReason {
    use aether_decision::AbstainReason;
    match reason {
        VerdictReason::NoEvidence => AbstainReason::Unknown,
        VerdictReason::Violations | VerdictReason::Posture => AbstainReason::Conflict,
        VerdictReason::Latch => AbstainReason::Ambiguous,
        VerdictReason::Certified
        | VerdictReason::Citation
        | VerdictReason::Quarantined
        | VerdictReason::NeedsHitl => AbstainReason::Ambiguous,
    }
}

/// Spec de uma pergunta. Defaults conservadores, sem erro de tipo.
struct QuestionSpec {
    subject: String,
    relation: String,
    intent: Intent,
    effect: Effect,
    declared_authority: u8,
    violations: u32,
    self_field_err: f32,
    cert_digest: Option<String>,
    signal: Option<DegradationSignal>,
    /// Cadeias de evidência independentes declaradas para esta pergunta.
    evidence_chains: usize,
    /// Identidades declaradas das cadeias: `(root, source)`.
    ///
    /// Quando presentes, vencem a contagem: a independência é decidida pelo
    /// mesmo `chain_digest` do agente, não por um número do cliente.
    evidence: Vec<(u64, u8)>,
}

impl QuestionSpec {
    /// Spec conservador: sem certificado, sem autoridade, consulta.
    fn empty() -> Self {
        Self {
            subject: String::new(),
            relation: String::new(),
            intent: Intent::Query,
            effect: Effect::Reversible,
            declared_authority: 0,
            violations: 0,
            self_field_err: 0.0,
            cert_digest: None,
            signal: None,
            evidence_chains: 0,
            evidence: Vec::new(),
        }
    }

    /// Cadeias independentes: identidades canônicas deduplicadas quando a
    /// borda as declara; senão, a contagem declarada (asserção do cliente).
    fn independent_chains(&self) -> usize {
        if self.evidence.is_empty() {
            return self.evidence_chains;
        }
        let scope = ScopeId::default();
        let mut keys: Vec<[u8; 32]> = Vec::with_capacity(self.evidence.len());
        for (root, source) in &self.evidence {
            let key = chain_digest(
                scope,
                Provenance::Inferred.code(),
                *source,
                *root,
                &self.subject,
                &self.relation,
            );
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys.len()
    }

    fn parse(raw: &Value) -> Option<Self> {
        if !raw.is_object() {
            return None;
        }
        let text = |key: &str| raw.get(key).and_then(Value::as_str).map(str::to_string);
        let cert_digest = text("cert_digest")
            .filter(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit()));
        let intent = text("intent")
            .or_else(|| text("kind"))
            .as_deref()
            .and_then(Intent::from_name)
            .unwrap_or(Intent::Query);
        let effect = match text("effect").as_deref() {
            Some("irreversible") => Effect::Irreversible,
            _ => Effect::Reversible,
        };
        let declared_authority = raw
            .get("authority")
            .and_then(Value::as_u64)
            .map_or(0, |n| n.min(u64::from(u8::MAX)) as u8);
        let violations = raw
            .get("violations")
            .and_then(Value::as_u64)
            .map_or(0, |n| n.min(u64::from(u32::MAX)) as u32);
        let self_field_err = raw
            .get("self_field_err")
            .and_then(Value::as_f64)
            .map_or(0.0, |v| v as f32);
        let signal = match text("signal").as_deref() {
            Some("contradiction") => Some(DegradationSignal::SustainedContradiction),
            Some("self_error") => Some(DegradationSignal::HighSelfPredictionError),
            Some("cert_gap") => Some(DegradationSignal::LowCertificateGap),
            _ => None,
        };
        // `evidence_chains` aceita a contagem legada (número) ou as
        // identidades das cadeias (array de números ou de `{root, source}`).
        let mut evidence_chains = 0usize;
        let mut evidence: Vec<(u64, u8)> = Vec::new();
        match raw.get("evidence_chains") {
            Some(Value::Array(items)) => {
                for item in items {
                    match item {
                        Value::Number(n) => {
                            if let Some(root) = n.as_u64() {
                                evidence.push((root, 0));
                            }
                        }
                        Value::Object(o) => {
                            let root = o
                                .get("root")
                                .and_then(Value::as_u64)
                                .unwrap_or(NO_ROOT);
                            let source = o
                                .get("source")
                                .and_then(Value::as_u64)
                                .map_or(0, |n| n.min(u64::from(u8::MAX)) as u8);
                            evidence.push((root, source));
                        }
                        _ => {}
                    }
                }
            }
            Some(value) => {
                evidence_chains = value
                    .as_u64()
                    .map_or(0, |n| n.min(usize::MAX as u64) as usize);
            }
            None => {}
        }
        Some(Self {
            subject: text("subject").unwrap_or_default(),
            relation: text("relation").unwrap_or_default(),
            intent,
            effect,
            declared_authority,
            violations,
            self_field_err,
            cert_digest,
            signal,
            evidence_chains,
            evidence,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn port(
        posture: Option<SystemPosture>,
        hitl: bool,
    ) -> (AetherDecisionPort, Arc<Mutex<DegradationLatch>>) {
        let latch = Arc::new(Mutex::new(DegradationLatch::new()));
        (
            AetherDecisionPort::new(
                Some(Subject::authenticated(AUTH_VERIFIED)),
                posture,
                Some(42),
                Arc::clone(&latch),
                hitl,
            )
            .with_fresh_certs(["a".repeat(64)]),
            latch,
        )
    }

    fn req(questions: Value) -> DecisionRequest {
        DecisionRequest {
            state: "digest".into(),
            questions,
        }
    }

    fn one(p: &AetherDecisionPort, spec: Value) -> Answer {
        let r = p.decide(&req(json!({ "q": spec }))).expect("decide");
        assert_eq!(r.answers.len(), 1);
        r.answers.into_iter().next().unwrap()
    }

    fn act_spec() -> Value {
        json!({
            "subject": "Brasil",
            "relation": "capital",
            "intent": "action",
            "authority": 200,
            "cert_digest": "a".repeat(64),
            "evidence_chains": 2
        })
    }

    #[test]
    fn verificado_com_certificado_act() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let a = one(&p, act_spec());
        assert_eq!(a.choice.as_deref(), Some("Act"));
        assert!(!a.abstain);
        let bloco = a.aether.expect("bloco aether");
        assert_eq!(bloco.effective_authority, 200);
        assert_eq!(bloco.cap_mask & (1 << 2), 1 << 2, "200 recebe wasm_net");
        assert_eq!(bloco.cert_digest.len(), 64);
        assert!(bloco.missing_evidence.is_empty());
    }

    #[test]
    fn irreversivel_sem_hitl_nunca_act() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let mut spec = act_spec();
        spec["effect"] = json!("irreversible");
        let a = one(&p, spec);
        assert_eq!(a.choice.as_deref(), Some("Propose"));
        let bloco = a.aether.unwrap();
        assert_eq!(bloco.reason, "needs_hitl");
        assert!(bloco.missing_evidence.iter().any(|s| s == "hitl_sanction"));
        assert_eq!(bloco.cap_mask & (1 << 6), 0, "sem 255 não há irreversible");
        assert!(!bloco.cert_digest.is_empty());
    }

    #[test]
    fn irreversivel_com_hitl_act() {
        let (p, _) = port(Some(SystemPosture::Normal), true);
        let mut spec = act_spec();
        spec["effect"] = json!("irreversible");
        let a = one(&p, spec);
        assert_eq!(a.choice.as_deref(), Some("Act"));
        assert_eq!(a.aether.unwrap().effective_authority, AUTH_HITL);
    }

    #[test]
    fn sem_certificado_fresco_cai_para_120() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let mut spec = act_spec();
        spec["authority"] = json!(128);
        // Digest que o servidor NÃO observou no S0: não é certificado.
        spec["cert_digest"] = json!("b".repeat(64));
        spec["evidence_chains"] = json!(2);
        let a = one(&p, spec);
        assert_eq!(a.choice.as_deref(), Some("Abstain"));
        let bloco = a.aether.unwrap();
        assert_eq!(bloco.declared_authority, 128);
        assert_eq!(bloco.effective_authority, AUTH_TETHERED);
        assert_eq!(bloco.chains, 0, "corpo não fabrica cadeia");
        assert_eq!(bloco.reason, "no_evidence");
    }

    #[test]
    fn cento_e_vinte_e_oito_corroborado_age_reversivel() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let mut spec = act_spec();
        spec["authority"] = json!(128);
        spec["evidence_chains"] = json!(2);
        let a = one(&p, spec);
        assert_eq!(a.choice.as_deref(), Some("Act"));
        assert_eq!(a.aether.unwrap().effective_authority, AUTH_CORROBORATED);
    }

    #[test]
    fn cento_e_vinte_e_oito_com_uma_cadeia_cai_para_120() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let mut spec = act_spec();
        spec["authority"] = json!(128);
        spec["evidence_chains"] = json!(1);
        let a = one(&p, spec);
        let bloco = a.aether.unwrap();
        assert_eq!(bloco.effective_authority, AUTH_TETHERED);
        assert_eq!(bloco.chains, 1);
        assert_eq!(a.choice.as_deref(), Some("Propose"));
    }

    #[test]
    fn cento_e_vinte_e_oito_com_mesma_raiz_cai_para_120() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let mut spec = act_spec();
        spec["authority"] = json!(128);
        // Duas entradas, mesma raiz epistêmica, fontes diferentes.
        spec["evidence_chains"] = json!([
            {"root": 7, "source": 0},
            {"root": 7, "source": 2}
        ]);
        let a = one(&p, spec);
        let bloco = a.aether.expect("bloco aether");
        assert_eq!(bloco.chains, 1, "mesma raiz = uma cadeia");
        assert_eq!(bloco.effective_authority, AUTH_TETHERED);
    }

    #[test]
    fn cento_e_vinte_e_oito_com_raizes_disjuntas_promove() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let mut spec = act_spec();
        spec["authority"] = json!(128);
        spec["evidence_chains"] = json!([
            {"root": 7, "source": 0},
            {"root": 8, "source": 2}
        ]);
        let a = one(&p, spec);
        assert_eq!(a.choice.as_deref(), Some("Act"));
        let bloco = a.aether.expect("bloco aether");
        assert_eq!(bloco.chains, 2);
        assert_eq!(bloco.effective_authority, AUTH_CORROBORATED);
    }

    #[test]
    fn consulta_em_200_cita_sem_agir() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let mut spec = act_spec();
        spec["intent"] = json!("query");
        let a = one(&p, spec);
        assert_eq!(a.choice.as_deref(), Some("Cite"));
        assert!(!a.abstain);
        assert_eq!(a.aether.unwrap().reason, "citation");
    }

    #[test]
    fn postura_de_alerta_veta_acao_e_consulta_cita() {
        let (p, _) = port(Some(SystemPosture::IdentityAlert), false);
        let a = one(&p, act_spec());
        assert_eq!(a.choice.as_deref(), Some("Abstain"));
        let bloco = a.aether.unwrap();
        assert_eq!(bloco.reason, "posture");
        assert_eq!(bloco.cap_mask & (1 << 2), 0, "alerta revoga wasm_net");
        assert!(a.abstain);

        let mut query = act_spec();
        query["intent"] = json!("query");
        let c = one(&p, query);
        assert_eq!(c.choice.as_deref(), Some("Cite"));
    }

    #[test]
    fn sem_s0_nao_assina_postura_e_abstem() {
        let (p, _) = port(None, true);
        let a = one(&p, act_spec());
        assert_eq!(a.choice.as_deref(), Some("Abstain"));
        let bloco = a.aether.unwrap();
        assert!(bloco.posture.is_none());
        assert!(bloco.posture_code.is_none());
        assert_eq!(bloco.reason, "no_evidence");
        assert_eq!(bloco.cap_mask, 3, "sem S0: só read_s0 + oracle_ask");
        assert!(bloco.missing_evidence.iter().any(|s| s == "cert_digest"));
    }

    #[test]
    fn contradicao_aberta_abstem() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let mut spec = act_spec();
        spec["violations"] = json!(1);
        let a = one(&p, spec);
        assert_eq!(a.choice.as_deref(), Some("Abstain"));
        assert_eq!(a.aether.unwrap().reason, "violations");
        assert!(a.abstain);
    }

    #[test]
    fn latch_tripado_rebaixa_act_para_cite_e_abstem_acao() {
        let (p, latch) = port(Some(SystemPosture::Normal), false);
        {
            let mut l = lock_latch(&latch);
            for _ in 0..3 {
                l.observe(DegradationSignal::HighSelfPredictionError);
            }
            assert_eq!(l.mode(), Mode::Degraded);
        }
        let mut query = act_spec();
        query["intent"] = json!("query");
        let c = one(&p, query);
        assert_eq!(c.choice.as_deref(), Some("Cite"));
        assert_eq!(c.aether.unwrap().reason, "latch");

        let a = one(&p, act_spec());
        assert_eq!(a.choice.as_deref(), Some("Abstain"));
        assert_eq!(a.aether.unwrap().reason, "latch");
        assert!(a.abstain);
    }

    #[test]
    fn sinal_no_request_arma_o_latch_em_tres() {
        let (p, latch) = port(Some(SystemPosture::Normal), false);
        let mut spec = act_spec();
        spec["signal"] = json!("contradiction");
        for n in 1..3 {
            let a = one(&p, spec.clone());
            assert_eq!(a.choice.as_deref(), Some("Act"), "golpe {n} ainda nominal");
            assert_eq!(a.aether.unwrap().strikes, n);
        }
        let a = one(&p, spec);
        assert_eq!(a.choice.as_deref(), Some("Abstain"), "terceiro golpe trava");
        assert_eq!(lock_latch(&latch).mode(), Mode::Degraded);
    }

    #[test]
    fn reset_so_com_hitl() {
        let (p, latch) = port(Some(SystemPosture::Normal), false);
        lock_latch(&latch).observe(DegradationSignal::SustainedContradiction);
        assert!(!p.reset_degradation(), "sem segredo HITL não reabre");
        assert_eq!(
            lock_latch(&latch).mode(),
            Mode::Nominal,
            "um golpe não trava"
        );

        let (hitl, latch2) = port(Some(SystemPosture::Normal), true);
        for _ in 0..3 {
            lock_latch(&latch2).observe(DegradationSignal::SustainedContradiction);
        }
        assert!(hitl.reset_degradation());
        assert_eq!(lock_latch(&latch2).mode(), Mode::Nominal);
    }

    #[test]
    fn sinal_da_segunda_pergunta_tambem_arma_o_latch() {
        let (p, latch) = port(Some(SystemPosture::Normal), false);
        let mut armed = act_spec();
        armed["signal"] = json!("contradiction");
        // "a" não tem sinal; "z" tem. A varredura não pode parar na primeira.
        let questions = json!({
            "a": {"subject": "x", "relation": "y"},
            "z": armed,
        });
        for n in 1..3 {
            let r = p.decide(&req(questions.clone())).expect("decide");
            assert_eq!(r.answers[1].aether.as_ref().unwrap().strikes, n);
        }
        let r = p.decide(&req(questions)).expect("decide");
        assert_eq!(r.answers[1].aether.as_ref().unwrap().reason, "latch");
        assert_eq!(lock_latch(&latch).mode(), Mode::Degraded);
    }

    #[test]
    fn digest_e_deterministico_e_muda_com_o_veredito() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let first = one(&p, act_spec()).aether.unwrap().cert_digest;
        let second = one(&p, act_spec()).aether.unwrap().cert_digest;
        assert_eq!(first, second, "mesma entrada, mesmo digest");

        let mut query = act_spec();
        query["intent"] = json!("query");
        let cited = one(&p, query).aether.unwrap().cert_digest;
        assert_ne!(first, cited, "Act e Cite não podem colidir");
    }

    /// Vetor dourado da receita `aether.decision/2`: a ponte externa em
    /// Python (`JARBAS/scripts/jarbas_socket_bridge.py`) reproduz este mesmo
    /// hex, então mudar a ordem/quantização quebra os dois lados de uma vez.
    #[test]
    fn digest_dourado_da_receita() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        let a = one(&p, act_spec());
        assert_eq!(
            a.aether.unwrap().cert_digest,
            "c95ed4c0bb375178be7f25917a2bda04170e55d21bb4ee4bf6118471e01d2085"
        );
    }

    #[test]
    fn questions_sem_objeto_e_erro_de_contrato() {
        let (p, _) = port(Some(SystemPosture::Normal), false);
        assert!(matches!(
            p.decide(&req(json!(["x"]))),
            Err(DecisionError::Contract(_))
        ));
    }
}
