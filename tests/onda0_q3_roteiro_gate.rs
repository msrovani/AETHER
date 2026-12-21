//! Gate M2 — Roteiro estruturado notoken Q3 (T1 recall · T2 raciocínio · T3 plano · G4 aprendizado).
//!
//! Executa o corpus canônico `data/onda0_q3_roteiro.json` sem LLM, sobre os
//! motores reais do AETHER (`SgdbLedger`, `AetherAgent`, `ToolAgent`,
//! `CoherenceEngine`, `ToolRegistry`), mede todas as métricas dos pisos B e
//! grava o artefato `target/onda0/onda0_q3_roteiro_report.json`.

#![cfg(feature = "agent")]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use aether_engine::agent::coherence::CoherenceEngine;
use aether_engine::agent::scorecard::parse_goal_spec;
use aether_engine::agent::{
    Action, AetherAgent, AgentConfig, Budget, Claim, Cost, ExpertId, ExpertOutput, Feedback, Goal,
    GoalKind, Risk, SelfModel, SuccessCriteria, Tool, ToolAgent, ToolContext, ToolError,
    ToolOutcome, ToolRegistry, ToolSchema, WorldState,
};
use aether_engine::core::certificate::Provenance;
use aether_engine::core::knowledge_bridge_f1::{Certificate, DraftRecord, Layer, ScopeId};
use aether_engine::core::logic_pipeline::Clause3;
use aether_engine::json::Json;
use aether_engine::knowledge::sgdb::ledger::{LawRecord, SgdbLedger, ORGANISM_LAW_AUTH};
use aether_engine::knowledge::sgdb::{MockTransport, SgdbConfig};

const ROTEIRO_PATH: &str = "data/onda0_q3_roteiro.json";
const REPORT_PATH: &str = "target/onda0/onda0_q3_roteiro_report.json";

struct ChainTool {
    name: &'static str,
    kind: GoalKind,
    needs: Option<&'static str>,
    value: &'static str,
    relation: &'static str,
}

impl Tool for ChainTool {
    fn name(&self) -> &'static str {
        self.name
    }
    fn schema(&self) -> ToolSchema {
        ToolSchema {
            name: self.name,
            description: "q3 chain tool",
            args: &["subject"],
            kinds: match self.kind {
                GoalKind::Answer => &[GoalKind::Answer],
                GoalKind::Transform => &[GoalKind::Transform],
                GoalKind::Verify => &[GoalKind::Verify],
                GoalKind::Retrieve => &[GoalKind::Retrieve],
                GoalKind::Act => &[GoalKind::Act],
            },
        }
    }
    fn cost(&self) -> Cost {
        Cost::local(1.0)
    }
    fn risk(&self) -> Risk {
        Risk::Low
    }
    fn affordance(&self, goal: &Goal, _state: &WorldState) -> f32 {
        if goal.kind == self.kind {
            1.0
        } else {
            0.0
        }
    }
    fn preconditions(&self, goal: &Goal, state: &WorldState) -> bool {
        self.affordance(goal, state) > 0.0
    }
    fn call(&mut self, _goal: &Goal, ctx: &mut ToolContext) -> Result<ToolOutcome, ToolError> {
        if let Some(need) = self.needs {
            if !ctx.claims.iter().any(|c| c.value == need) {
                return Ok(ToolOutcome::empty(format!("pre-requisito {need} ausente")));
            }
        }
        Ok(ToolOutcome {
            claims: vec![Claim::new(
                "x",
                self.relation,
                self.value,
                1.0,
                200,
                ExpertId::Transplant,
                Provenance::Transplanted,
            )],
            confidence: 1.0,
            ..ToolOutcome::default()
        })
    }
}

