//! T-GRAPH (A6) — evento estruturado → átomo tipado (BAM) → RG 64→16→4 →
//! assinatura/surpresa; claims → SGDB L6.
//!
//! # Contrato (docs/TOMADAS_FUTURO.md §A6; docs/CORE_TOMADAS.md §2.1 T-GRAPH)
//!
//! ```text
//! evento estruturado (IDs, timestamp, features) ──► átomo (64 fases BAM, u16)
//!                                                     │
//!                                                     ▼ RG 64→16→4
//!                                           assinatura macro [u16; 4] + surpresa
//!                                                     │
//!                                                     ▼
//!                                  T-MOE / T-PRED → T-COH → Action; claims → SGDB L6
//! ```
//!
//! **Disjuntores (ordem):**
//! * **schema break → reject** (`validate` → `Err`; nada é silenciosamente aceito);
//! * **auth ≤ 120** ([`GRAPH_AUTH`]); nunca 255 automático;
//! * **feature `graph` off** ([`graph_enabled`]); tomada off → no-op + log;
//! * **texto livre não atravessa** — só evento estruturado tipado (`GraphEvent`).
//!
//! Core só engole `Goal`/`Claim`/`Concept`/`Artifact`/`ToolOutcome`; bytes/texto
//! livre **param** na tomada. Esta tomada **não** alimenta `act` sozinha.

use crate::core::bam_phase::BamPhase;
use crate::core::certificate::Provenance;
use crate::core::knowledge_bridge_f1::ScopeId;
use crate::core::renormalization::RenormalizationHierarchy;
use crate::core::silicon_entropy::splitmix64;
use crate::json::Json;

use super::dec_status::DecTomadaStatus;
use super::tool::ToolError;
use super::{Claim, ExpertId};

/// Autoridade da tomada T-GRAPH: teto automático = **120** (nunca 255).
pub const GRAPH_AUTH: u8 = 120;
/// Canais micro do RG: **64 → 16 → 4**.
pub const GRAPH_MICRO: usize = 64;
/// Seed padrão para derivação do átomo (determinístico).
pub const GRAPH_SEED: u64 = 0xC0FF_EE00_A6A6_0001;
/// Artefato do gate A6 (evidência promovível para `data/` com `.meta.json`).
pub const GRAPH_GATE_PATH: &str = "target/aether_graph_gate.json";

/// Feature off por default: `feature = "graph"` (cargo) habilita a tomada.
#[must_use]
pub fn graph_enabled() -> bool {
    cfg!(feature = "graph")
}

/// Evento estruturado — **não** aceita texto livre arbitrário.
///
/// * `ids`: identificadores (nó, aresta, entidade); não-vazio, sem string vazia;
/// * `timestamp_ms`: ms desde epoch;
/// * `features`: pares `(nome, valor f64)`; valores devem ser finitos.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphEvent {
    /// IDs tipados do evento.
    pub ids: Vec<String>,
    /// Timestamp (ms).
    pub timestamp_ms: u64,
    /// Features numéricas nomeadas.
    pub features: Vec<(String, f64)>,
}

impl GraphEvent {
    /// Disjuntor **schema break → reject**. Sem regex no core; schema fixo.
    pub fn validate(&self) -> Result<(), ToolError> {
        if self.ids.is_empty() {
            return Err(ToolError::InvalidArgs("schema break: ids vazio".into()));
        }
        if self.ids.iter().any(String::is_empty) {
            return Err(ToolError::InvalidArgs("schema break: id vazio".into()));
        }
        if self.features.is_empty() {
            return Err(ToolError::InvalidArgs(
                "schema break: features vazio".into(),
            ));
        }
        if self.features.iter().any(|(k, _)| k.is_empty()) {
            return Err(ToolError::InvalidArgs(
                "schema break: feature sem nome".into(),
            ));
        }
        if self.features.iter().any(|(_, v)| !v.is_finite()) {
            return Err(ToolError::InvalidArgs(
                "schema break: feature não-finita".into(),
            ));
        }
        if self.ids.iter().any(|id| !is_ident(id)) {
            return Err(ToolError::InvalidArgs(
                "schema break: id não é identificador (texto livre para na tomada)".into(),
            ));
        }
        if self.features.iter().any(|(k, _)| !is_ident(k)) {
            return Err(ToolError::InvalidArgs(
                "schema break: feature não é identificador (texto livre para na tomada)".into(),
            ));
        }
        Ok(())
    }

