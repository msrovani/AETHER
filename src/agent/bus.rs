//! Barramento comum do trio T-NL-IN / T-HITL / T-NL-OUT.
//!
//! Um fio (Goal/Claim/Action/Hitl/CertifiedUtterance), disjuntor CORE,
//! filtros A7+P2+auth≤120, DB n-sgdb. Economia: recicla ParserPort,
//! MemoryCitations, certify_utterance, ToolAgent.

use crate::core::certificate::Provenance;
use crate::core::knowledge_bridge_f1::ScopeId;
use crate::json::Json;
use crate::knowledge::sgdb::{open, SgdbClient, SgdbConfig, Transport};

use super::dec_status::DecTomadaStatus;
use super::experts::MemoryCitations;
use super::gemma_scribe::{
    scribe_opt_in, vram_free_from_host_report, GemmaScribePort, ScribeRuntime,
};
use super::language::{GoalSchema, LanguageCaps, LanguagePort, ParserPort, Style};
use super::nl_out::{certify_utterance, CertifiedUtterance};
use super::tnl_in::{ABSTAIN_CEILING, TNL_IN_CONTRACT_VERSION};
use super::tool::{Goal, Risk};
use super::tool_agent::ToolAgent;
use super::{Action, AgentConfig, Claim, ExpertId};

/// Cap de aprendizado automático (nunca 255 sem HITL).
pub const LEARN_AUTH_CAP: u8 = 120;

/// Resultado de um turno no fio comum.
#[derive(Clone, Debug)]
pub struct TrioTurn {
    /// Texto para a bolha (CertifiedUtterance ou “não sei”).
    pub content: String,
    /// Verdict estável.
    pub verdict: &'static str,
    /// Payload `x_aether`.
    pub evidence: Json,
    /// Utterance se cite/act.
    pub utterance: Option<CertifiedUtterance>,
}

/// Opções do turno (economia: tudo opt-in).
#[derive(Clone, Debug, Default)]
pub struct TrioOpts {
    /// Spec SGDB (`mock`, stdio, http…).
    pub sgdb: Option<String>,
    /// Config do ToolAgent (None = default).
    pub agent_cfg: Option<AgentConfig>,
    /// Gravar aprendizado ≤120.
    pub learn: bool,
    /// Prompt de sistema do cliente (persona/`SOUL.md`).
    ///
    /// Alimenta **só** a borda de linguagem (T-LLM) — nunca o parser nem a
    /// autoridade: o trio continua decidindo pelo texto do usuário.
    pub system: Option<String>,
    /// Turnos anteriores `(role, content)` para a borda de linguagem.
    pub history: Vec<(String, String)>,
    /// Escopo `(organism, run, app)` para recall/learn (None = default `(1, 0, 1)`).
    pub scope: Option<ScopeId>,
}

/// T-DEC com política durável do `TrioOpts` (env > política > default off).
fn trio_dec_status(opts: &TrioOpts) -> DecTomadaStatus {
    DecTomadaStatus::from_env_with(opts.agent_cfg.as_ref().and_then(|c| c.policy.as_ref()))
}

/// T-MOE-HIER: leitor de status (default-off); `may_enable` intacto até A5.
fn trio_hier_moe_status(opts: &TrioOpts) -> crate::agent::hier_moe::HierMoeStatus {
    crate::agent::hier_moe::HierMoeStatus::from_env_with(
        opts.agent_cfg.as_ref().and_then(|c| c.policy.as_ref()),
    )
}