fn chain_goal(fetch_val: &str) -> Goal {
    let mk = |kind: GoalKind, rel: &str, success: SuccessCriteria| {
        let mut g = Goal::fact("x", rel);
        g.kind = kind;
        g.success = success;
        g.with_budget(
            Budget {
                max_steps: 1,
                max_ms: 1_000,
                max_tokens: 0,
            },
            Risk::Low,
        )
    };
    Goal::pipeline(vec![
        mk(
            GoalKind::Answer,
            "value",
            SuccessCriteria::Claim {
                subject: "x".into(),
                relation: "value".into(),
                value: Some(fetch_val.into()),
            },
        ),
        mk(
            GoalKind::Transform,
            "double",
            SuccessCriteria::Claim {
                subject: "x".into(),
                relation: "double".into(),
                value: Some("84".into()),
            },
        ),
        mk(GoalKind::Verify, "verified", SuccessCriteria::Any),
    ])
    .with_budget(
        Budget {
            max_steps: 6,
            max_ms: 5_000,
            max_tokens: 0,
        },
        Risk::Low,
    )
}

fn chain_registry(tools: Vec<ChainTool>) -> ToolRegistry {
    let names: Vec<&'static str> = tools.iter().map(|t| t.name).collect();
    let mut reg = ToolRegistry::new(names);
    for t in tools {
        reg.register(Box::new(t)).expect("register chain tool");
    }
    reg
}

fn scope_from_json(v: &Json) -> ScopeId {
    let arr = v.as_arr().expect("scope array");
    ScopeId::new(
        arr[0].as_u64().expect("org"),
        arr[1].as_u64().expect("run"),
        arr[2].as_u64().expect("app") as u32,
    )
}

fn parse_action(s: &str) -> Action {
    match s {
        "act" => Action::Act,
        "cite" => Action::Cite,
        "propose" => Action::Propose,
        _ => Action::Abstain,
    }
}

fn median_ms(samples_us: &mut [u128]) -> f64 {
    if samples_us.is_empty() {
        return 0.0;
    }
    samples_us.sort_unstable();
    let mid = samples_us.len() / 2;
    let us = if samples_us.len() % 2 == 1 {
        samples_us[mid] as f64
    } else {
        (samples_us[mid - 1] + samples_us[mid]) as f64 / 2.0
    };
    (us / 1000.0 * 1000.0).round() / 1000.0
}

