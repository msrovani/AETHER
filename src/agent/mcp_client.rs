//! Cliente MCP real (JSON-RPC 2.0 sobre stdio) — feature `mcp`.
//!
//! O `mcp.call` do P1 era um **proxy tipado**: só reconhecia três nomes e não
//! abria transporte. Esta é a peça que faltava para as conexões do OpenJarvis
//! virarem tomadas: o AETHER fala com servidores MCP externos (tools nativas,
//! connectors, speech) sem portar nada para Rust.
//!
//! Travas (mesmo modelo de confiança de `backend.rs`):
//!
//! * `AETHER_MCP_SERVERS="nome=cmd;nome2=cmd2"` é **config confiável** do
//!   operador; `cmd` passa por [`parse_cmd`] (prog concreto, sem shell).
//! * Nome de tool tem de estar na allowlist (`policy.mcp_allow` +
//!   `AETHER_MCP_ALLOW`), sempre no formato `servidor.tool`.
//! * Argumentos vêm de dado do chamador: nunca vão em argv (vão no JSON-RPC),
//!   tamanho limitado, e o retorno é truncado.
//! * Timeout em **toda** leitura; o processo é morto no fim de cada chamada
//!   (sem daemon órfão, sem fd vazando).
//! * Autoridade do retorno é sempre quarentena — a tool externa nunca promove
//!   nada; `act` continua exigindo HITL.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::agent::backend::parse_cmd;
use crate::json::Json;

/// Argumentos máximos enviados a uma tool (JSON serializado).
pub const MCP_MAX_ARGS: usize = 32 * 1024;

/// Retorno máximo aceito de uma tool (JSON serializado).
pub const MCP_MAX_RESULT: usize = 64 * 1024;

/// Timeout padrão (ms) de handshake + chamada.
pub const MCP_TIMEOUT_MS: u64 = 5_000;

/// Servidor MCP declarado pelo operador.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServerSpec {
    /// Nome curto (`jarvis`, `connectors`…).
    pub name: String,
    /// Comando concreto (`python -m ...`), sem shell.
    pub cmd: String,
}