/// Executa o fio: parse → (OOV cite | solve) → certify → learn ≤120 → HITL se High.
pub fn run_trio_turn(text: &str, opts: &TrioOpts) -> TrioTurn {
    let mut parser = ParserPort::new();
    let schema = GoalSchema::agent_default();
    let report = parser.analyze(text, &schema);
    let caps = parser.caps();
    let dec = trio_dec_status(opts);
    let scribe_meta = scribe_meta_json();

    let mut fields: Vec<(String, Json)> = vec![
        ("fio".into(), Json::str("T-NL-IN|T-HITL|T-NL-OUT")),
        ("tnl_in_version".into(), Json::str(TNL_IN_CONTRACT_VERSION)),
        (
            "parse_confidence".into(),
            Json::num(f64::from(report.confidence)),
        ),
        (
            "parse_intent".into(),
            report.intent.map(Json::str).unwrap_or(Json::Null),
        ),
        (
            "unconsumed".into(),
            Json::Arr(
                report
                    .unconsumed
                    .iter()
                    .map(|u| Json::str(u.as_str()))
                    .collect(),
            ),
        ),
        ("language_caps".into(), caps_json(&caps)),
        ("t_dec".into(), dec_json(&dec)),
        ("t_moe_hier".into(), trio_hier_moe_status(opts).to_json()),
        ("t_nl_out".into(), scribe_meta),
        (
            "auth_cap_learn".into(),
            Json::num(f64::from(LEARN_AUTH_CAP)),
        ),
        ("db".into(), Json::str("n-sgdb")),
        ("t_llm".into(), llm_meta_json()),
        ("context_turns".into(), Json::num(opts.history.len() as f64)),
        ("context_system".into(), Json::Bool(opts.system.is_some())),
    ];

    if report.is_oov() {
        return trio_oov(text, report.confidence, &mut fields, opts);
    }
    let Some(goal) = report.goal.clone() else {
        return trio_oov(text, report.confidence, &mut fields, opts);
    };
    trio_goal(
        goal,
        report.confidence,
        report.intent,
        &mut fields,
        opts,
        text,
    )
}

/// Status da tomada T-LLM (borda de linguagem) no payload de evidência.
fn llm_meta_json() -> Json {
    let port = crate::agent::llm::LlmPort::from_env();
    Json::obj([
        ("tomada", Json::str("T-LLM")),
        ("enabled", Json::Bool(port.enabled())),
        (
            "backend",
            Json::str(if port.enabled() {
                "donor_sidecar"
            } else {
                "off"
            }),
        ),
        ("needs_model", Json::Bool(true)),
        (
            "auth_cap",
            Json::num(f64::from(crate::agent::tool::AUTHORITY_QUARANTINE)),
        ),
    ])
}

fn trio_oov(text: &str, conf: f32, fields: &mut Vec<(String, Json)>, opts: &TrioOpts) -> TrioTurn {
    fields.push(("abstain".into(), Json::Bool(true)));
    fields.push(("verdict".into(), Json::str("abstain")));
    fields.push(("reason".into(), Json::str("oov_or_empty")));
    fields.push(("parse_oov".into(), Json::Bool(conf <= ABSTAIN_CEILING)));

    let scope = opts.scope.unwrap_or_else(|| ScopeId::new(1, 0, 1));
    let mut citations_json = Vec::new();
    let mut claims: Vec<Claim> = Vec::new();
    if let Some(spec) = opts.sgdb.as_deref() {
        if let Ok(mut mem) = MemoryCitations::new_with_scope(spec, scope) {
            if let Ok(hits) = mem.recall(text, 8) {
                let needle = crate::agent::experts::fold_label(text);
                for (i, h) in hits.iter().take(3).enumerate() {
                    let hay = crate::agent::experts::fold_label(&h.text);
                    if !needle.is_empty()
                        && !hay.contains(&needle)
                        && !needle
                            .split_whitespace()
                            .any(|tok| tok.len() >= 4 && hay.contains(tok))
                    {
                        continue;
                    }
                    let auth = h.authority.min(LEARN_AUTH_CAP);
                    citations_json.push(Json::obj([
                        ("text", Json::str(&h.text)),
                        ("score", Json::num(f64::from(h.score))),
                        ("authority", Json::num(f64::from(auth))),
                    ]));
                    claims.push(Claim::new(
                        "memory",
                        format!("cite.{i}"),
                        h.text.chars().take(160).collect::<String>(),
                        h.score.clamp(0.05, 0.99),
                        auth,
                        ExpertId::Memory,
                        Provenance::Inferred,
                    ));
                }
            }
        }
    }
    fields.push(("memory_citations".into(), Json::Arr(citations_json)));

    if !claims.is_empty() {
        if let Some(utt) =
            certify_with_scribe_or_template(&claims, Action::Cite, fields, opts, text)
        {
            // W1.3: citação OOV não regrava a utterance como fato.
            let _ = opts.learn;
            set_field(fields, "abstain", Json::Bool(false));
            set_field(fields, "verdict", Json::str("cite"));
            fields.push(("certified".into(), utt.to_json()));
            return TrioTurn {
                content: utt.text.clone(),
                verdict: "cite",
                evidence: Json::Obj(fields.clone()),
                utterance: Some(utt),
            };
        }
    }

    if !crate::agent::language::utterance_blocks_donor(text) {
        if let Some(turn) = donor_propose(text, fields, opts) {
            return turn;
        }
    }

    fields.push(("certified".into(), Json::Null));
    // Mensagem honesta: abstain ≠ silêncio seco — orienta pergunta factual.
    let tip = text.trim();
    let content = if tip.chars().count() <= 16 && !tip.contains('?') {
        format!(
            "não sei — «{tip}» não é pergunta factual (OOV). Ex.: «qual a capital do Brasil?» · cite/act só com evidência."
        )
    } else {
        "não sei — sem evidência no léxico/memória para citar. Reformule como fato (sujeito + relação) ou aponte SGDB."
            .into()
    };
    TrioTurn {
        content,
        verdict: "abstain",
        evidence: Json::Obj(fields.clone()),
        utterance: None,
    }
}