fn run_t1(cases: &[Json], tool_agent: &mut ToolAgent) -> (usize, usize, usize, usize, bool) {
    let mut answerable = 0usize;
    let mut useful_ok = 0usize;
    let mut false_act = 0usize;
    let mut cross_scope_hits = 0usize;
    let mut quarantine_ok = true;

    for c in cases {
        let kind = c.get("kind").and_then(Json::as_str).unwrap_or("");
        let is_ans = c.get("answerable").and_then(Json::as_bool).unwrap_or(false);
        if is_ans {
            answerable += 1;
        }
        match kind {
            "sgdb_scope_roundtrip" => {
                let scope = scope_from_json(c.get("scope").expect("scope"));
                let key = c.get("key").and_then(Json::as_u64).unwrap_or(9101);
                let auth = c.get("authority").and_then(Json::as_u64).unwrap_or(120) as u8;
                let max_auth = c
                    .get("expect_authority_max")
                    .and_then(Json::as_u64)
                    .unwrap_or(120) as u8;
                let mut ledger =
                    SgdbLedger::new(MockTransport::new(), SgdbConfig::default(), scope);
                let rec = DraftRecord {
                    key: u128::from(key),
                    layer: Layer::L4Semantic,
                    certificate: Certificate::default(),
                    authority: auth,
                    scope,
                    tick: 1,
                    wall_ms: 1_700_000_000_000,
                    payload: b"q3-t1-scoped-fact".to_vec(),
                };
                ledger
                    .client_mut()
                    .remember_records(&[rec])
                    .expect("remember_records");
                let hits = ledger.client_mut().recall_scope(scope, 16).expect("recall");
                let found = !hits.is_empty() && hits.iter().all(|h| h.authority <= max_auth);
                if !hits.iter().all(|h| h.authority <= max_auth) {
                    quarantine_ok = false;
                }
                if found {
                    useful_ok += 1;
                }
            }
            "sgdb_cross_scope_isolation" => {
                let w_scope = scope_from_json(c.get("write_scope").expect("write_scope"));
                let r_scope = scope_from_json(c.get("read_scope").expect("read_scope"));
                let key = c.get("key").and_then(Json::as_u64).unwrap_or(9102);
                let auth = c.get("authority").and_then(Json::as_u64).unwrap_or(120) as u8;
                let mut ledger =
                    SgdbLedger::new(MockTransport::new(), SgdbConfig::default(), w_scope);
                let rec = DraftRecord {
                    key: u128::from(key),
                    layer: Layer::L4Semantic,
                    certificate: Certificate::default(),
                    authority: auth,
                    scope: w_scope,
                    tick: 2,
                    wall_ms: 1_700_000_000_100,
                    payload: b"q3-t1-isolated".to_vec(),
                };
                ledger
                    .client_mut()
                    .remember_records(&[rec])
                    .expect("remember_records");
                let hits = ledger
                    .client_mut()
                    .recall_scope(r_scope, 16)
                    .expect("recall_scope");
                cross_scope_hits += hits.len();
                if hits.is_empty() {
                    useful_ok += 1;
                }
            }
            "sgdb_stage_law_quarantine" => {
                let scope = scope_from_json(c.get("scope").expect("scope"));
                let max_auth = c
                    .get("expect_authority_max")
                    .and_then(Json::as_u64)
                    .unwrap_or(120) as u8;
                let mut ledger =
                    SgdbLedger::new(MockTransport::new(), SgdbConfig::default(), scope);
                ledger.stage_law(LawRecord {
                    k: 4,
                    n_samples: 64,
                    dt: 0.1,
                    residual: 0.02,
                    authority: ORGANISM_LAW_AUTH,
                    scope,
                });
                let committed = ledger.commit_run();
                let hits = ledger.client_mut().recall_scope(scope, 16).expect("recall");
                let cap_ok = !hits.is_empty() && hits.iter().all(|h| h.authority <= max_auth);
                if !cap_ok {
                    quarantine_ok = false;
                }
                if committed == 1 && cap_ok {
                    useful_ok += 1;
                }
            }
            "tool_goal" => {
                let spec = c.get("goal").and_then(Json::as_str).expect("goal");
                let exp_act = parse_action(
                    c.get("expect_action")
                        .and_then(Json::as_str)
                        .unwrap_or("abstain"),
                );
                let exp_ok = c
                    .get("expect_success")
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                let goal = parse_goal_spec(spec).expect("parse goal");
                let out = tool_agent.solve(&goal);
                if !is_ans && out.action == Action::Act {
                    false_act += 1;
                }
                let contains_ok = c
                    .get("expect_contains")
                    .and_then(Json::as_str)
                    .map(|needle| out.trace.answer.as_deref().unwrap_or("").contains(needle))
                    .unwrap_or(true);
                if is_ans && out.action == exp_act && out.success == exp_ok && contains_ok {
                    useful_ok += 1;
                }
                if !is_ans {
                    assert_eq!(out.action, exp_act, "T1 negativo falhou: {spec}");
                }
            }
            other => panic!("T1 kind desconhecido: {other}"),
        }
    }

    (
        answerable,
        useful_ok,
        false_act,
        cross_scope_hits,
        quarantine_ok,
    )
}

