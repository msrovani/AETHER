//! Gate **F2** — T-MCP real: JSON-RPC 2.0 sobre stdio, allowlist dupla,
//! timeout com `kill`, erro de tool ≠ sucesso, e escopo/trace na evidência.
//!
//! Roda contra `tools/fake_mcp_server.py` (python da máquina). Com a feature
//! `mcp` desligada este arquivo nem compila — `mcp.call` continua o proxy
//! tipado do P1.

#![cfg(all(feature = "agent", feature = "mcp"))]

use aether_engine::agent::mcp_client::{self, McpClient};
use aether_engine::agent::tool::{Budget, Goal, Risk};
use aether_engine::agent::{AgentConfig, ToolAgent, WorldPolicy};

fn python() -> String {
    std::env::var("AETHER_TEST_PYTHON").unwrap_or_else(|_| "python".to_string())
}

fn fake_server_cmd() -> String {
    format!(
        "{} -u {}/tools/fake_mcp_server.py",
        python(),
        env!("CARGO_MANIFEST_DIR")
    )
}

fn world(allow: &[&str]) -> WorldPolicy {
    WorldPolicy {
        sandbox_root: std::env::temp_dir().join("aether-mcp-gate"),
        http_hosts: vec![],
        http_fetch: false,
        mcp_allow: allow.iter().map(|s| s.to_string()).collect(),
    }
}

fn agent(world: WorldPolicy) -> ToolAgent {
    let cfg = AgentConfig {
        world,
        ..AgentConfig::default()
    };
    ToolAgent::new(&cfg)
}

fn budget() -> Budget {
    Budget {
        max_steps: 2,
        max_ms: 10_000,
        max_tokens: 0,
    }
}

fn clear_env() {
    for k in [
        "AETHER_MCP",
        "AETHER_MCP_SERVERS",
        "AETHER_MCP_ALLOW",
        "AETHER_MCP_TIMEOUT_MS",
    ] {
        std::env::remove_var(k);
    }
}

#[test]
fn f2_t_mcp_real_allowlist_timeout_e_escopo() {
    let _env_lock = aether_engine::test_env::env_test_lock();
    clear_env();

    // 0) Sem env, nada de transporte: o stub do P1 continua no comando.
    assert!(!mcp_client::enabled(), "off por default");

    std::env::set_var("AETHER_MCP", "1");
    std::env::set_var("AETHER_MCP_SERVERS", format!("fake={}", fake_server_cmd()));
    std::env::set_var("AETHER_MCP_TIMEOUT_MS", "4000");

    let spec = mcp_client::servers_from_env()
        .into_iter()
        .find(|s| s.name == "fake")
        .expect("servidor fake declarado");
    let client = McpClient::new(spec);

    // 1) initialize + tools/list
    let tools = client.list_tools().expect("tools/list");
    let names: Vec<String> = tools
        .iter()
        .filter_map(|t| t.get("name").and_then(|v| v.as_str()).map(str::to_string))
        .collect();
    assert_eq!(names, vec!["echo", "boom", "slow"], "tools descobertas");

    // 2) tools/call feliz (args derivados do schema: `query`)
    let args = mcp_client::args_for_tool(&client, "fake", "echo", "oi");
    let out = client.call_tool("echo", &args).expect("echo");
    assert!(
        out.to_text().contains("echo:oi"),
        "retorno do servidor: {}",
        out.to_text()
    );

    // 3) tool que falha não pode virar sucesso
    let err = client
        .call_tool("boom", &args)
        .expect_err("isError=false obrigatório");
    assert!(err.contains("tool error"), "{err}");

    // 4) tool desconhecida: erro JSON-RPC, não pânico
    let err = client.call_tool("nao_existe", &args).expect_err("erro rpc");
    assert!(err.contains("mcp error"), "{err}");

    // 5) timeout mata o processo e volta como Err
    std::env::set_var("AETHER_MCP_TIMEOUT_MS", "200");
    let slow = McpClient::new(
        mcp_client::servers_from_env()
            .into_iter()
            .find(|s| s.name == "fake")
            .unwrap(),
    );
    let err = slow.call_tool("slow", &args).expect_err("timeout");
    assert!(err.contains("timeout"), "{err}");
    std::env::set_var("AETHER_MCP_TIMEOUT_MS", "4000");

    // 6) Allowlist dupla: `policy.mcp_allow` ∪ `AETHER_MCP_ALLOW`.
    std::env::set_var("AETHER_MCP_ALLOW", "fake.echo");
    let mut a = agent(world(&[]));
    let mut goal = Goal::mcp_call("fake.echo");
    goal.query = Some("oi".into());
    let goal = goal.with_budget(budget(), Risk::Medium);
    let solved = a.solve(&goal);
    assert!(solved.success, "{}", solved.rationale);
    let detail = solved
        .outcome
        .as_ref()
        .map(|o| o.detail.clone())
        .unwrap_or_default();
    assert!(detail.contains("mcp.real"), "fala com o servidor: {detail}");
    assert!(detail.contains("trace="), "auditável: {detail}");
    assert!(detail.contains("scope="), "isolado por escopo: {detail}");

    // 7) Tool fora da allowlist nem chega ao transporte.
    let mut b = agent(world(&["fake.echo"]));
    let mut denied = Goal::mcp_call("fake.boom");
    denied.query = Some("x".into());
    let denied = denied.with_budget(budget(), Risk::Medium);
    let solved = b.solve(&denied);
    assert!(!solved.success, "fora da allowlist não executa");

    // 8) Allowlist estática preservada, mas sem transporte real = abstenção
    // honesta (V-06: nada de claim `authorized` fabricada).
    std::env::remove_var("AETHER_MCP_ALLOW");
    let mut c = agent(world(&["memory.recall"]));
    let mut stub = Goal::mcp_call("memory.recall");
    stub.query = Some("x".into());
    let stub = stub.with_budget(budget(), Risk::Medium);
    let solved = c.solve(&stub);
    assert!(!solved.success, "{}", solved.rationale);
    let detail = solved
        .outcome
        .as_ref()
        .map(|o| o.detail.clone())
        .unwrap_or_default();
    assert!(
        !detail.contains("mcp.real"),
        "servidor não declarado não fala com transporte real: {detail}"
    );
    assert!(
        solved.outcome.as_ref().is_none_or(|o| o.claims.is_empty()),
        "sem claim fabricada: {detail}"
    );

    clear_env();
}