/// Doador de borda: prosa proposta, auth ≤ 96, nunca Act e nunca regrava fato.
fn donor_propose(
    text: &str,
    fields: &mut Vec<(String, Json)>,
    opts: &TrioOpts,
) -> Option<TrioTurn> {
    let mut llm = crate::agent::llm::LlmPort::from_env().with_context(
        opts.system.as_deref(),
        &opts.history,
        text,
    );
    if !llm.enabled() {
        return None;
    }
    match llm.converse() {
        Ok(prose) if !prose.trim().is_empty() => {
            set_field(fields, "abstain", Json::Bool(false));
            set_field(fields, "verdict", Json::str("propose"));
            fields.push(("nl_out_backend".into(), Json::str("llm_donor")));
            fields.push((
                "donor_auth".into(),
                Json::num(f64::from(crate::agent::llm::LLM_AUTH_CAP)),
            ));
            fields.push(("certified".into(), Json::Null));
            fields.push(("learned_key".into(), Json::Null));
            fields.push(("hitl_promote_enqueued".into(), Json::Bool(false)));
            fields.push(("donor_propose".into(), Json::Bool(true)));
            Some(TrioTurn {
                content: prose,
                verdict: "propose",
                evidence: Json::Obj(fields.clone()),
                utterance: None,
            })
        }
        _ => {
            if let Some(err) = llm.last_error {
                fields.push(("llm_error".into(), Json::str(err)));
            }
            None
        }
    }
}