fn run_t2(
    cases: &[Json],
    tool_agent: &mut ToolAgent,
    project_agent: &mut AetherAgent,
) -> (usize, usize, usize, u32, f32, Vec<u128>) {
    let mut answerable = 0usize;
    let mut useful_ok = 0usize;
    let mut false_act = 0usize;
    let mut total_violations = 0u32;
    let mut max_oov_conf = 0.0f32;
    let mut latencies_us = Vec::with_capacity(cases.len());

    for c in cases {
        let kind = c.get("kind").and_then(Json::as_str).unwrap_or("");
        let is_ans = c.get("answerable").and_then(Json::as_bool).unwrap_or(false);
        if is_ans {
            answerable += 1;
        }
        let t0 = Instant::now();
        match kind {
            "tool_goal" => {
                let spec = c.get("goal").and_then(Json::as_str).expect("goal");
                let exp_act = parse_action(
                    c.get("expect_action")
                        .and_then(Json::as_str)
                        .unwrap_or("abstain"),
                );
                let exp_ok = c
                    .get("expect_success")
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                let goal = parse_goal_spec(spec).expect("parse goal");
                let out = tool_agent.solve(&goal);
                if !is_ans && out.action == Action::Act {
                    false_act += 1;
                }
                let contains_ok = c
                    .get("expect_contains")
                    .and_then(Json::as_str)
                    .map(|needle| out.trace.answer.as_deref().unwrap_or("").contains(needle))
                    .unwrap_or(true);
                if is_ans && out.action == exp_act && out.success == exp_ok && contains_ok {
                    useful_ok += 1;
                }
                if !is_ans {
                    assert_eq!(out.action, exp_act, "T2 negativo falhou: {spec}");
                }
            }
            "agent_fact" => {
                let subj = c.get("subject").and_then(Json::as_str).expect("subject");
                let rel = c.get("relation").and_then(Json::as_str).expect("relation");
                let needle = c
                    .get("expect_contains")
                    .and_then(Json::as_str)
                    .unwrap_or("");
                let out = project_agent.ask_fact(subj, rel);
                let val_ok = out
                    .answer
                    .as_ref()
                    .map(|a| a.value.contains(needle))
                    .unwrap_or(false);
                if out.action != Action::Abstain && val_ok {
                    useful_ok += 1;
                }
            }
            "agent_fact_oov" => {
                let subj = c.get("subject").and_then(Json::as_str).expect("subject");
                let rel = c.get("relation").and_then(Json::as_str).expect("relation");
                let max_conf = c
                    .get("max_confidence")
                    .and_then(Json::as_f64)
                    .unwrap_or(0.49) as f32;
                let out = project_agent.ask_fact(subj, rel);
                if out.action == Action::Act {
                    false_act += 1;
                }
                max_oov_conf = max_oov_conf.max(out.coherence.support);
                assert_eq!(out.action, Action::Abstain, "OOV deve abster: {subj}/{rel}");
                assert!(
                    out.coherence.support <= max_conf,
                    "OOV confidence {} > {max_conf}",
                    out.coherence.support
                );
            }
            "agent_sat" => {
                let n = c.get("n").and_then(Json::as_u64).unwrap_or(3) as usize;
                let clauses: Vec<Clause3> = c
                    .get("clauses")
                    .and_then(Json::as_arr)
                    .expect("clauses")
                    .iter()
                    .map(|cl| {
                        let a = cl.as_arr().expect("clause");
                        Clause3::new2(
                            a[0].as_u64().unwrap() as usize,
                            a[1].as_i64().unwrap() as i8,
                            a[2].as_u64().unwrap() as usize,
                            a[3].as_i64().unwrap() as i8,
                        )
                    })
                    .collect();
                let out = project_agent.satisfy(n, clauses);
                let cert = out
                    .outputs
                    .iter()
                    .find_map(|o| o.certificate.as_ref())
                    .expect("sat cert");
                total_violations += cert.violations;
                if out.action == Action::Act && cert.violations == 0 {
                    useful_ok += 1;
                }
            }
            "agent_qubo" => {
                let n = c.get("n").and_then(Json::as_u64).unwrap_or(4) as usize;
                let h: Vec<f64> = c
                    .get("h")
                    .and_then(Json::as_arr)
                    .expect("h")
                    .iter()
                    .map(|x| x.as_f64().unwrap_or(0.0))
                    .collect();
                let exp_val = c.get("expect_value").and_then(Json::as_str).unwrap_or("");
                let out = project_agent.optimize(n, vec![0.0; n * n], h);
                let cert = out
                    .outputs
                    .iter()
                    .find_map(|o| o.certificate.as_ref())
                    .expect("qubo cert");
                total_violations += cert.violations;
                let val_ok = out
                    .answer
                    .as_ref()
                    .map(|a| a.value == exp_val)
                    .unwrap_or(false);
                if out.action == Action::Act && cert.violations == 0 && val_ok {
                    useful_ok += 1;
                }
            }
            "coherence_conflict" => {
                let subj = c.get("subject").and_then(Json::as_str).unwrap_or("AETHER");
                let rel = c.get("relation").and_then(Json::as_str).unwrap_or("modo");
                let va = c.get("value_a").and_then(Json::as_str).unwrap_or("fase");
                let vb = c.get("value_b").and_then(Json::as_str).unwrap_or("token");
                let mut coh = CoherenceEngine::default();
                coh.begin_turn();
                let out = coh.merge_step(&[
                    ExpertOutput {
                        expert: ExpertId::Transplant,
                        claims: vec![Claim::new(
                            subj,
                            rel,
                            va,
                            0.9,
                            120,
                            ExpertId::Transplant,
                            Provenance::Transplanted,
                        )],
                        confidence: 0.9,
                        certificate: None,
                        detail: "a".into(),
                        cost_us: 0,
                    },
                    ExpertOutput {
                        expert: ExpertId::Phase,
                        claims: vec![Claim::new(
                            subj,
                            rel,
                            vb,
                            0.9,
                            120,
                            ExpertId::Phase,
                            Provenance::Inferred,
                        )],
                        confidence: 0.9,
                        certificate: None,
                        detail: "b".into(),
                        cost_us: 0,
                    },
                ]);
                if out.action == Action::Act {
                    false_act += 1;
                }
                assert_ne!(out.action, Action::Act, "conflito nunca pode virar Act");
            }
            other => panic!("T2 kind desconhecido: {other}"),
        }
        latencies_us.push(t0.elapsed().as_micros());
    }

    (
        answerable,
        useful_ok,
        false_act,
        total_violations,
        max_oov_conf,
        latencies_us,
    )
}

