//! T-MCP — call tipada por nome allowlisted (A4 / G-A4).
//!
//! Duas camadas, uma lei:
//!
//! * **Proxy tipado (default)**: sem cliente genérico; só nomes na allowlist e
//!   args validados de forma mínima. Superfície inicial: `memory.recall`,
//!   `memory.write`, `sgdb.context`.
//! * **Cliente real (feature `mcp` + `AETHER_MCP=1`)**: `servidor.tool` é
//!   resolvido contra `AETHER_MCP_SERVERS` e executado por JSON-RPC sobre
//!   stdio ([`crate::agent::mcp_client`]). A allowlist continua sendo quem
//!   manda: nome fora dela nem chega ao transporte.
//!
//! Em ambas, o retorno entra como claim de **quarentena**: tool externa não
//! promove autoridade, e `act` segue exigindo HITL.

use crate::agent::tool::{
    Cost, Goal, GoalKind, Risk, Tool, ToolContext, ToolError, ToolOutcome, ToolSchema, WorldState,
    AUTHORITY_QUARANTINE,
};
use crate::agent::{Claim, ExpertId, WorldPolicy};
use crate::core::certificate::Provenance;

/// `mcp.call`
#[derive(Debug)]
pub struct McpCallTool {
    allow: Vec<String>,
}

impl McpCallTool {
    /// Nova tool com a política de mundo.
    ///
    /// A allowlist efetiva é `policy.mcp_allow` **mais** `AETHER_MCP_ALLOW`
    /// (config declarada pelo operador, mesma classe de confiança de
    /// `AETHER_*_CMD`). Sem a env, o comportamento é idêntico ao P1.
    pub fn new(policy: &WorldPolicy) -> Self {
        let mut allow = policy.mcp_allow.clone();
        for extra in allowlist_from_env() {
            if !allow.iter().any(|n| n == &extra) {
                allow.push(extra);
            }
        }
        Self { allow }
    }

    /// Allowlist efetiva (diagnóstico/teste).
    pub fn allow(&self) -> &[String] {
        &self.allow
    }

    fn allowed(&self, name: &str) -> bool {
        self.allow.iter().any(|n| n == name)
    }
}

/// `AETHER_MCP_ALLOW` (lista separada por vírgula), sem a feature `mcp`.
#[cfg(not(feature = "mcp"))]
fn allowlist_from_env() -> Vec<String> {
    std::env::var("AETHER_MCP_ALLOW")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(feature = "mcp")]
fn allowlist_from_env() -> Vec<String> {
    crate::agent::mcp_client::allow_from_env()
}

impl Tool for McpCallTool {
    fn name(&self) -> &'static str {
        "mcp.call"
    }

    fn schema(&self) -> ToolSchema {
        ToolSchema {
            name: "mcp.call",
            description: "invoke MCP tipado (só nomes na allowlist)",
            args: &["mcp_name", "query"],
            kinds: &[GoalKind::Act, GoalKind::Retrieve, GoalKind::Answer],
        }
    }

    fn cost(&self) -> Cost {
        Cost::local(4.0)
    }

    fn risk(&self) -> Risk {
        Risk::Medium
    }

    fn affordance(&self, goal: &Goal, _state: &WorldState) -> f32 {
        if goal.mcp_name.is_some()
            && (goal.relation.as_deref() == Some("mcp.call") || goal.kind == GoalKind::Act)
        {
            1.0
        } else {
            0.0
        }
    }

    fn preconditions(&self, goal: &Goal, state: &WorldState) -> bool {
        self.affordance(goal, state) > 0.0
    }

    fn dry_run(&self, goal: &Goal, _ctx: &ToolContext) -> Result<(), ToolError> {
        let name = goal
            .mcp_name
            .as_deref()
            .ok_or_else(|| ToolError::InvalidArgs("mcp_name ausente".into()))?;
        if !self.allowed(name) {
            return Err(ToolError::Precondition(format!(
                "mcp `{name}` fora da allowlist"
            )));
        }
        Ok(())
    }

    fn call(&mut self, goal: &Goal, ctx: &mut ToolContext) -> Result<ToolOutcome, ToolError> {
        self.dry_run(goal, ctx)?;
        let name = goal.mcp_name.as_deref().unwrap();
        let query = goal
            .query
            .clone()
            .or_else(|| goal.subject.clone())
            .unwrap_or_default();

        // T-MCP real (opt-in): só quando a feature existe, o env liga e o
        // servidor está declarado. Caso contrário, proxy tipado abaixo.
        #[cfg(feature = "mcp")]
        if let Some(result) = call_real(name, &query, ctx) {
            return result;
        }

        // Proxy tipado: não abre transporte arbitrário; devolve evidência de
        // autorização com scope/trace/authority (G-A4). Integração profunda
        // com SGDB real fica no caminho memory.* já existente.
        let detail = match name {
            "memory.recall" | "sgdb.context" => {
                format!("mcp.ok name={name} mode=recall_proxy query={query}")
            }
            "memory.write" => {
                format!(
                    "mcp.ok name={name} mode=write_proxy query_len={}",
                    query.len()
                )
            }
            other => format!("mcp.ok name={other} mode=typed_stub"),
        };
        Ok(ToolOutcome {
            claims: vec![Claim::new(
                name,
                "mcp.call",
                "authorized",
                1.0,
                AUTHORITY_QUARANTINE,
                ExpertId::Memory,
                Provenance::Inferred,
            )],
            confidence: 1.0,
            detail: format!(
                "{detail} scope={:?} trace={} authority_cap={}",
                ctx.scope, ctx.trace_id, AUTHORITY_QUARANTINE
            ),
            ..ToolOutcome::default()
        })
    }
}