fn trio_goal(
    goal: Goal,
    conf: f32,
    intent: Option<&'static str>,
    fields: &mut Vec<(String, Json)>,
    opts: &TrioOpts,
    question: &str,
) -> TrioTurn {
    fields.push((
        "goal".into(),
        Json::obj([
            ("kind", Json::str(format!("{}", goal.kind.code()))),
            (
                "subject",
                goal.subject
                    .as_ref()
                    .map(|s| Json::str(s.as_str()))
                    .unwrap_or(Json::Null),
            ),
            (
                "relation",
                goal.relation
                    .as_ref()
                    .map(|s| Json::str(s.as_str()))
                    .unwrap_or(Json::Null),
            ),
            ("intent", intent.map(Json::str).unwrap_or(Json::Null)),
            ("confidence", Json::num(f64::from(conf))),
        ]),
    ));

    if goal.n.is_some() && goal.clauses.is_empty() && goal.j.is_empty() {
        fields.push(("abstain".into(), Json::Bool(true)));
        fields.push(("verdict".into(), Json::str("abstain")));
        fields.push(("reason".into(), Json::str("sat_qubo_needs_structure")));
        // Estrutura pedida e faltando: não inventa prosa.
        return TrioTurn {
            content: "não sei".into(),
            verdict: "abstain",
            evidence: Json::Obj(fields.clone()),
            utterance: None,
        };
    }

    let cfg = opts.agent_cfg.clone().unwrap_or_else(|| {
        let mut c = AgentConfig::default();
        if let Some(spec) = &opts.sgdb {
            c.sgdb = Some(spec.clone());
        }
        c
    });
    let mut agent = ToolAgent::new(&cfg);
    let mut outcome = agent.solve(&goal);
    // W1.1: auth 120 nunca vira Act. Mesma escada do `/agent` e da CLI.
    let max_auth = outcome
        .claims
        .iter()
        .map(|c| c.authority)
        .max()
        .unwrap_or(0);
    if matches!(outcome.action, Action::Act) && max_auth < 128 {
        outcome.action = Action::Propose;
        outcome.rationale = format!(
            "{} [escada: auth {max_auth} < 128 ⇒ propose]",
            outcome.rationale
        );
    }

    // W1.4: fila HITL só com pedido humano explícito. Propose/chat não enfileira.
    fields.push(("hitl_enqueued".into(), Json::Bool(false)));

    let verdict = match outcome.action {
        Action::Act => "act",
        Action::Cite => "cite",
        Action::Propose => "propose",
        Action::Abstain => "abstain",
    };
    fields.push(("action".into(), Json::str(outcome.action.label())));
    fields.push(("verdict".into(), Json::str(verdict)));
    fields.push(("rationale".into(), Json::str(&outcome.rationale)));

    if matches!(outcome.action, Action::Abstain) || outcome.claims.is_empty() {
        fields.push(("abstain".into(), Json::Bool(true)));
        // Fato fechado (sujeito+relação) que abstém: doador não come o abstain.
        let closed_fact = goal.subject.is_some() && goal.relation.is_some();
        if !closed_fact && !crate::agent::language::utterance_blocks_donor(question) {
            if let Some(turn) = donor_propose(question, fields, opts) {
                return turn;
            }
        }
        return TrioTurn {
            content: "não sei".into(),
            verdict: "abstain",
            evidence: Json::Obj(fields.clone()),
            utterance: None,
        };
    }

    // P6: act + prosa scribe exige T-DEC AND saudável (opt-in declarado).
    if matches!(outcome.action, Action::Act) && scribe_opt_in() {
        let dec = trio_dec_status(opts);
        if dec.degraded {
            fields.push(("p6_and".into(), Json::str("blocked_engine_unavailable")));
            fields.push(("abstain".into(), Json::Bool(true)));
            fields.push(("verdict".into(), Json::str("abstain")));
            fields.push(("reason".into(), Json::str("p6_and_degraded")));
            if let Some(turn) = donor_propose(question, fields, opts) {
                return turn;
            }
            return TrioTurn {
                content: "não sei".into(),
                verdict: "abstain",
                evidence: Json::Obj(fields.clone()),
                utterance: None,
            };
        }
        fields.push(("p6_and".into(), Json::str("ok")));
    }

    match certify_with_scribe_or_template(&outcome.claims, outcome.action, fields, opts, question) {
        Some(utt) => {
            // W1.3/W1.4: não gravar a própria utterance como evidência e não
            // promover 120→255 só porque o chat respondeu.
            let _ = opts.learn;
            fields.push(("learned_key".into(), Json::Null));
            fields.push(("hitl_promote_enqueued".into(), Json::Bool(false)));
            fields.push(("abstain".into(), Json::Bool(false)));
            fields.push(("certified".into(), utt.to_json()));
            let content = utt.text.clone();
            TrioTurn {
                content,
                verdict,
                evidence: Json::Obj(fields.clone()),
                utterance: Some(utt),
            }
        }
        None => {
            fields.push(("abstain".into(), Json::Bool(true)));
            fields.push(("reason".into(), Json::str("p2_reject_no_evidence")));
            let closed_fact = goal.subject.is_some() && goal.relation.is_some();
            if !closed_fact && !crate::agent::language::utterance_blocks_donor(question) {
                if let Some(turn) = donor_propose(question, fields, opts) {
                    return turn;
                }
            }
            TrioTurn {
                content: "não sei".into(),
                verdict: "abstain",
                evidence: Json::Obj(fields.clone()),
                utterance: None,
            }
        }
    }
}