/// `AETHER_MCP=1|true` — liga o cliente real (sem ele, `mcp.call` segue stub).
pub fn enabled() -> bool {
    std::env::var("AETHER_MCP")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Timeout de chamada (`AETHER_MCP_TIMEOUT_MS`).
pub fn timeout_ms() -> u64 {
    std::env::var("AETHER_MCP_TIMEOUT_MS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(MCP_TIMEOUT_MS)
}

/// `AETHER_MCP_SERVERS="nome=cmd;nome2=cmd2"` → servidores válidos.
///
/// Entradas sem `=` ou com nome vazio são ignoradas (config quebrada não
/// derruba a borda); `cmd` repetido no mesmo nome vale a primeira ocorrência.
pub fn servers_from_env() -> Vec<McpServerSpec> {
    let raw = std::env::var("AETHER_MCP_SERVERS").unwrap_or_default();
    let mut out: Vec<McpServerSpec> = Vec::new();
    for part in raw.split(';') {
        let part = part.trim();
        let Some((name, cmd)) = part.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let cmd = cmd.trim();
        if name.is_empty() || cmd.is_empty() || out.iter().any(|s| s.name == name) {
            continue;
        }
        out.push(McpServerSpec {
            name: name.to_string(),
            cmd: cmd.to_string(),
        });
    }
    out
}

/// `AETHER_MCP_ALLOW="srv.tool,srv2.tool2"` — allowlist declarada.
pub fn allow_from_env() -> Vec<String> {
    std::env::var("AETHER_MCP_ALLOW")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// Separa `servidor.tool` e confere se o servidor existe.
pub fn split_tool(name: &str) -> Option<(String, String)> {
    let (server, tool) = name.split_once('.')?;
    let server = server.trim();
    let tool = tool.trim();
    if server.is_empty() || tool.is_empty() {
        return None;
    }
    Some((server.to_string(), tool.to_string()))
}

/// Cliente de um servidor (sessão curta: abre, usa, mata).
#[derive(Clone, Debug)]
pub struct McpClient {
    spec: McpServerSpec,
    timeout: Duration,
}

impl McpClient {
    /// Cliente para um servidor declarado.
    pub fn new(spec: McpServerSpec) -> Self {
        Self {
            spec,
            timeout: Duration::from_millis(timeout_ms()),
        }
    }

    /// Cliente para `nome`, se declarado em `AETHER_MCP_SERVERS`.
    pub fn for_server(name: &str) -> Option<Self> {
        servers_from_env()
            .into_iter()
            .find(|s| s.name == name)
            .map(Self::new)
    }

    /// `tools/list` — schemas das tools do servidor.
    pub fn list_tools(&self) -> Result<Vec<Json>, String> {
        let mut s = self.session()?;
        let deadline = Instant::now() + self.timeout;
        s.send(&request(2.0, "tools/list", Json::Obj(Vec::new())))?;
        let result = s.recv_for(2, deadline)?;
        Ok(result
            .get("tools")
            .and_then(|t| t.as_arr())
            .map(|a| a.to_vec())
            .unwrap_or_default())
    }

    /// `tools/call` — executa `tool` com `args`.
    pub fn call_tool(&self, tool: &str, args: &Json) -> Result<Json, String> {
        let encoded = args.to_text();
        if encoded.len() > MCP_MAX_ARGS {
            return Err(format!(
                "mcp args acima do teto ({} > {MCP_MAX_ARGS})",
                encoded.len()
            ));
        }
        let mut s = self.session()?;
        let deadline = Instant::now() + self.timeout;
        s.send(&request(
            2.0,
            "tools/call",
            Json::obj([("name", Json::str(tool)), ("arguments", args.clone())]),
        ))?;
        let result = s.recv_for(2, deadline)?;
        let text = result.to_text();
        if text.len() > MCP_MAX_RESULT {
            return Err(format!("mcp result acima do teto ({} bytes)", text.len()));
        }
        // `isError: true` no resultado MCP = falha da tool, não do transporte.
        if result.get("isError").and_then(Json::as_bool) == Some(true) {
            return Err(format!("mcp tool error: {text}"));
        }
        Ok(result)
    }

    /// Abre sessão e faz o handshake (`initialize` + `notifications/initialized`).
    fn session(&self) -> Result<Session, String> {
        let mut session = Session::open(&self.spec)?;
        let deadline = Instant::now() + self.timeout;
        session.send(&request(
            1.0,
            "initialize",
            Json::obj([
                ("protocolVersion", Json::str("2024-11-05")),
                ("capabilities", Json::Obj(Vec::new())),
                (
                    "clientInfo",
                    Json::obj([
                        ("name", Json::str("aether")),
                        ("version", Json::str(env!("CARGO_PKG_VERSION"))),
                    ]),
                ),
            ]),
        ))?;
        let _init = session.recv_for(1, deadline)?;
        session.send(&Json::obj([
            ("jsonrpc", Json::str("2.0")),
            ("method", Json::str("notifications/initialized")),
        ]))?;
        Ok(session)
    }
}

fn request(id: f64, method: &str, params: Json) -> Json {
    Json::obj([
        ("jsonrpc", Json::str("2.0")),
        ("id", Json::num(id)),
        ("method", Json::str(method)),
        ("params", params),
    ])
}

/// Processo filho com leitor em thread + deadline por mensagem.
struct Session {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<String>,
}

impl Session {
    fn open(spec: &McpServerSpec) -> Result<Self, String> {
        let (prog, args) = parse_cmd(&spec.cmd)?;
        let mut cmd = Command::new(&prog);
        cmd.args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            // Servidor MCP é código de terceiro: não herda AETHER_HITL_TOKEN
            // nem AETHER_UNDO_TOKEN. Só o mínimo para o processo rodar.
            .env_clear();
        for key in ["PATH", "SystemRoot", "TEMP", "TMP", "HOME", "USERPROFILE"] {
            if let Ok(v) = std::env::var(key) {
                cmd.env(key, v);
            }
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("mcp spawn `{}` ({}): {e}", spec.name, prog))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "mcp stdout ausente".to_string())?;
        // Fila limitada + linha limitada: servidor MCP hostil não cresce
        // memória sem teto (antes: `lines()` + canal ilimitado).
        let (tx, rx) = mpsc::sync_channel(64);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                match reader
                    .by_ref()
                    .take(MCP_MAX_RESULT as u64)
                    .read_line(&mut line)
                {
                    Ok(0) => break,
                    Ok(n) if n >= MCP_MAX_RESULT && !line.ends_with('\n') => break,
                    Ok(_) => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "mcp stdin ausente".to_string())?;
        Ok(Self { child, stdin, rx })
    }

    fn send(&mut self, msg: &Json) -> Result<(), String> {
        let mut line = msg.to_text();
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("mcp stdin: {e}"))
    }

    /// Espera a resposta de `id`, ignorando notificações e ruído.
    fn recv_for(&mut self, id: u64, deadline: Instant) -> Result<Json, String> {
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(format!("mcp timeout esperando id={id}"));
            }
            let line = self
                .rx
                .recv_timeout(remaining)
                .map_err(|_| format!("mcp timeout esperando id={id}"))?;
            let Ok(value) = Json::parse(&line) else {
                continue; // stdout de log do servidor não é protocolo
            };
            if value.get("id").and_then(Json::as_u64) != Some(id) {
                continue;
            }
            if let Some(err) = value.get("error") {
                return Err(format!("mcp error: {}", err.to_text()));
            }
            return Ok(value.get("result").cloned().unwrap_or(Json::Null));
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Schema de `servidor.tool`, com cache por processo (um handshake extra por
/// tool, não por chamada). Falha de descoberta não é cacheada: tenta de novo.
pub fn tool_schema(client: &McpClient, server: &str, tool: &str) -> Json {
    static CACHE: OnceLock<Mutex<HashMap<String, Json>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = format!("{server}.{tool}");
    if let Some(hit) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return hit;
    }
    let schema = client
        .list_tools()
        .ok()
        .and_then(|tools| {
            tools
                .into_iter()
                .find(|t| t.get("name").and_then(Json::as_str) == Some(tool))
        })
        .unwrap_or(Json::Null);
    if schema != Json::Null {
        if let Ok(mut c) = cache.lock() {
            c.insert(key, schema.clone());
        }
    }
    schema
}

/// Argumentos para uma tool a partir do schema descoberto.
pub fn args_for_tool(client: &McpClient, server: &str, tool: &str, query: &str) -> Json {
    args_for_schema(&tool_schema(client, server, tool), query)
}

/// Argumentos heurísticos para uma tool: usa o único campo obrigatório do
/// `inputSchema` quando existe; senão manda `{"query": ...}`.
///
/// Isso faz `web_search` (args `{query}`) e `gmail.search` (`{q}`) funcionarem
/// sem tabela de mapeamento por tool. Schema ausente → `query`.
pub fn args_for_schema(expected: &Json, query: &str) -> Json {
    let fields = expected
        .get("inputSchema")
        .and_then(|s| s.get("required"))
        .and_then(|r| r.as_arr());
    match fields {
        Some(req) if req.len() == 1 => {
            let name = req[0].as_str().unwrap_or("query");
            Json::obj([(name, Json::str(query))])
        }
        _ => Json::obj([("query", Json::str(query))]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_de_servidores_e_tolerante() {
        let _env_lock = crate::test_env::env_test_lock();
        std::env::set_var(
            "AETHER_MCP_SERVERS",
            "jarvis=python -m openjarvis.mcp.servers.tools; lixo ;= vazio;x=cmd2;jarvis=ignorado",
        );
        let servers = servers_from_env();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].name, "jarvis");
        assert!(servers[0].cmd.contains("tools"));
        assert_eq!(servers[1].name, "x");
        std::env::remove_var("AETHER_MCP_SERVERS");
    }

    #[test]
    fn allowlist_e_split() {
        let _env_lock = crate::test_env::env_test_lock();
        std::env::set_var(
            "AETHER_MCP_ALLOW",
            "jarvis.web_search, connectors.gmail_search ",
        );
        let allow = allow_from_env();
        assert_eq!(allow, vec!["jarvis.web_search", "connectors.gmail_search"]);
        assert_eq!(
            split_tool("jarvis.web_search"),
            Some(("jarvis".into(), "web_search".into()))
        );
        assert_eq!(split_tool("sem_ponto"), None);
        assert_eq!(split_tool(".vazio"), None);
        std::env::remove_var("AETHER_MCP_ALLOW");
    }

    #[test]
    fn args_pelo_schema() {
        let schema = Json::obj([(
            "inputSchema",
            Json::obj([("required", Json::Arr(vec![Json::str("q")]))]),
        )]);
        let args = args_for_schema(&schema, "gatos");
        assert_eq!(args.get("q").and_then(Json::as_str), Some("gatos"));
        // Schema sem `required` → query
        let args = args_for_schema(&Json::Null, "x");
        assert_eq!(args.get("query").and_then(Json::as_str), Some("x"));
    }
}
