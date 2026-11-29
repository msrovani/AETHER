//! Onda 3A — barramento de telemetria back↔front (snapshot atômico, sem lock
//! no produtor).
//!
//! O `/props` da borda precisa ler métricas reais (`SupervisionSnapshot`),
//! o contrato `S0Snapshot` (80 B) e o estado das tomadas **sem adquirir
//! Mutex no caminho cognitivo**: o produtor (`T1`/`T2`) publica com
//! [`TelemetryBus::try_publish`] — `try_lock`, e em contenção a telemetria é
//! **descartada e contada**, nunca atrasa o ciclo. A mesma disciplina do
//! [`crate::core::knowledge_bridge::SpscKnowledgeBridge`]: perder telemetria
//! é preferível a atrasar o sinal.
//!
//! O leitor ([`TelemetryBus::latest`]) segura o Mutex por uma cópia de
//! `Arc` (seção crítica de nanosegundos) — nenhum produtor cognitivo espera
//! por ele, porque a publicação não bloqueia.
//!
//! # Zero alocação no `T0`
//!
//! [`TelemetrySnapshot`] é `Copy` com capacidade fixa
//! ([`TOMADA_CAP`]): nenhum `String`, nenhum `Vec`. A única alocação é o
//! `Arc` publicado (fora do quadro de 60 Hz).
//!
//! # Isolamento de features
//!
//! Este módulo **não** importa `crate::agent` (que depende da feature
//! `agent`): o estado das tomadas entra como [`TomadaStatusLite`], convertido
//! para/de [`crate::agent::dec_status::DecTomadaStatus`] na borda.

#![deny(unsafe_code)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::core::s0_snapshot::S0Snapshot;
use crate::core::supervision::SupervisionSnapshot;

/// Capacidade máxima de tomadas no snapshot (16 cabem o inventário atual).
pub const TOMADA_CAP: usize = 16;

/// Bytes máximos do `reason` embutido (sem `String`).
pub const REASON_BYTES: usize = 48;

/// Estado tipado de uma tomada, sem alocação.
///
/// Espelha [`crate::agent::dec_status::DecTomadaStatus`] em formato `Copy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TomadaStatusLite {
    /// Tomada inventariada (`T-DEC`, `T-GRAPH`, `T-MOE`, ...).
    pub tomada: &'static str,
    /// Feature/opt-in ativo?
    pub enabled: bool,
    /// Degradado (stub ou engine down)?
    pub degraded: bool,
    /// Backend (`stub` | `vega` | `exp3` | ...).
    pub backend: &'static str,
    /// Comprimento do `reason` em bytes (`0` = vazio).
    pub reason_len: u8,
    /// Buffer do `reason` (UTF-8 válido; origem é um `String` validado).
    pub reason_buf: [u8; REASON_BYTES],
}

impl TomadaStatusLite {
    /// Entrada vazia com rótulo e backend fixos.
    pub fn new(tomada: &'static str, backend: &'static str) -> Self {
        Self {
            tomada,
            enabled: false,
            degraded: true,
            backend,
            reason_len: 0,
            reason_buf: [0u8; REASON_BYTES],
        }
    }

    /// Preenche o `reason` a partir de um `&str` (truncado no teto).
    pub fn with_reason(mut self, reason: &str) -> Self {
        let bytes = reason.as_bytes();
        let n = bytes.len().min(REASON_BYTES);
        self.reason_buf[..n].copy_from_slice(&bytes[..n]);
        self.reason_len = n as u8;
        self
    }

    /// `reason` como `&str` (vazio se truncado em fronteira inválida).
    pub fn reason(&self) -> &str {
        std::str::from_utf8(&self.reason_buf[..self.reason_len as usize]).unwrap_or("")
    }
}

/// Snapshot publicado pelos produtores `T1`/`T2` e lido pela borda HTTP.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TelemetrySnapshot {
    /// Métricas de supervisão (schema `aether.supervision/1`).
    pub supervision: SupervisionSnapshot,
    /// Contrato binário `S0Snapshot v1` (80 B) do último quadro.
    pub s0: S0Snapshot,
    /// Quantas tomadas estão preenchidas (`<= TOMADA_CAP`).
    pub tomadas_len: usize,
    /// Estados das tomadas (borda `T2`).
    pub tomadas: [TomadaStatusLite; TOMADA_CAP],
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            supervision: SupervisionSnapshot::empty(),
            s0: S0Snapshot::at(0),
            tomadas_len: 0,
            tomadas: [TomadaStatusLite::new("", "stub"); TOMADA_CAP],
        }
    }
}