/// Certifica com GemmaScribe (opt-in) → T-LLM (opt-in) → template.
///
/// Toda prosa passa pelo juíz P2 (`certify_utterance`): só fala o que os
/// slots + a fonte das claims cobrem. O LLM é **borda**, não motor: entra
/// como reescrita ancorada, com autoridade travada em quarentena, e quando o
/// P2 rejeita a resposta o template (extrativo) assume.
fn certify_with_scribe_or_template(
    claims: &[Claim],
    action: Action,
    fields: &mut Vec<(String, Json)>,
    opts: &TrioOpts,
    question: &str,
) -> Option<CertifiedUtterance> {
    if let Some(mut scribe) = GemmaScribePort::from_env(vram_free_from_host_report()) {
        fields.push(("nl_out_backend".into(), Json::str(scribe.backend_label)));
        fields.push(("scribe_runtime".into(), Json::str(scribe.runtime.label())));
        fields.push(("scribe_artifact".into(), Json::str(&scribe.artifact_path)));
        if let Ok(utt) = certify_utterance(&mut scribe, claims, action, Style::Factual) {
            return Some(utt);
        }
        fields.push(("nl_out_fallback".into(), Json::str("llm_or_template")));
    }
    let mut llm = crate::agent::llm::LlmPort::from_env().with_context(
        opts.system.as_deref(),
        &opts.history,
        question,
    );
    if llm.enabled() {
        fields.push(("nl_out_backend".into(), Json::str("llm_sidecar")));
        match certify_utterance(&mut llm, claims, action, Style::Factual) {
            Ok(utt) => return Some(utt),
            Err(_) => fields.push(("nl_out_fallback".into(), Json::str("llm_rejected"))),
        }
    }
    let mut port = ParserPort::new();
    fields.push(("nl_out_backend".into(), Json::str("template")));
    certify_utterance(&mut port, claims, action, Style::Factual).ok()
}

fn scribe_meta_json() -> Json {
    if !scribe_opt_in() {
        return Json::obj([
            ("backend", Json::str("template")),
            ("scribe_opt_in", Json::Bool(false)),
            (
                "roles",
                Json::str("sentinel_only_until_AETHER_SCRIBE=gemma"),
            ),
        ]);
    }
    let runtime = GemmaScribePort::from_env(vram_free_from_host_report())
        .map(|s| s.runtime)
        .unwrap_or(ScribeRuntime::TemplateOnly);
    Json::obj([
        ("backend", Json::str("gemma_scribe")),
        ("scribe_opt_in", Json::Bool(true)),
        ("runtime", Json::str(runtime.label())),
        (
            "artifact",
            Json::str(
                super::gemma_scribe::active_scribe_path()
                    .unwrap_or_else(|| "gemma-3-1b-prose".into()),
            ),
        ),
        ("roles", Json::str("sentinel_and_scribe")),
    ])
}

fn set_field(fields: &mut Vec<(String, Json)>, key: &str, value: Json) {
    if let Some(slot) = fields.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value;
    } else {
        fields.push((key.into(), value));
    }
}

/// Escrita SGDB de texto (W5.4). O chat **não** chama isto com a própria resposta.
#[allow(dead_code)]
fn learn_text(sgdb: Option<&str>, scope: ScopeId, text: &str, auth: u8) -> Option<String> {
    let spec = sgdb?;
    let cfg = SgdbConfig::from_env();
    let mut client = open(spec, cfg).ok()?;
    let auth = auth.min(LEARN_AUTH_CAP);
    client
        .remember_text(
            scope,
            text,
            &["mom/learning".into(), "aether/trio".into()],
            "L3",
            auth,
            None,
        )
        .ok()
        .flatten()
}