    /// Átomo tipado: [`GRAPH_MICRO`] fases BAM (`u16`) por `splitmix64` sobre
    /// ids + timestamp + features + seed. **Determinístico**; sem alocação no
    /// hot path (saída em array de 64).
    #[must_use]
    pub fn to_atom(&self, seed: u64) -> [BamPhase; GRAPH_MICRO] {
        let mut st = seed ^ GRAPH_SEED;
        mix_str(&mut st, "t-graph");
        for id in &self.ids {
            mix_str(&mut st, id);
        }
        mix_u64(&mut st, self.timestamp_ms);
        for (k, v) in &self.features {
            mix_str(&mut st, k);
            mix_u64(&mut st, v.to_bits());
        }
        let mut atom = [BamPhase::ZERO; GRAPH_MICRO];
        for p in atom.iter_mut() {
            *p = BamPhase((splitmix64(&mut st) & 0xFFFF) as u16);
        }
        atom
    }

    /// Assinatura macro `[u16; 4]` — RG **64→16→4** + `macro_signature`
    /// (Sprint A, R6, F23; Sprint B L6). Determinística.
    #[must_use]
    pub fn signature(&self, seed: u64) -> [u16; 4] {
        signature_from_atom(&self.to_atom(seed))
    }

    /// Evidência do gate: contrato medido do evento (RG, assinatura, surpresa,
    /// claims e teto de auth). Determinística para `(evento, seed)`.
    ///
    /// `artifact_from` diz qual lado do disjuntor escreveu o artefato, porque o
    /// gate roda duas vezes (`cfg!` só vê uma feature por binário).
    ///
    /// As claims vêm de `claims_from_event` (não do caminho `_inner`), então com
    /// a tomada off a evidência mostra `claims: 0` — é o disjuntor, medido.
    ///
    /// # Panics
    ///
    /// Se o evento não passar em [`GraphEvent::validate`].
    #[must_use]
    pub fn gate_evidence(&self, seed: u64) -> Json {
        let atom = self.to_atom(seed);
        let sig = signature_from_atom(&atom);
        let (micro, meso, macro_) = rg_levels();
        let claims = self
            .claims_from_event(seed)
            .expect("gate_evidence: evento precisa passar em validate()");
        let max_authority = claims.iter().map(|c| c.authority).max().unwrap_or(0);
        Json::obj([
            ("tomada", Json::str("T-GRAPH")),
            ("feature", Json::Bool(graph_enabled())),
            (
                "artifact_from",
                Json::str(if graph_enabled() { "on" } else { "off" }),
            ),
            ("auth_teto", Json::Num(f64::from(GRAPH_AUTH))),
            (
                "rg",
                Json::obj([
                    ("micro", Json::Num(micro as f64)),
                    ("meso", Json::Num(meso as f64)),
                    ("macro", Json::Num(macro_ as f64)),
                ]),
            ),
            ("atom_len", Json::Num(atom.len() as f64)),
            (
                "signature",
                Json::str(format!(
                    "{:x},{:x},{:x},{:x}",
                    sig[0], sig[1], sig[2], sig[3]
                )),
            ),
            ("surprise_self", Json::Num(f64::from(surprise(&sig, &sig)))),
            ("claims", Json::Num(claims.len() as f64)),
            ("max_authority", Json::Num(f64::from(max_authority))),
            ("ok", Json::Bool(true)),
        ])
    }

    /// Claims tipadas → SGDB L6, **auth ≤ 120**, `Provenance::Observed`.
    ///
    /// * schema break → `Err` (0 claims inventadas);
    /// * **tomada off** (`!graph_enabled()`) → `Ok(vec![])` no-op.
    pub fn claims_from_event(&self, seed: u64) -> Result<Vec<Claim>, ToolError> {
        self.validate()?;
        if !graph_enabled() {
            // tomada off → no-op + log (Eixo C).
            eprintln!("t-graph: tomada off — evento ignorado (feature `graph` off)");
            return Ok(Vec::new());
        }
        self.claims_from_event_inner(seed)
    }