impl TelemetrySnapshot {
    /// Snapshot vazio (métricas `null`, `S0` no tick 0).
    pub fn empty() -> Self {
        Self::default()
    }

    /// Registra/atualiza uma tomada por rótulo (ordem estável: 1ª inserção).
    pub fn push_tomada(&mut self, lite: TomadaStatusLite) {
        if let Some(slot) = self
            .tomadas[..self.tomadas_len.min(TOMADA_CAP)]
            .iter_mut()
            .find(|t| t.tomada == lite.tomada)
        {
            *slot = lite;
            return;
        }
        let n = self.tomadas_len;
        if n < TOMADA_CAP {
            self.tomadas[n] = lite;
            self.tomadas_len = n + 1;
        }
        // Excedente é descartado (teto fixo do snapshot).
    }
}

/// Barramento de telemetria: produtores nunca bloqueiam, leitores nunca
/// bloqueiam o produtor.
#[derive(Debug, Default)]
pub struct TelemetryBus {
    current: Mutex<Option<Arc<TelemetrySnapshot>>>,
    published: AtomicU64,
    dropped: AtomicU64,
}

impl TelemetryBus {
    /// Barramento vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Publica **sem bloquear**: em contenção, o snapshot é descartado
    /// (contado) e o produtor segue — `false` = não publicado.
    pub fn try_publish(&self, snapshot: TelemetrySnapshot) -> bool {
        match self.current.try_lock() {
            Ok(mut guard) => {
                *guard = Some(Arc::new(snapshot));
                self.published.fetch_add(1, Ordering::Relaxed);
                true
            }
            Err(_) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    /// Último snapshot publicado (clone de `Arc`, seção crítica curta).
    pub fn latest(&self) -> Option<Arc<TelemetrySnapshot>> {
        self.current.lock().ok().and_then(|g| g.clone())
    }

    /// Publicações aceitas.
    pub fn published(&self) -> u64 {
        self.published.load(Ordering::Relaxed)
    }

    /// Publicações descartadas por contenção.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lite(tomada: &'static str) -> TomadaStatusLite {
        let mut l = TomadaStatusLite::new(tomada, "stub").with_reason("opt_in_declared");
        l.enabled = true;
        l.degraded = false;
        l
    }

    #[test]
    fn snapshot_e_copy_sem_string() {
        assert!(!std::mem::needs_drop::<TelemetrySnapshot>());
        let s = TelemetrySnapshot::empty();
        let mut c = s;
        c.push_tomada(lite("T-GRAPH"));
        assert_eq!(s.tomadas_len, 0, "Copy: original intacto");
        assert_eq!(c.tomadas_len, 1);
    }

    #[test]
    fn tomada_atualiza_na_ordem_e_respeita_teto() {
        let mut s = TelemetrySnapshot::empty();
        s.push_tomada(lite("T-DEC"));
        s.push_tomada(lite("T-GRAPH"));
        s.push_tomada(lite("T-DEC"));
        assert_eq!(s.tomadas_len, 2, "mesma tomada atualiza, não duplica");
        assert_eq!(s.tomadas[0].tomada, "T-DEC");
        assert_eq!(s.tomadas[1].reason(), "opt_in_declared");
    }

    #[test]
    fn reason_trunca_sem_panico() {
        let big = "x".repeat(REASON_BYTES * 4);
        let l = TomadaStatusLite::new("T-X", "stub").with_reason(&big);
        assert_eq!(l.reason_len as usize, REASON_BYTES);
        assert_eq!(l.reason().len(), REASON_BYTES);
    }

    #[test]
    fn barramento_publica_e_conta_descartes_sob_contencao() {
        let bus = TelemetryBus::new();
        assert!(bus.latest().is_none());
        assert!(bus.try_publish(TelemetrySnapshot::empty()));
        let snap = bus.latest().expect("publicado");
        assert_eq!(snap.s0.tick, 0);
        assert_eq!(bus.published(), 1);
        assert_eq!(bus.dropped(), 0);
        // Contenção (lock held) ⇒ descarte contado, sem bloquear.
        let guard = bus.current.lock().expect("guard");
        assert!(!bus.try_publish(TelemetrySnapshot::empty()));
        assert_eq!(bus.dropped(), 1);
        drop(guard);
        assert!(bus.try_publish(TelemetrySnapshot::empty()));
        assert_eq!(bus.published(), 2);
    }
}
