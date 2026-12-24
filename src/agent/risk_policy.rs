//! A7 — matriz de risco publicada + kill switch + HITL calibrado.
//!
//! - `Low` → nunca HITL (só teto do goal).
//! - `Medium` → HITL **opcional** (`AETHER_HITL_MEDIUM=1`).
//! - `High` → HITL **sempre** (token casando `AETHER_HITL_TOKEN`).
//! - `AETHER_AGENT_KILL=1` → corta **toda** call (vence teto/token).

use crate::json::Json;

use super::hitl::{HitlKind, HitlRequest};
use super::policy::PolicyMemory;
use super::tool::{
    Effect, Goal, Reversibility, Risk, ToolError, AUTHORITY_HITL, AUTHORITY_QUARANTINE,
};

/// Exigência HITL da matriz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitlRequirement {
    /// Sem pedido humano (Low).
    Never,
    /// Opcional: só se `AETHER_HITL_MEDIUM` ligado.
    Optional,
    /// Sempre (High).
    Always,
}

impl HitlRequirement {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::Optional => "optional",
            Self::Always => "always",
        }
    }
}

/// Linha da matriz publicada (A7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiskRow {
    /// Classe estável.
    pub class: &'static str,
    /// Risco canônico.
    pub risk: Risk,
    /// Política HITL.
    pub hitl: HitlRequirement,
    /// Exemplos de tools.
    pub examples: &'static [&'static str],
}

/// Matriz canônica (não inventar classes fora daqui).
pub const RISK_MATRIX: &[RiskRow] = &[
    RiskRow {
        class: "read_local",
        risk: Risk::Low,
        hitl: HitlRequirement::Never,
        examples: &[
            "fact",
            "arith.eval",
            "sat",
            "qubo",
            "memory.recall",
            "language.parse",
            "code.check",
            "code.ast_grep",
            "code.test",
            "verify",
            "predict.series",
        ],
    },
    RiskRow {
        class: "world_sandbox",
        risk: Risk::Medium,
        hitl: HitlRequirement::Optional,
        examples: &[
            "fs.read",
            "fs.write",
            "http.get",
            "mcp.call",
            "memory.write",
            "code.patch",
            "code.generate",
            "code.apply_proposal",
            "code.loop",
            "code.grammar",
            "code.lm",
            "code.eval",
            "research.query",
        ],
    },
    RiskRow {
        class: "privileged",
        risk: Risk::High,
        hitl: HitlRequirement::Always,
        examples: &["shell.exec", "research.expand", "ask.human", "goal.propose"],
    },
];

/// Chave de política do HITL Medium (env continua vencendo).
pub const HITL_MEDIUM_POLICY_KEY: &str = "risk.hitl_medium";

/// Kill switch global do agente.
pub fn agent_kill_switch() -> bool {
    env_flag("AETHER_AGENT_KILL")
}

/// Medium exige HITL quando ligado (só env).
pub fn hitl_medium_required() -> bool {
    hitl_medium_required_with(None)
}

/// Medium exige HITL: precedência `env > política > default(false)`.
///
/// `AETHER_HITL_MEDIUM` presente vence (inclusive `0`); sem env, a política
/// durável `risk.hitl_medium` decide. Kill switches não entram aqui.
pub fn hitl_medium_required_with(policy: Option<&PolicyMemory>) -> bool {
    if let Some(env) = env_flag_opt("AETHER_HITL_MEDIUM") {
        return env;
    }
    policy
        .and_then(|p| p.get(HITL_MEDIUM_POLICY_KEY))
        .filter(|e| e.authority > 0)
        .map(|e| parse_flag(&e.value))
        .unwrap_or(false)
}

fn parse_flag(v: &str) -> bool {
    matches!(
        v.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on" | "kill"
    )
}

fn env_flag_opt(name: &str) -> Option<bool> {
    std::env::var(name).ok().map(|v| parse_flag(&v))
}

fn env_flag(name: &str) -> bool {
    env_flag_opt(name).unwrap_or(false)
}

/// Exigência efetiva para o risco da tool.
pub fn requirement_for(risk: Risk) -> HitlRequirement {
    match risk {
        Risk::Low => HitlRequirement::Never,
        Risk::Medium => HitlRequirement::Optional,
        Risk::High => HitlRequirement::Always,
    }
}

/// Classe da matriz que casa o nome da tool (fallback pelo risco).
pub fn class_for_tool(name: &str, risk: Risk) -> &'static str {
    for row in RISK_MATRIX {
        if row.examples.contains(&name) {
            return row.class;
        }
    }
    match risk {
        Risk::Low => "read_local",
        Risk::Medium => "world_sandbox",
        Risk::High => "privileged",
    }
}