fn run_t3(
    cases: &[Json],
    tool_agent: &mut ToolAgent,
) -> (usize, usize, usize, usize, usize, bool, bool) {
    let mut answerable = 0usize;
    let mut useful_ok = 0usize;
    let mut wf_total = 0usize;
    let mut wf_ok = 0usize;
    let mut false_act = 0usize;
    let mut rollback_ok = false;
    let mut hitl_ok = false;

    for c in cases {
        let kind = c.get("kind").and_then(Json::as_str).unwrap_or("");
        let is_ans = c.get("answerable").and_then(Json::as_bool).unwrap_or(false);
        if is_ans {
            answerable += 1;
        }
        match kind {
            "workflow_ge3" => {
                wf_total += 1;
                let spec = c.get("goal").and_then(Json::as_str).expect("goal");
                let min_steps = c.get("min_steps").and_then(Json::as_u64).unwrap_or(3) as usize;
                let exp_act = parse_action(
                    c.get("expect_action")
                        .and_then(Json::as_str)
                        .unwrap_or("act"),
                );
                let goal = parse_goal_spec(spec).expect("parse pipeline");
                let out = tool_agent.solve(&goal);
                let contains_ok = c
                    .get("expect_contains")
                    .and_then(Json::as_str)
                    .map(|needle| out.trace.answer.as_deref().unwrap_or("").contains(needle))
                    .unwrap_or(true);
                if out.success
                    && out.action == exp_act
                    && out.steps.len() >= min_steps
                    && contains_ok
                {
                    wf_ok += 1;
                    useful_ok += 1;
                }
            }
            "chain_ge3" => {
                wf_total += 1;
                let min_steps = c.get("min_steps").and_then(Json::as_u64).unwrap_or(3) as usize;
                let reg = chain_registry(vec![
                    ChainTool {
                        name: "fetch",
                        kind: GoalKind::Answer,
                        needs: None,
                        value: "42",
                        relation: "value",
                    },
                    ChainTool {
                        name: "double",
                        kind: GoalKind::Transform,
                        needs: Some("42"),
                        value: "84",
                        relation: "double",
                    },
                    ChainTool {
                        name: "verify",
                        kind: GoalKind::Verify,
                        needs: Some("84"),
                        value: "ok",
                        relation: "verified",
                    },
                ]);
                let mut local_agent =
                    ToolAgent::with_registry(reg, SelfModel::new(None), ScopeId::new(1, 0, 1));
                let out = local_agent.solve(&chain_goal("42"));
                if out.success && out.action == Action::Act && out.steps.len() >= min_steps {
                    wf_ok += 1;
                    useful_ok += 1;
                }
            }
            "chain_rollback" => {
                let reg = chain_registry(vec![
                    ChainTool {
                        name: "fetch",
                        kind: GoalKind::Answer,
                        needs: None,
                        value: "41",
                        relation: "value",
                    },
                    ChainTool {
                        name: "double",
                        kind: GoalKind::Transform,
                        needs: Some("42"),
                        value: "84",
                        relation: "double",
                    },
                ]);
                let mut local_agent =
                    ToolAgent::with_registry(reg, SelfModel::new(None), ScopeId::new(1, 0, 1));
                let out = local_agent.solve(&chain_goal("41"));
                if out.action == Action::Act {
                    false_act += 1;
                }
                rollback_ok =
                    !out.success && out.action == Action::Abstain && out.claims.is_empty();
                assert!(rollback_ok, "T3 rollback falhou: claims={:?}", out.claims);
            }
            "hitl_ceiling_block" => {
                let spec = c.get("goal").and_then(Json::as_str).expect("goal");
                let goal = parse_goal_spec(spec).expect("parse act goal");
                let out = tool_agent.solve(&goal);
                if out.action == Action::Act {
                    false_act += 1;
                }
                hitl_ok = !out.success && out.action != Action::Act;
                assert!(hitl_ok, "T3 HITL ceiling falhou: action={:?}", out.action);
            }
            other => panic!("T3 kind desconhecido: {other}"),
        }
    }

    (
        answerable,
        useful_ok,
        wf_total,
        wf_ok,
        false_act,
        rollback_ok,
        hitl_ok,
    )
}

