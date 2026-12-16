//! Sonda JEPA via contrato `/embed` do sidecar.
//!
//! **É sonda, não gate:** mede Recall@K, separação good/bad e resíduo de
//! Procrustes, imprime JSON e não promove nada. O critério de aceitação só
//! congela depois, num gate separado (regra “sonda ≠ claim”).
//!
//! Uso:
//! ```text
//! jepa_probe --selftest
//! jepa_probe --url http://127.0.0.1:8788/embed --manifest pares.jsonl --k 5
//! ```
//! Cada linha do manifesto: `{"scene_id":"s1","text":"uma legenda"}`.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use aether_engine::agent::jepa::procrustes_residual;
use aether_engine::json::Json;

fn main() {
    if let Err(err) = run() {
        eprintln!("jepa_probe: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--selftest") {
        return selftest();
    }
    let mut url = "http://127.0.0.1:8788/embed".to_string();
    let mut manifest: Option<String> = None;
    let mut k = 5usize;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--url" => {
                url = args.get(i + 1).ok_or("--url sem valor")?.clone();
                i += 2;
            }
            "--manifest" => {
                manifest = Some(args.get(i + 1).ok_or("--manifest sem valor")?.clone());
                i += 2;
            }
            "--k" => {
                k = args
                    .get(i + 1)
                    .ok_or("--k sem valor")?
                    .parse()
                    .map_err(|e| format!("--k inválido: {e}"))?;
                i += 2;
            }
            other => return Err(format!("argumento desconhecido `{other}`")),
        }
    }
    let manifest = manifest.ok_or("--manifest é obrigatório (ou use --selftest)")?;
    let text =
        std::fs::read_to_string(&manifest).map_err(|e| format!("leitura {manifest}: {e}"))?;
    let mut rows: Vec<(String, String)> = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let doc = Json::parse(line).map_err(|e| format!("linha {}: {e}", line_no + 1))?;
        let scene = doc
            .get("scene_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("linha {}: sem scene_id", line_no + 1))?;
        let text = doc
            .get("text")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("linha {}: sem text", line_no + 1))?;
        rows.push((scene.to_string(), text.to_string()));
    }
    if rows.is_empty() {
        return Err("manifesto vazio".into());
    }

    let mut vectors = Vec::with_capacity(rows.len());
    for (_, text) in &rows {
        vectors.push(embed(&url, text)?);
    }
    let dim = vectors.first().map_or(0, Vec::len);
    if dim == 0 {
        return Err("embedding vazio".into());
    }
    if vectors.iter().any(|v| v.len() != dim) {
        return Err("dims diferentes entre embeddings (era misturada?)".into());
    }

    let k = k.min(rows.len().saturating_sub(1)).max(1);
    let mut hits = 0usize;
    let mut same_best = 0.0f64;
    let mut same_n = 0usize;
    let mut other_best = 0.0f64;
    let mut other_n = 0usize;
    for i in 0..rows.len() {
        let mut ranked: Vec<(usize, f32)> = (0..rows.len())
            .filter(|j| *j != i)
            .map(|j| (j, cosine(&vectors[i], &vectors[j])))
            .collect();
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        if ranked.iter().take(k).any(|(j, _)| rows[*j].0 == rows[i].0) {
            hits += 1;
        }
        let same = ranked
            .iter()
            .filter(|(j, _)| rows[*j].0 == rows[i].0)
            .map(|(_, s)| f64::from(*s))
            .fold(f64::NEG_INFINITY, f64::max);
        if same.is_finite() {
            same_best += same;
            same_n += 1;
        }
        let other = ranked
            .iter()
            .filter(|(j, _)| rows[*j].0 != rows[i].0)
            .map(|(_, s)| f64::from(*s))
            .fold(f64::NEG_INFINITY, f64::max);
        if other.is_finite() {
            other_best += other;
            other_n += 1;
        }
    }

    // Alinhamento entre duas observações da mesma cena (quando existirem).
    let mut scenes: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    scenes.sort_unstable();
    scenes.dedup();
    let mut a = Vec::new();
    let mut b = Vec::new();
    for scene in &scenes {
        let idx: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.0 == *scene)
            .map(|(i, _)| i)
            .collect();
        if idx.len() >= 2 {
            a.push(vectors[idx[0]].clone());
            b.push(vectors[idx[1]].clone());
        }
    }
    let residual = if a.len() >= 2 && a.len() >= dim {
        procrustes_residual(&a, &b).ok()
    } else {
        None
    };

    let report = Json::obj([
        ("kind", Json::str("probe")),
        ("promotes", Json::Bool(false)),
        ("url", Json::str(&url)),
        ("manifest", Json::str(&manifest)),
        ("n", Json::num(rows.len() as f64)),
        ("dim", Json::num(dim as f64)),
        ("scenes", Json::num(scenes.len() as f64)),
        ("k", Json::num(k as f64)),
        ("recall_at_k", Json::num(hits as f64 / rows.len() as f64)),
        (
            "mean_best_same_scene",
            Json::num(if same_n > 0 {
                same_best / same_n as f64
            } else {
                0.0
            }),
        ),
        (
            "mean_best_other_scene",
            Json::num(if other_n > 0 {
                other_best / other_n as f64
            } else {
                0.0
            }),
        ),
        (
            "procrustes_residual",
            residual.map_or(Json::Null, |r| Json::num(f64::from(r))),
        ),
        (
            "note",
            Json::str("sonda exploratoria; nao promove fato nem congela gate"),
        ),
    ]);
    println!("{}", report);
    Ok(())
}