    /// Como `claims_from_event`, mas **sem** verificar `graph_enabled()`.
    ///
    /// Disponível para fiar/emitir claims explicitamente (inclusive do gate, que
    /// roda com a feature off). **W7:** `pub` + `Result`; chama `validate()`;
    /// `ids.first()` — **nunca `ids[0]` panic**.
    pub fn claims_from_event_inner(&self, seed: u64) -> Result<Vec<Claim>, ToolError> {
        self.validate()?; // W7: schema break → Err, nunca panic
        let subject = self
            .ids
            .first()
            .cloned()
            .ok_or_else(|| ToolError::InvalidArgs("schema break: ids vazio".into()))?;
        let sig = self.signature(seed);
        let sig_str = format!("{:x},{:x},{:x},{:x}", sig[0], sig[1], sig[2], sig[3]);
        let mut claims = Vec::with_capacity(self.features.len() + 1);
        claims.push(Claim {
            subject: subject.clone(),
            relation: "graph.signature".to_string(),
            value: sig_str,
            confidence: 1.0,
            authority: GRAPH_AUTH,
            source: ExpertId::Memory,
            provenance: Provenance::Observed,
        });
        for (k, v) in &self.features {
            claims.push(Claim {
                subject: subject.clone(),
                relation: k.clone(),
                value: format!("{v}"),
                confidence: 1.0,
                authority: GRAPH_AUTH,
                source: ExpertId::Memory,
                provenance: Provenance::Observed,
            });
        }
        Ok(claims) // W7
    }
}

/// Porta **T-GRAPH** — produtor de eventos estruturados tipados → claims.
///
/// Core só engole `Goal`/`Claim`/`Concept`/`Artifact`/`ToolOutcome`; bytes ou
/// texto livre **param** na tomada. Disjuntor: schema break → `Err`.
pub trait GraphPort {
    /// Valida o evento e emite claims (`auth ≤ 120`); tomada off → `Ok(vec![])`.
    fn to_claims(&self, event: &GraphEvent, seed: u64) -> Result<Vec<Claim>, ToolError>;
}

/// Implementação canônica sobre [`GraphEvent`].
#[derive(Clone, Copy, Debug, Default)]
pub struct GraphEventPort;

impl GraphPort for GraphEventPort {
    fn to_claims(&self, event: &GraphEvent, seed: u64) -> Result<Vec<Claim>, ToolError> {
        event.claims_from_event(seed)
    }
}

/// Assinatura macro a partir de um átomo BAM: RG 64→16→4 + `macro_signature`.
#[must_use]
pub fn signature_from_atom(atom: &[BamPhase; GRAPH_MICRO]) -> [u16; 4] {
    let phases = atom_phases(atom);
    let mut rg =
        RenormalizationHierarchy::new(GRAPH_MICRO).expect("RG: GRAPH_MICRO=64 é múltiplo de 16");
    rg.forward(&phases).expect("RG: 64 fases finitas");
    rg.macro_signature()
}

/// Tamanhos `(micro, meso, macro)` do RG: **(64, 16, 4)**.
#[must_use]
pub fn rg_levels() -> (usize, usize, usize) {
    let rg = RenormalizationHierarchy::new(GRAPH_MICRO).expect("RG: 64");
    rg.level_sizes()
}

/// Converte átomo BAM (`u16`) em fases `f32 ∈ [0, 2π)`.
#[must_use]
pub fn atom_phases(atom: &[BamPhase; GRAPH_MICRO]) -> [f32; GRAPH_MICRO] {
    let tau = std::f32::consts::TAU;
    let mut out = [0.0f32; GRAPH_MICRO];
    for (o, p) in out.iter_mut().zip(atom) {
        *o = (p.0 as f32 / 65536.0) * tau;
    }
    out
}

/// **Surpresa**: distância circular `u16` média entre assinaturas
/// anterior e atual, normalizada `∈ [0, 1]`. 0 = idêntica.
#[must_use]
pub fn surprise(prev: &[u16; 4], next: &[u16; 4]) -> f32 {
    let mut acc = 0.0f32;
    for (p, n) in prev.iter().zip(next) {
        acc += p.wrapping_sub(*n).min(n.wrapping_sub(*p)) as f32;
    }
    (acc / (4.0 * 32768.0)).clamp(0.0, 1.0)
}

/// Identificador lexical aceito: `[A-Za-z0-9._:/-]`, 1..=128 bytes.
///
/// É o disjuntor de "texto livre não atravessa": frase, espaço, quebra de linha
/// ou blob não são IDs.
#[must_use]
fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'/' | b'-'))
}

