//! T-HTTP — GET allowlist (A4 / G-A4). Deny-default; sem POST.
//!
//! Por default **não abre socket** (`http_fetch=false`): só valida a política.
//! Com `http_fetch=true` e host na lista, faz GET HTTP/1.1 mínimo via
//! `std::net::TcpStream`.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::agent::tool::{
    Cost, Goal, GoalKind, Risk, Tool, ToolContext, ToolError, ToolOutcome, ToolSchema, WorldState,
    AUTHORITY_QUARANTINE,
};
use crate::agent::{Claim, ExpertId, WorldPolicy};
use crate::core::certificate::Provenance;

/// Extrai host lowercase de uma URL `http(s)://…` ou `host/path`.
pub fn normalize_host(url: &str) -> Result<String, ToolError> {
    let raw = url.trim();
    if raw.is_empty() {
        return Err(ToolError::InvalidArgs("url vazia".into()));
    }
    let without_scheme = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
        .unwrap_or(raw);
    let hostport = without_scheme.split('/').next().unwrap_or("");
    let host = hostport
        .split(':')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if host.is_empty() || host.contains("..") {
        return Err(ToolError::InvalidArgs("host inválido".into()));
    }
    Ok(host)
}

fn host_allowed(host: &str, allow: &[String]) -> bool {
    allow.iter().any(|h| h.eq_ignore_ascii_case(host))
}

/// Pol?tica SSRF: s? unicast global. Loopback/privado/link-local/CGNAT/
/// documenta??o/benchmark/multicast/reservado e IPv6 ULA/link-local/mapped
/// para endere?o bloqueado s?o recusados (fail-closed).
pub fn ip_allowed(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => ipv4_allowed(v4),
        IpAddr::V6(v6) => ipv6_allowed(v6),
    }
}

fn ipv4_allowed(v4: Ipv4Addr) -> bool {
    let [a, b, c, _] = v4.octets();
    if a == 0 || a == 10 || a == 127 || a >= 224 {
        return false;
    }
    if a == 100 && (64..=127).contains(&b) {
        return false; // CGNAT 100.64.0.0/10
    }
    if a == 169 && b == 254 {
        return false; // link-local / metadados de cloud
    }
    if a == 172 && (16..=31).contains(&b) {
        return false;
    }
    if a == 192 && b == 168 {
        return false;
    }
    if a == 192 && b == 0 && (c == 0 || c == 2) {
        return false; // IETF protocol / TEST-NET-1
    }
    if a == 192 && b == 88 && c == 99 {
        return false;
    }
    if a == 198 && (b == 18 || b == 19) {
        return false; // benchmark
    }
    if a == 198 && b == 51 && c == 100 {
        return false; // TEST-NET-2
    }
    if a == 203 && b == 0 && c == 113 {
        return false; // TEST-NET-3
    }
    // 240/4 j? coberto por a >= 224 (broadcast inclu?do).
    true
}

