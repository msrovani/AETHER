//! Fase 5+ no dashboard: telemetria edge viva (sensores reais + malha Kuramoto).
//!
//! Lê `target/aether_edge.json` publicado por
//! [`crate::platform::edge_bridge::EdgeBridge`]. Nenhum número é inventado:
//! sem artefato, `present = false` e a UI informa que o nó edge não está ativo.

use std::fs;
use std::path::{Path, PathBuf};

/// Snapshot de telemetria edge para exibição.
#[derive(Clone, Debug, Default)]
pub struct EdgeView {
    pub present: bool,
    pub path: PathBuf,
    pub node_id: u32,
    pub ticks: u64,
    pub order_parameter: f64,
    pub active_peers: u16,
    pub configured_peers: u16,
    pub rx_packets: u64,
    pub sensor_samples: u64,
    pub sensor_jitter_ns: f32,
    pub sensor_load: f32,
    pub sensor_dt_us: f32,
    pub sensor_identity: f32,
    pub sync_achieved: bool,
    pub error: Option<String>,
}

/// Caminho padrão do snapshot JSON do nó edge.
pub fn edge_view_path() -> PathBuf {
    PathBuf::from("target/aether_edge.json")
}

/// Carrega o snapshot de telemetria edge.
pub fn load_edge_view(path: Option<&Path>) -> EdgeView {
    let path = path.map(Path::to_path_buf).unwrap_or_else(edge_view_path);
    let mut view = EdgeView {
        path: path.clone(),
        ..EdgeView::default()
    };
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return view,
        Err(e) => {
            view.error = Some(format!("{e}"));
            return view;
        }
    };
    let v: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            view.error = Some(format!("JSON inválido: {e}"));
            return view;
        }
    };
    if v.get("schema").and_then(|s| s.as_str()) != Some("aether-edge/v1") {
        view.error = Some("schema desconhecido (esperado aether-edge/v1)".into());
        return view;
    }
    let num = |key: &str| -> f64 { v.get(key).and_then(|x| x.as_f64()).unwrap_or(0.0) };
    view.present = true;
    view.node_id = num("node_id") as u32;
    view.ticks = num("ticks") as u64;
    view.order_parameter = num("order_parameter");
    view.active_peers = num("active_peers") as u16;
    view.configured_peers = num("configured_peers") as u16;
    view.rx_packets = num("rx_packets") as u64;
    view.sensor_samples = num("sensor_samples") as u64;
    view.sensor_jitter_ns = num("sensor_jitter_ns") as f32;
    view.sensor_load = num("sensor_load") as f32;
    view.sensor_dt_us = num("sensor_dt_us") as f32;
    view.sensor_identity = num("sensor_identity") as f32;
    view.sync_achieved = v
        .get("sync_achieved")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    view
}

/// Linha compacta de status para o cabeçalho do hub.
pub fn edge_program_line(view: &EdgeView) -> String {
    if !view.present {
        return "EDGE · nó inativo (rode aether-edge)".into();
    }
    format!(
        "EDGE · nó {} · R={:.3} · peers={}/{} · jitter={:.0}ns · load={:.2} · {}",
        view.node_id,
        view.order_parameter,
        view.active_peers,
        view.configured_peers,
        view.sensor_jitter_ns,
        view.sensor_load,
        if view.sync_achieved {
            "SYNC"
        } else {
            "sync em curso"
        }
    )
}

/// Detalhe legível para o painel de ficha.
pub fn edge_detail(view: &EdgeView) -> String {
    if !view.present {
        return format!(
            "Nó edge não publicou telemetria em {}.\nRode `aether-edge --features \"m1,m2,m3,m5,multi_agent\"` para ligar sensores reais + malha Kuramoto.",
            view.path.display()
        );
    }
    format!(
        "Fase 5+ · sensores reais → Kuramoto P2P (UDP 40 B)\n\
         nó={} ticks={} R={:.4} sync={}\n\
         peers ativos={}/{} · pacotes válidos={} · amostras={}\n\
         jitter={:.0} ns · carga={:.3} · cadência={:.0} µs · identidade={:.3}\n\
         fonte: {}",
        view.node_id,
        view.ticks,
        view.order_parameter,
        if view.sync_achieved { "sim" } else { "não" },
        view.active_peers,
        view.configured_peers,
        view.rx_packets,
        view.sensor_samples,
        view.sensor_jitter_ns,
        view.sensor_load,
        view.sensor_dt_us,
        view.sensor_identity,
        view.path.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_reports_inactive() {
        let v = load_edge_view(Some(Path::new(
            "target/definitivamente_nao_existe_edge.json",
        )));
        assert!(!v.present);
        assert!(v.error.is_none());
        assert!(edge_program_line(&v).contains("inativo"));
    }
}