fn mix_str(st: &mut u64, s: &str) {
    for b in s.bytes() {
        *st ^= u64::from(b);
        *st = st.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

fn mix_u64(st: &mut u64, x: u64) {
    *st ^= x;
    *st = st.wrapping_mul(0x9E37_79B9_7F4A_7C15);
}

// ---------------------------------------------------------------------------
// Onda 3B — arestas temporais `(src, dst, rel, tick, wall_ms)` por escopo
// ---------------------------------------------------------------------------

/// Teto de arestas por armazém (ring append-only; escopo isolado).
pub const GRAPH_EDGES_CAP: usize = 4096;

/// Aresta temporal tipada: `(src, dst, rel, tick, wall_ms)`.
///
/// * `tick` é o relógio **monotônico lógico** (a ordem causal local);
/// * `wall_ms` é o relógio de parede (diagnóstico; **nunca** decide ordem).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemporalEdge {
    /// Origem da aresta (ID tipado).
    pub src: String,
    /// Destino da aresta (ID tipado).
    pub dst: String,
    /// Relação tipada.
    pub rel: String,
    /// Relógio lógico monotônico.
    pub tick: u64,
    /// Relógio de parede (ms; diagnóstico).
    pub wall_ms: u64,
}

impl TemporalEdge {
    /// Validação de schema: IDs e relação são identificadores.
    pub fn validate(&self) -> Result<(), ToolError> {
        for (nome, id) in [("src", &self.src), ("dst", &self.dst), ("rel", &self.rel)] {
            if !is_ident(id) {
                return Err(ToolError::InvalidArgs(format!(
                    "schema break: {nome} não é identificador (texto livre para na tomada)"
                )));
            }
        }
        Ok(())
    }

    /// Chave de monotonicidade: `(src, dst, rel)`.
    fn key(&self) -> (&str, &str, &str) {
        (&self.src, &self.dst, &self.rel)
    }

    /// Assinatura macro da aresta: átomo BAM de 64 fases → RG 64→16→4.
    ///
    /// É o elo FHRR/BAM da aresta (determinístico por conteúdo + seed).
    pub fn signature(&self, seed: u64) -> [u16; 4] {
        let mut st = seed ^ GRAPH_SEED ^ 0xE0E0_0000_0000_00A6;
        mix_str(&mut st, "t-graph-edge");
        mix_str(&mut st, &self.src);
        mix_str(&mut st, &self.dst);
        mix_str(&mut st, &self.rel);
        mix_u64(&mut st, self.tick);
        let mut atom = [BamPhase::ZERO; GRAPH_MICRO];
        for p in atom.iter_mut() {
            *p = BamPhase((splitmix64(&mut st) & 0xFFFF) as u16);
        }
        signature_from_atom(&atom)
    }
}

/// Claim canônica de contradição (sem LWW: quem decide é `coherence.rs`).
fn contradicts_claim(subject: &str, value: String) -> Claim {
    Claim {
        subject: subject.to_string(),
        relation: "contradicts".to_string(),
        value,
        confidence: 1.0,
        authority: GRAPH_AUTH,
        source: ExpertId::Memory,
        provenance: Provenance::Observed,
    }
}

/// Resultado da gravação de uma aresta temporal.
#[derive(Clone, Debug, PartialEq)]
pub enum EdgeOutcome {
    /// Aresta gravada; `Some` = ciclo causal detectado (claim `contradicts`
    /// emitida — nunca suprimida, nunca resolve por tempo).
    Recorded {
        /// Claim `contradicts` do ciclo causal (quando há).
        contradicts: Option<Claim>,
    },
    /// `tick` retrocedido para a mesma chave: aresta **não gravada** (sem
    /// sobrescrita, sem LWW) e claim `contradicts` emitida.
    OlderTick(Claim),
}

impl EdgeOutcome {
    /// A aresta foi gravada?
    pub const fn recorded(&self) -> bool {
        matches!(self, Self::Recorded { .. })
    }

    /// Claim `contradicts` emitida nesta operação (quando há).
    pub fn contradicts(&self) -> Option<&Claim> {
        match self {
            Self::Recorded { contradicts } => contradicts.as_ref(),
            Self::OlderTick(claim) => Some(claim),
        }
    }
}

/// Armazém de arestas temporais, **isolado por `ScopeId`**.
///
/// O tick monotônico é por chave `(src, dst, rel)` **dentro do escopo**:
/// escopos diferentes têm causalidades diferentes e nunca se consultam.
#[derive(Clone, Debug, Default)]
pub struct GraphEdgeStore {
    /// `(escopo, aresta)` — append-only com teto [`GRAPH_EDGES_CAP`].
    edges: Vec<(ScopeId, TemporalEdge)>,
    /// Retrocessos de tick recusados (sem LWW) desde a criação.
    rejected: u64,
    /// Ciclos causais detectados (claim `contradicts`) desde a criação.
    cycles: u64,
}

impl GraphEdgeStore {
    /// Armazém vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Arestas gravadas (todos os escopos).
    pub fn len(&self) -> usize {
        self.edges.len()
    }

    /// Armazém vazio?
    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }

    /// Contadores de disjuntores: `(recusados por tick, ciclos detectados)`.
    pub fn counters(&self) -> (u64, u64) {
        (self.rejected, self.cycles)
    }

    /// Arestas de um escopo.
    pub fn edges_in_scope(&self, scope: ScopeId) -> impl Iterator<Item = &TemporalEdge> {
        self.edges
            .iter()
            .filter(move |(s, _)| *s == scope)
            .map(|(_, e)| e)
    }

    /// Grava uma aresta temporal no escopo.
    ///
    /// Ordem dos disjuntores:
    /// 1. **schema break → reject** (`validate` → `Err`; nada silencioso);
    /// 2. **tick monotônico** — retrocesso para a mesma chave não sobrescreve
    ///    (sem LWW) e emite claim `contradicts`;
    /// 3. **ciclo causal** — caminho `src → … → src` no escopo emite claim
    ///    `contradicts` e a aresta continua gravada (append-only).
    pub fn insert(&mut self, scope: ScopeId, edge: TemporalEdge) -> Result<EdgeOutcome, ToolError> {
        edge.validate()?;
        // Monotonicidade por chave, local ao escopo.
        let key = edge.key();
        let prev = self
            .edges
            .iter()
            .rev()
            .find(|(s, e)| *s == scope && e.key() == key)
            .map(|(_, e)| e);
        if prev.is_some_and(|p| edge.tick < p.tick) {
            self.rejected += 1;
            let p = prev.expect("acima");
            return Ok(EdgeOutcome::OlderTick(contradicts_claim(
                &edge.src,
                format!(
                    "tick retrocedido: {} -> {} ({}) tem tick {} < {}",
                    edge.src, edge.dst, edge.rel, edge.tick, p.tick
                ),
            )));
        }
        // Teto: ring — a aresta mais antiga do armazém sai (append-only lógico
        // por escopo enquanto não encher; cap é memória, não história).
        if self.edges.len() >= GRAPH_EDGES_CAP {
            self.edges.remove(0);
        }
        // Ciclo causal: existe caminho dst →* src antes de gravar?
        let contradicts = self.cycle_through(scope, &edge);
        self.edges.push((scope, edge));
        Ok(EdgeOutcome::Recorded { contradicts })
    }

    /// Caminho `dst →* src` no escopo (DFS iterativo, teto do armazém).
    ///
    /// Devolve a descrição do ciclo quando existe — a "causa contém a si
    /// mesma" é a contradição tipada que o `coherence.rs` decide citar.
    fn cycle_through(&mut self, scope: ScopeId, edge: &TemporalEdge) -> Option<Claim> {
        if edge.dst == edge.src {
            self.cycles += 1;
            return Some(contradicts_claim(
                &edge.src,
                format!("ciclo causal imediato: {} -> {}", edge.src, edge.dst),
            ));
        }
        let n = self.edges.len();
        // Adjacência (src, dst) das arestas do escopo, sem HashMap.
        let mut frontier: Vec<String> = vec![edge.dst.clone()];
        let mut visited: Vec<String> = vec![edge.dst.clone()];
        let mut steps = 0usize;
        while let Some(current) = frontier.pop() {
            for (s, e) in self.edges[..n].iter() {
                if *s != scope || e.src != current || e.dst == current {
                    continue;
                }
                steps += 1;
                if steps > GRAPH_EDGES_CAP {
                    return None; // teto de trabalho: sem laço infinito
                }
                if e.dst == edge.src {
                    self.cycles += 1;
                    return Some(contradicts_claim(
                        &edge.src,
                        format!(
                            "ciclo causal: {} -> {} fecha caminho de {} passos",
                            edge.src, edge.dst, steps
                        ),
                    ));
                }
                if !visited.contains(&e.dst) {
                    visited.push(e.dst.clone());
                    frontier.push(e.dst.clone());
                }
            }
        }
        None
    }
}