fn embed(url: &str, text: &str) -> Result<Vec<f32>, String> {
    let (host, port, path) = parse_http(url)?;
    let body = Json::obj([("text", Json::str(text))]).to_string();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect((host.as_str(), port))
        .map_err(|e| format!("conecta {host}:{port}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .map_err(|e| format!("timeout: {e}"))?;
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("envia: {e}"))?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| format!("lê: {e}"))?;
    let (head, body) = response
        .split_once("\r\n\r\n")
        .ok_or("resposta HTTP sem corpo")?;
    if !head.starts_with("HTTP/1.1 200") && !head.starts_with("HTTP/1.0 200") {
        return Err(format!(
            "HTTP não-200: {}",
            head.lines().next().unwrap_or("")
        ));
    }
    let doc = Json::parse(body).map_err(|e| format!("JSON do /embed: {e}"))?;
    let arr = doc
        .get("embedding")
        .and_then(|v| v.as_arr())
        .ok_or("/embed sem `embedding`")?;
    Ok(arr
        .iter()
        .filter_map(|v| v.as_f64().map(|x| x as f32))
        .collect())
}

fn parse_http(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or("apenas http:// é suportado")?;
    let (authority, path) = match rest.find('/') {
        Some(pos) => (&rest[..pos], &rest[pos..]),
        None => (rest, "/embed"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (
            host.to_string(),
            port.parse::<u16>().map_err(|e| format!("porta: {e}"))?,
        ),
        None => (authority.to_string(), 80),
    };
    if host.is_empty() {
        return Err("host vazio".into());
    }
    Ok((host, port, path.to_string()))
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na > 0.0 && nb > 0.0 {
        dot / (na.sqrt() * nb.sqrt())
    } else {
        0.0
    }
}

fn selftest() -> Result<(), String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().expect("accept");
        let mut buf = [0u8; 4096];
        let _ = socket.read(&mut buf).expect("read");
        let body = r#"{"embedding":[1.0,0.0,0.5]}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        socket
            .write_all(response.as_bytes())
            .expect("write response");
    });
    let got = embed(&format!("http://{addr}/embed"), "oi")?;
    server.join().map_err(|_| "thread do servidor falhou")?;
    if got != vec![1.0, 0.0, 0.5] {
        return Err(format!("selftest: esperado [1,0,0.5], veio {got:?}"));
    }
    println!(
        "{}",
        Json::obj([
            ("selftest", Json::str("ok")),
            ("kind", Json::str("probe")),
            ("promotes", Json::Bool(false)),
        ])
    );
    Ok(())
}