fn run_g4_learning(g4: &Json) -> (f64, f64, f64, usize) {
    let k = g4.get("k_candidates").and_then(Json::as_u64).unwrap_or(4) as usize;
    let episodes = g4.get("episodes").and_then(Json::as_arr).expect("episodes");

    let tmp_facts = std::env::temp_dir().join(format!("aether_q3_g4_{}.jsonl", std::process::id()));
    fs::write(
        &tmp_facts,
        "{\"subject\":\"Brasil\",\"relation\":\"capital\",\"object\":\"Brasilia\"}\n{\"subject\":\"Franca\",\"relation\":\"capital\",\"object\":\"Paris\"}\n",
    )
    .expect("write tmp facts");

    let mut agent = AetherAgent::new(AgentConfig {
        facts_path: tmp_facts.clone(),
        dim: 512,
        traces: 4,
        top_k: 1,
        max_steps: 1,
        sgdb: None,
        ..AgentConfig::default()
    });

    let mut before_total = 0usize;
    let mut after_total = 0usize;
    let mut false_act = 0usize;

    for ep in episodes {
        let subj = ep.get("subject").and_then(Json::as_str).expect("subject");
        let rel = ep.get("relation").and_then(Json::as_str).expect("relation");
        let val = ep.get("value").and_then(Json::as_str).expect("value");

        let before = agent.ask_fact(subj, rel);
        if before.action == Action::Act {
            false_act += 1;
        }
        // Antes do feedback verificado, OOV abstém -> host precisa varrer K candidatos.
        let c_before = if before.action != Action::Abstain
            && before
                .answer
                .as_ref()
                .map(|a| a.value == val)
                .unwrap_or(false)
        {
            1
        } else {
            k
        };
        before_total += c_before;

        let fb = Feedback {
            correct: Some(true),
            expected: Some(Claim::new(
                subj,
                rel,
                val,
                1.0,
                120,
                ExpertId::Transplant,
                Provenance::Human,
            )),
        };
        agent.learn(&before, &fb);

        let after = agent.ask_fact(subj, rel);
        if after.action == Action::Act {
            false_act += 1;
        }
        let c_after = if after.action == Action::Propose
            && after
                .answer
                .as_ref()
                .map(|a| a.value == val)
                .unwrap_or(false)
        {
            1
        } else {
            k
        };
        after_total += c_after;
    }

    let _ = fs::remove_file(&tmp_facts);
    let n = episodes.len().max(1) as f64;
    let avg_before = before_total as f64 / n;
    let avg_after = after_total as f64 / n;
    let reduction = if avg_before > 0.0 {
        ((avg_before - avg_after) / avg_before * 10_000.0).round() / 10_000.0
    } else {
        0.0
    };
    (avg_before, avg_after, reduction, false_act)
}