/// Executa `servidor.tool` pelo cliente real; `None` = não aplicável (cai no
/// stub). `Some(Err(..))` = o transporte foi tentado e falhou (abstenção
/// honesta, nunca sucesso fingido).
#[cfg(feature = "mcp")]
fn call_real(
    name: &str,
    query: &str,
    ctx: &mut ToolContext,
) -> Option<Result<ToolOutcome, ToolError>> {
    use crate::agent::mcp_client;
    if !mcp_client::enabled() {
        return None;
    }
    let (server, tool) = mcp_client::split_tool(name)?;
    let client = mcp_client::McpClient::for_server(&server)?;
    let args = mcp_client::args_for_tool(&client, &server, &tool, query);
    Some(match client.call_tool(&tool, &args) {
        Ok(value) => {
            let text: String = value.to_text().chars().take(400).collect();
            Ok(ToolOutcome {
                claims: vec![Claim::new(
                    name,
                    "mcp.call",
                    text,
                    0.9,
                    AUTHORITY_QUARANTINE,
                    ExpertId::Memory,
                    Provenance::Inferred,
                )],
                confidence: 0.8,
                detail: format!(
                    "mcp.real server={server} tool={tool} scope={:?} trace={} authority_cap={}",
                    ctx.scope, ctx.trace_id, AUTHORITY_QUARANTINE
                ),
                ..ToolOutcome::default()
            })
        }
        Err(e) => Err(ToolError::Precondition(format!("mcp `{name}`: {e}"))),
    })
}

/// `mcp.list` — descobre as tools dos servidores declarados.
///
/// Sem a feature (ou sem `AETHER_MCP=1`) responde com a allowlist estática:
/// é o inventário honesto do que **existe**, sem fingir descoberta.
#[derive(Debug)]
pub struct McpListTool {
    allow: Vec<String>,
}

impl McpListTool {
    /// Nova tool com a política de mundo.
    pub fn new(policy: &WorldPolicy) -> Self {
        let mut allow = policy.mcp_allow.clone();
        for extra in allowlist_from_env() {
            if !allow.iter().any(|n| n == &extra) {
                allow.push(extra);
            }
        }
        Self { allow }
    }
}

impl Tool for McpListTool {
    fn name(&self) -> &'static str {
        "mcp.list"
    }

    fn schema(&self) -> ToolSchema {
        ToolSchema {
            name: "mcp.list",
            description: "lista tools MCP declaradas (allowlist + servidores)",
            args: &[],
            kinds: &[GoalKind::Retrieve, GoalKind::Answer],
        }
    }

    fn cost(&self) -> Cost {
        Cost::local(1.0)
    }

    fn risk(&self) -> Risk {
        Risk::Low
    }

    fn affordance(&self, goal: &Goal, _state: &WorldState) -> f32 {
        if goal.relation.as_deref() == Some("mcp.list") {
            1.0
        } else {
            0.0
        }
    }

    fn preconditions(&self, goal: &Goal, state: &WorldState) -> bool {
        self.affordance(goal, state) > 0.0
    }

    fn dry_run(&self, goal: &Goal, _ctx: &ToolContext) -> Result<(), ToolError> {
        if goal.relation.as_deref() != Some("mcp.list") {
            return Err(ToolError::Precondition("relation mcp.list ausente".into()));
        }
        Ok(())
    }

    fn call(&mut self, goal: &Goal, ctx: &mut ToolContext) -> Result<ToolOutcome, ToolError> {
        self.dry_run(goal, ctx)?;
        let mut lines: Vec<String> = Vec::new();

        #[cfg(feature = "mcp")]
        {
            use crate::agent::mcp_client;
            if mcp_client::enabled() {
                for spec in mcp_client::servers_from_env() {
                    let client = mcp_client::McpClient::new(spec.clone());
                    match client.list_tools() {
                        Ok(tools) => {
                            for t in tools {
                                let name = t
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("?")
                                    .to_string();
                                lines.push(format!("{}.{}", spec.name, name));
                            }
                        }
                        Err(e) => lines.push(format!("{}!erro={e}", spec.name)),
                    }
                }
            }
        }

        if lines.is_empty() {
            lines = self.allow.clone();
        }
        let text: String = lines.join(",");
        Ok(ToolOutcome {
            claims: vec![Claim::new(
                "mcp.list",
                "mcp.call",
                text.chars().take(400).collect::<String>(),
                1.0,
                AUTHORITY_QUARANTINE,
                ExpertId::Memory,
                Provenance::Inferred,
            )],
            confidence: 1.0,
            detail: format!(
                "mcp.list declared={} scope={:?} trace={}",
                self.allow.len(),
                ctx.scope,
                ctx.trace_id
            ),
            ..ToolOutcome::default()
        })
    }
}