fn ipv6_allowed(v6: Ipv6Addr) -> bool {
    let s = v6.segments();
    if v6.is_unspecified() || v6.is_loopback() || v6.is_multicast() {
        return false;
    }
    // ULA fc00::/7, link-local fe80::/10, site-local deprecated fec0::/10.
    if (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfe80 || (s[0] & 0xffc0) == 0xfec0 {
        return false;
    }
    // Documenta??o 2001:db8::/32 e Teredo 2001::/32.
    if s[0] == 0x2001 && (s[1] == 0x0db8 || s[1] == 0) {
        return false;
    }
    // IPv4-mapped ::ffff:a.b.c.d e IPv4-compatible ::a.b.c.d.
    if s[0] == 0 && s[1] == 0 && s[2] == 0 && s[3] == 0 && s[4] == 0 {
        if s[5] == 0xffff || s[5] == 0 {
            let v4 = Ipv4Addr::new(
                (s[6] >> 8) as u8,
                (s[6] & 0xff) as u8,
                (s[7] >> 8) as u8,
                (s[7] & 0xff) as u8,
            );
            return ipv4_allowed(v4);
        }
        return false;
    }
    // 6to4 2002::/16: o IPv4 embutido tamb?m precisa ser global.
    if s[0] == 0x2002 {
        let v4 = Ipv4Addr::new(
            (s[1] >> 8) as u8,
            (s[1] & 0xff) as u8,
            (s[2] >> 8) as u8,
            (s[2] & 0xff) as u8,
        );
        return ipv4_allowed(v4);
    }
    true
}

/// `http.get`
#[derive(Debug)]
pub struct HttpGetTool {
    hosts: Vec<String>,
    fetch: bool,
}

impl HttpGetTool {
    /// Nova tool com a política de mundo.
    pub fn new(policy: &WorldPolicy) -> Self {
        Self {
            hosts: policy.http_hosts.clone(),
            fetch: policy.http_fetch,
        }
    }
}

impl Tool for HttpGetTool {
    fn name(&self) -> &'static str {
        "http.get"
    }

    fn schema(&self) -> ToolSchema {
        ToolSchema {
            name: "http.get",
            description: "GET HTTP allowlisted (sem POST); fetch opt-in",
            args: &["url"],
            kinds: &[GoalKind::Retrieve, GoalKind::Answer],
        }
    }

    fn cost(&self) -> Cost {
        Cost {
            ms: 25.0,
            tokens: 0,
        }
    }

    fn risk(&self) -> Risk {
        Risk::Medium
    }

    fn affordance(&self, goal: &Goal, _state: &WorldState) -> f32 {
        if goal.url.is_some()
            && (goal.relation.as_deref() == Some("http.get") || goal.kind == GoalKind::Retrieve)
        {
            if goal.relation.as_deref() == Some("http.get") {
                1.0
            } else if goal.path.is_none() && goal.mcp_name.is_none() {
                0.35
            } else {
                0.0
            }
        } else {
            0.0
        }
    }

    fn preconditions(&self, goal: &Goal, state: &WorldState) -> bool {
        self.affordance(goal, state) > 0.0
    }

    fn dry_run(&self, goal: &Goal, _ctx: &ToolContext) -> Result<(), ToolError> {
        let url = goal
            .url
            .as_deref()
            .ok_or_else(|| ToolError::InvalidArgs("url ausente".into()))?;
        if url.trim().to_ascii_lowercase().starts_with("https://") && self.fetch {
            // TLS fora do escopo A4 mínimo — deny honesto.
            return Err(ToolError::Precondition(
                "https exige sidecar; use http:// em fetch local ou desligue fetch".into(),
            ));
        }
        let host = normalize_host(url)?;
        if !host_allowed(&host, &self.hosts) {
            return Err(ToolError::Precondition(format!(
                "host `{host}` fora da allowlist"
            )));
        }
        Ok(())
    }

    fn call(&mut self, goal: &Goal, ctx: &mut ToolContext) -> Result<ToolOutcome, ToolError> {
        self.dry_run(goal, ctx)?;
        let url = goal
            .url
            .as_deref()
            .ok_or_else(|| ToolError::InvalidArgs("url ausente".into()))?;
        let host = normalize_host(url)?;
        if !self.fetch {
            return Ok(ToolOutcome {
                claims: vec![Claim::new(
                    host.clone(),
                    "http.get",
                    "allowlist_ok_network_off",
                    1.0,
                    AUTHORITY_QUARANTINE,
                    ExpertId::Memory,
                    Provenance::Inferred,
                )],
                confidence: 1.0,
                detail: format!(
                    "http.get policy-ok fetch=false host={host} scope={:?} trace={}",
                    ctx.scope, ctx.trace_id
                ),
                ..ToolOutcome::default()
            });
        }
        let body = http_get_plain(url, &host)?;
        let preview: String = body.chars().take(2_048).collect();
        Ok(ToolOutcome {
            claims: vec![Claim::new(
                host,
                "http.get",
                preview,
                1.0,
                AUTHORITY_QUARANTINE,
                ExpertId::Memory,
                Provenance::Inferred,
            )],
            confidence: 1.0,
            detail: format!(
                "http.get ok scope={:?} trace={} bytes={}",
                ctx.scope,
                ctx.trace_id,
                body.len()
            ),
            ..ToolOutcome::default()
        })
    }
}

fn http_get_plain(url: &str, host: &str) -> Result<String, ToolError> {
    // R4: path derivado só de índices ASCII (`find` devolve fronteira de char)
    // e validado antes de virar request line. Antes: CR/LF/espaço passavam
    // direto → request-smuggling contra o host allowlisted.
    let after_scheme = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .unwrap_or(url);
    let raw_path = after_scheme
        .find('/')
        .map(|i| &after_scheme[i..])
        .unwrap_or("/");
    let path = if raw_path.is_empty() { "/" } else { raw_path };
    if path.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return Err(ToolError::InvalidArgs(
            "http.get: path com CR/LF/espaço/controle (anti-smuggling)".into(),
        ));
    }
    // R4 + SSRF: resolve todos os endereços e valida `ip_allowed` em TODOS antes
    // de abrir qualquer socket (fail-closed contra DNS rebinding / dual-stack).
    let addrs: Vec<std::net::SocketAddr> = (host, 80u16)
        .to_socket_addrs()
        .map_err(|e| ToolError::Failed(format!("resolve: {e}")))?
        .collect();
    if addrs.is_empty() {
        return Err(ToolError::Failed("host sem endereço".into()));
    }
    for addr in &addrs {
        if !ip_allowed(addr.ip()) {
            return Err(ToolError::Precondition(format!(
                "http.get: endereço bloqueado por política SSRF ({})",
                addr.ip()
            )));
        }
    }
    let mut last_err = None;
    let mut stream_opt = None;
    for addr in &addrs {
        match TcpStream::connect_timeout(addr, Duration::from_secs(5)) {
            Ok(s) => {
                stream_opt = Some(s);
                break;
            }
            Err(e) => last_err = Some(e),
        }
    }
    let mut stream = stream_opt.ok_or_else(|| {
        ToolError::Failed(format!(
            "connect: {}",
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "nenhum endereço acessível".into())
        ))
    })?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();
    let req = format!("GET {path} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| ToolError::Failed(format!("write: {e}")))?;
    let mut buf = Vec::new();
    stream
        .take(64 * 1024)
        .read_to_end(&mut buf)
        .map_err(|e| ToolError::Failed(format!("read: {e}")))?;
    let text = String::from_utf8_lossy(&buf);
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_string())
        .unwrap_or_else(|| text.into_owned());
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_get_plain_bloqueia_ssrf_loopback() {
        let err = http_get_plain("http://127.0.0.1/", "127.0.0.1")
            .expect_err("loopback deve ser recusado por ip_allowed");
        assert!(
            matches!(err, ToolError::Precondition(_)),
            "esperado Precondition SSRF, veio: {err:?}"
        );
    }
}