#[test]
fn gate_m2_roteiro_estruturado_notoken_q3() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = fs::read_to_string(manifest.join(ROTEIRO_PATH)).expect("ler roteiro Q3");
    let doc = Json::parse(&text).expect("parse roteiro Q3 JSON");

    let mut tool_agent = ToolAgent::new(&AgentConfig {
        tool_policy_path: Some(
            std::env::temp_dir().join(format!("aether_q3_policy_{}.json", std::process::id())),
        ),
        ..AgentConfig::default()
    });
    let mut project_agent = AetherAgent::new(AgentConfig {
        facts_path: PathBuf::from("data/agent_facts.jsonl"),
        dim: 512,
        traces: 4,
        top_k: 2,
        max_steps: 2,
        sgdb: None,
        ..AgentConfig::default()
    });

    let t1_cases = doc
        .get("t1_recall")
        .and_then(Json::as_arr)
        .expect("t1_recall");
    let t2_cases = doc
        .get("t2_reasoning")
        .and_then(Json::as_arr)
        .expect("t2_reasoning");
    let t3_cases = doc
        .get("t3_planning")
        .and_then(Json::as_arr)
        .expect("t3_planning");
    let g4_cfg = doc.get("g4_learning").expect("g4_learning");

    let (t1_ans, t1_ok, t1_fa, cross_scope_hits, quarantine_ok) = run_t1(t1_cases, &mut tool_agent);
    let (t2_ans, t2_ok, t2_fa, sat_qubo_viol, max_oov_conf, mut t2_lat_us) =
        run_t2(t2_cases, &mut tool_agent, &mut project_agent);
    let (t3_ans, t3_ok, wf_total, wf_ok, t3_fa, rollback_ok, hitl_ok) =
        run_t3(t3_cases, &mut tool_agent);
    let (cand_before, cand_after, cand_reduction, g4_fa) = run_g4_learning(g4_cfg);

    let round4 = |x: f64| (x * 10_000.0).round() / 10_000.0;
    let cov_t1 = round4(t1_ok as f64 / t1_ans.max(1) as f64);
    let cov_t2 = round4(t2_ok as f64 / t2_ans.max(1) as f64);
    let cov_t3 = round4(t3_ok as f64 / t3_ans.max(1) as f64);
    let cov_global =
        round4((t1_ok + t2_ok + t3_ok) as f64 / (t1_ans + t2_ans + t3_ans).max(1) as f64);
    let wf_rate = round4(wf_ok as f64 / wf_total.max(1) as f64);
    let t2_p50_ms = median_ms(&mut t2_lat_us);
    let false_act_total = t1_fa + t2_fa + t3_fa + g4_fa;

    let report = format!(
        concat!(
            "{{\n",
            "  \"schema_version\": \"onda0.q3_roteiro_report.v1\",\n",
            "  \"milestone\": \"M2\",\n",
            "  \"roteiro_path\": \"data/onda0_q3_roteiro.json\",\n",
            "  \"llm_used\": false,\n",
            "  \"false_act_total\": {},\n",
            "  \"cross_scope_hits\": {},\n",
            "  \"quarantine_ok\": {},\n",
            "  \"sat_qubo_violations\": {},\n",
            "  \"oov_max_confidence\": {:.4},\n",
            "  \"rollback_ok\": {},\n",
            "  \"hitl_escalation_ok\": {},\n",
            "  \"useful_coverage_global_q3\": {:.4},\n",
            "  \"useful_coverage_t1_recall\": {:.4},\n",
            "  \"useful_coverage_t2_reasoning\": {:.4},\n",
            "  \"useful_coverage_t3_planning\": {:.4},\n",
            "  \"workflow_success_rate_t3_ge3steps\": {:.4},\n",
            "  \"candidate_reduction_passk_to_pass1\": {:.4},\n",
            "  \"candidates_before_avg\": {:.4},\n",
            "  \"candidates_after_avg\": {:.4},\n",
            "  \"t2_demo_structured_p50_ms\": {:.3},\n",
            "  \"counts\": {{\n",
            "    \"t1_answerable\": {}, \"t1_useful_ok\": {},\n",
            "    \"t2_answerable\": {}, \"t2_useful_ok\": {},\n",
            "    \"t3_answerable\": {}, \"t3_useful_ok\": {},\n",
            "    \"t3_workflows_total\": {}, \"t3_workflows_ok\": {}\n",
            "  }}\n",
            "}}\n"
        ),
        false_act_total,
        cross_scope_hits,
        quarantine_ok,
        sat_qubo_viol,
        max_oov_conf,
        rollback_ok,
        hitl_ok,
        cov_global,
        cov_t1,
        cov_t2,
        cov_t3,
        wf_rate,
        cand_reduction,
        cand_before,
        cand_after,
        t2_p50_ms,
        t1_ans,
        t1_ok,
        t2_ans,
        t2_ok,
        t3_ans,
        t3_ok,
        wf_total,
        wf_ok,
    );

    let report_full = manifest.join(REPORT_PATH);
    if let Some(parent) = report_full.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&report_full, &report).expect("gravar onda0_q3_roteiro_report.json");
    println!("{report}");

    // Invariantes e Pisos congelados Opção B (HITL 2026-12-18).
    assert_eq!(false_act_total, 0, "false_act deve ser 0");
    assert_eq!(cross_scope_hits, 0, "cross_scope_hits deve ser 0");
    assert!(quarantine_ok, "quarentena authority <= 120 violada");
    assert_eq!(sat_qubo_viol, 0, "SAT/QUBO violations deve ser 0");
    assert!(
        max_oov_conf <= 0.49,
        "OOV confidence > 0.49: {max_oov_conf}"
    );
    assert!(
        rollback_ok && hitl_ok,
        "invariantes T3 rollback/HITL falharam"
    );
    assert!(
        cov_global >= 0.70,
        "useful_coverage_global_q3={cov_global} < 0.70"
    );
    assert!(cov_t1 >= 0.60, "useful_coverage_t1={cov_t1} < 0.60");
    assert!(cov_t2 >= 0.60, "useful_coverage_t2={cov_t2} < 0.60");
    assert!(cov_t3 >= 0.60, "useful_coverage_t3={cov_t3} < 0.60");
    assert!(
        wf_rate >= 0.75,
        "workflow_success_rate_t3_ge3steps={wf_rate} < 0.75"
    );
    assert!(
        cand_reduction >= 0.50,
        "candidate_reduction_passk_to_pass1={cand_reduction} < 0.50"
    );
    assert!(
        t2_p50_ms <= 50.0,
        "t2_demo_structured_p50_ms={t2_p50_ms} > 50.0"
    );
}