/// Promote auth 255 no n-sgdb após HITL real (`curate set_authority`).
///
/// Exige `hitl_token` casando em tempo constante com `AETHER_HITL_TOKEN` do
/// host/servidor. Sem segredo configurado ou token inválido, recusa (0 auto-255).
pub fn promote_key_255(sgdb: Option<&str>, key: &str, hitl_token: &str) -> Result<(), String> {
    let expected = std::env::var("AETHER_HITL_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "promote_key_255: AETHER_HITL_TOKEN ausente no host".to_string())?;
    let presented = hitl_token.trim();
    if presented.is_empty() || !crate::core::ct::token_eq(presented, &expected) {
        return Err("promote_key_255: hitl_token inválido".into());
    }
    let spec = sgdb.ok_or_else(|| "sgdb ausente".to_string())?;
    let cfg = SgdbConfig::from_env();
    let mut client: SgdbClient<Box<dyn Transport>> = open(spec, cfg).map_err(|e| e.to_string())?;
    client
        .call_tool(
            "curate",
            Json::obj([
                ("op", Json::str("set_authority")),
                ("key", Json::str(key)),
                ("authority", Json::num(255.0)),
            ]),
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn caps_json(c: &LanguageCaps) -> Json {
    Json::obj([
        ("cost", Json::num(f64::from(c.cost))),
        ("risk", Json::str(c.risk.label())),
        ("latency_ms_p99", Json::num(f64::from(c.latency_ms_p99))),
        ("needs_model", Json::Bool(c.needs_model)),
        (
            "backend",
            Json::str(if scribe_opt_in() {
                "gemma_scribe_or_template"
            } else {
                "template"
            }),
        ),
    ])
}

fn dec_json(d: &DecTomadaStatus) -> Json {
    Json::obj([
        ("enabled", Json::Bool(d.enabled)),
        ("backend", Json::str(d.backend)),
        ("degraded", Json::Bool(d.degraded)),
        (
            "note",
            Json::str(
                "AND Vega∧gemma opt-in; só bank active; candidate nunca no bus; não gera prosa; não promove 255",
            ),
        ),
    ])
}

#[allow(dead_code)]
fn _risk_label(r: Risk) -> &'static str {
    r.label()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oov_abstain_nao_sei() {
        let turn = run_trio_turn("xyzzy blorp", &TrioOpts::default());
        assert_eq!(turn.verdict, "abstain");
        assert!(turn.content.starts_with("não sei"));
        assert!(turn.evidence.to_string().contains("tnl_in_version"));
    }

    #[test]
    fn ask_brasil_produz_certified_ou_abstain() {
        let turn = run_trio_turn("ask Brasil capital", &TrioOpts::default());
        assert!(
            matches!(turn.verdict, "cite" | "act" | "abstain" | "propose"),
            "{}",
            turn.verdict
        );
        if turn.verdict == "abstain" {
            assert!(turn.content.starts_with("não sei"));
        } else {
            assert!(!turn.content.is_empty());
        }
    }

    #[test]
    fn trio_dec_status_le_politica_do_agente() {
        let env = crate::agent::dec_status::test_env::VegaEnv::clear();
        let mut mem = crate::agent::policy::PolicyMemory::new();
        mem.propose(crate::agent::dec_status::VEGA_POLICY_KEY, "1");
        let cfg = AgentConfig {
            policy: Some(mem),
            ..AgentConfig::default()
        };
        let opts = TrioOpts {
            agent_cfg: Some(cfg),
            ..TrioOpts::default()
        };
        assert!(trio_dec_status(&opts).enabled);
        assert!(!trio_dec_status(&TrioOpts::default()).enabled);
        env.set_vega("0");
        assert!(!trio_dec_status(&opts).enabled);
    }

    #[test]
    fn promote_key_255_exige_hitl_token() {
        let err = promote_key_255(Some("mock"), "md/L3/k", "").unwrap_err();
        assert!(
            err.contains("AETHER_HITL_TOKEN") || err.contains("hitl_token"),
            "{err}"
        );
    }
}