fn expected_hitl_token() -> Option<String> {
    std::env::var("AETHER_HITL_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

use crate::core::ct::token_eq;

/// Extrai `hitl_token` do `goal.query` (JSON) se presente.
pub fn goal_hitl_token(goal: &Goal) -> Option<String> {
    let raw = goal.query.as_deref()?.trim();
    if raw.is_empty() {
        return None;
    }
    if let Ok(v) = Json::parse(raw) {
        if let Some(t) = v.get("hitl_token").and_then(|t| t.as_str()) {
            let t = t.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

/// Token do goal casa com `AETHER_HITL_TOKEN` do host.
pub fn hitl_token_ok(goal: &Goal) -> bool {
    let Some(expected) = expected_hitl_token() else {
        return false;
    };
    let Some(presented) = goal_hitl_token(goal) else {
        return false;
    };
    token_eq(presented.trim(), &expected)
}

/// Gate A7 **antes** da call (kill → High always → Medium optional).
pub fn gate_before_call(
    tool_name: &str,
    tool_risk: Risk,
    goal: &Goal,
    trace_id: u64,
) -> Result<(), ToolError> {
    gate_before_call_with(tool_name, tool_risk, goal, trace_id, None)
}

/// Gate A7 com **política durável** (`risk.hitl_medium`).
///
/// O kill switch continua exclusivamente em env; só a calibração do HITL
/// Medium consulta a política, com `env > política > default`.
pub fn gate_before_call_with(
    tool_name: &str,
    tool_risk: Risk,
    goal: &Goal,
    trace_id: u64,
    policy: Option<&PolicyMemory>,
) -> Result<(), ToolError> {
    if agent_kill_switch() {
        return Err(ToolError::Failed(
            "AETHER_AGENT_KILL: agente parado (kill switch A7)".into(),
        ));
    }
    let class = class_for_tool(tool_name, tool_risk);
    let req = requirement_for(tool_risk);
    let needs = match req {
        HitlRequirement::Never => false,
        HitlRequirement::Optional => hitl_medium_required_with(policy),
        HitlRequirement::Always => true,
    };
    if !needs {
        return Ok(());
    }
    if hitl_token_ok(goal) {
        return Ok(());
    }
    let reason = match req {
        HitlRequirement::Always => format!(
            "A7: risco high (`{tool_name}` class={class}) exige hitl_token + AETHER_HITL_TOKEN"
        ),
        HitlRequirement::Optional => {
            let src = if env_flag_opt("AETHER_HITL_MEDIUM").is_some() {
                "AETHER_HITL_MEDIUM"
            } else {
                "política risk.hitl_medium"
            };
            format!(
                "A7: HITL Medium ligado ({src}) — `{tool_name}` (class={class}) exige hitl_token"
            )
        }
        HitlRequirement::Never => unreachable!(),
    };
    let hitl = HitlRequest {
        request_id: trace_id,
        kind: HitlKind::Ask,
        reason: reason.clone(),
        from_authority: AUTHORITY_QUARANTINE,
        to_authority: AUTHORITY_QUARANTINE,
        subject: Some(tool_name.into()),
        timeout_ms: 0,
    };
    Err(ToolError::NeedsHuman(format!(
        "{reason} request={}",
        hitl.to_json()
    )))
}

/// Gate de **reversibilidade** antes de emitir um `Effect`.
///
/// Regra dura: `Effect::Irreversible` só passa com sanção humana explícita
/// (`AUTHORITY_HITL == 255`), independentemente da confiança interna. Um
/// `Compensable` passa, mas o chamador registra o raio de compensação no undo
/// log; um `Reversible` passa sempre.
pub fn gate_before_effect(effect: &Effect, authority: u8) -> Result<Reversibility, Reversibility> {
    let rev = effect.reversibility();
    if rev == Reversibility::Irreversible && authority < AUTHORITY_HITL {
        return Err(rev);
    }
    Ok(rev)
}

/// JSON da matriz (artefato / audit).
pub fn matrix_json() -> Json {
    let rows: Vec<Json> = RISK_MATRIX
        .iter()
        .map(|row| {
            Json::obj([
                ("class", Json::str(row.class)),
                ("risk", Json::str(row.risk.label())),
                ("hitl", Json::str(row.hitl.label())),
                (
                    "examples",
                    Json::Arr(row.examples.iter().map(|e| Json::str(*e)).collect()),
                ),
            ])
        })
        .collect();
    Json::obj([
        ("schema", Json::str("aether_risk_matrix/a7")),
        ("kill_env", Json::str("AETHER_AGENT_KILL")),
        ("medium_hitl_env", Json::str("AETHER_HITL_MEDIUM")),
        ("medium_hitl_policy", Json::str(HITL_MEDIUM_POLICY_KEY)),
        ("token_env", Json::str("AETHER_HITL_TOKEN")),
        ("rows", Json::Arr(rows)),
    ])
}

/// Grava artefato da matriz (gate D-G style).
pub fn write_matrix_artifact(path: impl AsRef<std::path::Path>) -> std::io::Result<()> {
    super::tools::fs::write_atomic(path.as_ref(), matrix_json().to_text().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hitl_medium_rejeita_politica_com_authority_zero() {
        let _lock = crate::test_env::env_test_lock();
        let prev = std::env::var("AETHER_HITL_MEDIUM").ok();
        std::env::remove_var("AETHER_HITL_MEDIUM");

        let raw = r#"{"schema":"aether.policy_memory/1","entries":[
            {"key":"risk.hitl_medium","value":"1","authority":0}
        ]}"#;
        let doc = Json::parse(raw).expect("json valido");
        let mem_zero = PolicyMemory::from_json(&doc);
        let enabled_zero = hitl_medium_required_with(Some(&mem_zero));

        let mut mem_ok = PolicyMemory::new();
        mem_ok.propose(HITL_MEDIUM_POLICY_KEY, "1");
        let enabled_ok = hitl_medium_required_with(Some(&mem_ok));

        match prev {
            Some(v) => std::env::set_var("AETHER_HITL_MEDIUM", v),
            None => std::env::remove_var("AETHER_HITL_MEDIUM"),
        }

        assert!(
            !enabled_zero,
            "authority=0 com value=\"1\" nao pode ativar hitl_medium"
        );
        assert!(
            enabled_ok,
            "authority=120 com value=\"1\" deve ativar hitl_medium"
        );
    }
}