/// Status operacional da tomada **T-GRAPH** para o barramento (`/props`).
///
/// Feature off → degradado honesto (`feature_off`), nunca "ok de mentira".
pub fn tomada_status() -> DecTomadaStatus {
    if graph_enabled() {
        DecTomadaStatus {
            tomada: "T-GRAPH",
            enabled: true,
            degraded: false,
            reason: "opt_in_feature".into(),
            backend: "bam-rg",
        }
    } else {
        DecTomadaStatus {
            tomada: "T-GRAPH",
            enabled: false,
            degraded: true,
            reason: "feature_off".into(),
            backend: "stub",
        }
    }
}

#[cfg(test)]
mod edge_tests {
    use super::*;

    fn edge(src: &str, dst: &str, rel: &str, tick: u64) -> TemporalEdge {
        TemporalEdge {
            src: src.into(),
            dst: dst.into(),
            rel: rel.into(),
            tick,
            wall_ms: 0,
        }
    }

    #[test]
    fn aresta_grava_e_assina_deterministico() {
        let mut g = GraphEdgeStore::new();
        let scope = ScopeId::new(1, 0, 1);
        let out = g.insert(scope, edge("a", "b", "causa", 1)).expect("insert");
        assert!(out.recorded());
        assert!(out.contradicts().is_none());
        assert_eq!(g.len(), 1);
        assert_eq!(g.edges_in_scope(scope).count(), 1);
        let s1 = edge("a", "b", "causa", 1).signature(7);
        let s2 = edge("a", "b", "causa", 1).signature(7);
        assert_eq!(s1, s2, "assinatura determinística");
    }

    #[test]
    fn tick_retrocedido_nao_sobrescreve_emite_contradicts() {
        let mut g = GraphEdgeStore::new();
        let scope = ScopeId::new(1, 0, 1);
        g.insert(scope, edge("a", "b", "causa", 5)).expect("1");
        let out = g.insert(scope, edge("a", "b", "causa", 3)).expect("2");
        assert!(matches!(out, EdgeOutcome::OlderTick(_)));
        assert_eq!(g.counters(), (1, 0));
        assert_eq!(g.len(), 1, "sem LWW: nada sobrescrito");
        let claim = out.contradicts().expect("contradicts");
        assert_eq!(claim.relation, "contradicts");
        assert_eq!(claim.authority, GRAPH_AUTH);
        // Tick igual é aceito (mesma causalidade reafirmada).
        assert!(g
            .insert(scope, edge("a", "b", "causa", 5))
            .expect("3")
            .recorded());
    }

    #[test]
    fn escopo_isolado_retrocesso_entra() {
        let mut g = GraphEdgeStore::new();
        let a = ScopeId::new(1, 0, 1);
        let b = ScopeId::new(2, 0, 1);
        g.insert(a, edge("a", "b", "causa", 5)).expect("a");
        assert!(
            g.insert(b, edge("a", "b", "causa", 3))
                .expect("b")
                .recorded(),
            "escopo diferente tem causalidade própria"
        );
        assert_eq!(g.counters(), (0, 0));
    }

    #[test]
    fn ciclo_causal_emite_contradicts() {
        let mut g = GraphEdgeStore::new();
        let scope = ScopeId::new(1, 0, 1);
        g.insert(scope, edge("b", "c", "causa", 1)).expect("1");
        g.insert(scope, edge("c", "d", "causa", 2)).expect("2");
        let out = g.insert(scope, edge("d", "b", "causa", 3)).expect("3");
        assert!(out.recorded());
        let claim = out.contradicts().expect("ciclo detectado");
        assert_eq!(claim.relation, "contradicts");
        assert_eq!(g.counters(), (0, 1));
        // Aresta auto-referente é ciclo imediato.
        let out = g.insert(scope, edge("x", "x", "causa", 4)).expect("4");
        assert!(out.contradicts().is_some());
        assert_eq!(g.counters(), (0, 2));
    }

    #[test]
    fn schema_break_rejeita_texto_livre() {
        let mut g = GraphEdgeStore::new();
        let scope = ScopeId::new(1, 0, 1);
        assert!(g
            .insert(scope, edge("frase com espaço", "b", "r", 1))
            .is_err());
        assert!(g.insert(scope, edge("a", "b", "r com !", 1)).is_err());
        assert_eq!(g.len(), 0);
    }

    #[test]
    fn status_da_tomada_e_honesto_com_feature_off() {
        let st = tomada_status();
        assert_eq!(st.tomada, "T-GRAPH");
        assert_eq!(st.enabled, graph_enabled());
        assert_eq!(st.degraded, !graph_enabled());
        if !graph_enabled() {
            assert_eq!(st.reason, "feature_off");
            assert_eq!(st.backend, "stub");
        }
    }
}
