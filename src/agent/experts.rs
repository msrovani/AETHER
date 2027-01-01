//! Especialistas: cada um é uma capacidade determinística do AETHER.
//!
//! Nenhum deles chama outro; o roteador decide quem fala e a coerência decide
//! se a resposta vale. O contrato é sempre o mesmo: [`Expert::probe`] declara
//! competência (0..1) e [`Expert::infer`] devolve claims + certificado.
//!
//! | Especialista | Base | Tarefa |
//! |---|---|---|
//! | `Transplant` | FHRR (`core::fhrr`) | fatos relacionais do transplante |
//! | `Phase` | `ComplexPhaseMemory` | completar padrão de fase |
//! | `Logic` | `LogicPipeline` | SAT/3-CNF |
//! | `Solver` | `ThermodynamicIsingSolver` | QUBO/Ising |
//! | `Memory` | `neural-sgdb` | fatos textuais duráveis |

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use ndarray::{Array2, Array3};

use crate::core::certificate::{self, Certificate as EngineCertificate, Provenance};
use crate::core::fhrr::{FhrrScratch, FhrrStore};
use crate::core::knowledge_bridge_f1::ScopeId;
use crate::core::logic_pipeline::{violations_3, LogicPipeline};
use crate::core::thermodynamic_solver::{IsingLandscape, RelaxOutcome, ThermodynamicIsingSolver};
use crate::json::Json;
use crate::knowledge::sgdb::{open, SgdbClient, SgdbConfig, TextHit, Transport};
use crate::phase_memory::ComplexPhaseMemory;

use super::plh::{PlhCodebook, PlhIndex};
use super::provenance::{corroborate, Witness};
use super::{AgentConfig, Claim, ExpertId, ExpertOutput, Feedback, Task, TaskFeatures};

/// Contrato de um especialista.
pub trait Expert: Send {
    /// Identidade.
    fn id(&self) -> ExpertId;

    /// Competência declarada para a tarefa (`0` = não atende).
    fn probe(&self, task: &Task, features: &TaskFeatures) -> f32;

    /// Executa a inferência.
    fn infer(&mut self, task: &Task) -> ExpertOutput;

    /// Aprende com feedback verificado.
    fn learn(&mut self, task: &Task, feedback: &Feedback);

    /// Fatos/atoms mantidos (diagnóstico).
    fn facts(&self) -> usize {
        0
    }
}

/// Monta os especialistas padrão a partir da configuração.
pub fn default_experts(cfg: &AgentConfig) -> Vec<Box<dyn Expert>> {
    let facts = load_facts(&cfg.facts_path);
    // Codebook semântico do PLH, se o host forneceu um artefato válido.
    let plh_codebook = cfg
        .plh_codebook_path
        .as_ref()
        .and_then(|path| PlhCodebook::load(path));
    let mut experts: Vec<Box<dyn Expert>> = Vec::new();
    match TransplantExpert::new(cfg.dim, cfg.traces, &facts) {
        Ok(expert) => experts.push(Box::new(expert)),
        Err(e) => eprintln!("aviso: transplante indisponível ({e})"),
    }
    experts.push(Box::new(match &plh_codebook {
        Some(codebook) => PhaseExpert::with_semantic_plh(64, &facts, codebook),
        None => PhaseExpert::with_plh(64, &facts),
    }));
    experts.push(Box::new(LogicExpert::new(96, 512)));
    experts.push(Box::new(SolverExpert::new(256, 400)));
    if let Some(spec) = &cfg.sgdb {
        match MemoryExpert::new(spec) {
            Ok(expert) => experts.push(Box::new(expert)),
            Err(e) => eprintln!("aviso: memoria SGDB indisponível ({e})"),
        }
    }
    // T-PRED cheio no MoE (A8 / Fase 6) — probe 0 fora de Task::Predict.
    experts.push(Box::new(super::predict::PredictExpert::new()));
    experts
}

/// Casefold + sem acento, alinhado ao parser (`language::fold_text`).
pub fn fold_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    for c in label.chars() {
        let lower = c.to_lowercase().next().unwrap_or(c);
        out.push(match lower {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ē' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' => 'u',
            'ç' | 'ć' | 'č' => 'c',
            'ñ' | 'ń' => 'n',
            'ý' | 'ÿ' => 'y',
            'ß' => 's',
            _ => lower,
        });
    }
    out
}

fn parse_facts_jsonl(text: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Ok(json) = Json::parse(line) else {
            continue;
        };
        let Some(subject) = json.get("subject").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(relation) = json.get("relation").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(object) = json
            .get("object")
            .or_else(|| json.get("value"))
            .and_then(|v| v.as_str())
        else {
            continue;
        };
        out.push((
            subject.to_string(),
            relation.to_string(),
            object.to_string(),
        ));
    }
    out
}

/// Lê `subject|relation|object` de um JSONL (formato do transplante).
/// Também mescla `data/p36_capitals_cc0.jsonl` (W2.2) sem misturar ConceptNet.
/// Cache de fatos (W4.5): mtime do JSONL + CC0. Invalidado quando o arquivo muda
/// (ex.: `/remember` / `teach` que reescrevem o path). Sem crate nova.
static FACTS_CACHE: Mutex<Option<FactsCacheEntry>> = Mutex::new(None);

struct FactsCacheEntry {
    path: PathBuf,
    stamp: u128,
    facts: Vec<(String, String, String)>,
}

fn facts_stamp(path: &Path) -> u128 {
    let mut stamp = 0u128;
    for p in [
        path,
        Path::new("data/p36_capitals_cc0.jsonl"),
        Path::new("data/country_facts_cc0.jsonl"),
        Path::new("data/p36_capitals_transfuse_2026-12-24.jsonl"),
        Path::new("data/country_facts_transfuse_2026-12-24.jsonl"),
    ] {
        if let Ok(meta) = fs::metadata(p) {
            if let Ok(m) = meta.modified() {
                if let Ok(d) = m.duration_since(SystemTime::UNIX_EPOCH) {
                    stamp = stamp
                        .wrapping_mul(31)
                        .wrapping_add(d.as_nanos())
                        .wrapping_add(meta.len() as u128);
                }
            }
        }
    }
    stamp
}

/// Invalida o cache de fatos (chamado após teach / remember que muta JSONL).
pub fn invalidate_facts_cache() {
    if let Ok(mut guard) = FACTS_CACHE.lock() {
        *guard = None;
    }
}

pub fn load_facts(path: &Path) -> Vec<(String, String, String)> {
    let stamp = facts_stamp(path);
    if let Ok(guard) = FACTS_CACHE.lock() {
        if let Some(entry) = guard.as_ref() {
            if entry.path == path && entry.stamp == stamp {
                return entry.facts.clone();
            }
        }
    }
    let mut out = match fs::read_to_string(path) {
        Ok(text) => parse_facts_jsonl(&text),
        Err(_) => Vec::new(),
    };
    merge_cc0_jsonl(&mut out, "data/p36_capitals_cc0.jsonl");
    merge_cc0_jsonl(&mut out, "data/country_facts_cc0.jsonl");
    // Transfusão CC0 do ciclo (artefato timestamped; canônico acima já cobre).
    merge_cc0_jsonl(&mut out, "data/p36_capitals_transfuse_2026-12-24.jsonl");
    merge_cc0_jsonl(&mut out, "data/country_facts_transfuse_2026-12-24.jsonl");
    let facts = if out.is_empty() { builtin_facts() } else { out };
    if let Ok(mut guard) = FACTS_CACHE.lock() {
        *guard = Some(FactsCacheEntry {
            path: path.to_path_buf(),
            stamp,
            facts: facts.clone(),
        });
    }
    facts
}

fn merge_cc0_jsonl(out: &mut Vec<(String, String, String)>, path: &str) {
    if let Ok(extra) = fs::read_to_string(path) {
        for fact in parse_facts_jsonl(&extra) {
            let dup = out.iter().any(|(s, r, _)| {
                fold_label(s) == fold_label(&fact.0) && fold_label(r) == fold_label(&fact.1)
            });
            if !dup {
                out.push(fact);
            }
        }
    }
}

/// Fatos mínimos quando `data/facts.jsonl` não existe.
pub fn builtin_facts() -> Vec<(String, String, String)> {
    [
        ("Brasil", "capital", "Brasília"),
        ("França", "capital", "Paris"),
        ("Rust", "é_uma", "linguagem"),
        ("Python", "é_uma", "linguagem"),
        ("água", "é", "H2O"),
        ("sol", "é_uma", "estrela"),
        ("Lua", "orbita", "Terra"),
        ("AETHER", "usa", "fase"),
        ("AETHER", "tem", "certificado"),
        ("neural-sgdb", "guarda", "memória"),
    ]
    .into_iter()
    .map(|(s, r, o)| (s.to_string(), r.to_string(), o.to_string()))
    .collect()
}

fn hash64(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Fases determinísticas de um símbolo (o "transplante" sem embedding externo).
pub fn symbol_phases(label: &str, dim: usize) -> Vec<f32> {
    let mut x = hash64(label) | 1;
    (0..dim)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f32 / (1u64 << 53) as f32 * std::f32::consts::TAU
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Transplant (FHRR)
// ---------------------------------------------------------------------------

struct TransplantExpert {
    dim: usize,
    traces: usize,
    store: FhrrStore,
    symbols: HashMap<String, Vec<f32>>,
    values_by_index: Vec<String>,
    /// Tabela léxica (sujeito,relação)→valor: o FHRR pode cruzar cópulas.
    lexicon: HashMap<(String, String), String>,
    facts: usize,
    /// Máscara all-true reusada (antes: `vec![true; dim]` por consulta).
    mask: Vec<bool>,
    /// Workspace pré-alocado do `query_into` (zero-alloc por consulta).
    scratch: FhrrScratch,
}

impl TransplantExpert {
    fn new(dim: usize, traces: usize, facts: &[(String, String, String)]) -> Result<Self, String> {
        let dim = dim.max(64);
        let traces = traces.max(1);
        let mut store = FhrrStore::with_traces(dim, traces).map_err(|e| e.to_string())?;
        let mut symbols: HashMap<String, Vec<f32>> = HashMap::new();
        let mut values_by_index = Vec::new();
        let mut lexicon = HashMap::new();
        for (subject, relation, value) in facts {
            lexicon.insert((fold_label(subject), fold_label(relation)), value.clone());
            let entity = symbol(&mut symbols, subject, dim);
            let rel = symbol(&mut symbols, relation, dim);
            let val = symbol(&mut symbols, value, dim);
            store
                .add_fact(&entity, &rel, &val)
                .map_err(|e| e.to_string())?;
            values_by_index.push(value.clone());
        }
        let mask = vec![true; dim];
        let scratch = store.scratch(0);
        Ok(Self {
            dim,
            traces,
            store,
            symbols,
            values_by_index,
            lexicon,
            facts: facts.len(),
            mask,
            scratch,
        })
    }

    fn lexicon_hit(&self, subject: &str, relation: &str) -> Option<(String, f32, f32, usize)> {
        let key = (fold_label(subject), fold_label(relation));
        self.lexicon
            .get(&key)
            .map(|value| (value.clone(), 1.0, 1.0, 0))
    }

    fn query(&mut self, subject: &str, relation: &str) -> Option<(String, f32, f32, usize)> {
        if let Some(hit) = self.lexicon_hit(subject, relation) {
            return Some(hit);
        }
        if is_copula(relation) {
            for alt in ["é", "é_um", "é_uma", "e", "e_um", "e_uma"] {
                if fold_label(alt) == fold_label(relation) {
                    continue;
                }
                if let Some(hit) = self.lexicon_hit(subject, alt) {
                    return Some(hit);
                }
            }
        }
        if let Some(hit) = self.query_exact(subject, relation) {
            return Some(hit);
        }
        if is_copula(relation) {
            for alt in ["é", "é_um", "é_uma", "e", "e_um", "e_uma"] {
                if fold_label(alt) == fold_label(relation) {
                    continue;
                }
                if let Some(hit) = self.query_exact(subject, alt) {
                    return Some(hit);
                }
            }
        }
        None
    }

    fn query_exact(&mut self, subject: &str, relation: &str) -> Option<(String, f32, f32, usize)> {
        let entity = lookup_symbol(&self.symbols, subject)?;
        let rel = lookup_symbol(&self.symbols, relation)?;
        // Zero-alloc: máscara e workspace são reusados; a evidência mínima
        // (0,05) reproduz o disjuntor do `query_selective`. `ensure` só cresce
        // o scratch se o aprendizado adicionou valores desde a última consulta.
        self.scratch.ensure(self.store.len());
        let hit = self
            .store
            .query_into(entity, rel, &self.mask, &mut self.scratch)
            .ok()?;
        if hit.role_similarity < 0.05 {
            return None;
        }
        let value = self.values_by_index.get(hit.value_index)?.clone();
        let confidence = self
            .scratch
            .sims()
            .get(hit.value_index)
            .copied()
            .unwrap_or(hit.similarity)
            .clamp(0.0, 1.0);
        Some((value, confidence, hit.margin, hit.fact_index))
    }
}

fn symbol(cache: &mut HashMap<String, Vec<f32>>, label: &str, dim: usize) -> Vec<f32> {
    let folded = fold_label(label);
    let phases = cache
        .entry(label.to_string())
        .or_insert_with(|| symbol_phases(&folded, dim))
        .clone();
    cache.entry(folded).or_insert_with(|| phases.clone());
    phases
}

fn lookup_symbol<'a>(symbols: &'a HashMap<String, Vec<f32>>, label: &str) -> Option<&'a Vec<f32>> {
    symbols
        .get(label)
        .or_else(|| symbols.get(&fold_label(label)))
}

fn is_copula(relation: &str) -> bool {
    matches!(
        fold_label(relation).as_str(),
        "e" | "e_um" | "e_uma" | "eh" | "is"
    )
}

impl Expert for TransplantExpert {
    fn id(&self) -> ExpertId {
        ExpertId::Transplant
    }

    fn probe(&self, task: &Task, features: &TaskFeatures) -> f32 {
        if matches!(task, Task::Fact { .. }) {
            (1.0 - features.density).max(0.5)
        } else {
            0.0
        }
    }

    fn infer(&mut self, task: &Task) -> ExpertOutput {
        let Task::Fact { subject, relation } = task else {
            return ExpertOutput::empty(self.id(), "tarefa não relacional");
        };
        match self.query(subject, relation) {
            Some((value, confidence, margin, fact_index)) => {
                // Uma consulta FHRR é UMA cadeia de proveniência. `128` exige
                // >= 2 cadeias independentes (provenance::MIN_INDEPENDENT_CHAINS);
                // sem segunda fonte o teto é `120` (Propose, nunca Act).
                let witness = Witness::inference(self.id(), fact_index as u64, subject, relation);
                let authority = corroborate(super::LEARN_AUTH_CAP, &[witness]).authority;
                let claim = Claim::new(
                    subject.clone(),
                    relation.clone(),
                    value,
                    confidence,
                    // Transplantado = confiável (≤120), não "verificado" (200):
                    // verificação exige evidência local/HITL.
                    authority,
                    self.id(),
                    Provenance::Transplanted,
                );
                let cert = EngineCertificate::new(
                    0.0,
                    f64::from(confidence),
                    0,
                    f64::from(confidence),
                    Provenance::Transplanted,
                );
                ExpertOutput {
                    expert: self.id(),
                    claims: vec![claim],
                    confidence,
                    certificate: Some(cert),
                    detail: format!(
                        "FHRR dim={} traces={} fatos={} margem={margin:.3}",
                        self.dim, self.traces, self.facts
                    ),
                    cost_us: 0,
                }
            }
            None => ExpertOutput::empty(self.id(), "nenhum valor com evidência suficiente"),
        }
    }

    fn learn(&mut self, task: &Task, feedback: &Feedback) {
        let Some(true) = feedback.correct else {
            return;
        };
        let Some(expected) = &feedback.expected else {
            return;
        };
        let Task::Fact { subject, relation } = task else {
            return;
        };
        // O fato esperado só entra no slot que ele de fato descreve: sem esta
        // checagem `same_value(expected)` era tautologia e qualquer feedback
        // injetava um valor estranho em (subject, relation).
        let same_slot = expected.subject.trim().eq_ignore_ascii_case(subject.trim())
            && expected
                .relation
                .trim()
                .eq_ignore_ascii_case(relation.trim());
        if !expected.value.trim().is_empty() && same_slot {
            let entity = symbol(&mut self.symbols, subject, self.dim);
            let rel = symbol(&mut self.symbols, relation, self.dim);
            let val = symbol(&mut self.symbols, &expected.value, self.dim);
            if self.store.add_fact(&entity, &rel, &val).is_ok() {
                self.values_by_index.push(expected.value.clone());
                self.facts += 1;
                // Léxico curto-circuita o FHRR: teach tem de atualizar os dois.
                self.lexicon.insert(
                    (fold_label(subject), fold_label(relation)),
                    expected.value.clone(),
                );
            }
        }
    }

    fn facts(&self) -> usize {
        self.facts
    }
}

// ---------------------------------------------------------------------------
// Phase (memória associativa)
// ---------------------------------------------------------------------------

struct PhaseExpert {
    memory: ComplexPhaseMemory,
    labels: Vec<String>,
    dim: usize,
    /// Índice PLH para consultas relacionais (opcional).
    plh: Option<PlhIndex>,
}

impl PhaseExpert {
    fn new(dim: usize) -> Self {
        let dim = dim.max(8);
        Self {
            memory: ComplexPhaseMemory::new(dim),
            labels: Vec::new(),
            dim,
            plh: None,
        }
    }

    /// Especialista de fase com o índice PLH construído dos fatos.
    fn with_plh(dim: usize, facts: &[(String, String, String)]) -> Self {
        let mut expert = Self::new(dim);
        expert.plh = Some(PlhIndex::new(facts));
        expert
    }

    /// Especialista de fase com o codebook semântico carregado.
    fn with_semantic_plh(
        dim: usize,
        facts: &[(String, String, String)],
        codebook: &PlhCodebook,
    ) -> Self {
        let mut expert = Self::new(dim);
        expert.plh = Some(PlhIndex::from_codebook(facts, codebook));
        expert
    }

    /// Semeia padrões rotulados (para testes/demos).
    #[allow(dead_code)]
    pub fn with_patterns(dim: usize, patterns: &[Vec<f32>], labels: &[String]) -> Self {
        let mut expert = Self::new(dim);
        for (pattern, label) in patterns.iter().zip(labels.iter()) {
            if pattern.len() == expert.dim {
                expert.memory.imprint(pattern, 2);
                expert.labels.push(label.clone());
            }
        }
        expert
    }

    /// Consulta relacional pelo índice PLH (autoridade ≤ 120, nunca `Act`).
    fn infer_fact(&mut self, task: &Task) -> ExpertOutput {
        let Task::Fact { subject, relation } = task else {
            return ExpertOutput::empty(ExpertId::Phase, "tarefa não é recall nem fato");
        };
        let Some(plh) = self.plh.as_mut() else {
            return ExpertOutput::empty(ExpertId::Phase, "PLH desligado");
        };
        let Some((value, confidence)) = plh.query(subject, relation) else {
            return ExpertOutput::empty(ExpertId::Phase, "PLH sem evidência");
        };
        let cert = EngineCertificate::new(
            0.0,
            f64::from(confidence),
            0,
            f64::from(confidence),
            Provenance::Inferred,
        );
        ExpertOutput {
            expert: ExpertId::Phase,
            claims: vec![Claim::new(
                subject.clone(),
                relation.clone(),
                value,
                confidence,
                super::LEARN_AUTH_CAP,
                ExpertId::Phase,
                Provenance::Inferred,
            )],
            confidence,
            certificate: Some(cert),
            detail: format!(
                "PLH ent={} verb={} max_load={} dropped={}",
                plh.entities(),
                plh.verbs(),
                plh.max_load(),
                plh.dropped()
            ),
            cost_us: 0,
        }
    }
}

impl Expert for PhaseExpert {
    fn id(&self) -> ExpertId {
        ExpertId::Phase
    }

    fn probe(&self, task: &Task, _features: &TaskFeatures) -> f32 {
        match task {
            Task::Recall { .. } => 1.0,
            Task::Fact { .. } if self.plh.is_some() => 0.5,
            _ => 0.0,
        }
    }

    fn infer(&mut self, task: &Task) -> ExpertOutput {
        let Task::Recall { cue } = task else {
            return self.infer_fact(task);
        };
        if cue.len() != self.dim {
            return ExpertOutput::empty(
                self.id(),
                format!("cue de {} fases; esperado {}", cue.len(), self.dim),
            );
        }
        let mask = vec![true; self.dim];
        let result = self.memory.recall_with_confidence(cue, &mask, 12, 0.05);
        let (_, confidence) = match result {
            Ok(pair) => pair,
            Err(e) => return ExpertOutput::empty(self.id(), e.to_string()),
        };
        if confidence.should_abstain() || confidence.best >= self.labels.len() {
            return ExpertOutput::empty(
                self.id(),
                format!("margem {:.3} abaixo do piso", confidence.margin),
            );
        }
        let label = self.labels[confidence.best].clone();
        let support = confidence.best_similarity.clamp(0.0, 1.0);
        let cert = EngineCertificate::new(
            0.0,
            f64::from(support),
            0,
            f64::from(confidence.margin.max(0.0)),
            Provenance::Observed,
        );
        ExpertOutput {
            expert: self.id(),
            claims: vec![Claim::new(
                "phase",
                "pattern",
                label,
                support,
                200,
                self.id(),
                Provenance::Observed,
            )],
            confidence: support,
            certificate: Some(cert),
            detail: format!(
                "margem={:.3} sim={:.3} P={}",
                confidence.margin,
                confidence.best_similarity,
                self.labels.len()
            ),
            cost_us: 0,
        }
    }

    fn learn(&mut self, task: &Task, feedback: &Feedback) {
        let Some(true) = feedback.correct else {
            return;
        };
        match task {
            Task::Recall { cue } => {
                if cue.len() == self.dim {
                    self.memory.imprint(cue, 1);
                    if let Some(expected) = &feedback.expected {
                        self.labels.push(expected.value.clone());
                    }
                }
            }
            Task::Fact { subject, relation } => {
                let Some(expected) = &feedback.expected else {
                    return;
                };
                let same_slot = expected.subject.trim().eq_ignore_ascii_case(subject.trim())
                    && expected
                        .relation
                        .trim()
                        .eq_ignore_ascii_case(relation.trim());
                if !expected.value.trim().is_empty() && same_slot {
                    if let Some(plh) = self.plh.as_mut() {
                        plh.learn_fact(subject, relation, &expected.value);
                    }
                }
            }
            _ => {}
        }
    }

    fn facts(&self) -> usize {
        self.labels.len()
    }
}

// ---------------------------------------------------------------------------
// Logic (SAT)
// ---------------------------------------------------------------------------

struct LogicExpert {
    pipeline: LogicPipeline,
    n_max: usize,
    m_max: usize,
    seed: u64,
}

impl LogicExpert {
    fn new(n_max: usize, m_max: usize) -> Self {
        Self {
            pipeline: LogicPipeline::new(n_max, m_max, 400, 2, 3, 0.5),
            n_max,
            m_max,
            seed: 0xA37E_10C1,
        }
    }
}

impl Expert for LogicExpert {
    fn id(&self) -> ExpertId {
        ExpertId::Logic
    }

    fn probe(&self, task: &Task, features: &TaskFeatures) -> f32 {
        if matches!(task, Task::Satisfy { .. }) {
            (0.6 + features.density).min(1.0)
        } else {
            0.0
        }
    }

    fn infer(&mut self, task: &Task) -> ExpertOutput {
        let Task::Satisfy { n, clauses } = task else {
            return ExpertOutput::empty(self.id(), "tarefa não é SAT");
        };
        if *n == 0 || *n > self.n_max || clauses.len() > self.m_max {
            return ExpertOutput::empty(
                self.id(),
                format!("instância fora do limite (n={n}, m={})", clauses.len()),
            );
        }
        let mut state = vec![1i8; *n];
        let mut cert = EngineCertificate::new(f64::NAN, 0.0, 0, 0.0, Provenance::Inferred);
        if let Err(e) = self
            .pipeline
            .resolve_into(*n, clauses, self.seed, &mut state, &mut cert)
        {
            return ExpertOutput::empty(self.id(), e.to_string());
        }
        let violations = violations_3(clauses, &state);
        let value: String = state
            .iter()
            .map(|s| if *s > 0 { '1' } else { '0' })
            .collect();
        let support = if violations == 0 { 1.0 } else { 0.0 };
        ExpertOutput {
            expert: self.id(),
            claims: vec![Claim::new(
                "sat",
                "assignment",
                value,
                support,
                200,
                self.id(),
                Provenance::Observed,
            )],
            confidence: support,
            certificate: Some(EngineCertificate::new(
                cert.energy,
                cert.gap,
                violations,
                cert.consensus,
                Provenance::Inferred,
            )),
            detail: format!(
                "n={} m={} violações={} stages={:?}",
                n,
                clauses.len(),
                violations,
                self.pipeline.last
            ),
            cost_us: 0,
        }
    }

    fn learn(&mut self, _task: &Task, _feedback: &Feedback) {}
}

// ---------------------------------------------------------------------------
// Solver (QUBO)
// ---------------------------------------------------------------------------

struct SolverExpert {
    n_max: usize,
    steps: usize,
    /// Workspace reutilizado enquanto `n`/`steps` não mudam (UB-03).
    cache: Option<SolverWorkspace>,
}

/// Buffers por instância do solver (UB-03/UC-01), reusados entre requests.
struct SolverWorkspace {
    n: usize,
    solver: ThermodynamicIsingSolver,
    out: RelaxOutcome,
    j3: Array3<f64>,
    h2: Array2<f64>,
    state: Vec<i8>,
    gap_scratch: Vec<f64>,
}

impl SolverExpert {
    fn new(n_max: usize, steps: usize) -> Self {
        Self {
            n_max,
            steps,
            cache: None,
        }
    }
}
impl Expert for SolverExpert {
    fn id(&self) -> ExpertId {
        ExpertId::Solver
    }

    fn probe(&self, task: &Task, _features: &TaskFeatures) -> f32 {
        if matches!(task, Task::Optimize { .. }) {
            1.0
        } else {
            0.0
        }
    }

    fn infer(&mut self, task: &Task) -> ExpertOutput {
        let Task::Optimize { n, j, h } = task else {
            return ExpertOutput::empty(self.id(), "tarefa não é otimização");
        };
        if *n == 0 || *n > self.n_max || j.len() != n * n || h.len() != *n {
            return ExpertOutput::empty(
                self.id(),
                format!("instância inválida (n={n}, J={}, h={})", j.len(), h.len()),
            );
        }
        let steps = self.steps;
        // UB-03: solver/outcome/matrizes são reusados enquanto `n` não muda.
        let cache = match &mut self.cache {
            Some(ws) if ws.n == *n => ws,
            slot => {
                *slot = Some(SolverWorkspace {
                    n: *n,
                    solver: ThermodynamicIsingSolver::new(1, *n, steps, 0.05),
                    out: RelaxOutcome::with_capacity(1, *n, steps),
                    j3: Array3::zeros((1, *n, *n)),
                    h2: Array2::zeros((1, *n)),
                    state: vec![0i8; *n],
                    gap_scratch: vec![0.0f64; *n],
                });
                slot.as_mut().expect("acima")
            }
        };
        cache
            .j3
            .as_slice_mut()
            .expect("j3 C-contíguo")
            .copy_from_slice(j);
        cache
            .h2
            .as_slice_mut()
            .expect("h2 C-contíguo")
            .copy_from_slice(h);
        // Determinismo entre requests: o workspace é reusado, mas o estado
        // contínuo (x/y e RNG) tem de voltar à semente padrão.
        cache.solver.reset_default();
        if let Err(e) = cache.solver.relax_into(
            IsingLandscape::new(cache.j3.view(), cache.h2.view()),
            &mut cache.out,
        ) {
            return ExpertOutput::empty(ExpertId::Solver, e.to_string());
        }
        for (dst, src) in cache.state.iter_mut().zip(cache.out.states.row(0).iter()) {
            *dst = *src;
        }
        // UC-01: `best_energy[0]` já é H(states) (RelaxOutcome) — não recalcular
        // O(N²). O gap usa o mesmo `g = J s` com scratch pré-alocado.
        let energy = cache.out.best_energy[0];
        let gap = certificate::local_gap_with(j, h, *n, &cache.state, &mut cache.gap_scratch);
        let value: String = cache
            .state
            .iter()
            .map(|s| if *s > 0 { '+' } else { '-' })
            .collect();
        let support = if gap > 0.0 {
            (gap / (1.0 + gap)) as f32
        } else {
            0.0
        };
        ExpertOutput {
            expert: ExpertId::Solver,
            claims: vec![Claim::new(
                "qubo",
                "argmin",
                value,
                support,
                200,
                ExpertId::Solver,
                Provenance::Observed,
            )],
            confidence: support,
            certificate: Some(EngineCertificate::new(
                energy,
                gap,
                0,
                1.0,
                Provenance::Inferred,
            )),
            detail: format!("E={energy:.4} ΔE={gap:.4} n={n}"),
            cost_us: 0,
        }
    }

    fn learn(&mut self, _task: &Task, _feedback: &Feedback) {}
}

// ---------------------------------------------------------------------------
// Memory (SGDB)
// ---------------------------------------------------------------------------

struct MemoryExpert {
    client: SgdbClient<Box<dyn Transport>>,
}

/// Citação de memória para a borda: hit bruto do recall, sem síntese.
///
/// A doutrina separa **citar** de **afirmar**: a coerência do motor julga
/// grupos de claims e pode abstain por heterogeneidade legítima; a borda
/// conversacional não afirma — expõe os hits com score/authority. Para isso
/// existe este cliente dedicado, fora do laço de coerência.
pub struct MemoryCitations {
    client: SgdbClient<Box<dyn Transport>>,
    scope: ScopeId,
}

/// `Debug` manual: o cliente embute `Box<dyn Transport>`, que não é `Debug`
/// (o derive do cliente exige `T: Debug`). O lint do crate
/// (`missing_debug_implementations`) exige que todo tipo público o implemente.
impl std::fmt::Debug for MemoryCitations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryCitations")
            .field("scope", &self.scope)
            .finish_non_exhaustive()
    }
}

/// Um hit pronto para citação na borda.
#[derive(Debug, Clone)]
pub struct RecallCitation {
    pub text: String,
    pub score: f32,
    pub authority: u8,
}

impl MemoryCitations {
    /// Abre a memória durável uma vez no escopo padrão `(1, 0, 1)`.
    pub fn new(spec: &str) -> Result<Self, String> {
        Self::new_with_scope(spec, ScopeId::new(1, 0, 1))
    }

    /// Abre a memória durável amarrada a um `ScopeId` explícito (R8).
    pub fn new_with_scope(spec: &str, scope: ScopeId) -> Result<Self, String> {
        let cfg = SgdbConfig::from_env();
        let client = open(spec, cfg).map_err(|e| e.to_string())?;
        Ok(Self { client, scope })
    }

    /// Recall textual cru — citações, não afirmações.
    pub fn recall(&mut self, query: &str, k: usize) -> Result<Vec<RecallCitation>, String> {
        let hits = self
            .client
            .recall_text(self.scope, query, k)
            .map_err(|e| e.to_string())?;
        let mut hits = hits;
        self.enrich_authority(&mut hits);
        Ok(hits
            .into_iter()
            .map(|h| RecallCitation {
                text: h.text,
                score: h.score,
                authority: h.authority,
            })
            .collect())
    }

    /// Enriquece a autoridade dos hits que voltaram sem ela.
    ///
    /// Estratégia:
    /// 1. Se `cached_authority > 0` (preenchido na gravação/remember), usa-se
    ///    diretamente — elimina calls ao `explain`.
    /// 2. Se `cached_authority == 0`, chama-se `explain` no máximo 3 vezes
    ///    (comportamento anterior), para recuperar autoridade do servidor.
    ///
    /// O teto máximo de autoridade é 120 (UA-01): valores lidos de 121..255
    /// são tratados como não confiáveis e corrompidos para 120.
    fn enrich_authority(&mut self, hits: &mut [TextHit]) {
        const MAX_ASKS: usize = 3;
        let mut asks = 0;
        for h in hits.iter_mut() {
            // Passo 1: usar cached_authority se disponível (elimina explain)
            if h.cached_authority > 0 {
                // Teto UA-01: nunca acima de 120 sem HITL explícita.
                h.authority = h.cached_authority.min(120);
                continue;
            }
            // Passo 2: cached_authority == 0, tentar recuperar via explain
            if asks >= MAX_ASKS {
                continue;
            }
            asks += 1;
            let Some(key) = h.storage_key.clone() else {
                continue;
            };
            if let Ok(json) = self.client.explain(&key) {
                if let Some(a) = authority_from_explain(&json) {
                    // Aplicar teto UA-01: 120 é o máximo confiável sem HITL.
                    h.authority = a.min(120);
                }
            }
        }
    }
}

/// Autoridade de texto vindo do banco: nunca acima do teto aprendido (120).
fn untrusted_authority(v: u64) -> u8 {
    crate::core::authority::Authority::from_untrusted_text(v.min(255) as u8).raw()
}

/// Lê a autoridade de um `explain` (o banco pode mudar a forma do payload).
fn authority_from_explain(json: &Json) -> Option<u8> {
    let direct = json.get("authority").and_then(|a| a.as_u64()).or_else(|| {
        json.get("structuredContent")
            .and_then(|s| s.get("authority"))
            .and_then(|a| a.as_u64())
    });
    if let Some(v) = direct {
        return Some(untrusted_authority(v));
    }
    // `content[0].text` costuma ser o documento em JSON.
    let text = json
        .get("content")
        .and_then(|c| c.idx(0))
        .and_then(|c| c.get("text"))
        .and_then(|t| t.as_str())?;
    let doc = crate::json::Json::parse(text).ok()?;
    doc.get("authority")
        .and_then(|a| a.as_u64())
        .or_else(|| {
            doc.get("meta")
                .and_then(|m| m.get("authority"))
                .and_then(|a| a.as_u64())
        })
        .map(untrusted_authority)
}

impl MemoryExpert {
    fn new(spec: &str) -> Result<Self, String> {
        let cfg = SgdbConfig::from_env();
        let client = open(spec, cfg).map_err(|e| e.to_string())?;
        Ok(Self { client })
    }
}

impl Expert for MemoryExpert {
    fn id(&self) -> ExpertId {
        ExpertId::Memory
    }

    fn probe(&self, task: &Task, _features: &TaskFeatures) -> f32 {
        if matches!(task, Task::Memory { .. }) {
            0.9
        } else {
            0.0
        }
    }

    fn infer(&mut self, task: &Task) -> ExpertOutput {
        let Task::Memory {
            query,
            scope,
            preloaded,
        } = task
        else {
            return ExpertOutput::empty(self.id(), "tarefa não é memória");
        };
        // UB-01: hits pré-carregados pela borda (fora do lock do agente) evitam
        // a rede aqui dentro; sem eles, o especialista consulta como antes.
        let fetched;
        let hits: &[TextHit] = match preloaded {
            Some(hits) => hits.as_slice(),
            None => {
                fetched = match self.client.recall_text(*scope, query, 8) {
                    Ok(hits) => hits,
                    Err(e) => return ExpertOutput::empty(self.id(), e.to_string()),
                };
                fetched.as_slice()
            }
        };
        if hits.is_empty() {
            return ExpertOutput::empty(self.id(), "sem hit durável");
        }
        let claims = hits
            .iter()
            .enumerate()
            .map(|(i, hit)| {
                // Cada hit é o próprio grupo de coerência (subject único):
                // fatos DIFERENTES não podem se acusar de contradição só
                // porque compartilham o especialista de origem. A detecção
                // de contradição semântica entre fatos (sujeito extraído do
                // texto) é refinamento futuro via LanguagePort parser.
                let subject = hit
                    .storage_key
                    .clone()
                    .unwrap_or_else(|| format!("mem/{i}"));
                // Calibração BM25→confiança: score cru não é 0..1 (BM25 de
                // stop-words com IDF baixo ainda soma ~3); saturação
                // score/(score+2) faz score 8≈0.80 (relevante passa o
                // min_confidence 0.75 do agente) e score 3≈0.60 (match de
                // stop-word só, cai fora — abstenção calibrada preservada).
                let confidence = (hit.score / (hit.score + 2.0)).clamp(0.0, 1.0);
                Claim::new(
                    subject,
                    "fato",
                    hit.text.clone(),
                    confidence,
                    hit.authority,
                    self.id(),
                    Provenance::Transplanted,
                )
            })
            .collect();
        let confidence = hits
            .iter()
            .map(|hit| hit.score / (hit.score + 2.0))
            .fold(0.0f32, f32::max)
            .clamp(0.0, 1.0);
        ExpertOutput {
            expert: self.id(),
            claims,
            confidence,
            certificate: None,
            detail: format!("{} hit(s) no SGDB", hits.len()),
            cost_us: 0,
        }
    }

    fn learn(&mut self, _task: &Task, _feedback: &Feedback) {}
}

/// Fábrica do especialista de transplante (usada pelas tools do agente).
pub fn make_transplant(dim: usize, traces: usize, facts_path: &Path) -> Option<Box<dyn Expert>> {
    let facts = load_facts(facts_path);
    TransplantExpert::new(dim, traces, &facts)
        .ok()
        .map(|expert| Box::new(expert) as Box<dyn Expert>)
}

/// Fábrica do especialista SAT.
pub fn make_logic(n_max: usize, m_max: usize) -> Box<dyn Expert> {
    Box::new(LogicExpert::new(n_max, m_max))
}

/// Fábrica do especialista QUBO.
pub fn make_solver(n_max: usize, steps: usize) -> Box<dyn Expert> {
    Box::new(SolverExpert::new(n_max, steps))
}

/// Fábrica do especialista de memória durável.
pub fn make_memory(spec: &str) -> Option<Box<dyn Expert>> {
    MemoryExpert::new(spec)
        .ok()
        .map(|expert| Box::new(expert) as Box<dyn Expert>)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::logic_pipeline::Clause3;

    fn fact_task(s: &str, r: &str) -> Task {
        Task::Fact {
            subject: s.to_string(),
            relation: r.to_string(),
        }
    }

    #[test]
    fn transplant_aprende_e_responde() {
        let mut expert = TransplantExpert::new(
            256,
            4,
            &[
                ("Brasil".into(), "capital".into(), "Brasília".into()),
                ("França".into(), "capital".into(), "Paris".into()),
            ],
        )
        .unwrap();
        let features = TaskFeatures::from_task(&fact_task("Brasil", "capital"));
        assert!(expert.probe(&fact_task("Brasil", "capital"), &features) > 0.5);
        let out = expert.infer(&fact_task("Brasil", "capital"));
        assert_eq!(out.claims.len(), 1);
        assert_eq!(out.claims[0].value, "Brasília");
        let folded = expert.infer(&fact_task("brasil", "capital"));
        assert_eq!(folded.claims[0].value, "Brasília");
        assert!(out.confidence > 0.5);
        // Aprende um fato novo com feedback verificado.
        let task = fact_task("Itália", "capital");
        expert.learn(
            &task,
            &Feedback {
                correct: Some(true),
                expected: Some(Claim::new(
                    "Itália",
                    "capital",
                    "Roma",
                    1.0,
                    255,
                    ExpertId::Transplant,
                    Provenance::Human,
                )),
            },
        );
        let out = expert.infer(&task);
        assert_eq!(out.claims[0].value, "Roma");
    }

    #[test]
    fn learn_recusa_fato_de_outro_slot() {
        let mut expert = TransplantExpert::new(128, 2, &[]).unwrap();
        let task = fact_task("Brasil", "capital");
        expert.learn(
            &task,
            &Feedback {
                correct: Some(true),
                expected: Some(Claim::new(
                    "Brasil",
                    "moeda",
                    "Real",
                    1.0,
                    255,
                    ExpertId::Transplant,
                    Provenance::Human,
                )),
            },
        );
        assert_eq!(expert.facts(), 0, "fato de outro slot não pode entrar");
    }

    #[test]
    fn logic_resolve_sat_simples() {
        let mut expert = LogicExpert::new(16, 64);
        // (x1 ∨ x2) ∧ (¬x1 ∨ x3)
        let clauses = vec![Clause3::new2(0, 1, 1, 1), Clause3::new2(0, -1, 2, 1)];
        let task = Task::Satisfy { n: 3, clauses };
        let out = expert.infer(&task);
        assert_eq!(out.claims.len(), 1);
        assert!(out.confidence > 0.5);
        assert_eq!(out.certificate.unwrap().violations, 0);
    }

    #[test]
    fn solver_resolve_qubo_trivial() {
        let mut expert = SolverExpert::new(8, 200);
        let n = 4;
        // Campo h=+1 favorece todos +1 (J=0): mínimo único.
        let j = vec![0.0; n * n];
        let out = expert.infer(&Task::Optimize {
            n,
            j,
            h: vec![1.0; n],
        });
        assert_eq!(out.claims.len(), 1);
        assert_eq!(out.claims[0].value, "++++");
        assert!(out.certificate.unwrap().gap > 0.0);
    }

    /// A autoridade gravada tem de chegar à citação: o `recall` do servidor
    /// devolve 0 e uma citação com `auth=0` mente sobre a proveniência.
    #[test]
    fn autoridade_vem_do_explain_em_qualquer_forma_do_payload() {
        // Forma direta (structuredContent).
        let j = Json::obj([(
            "structuredContent",
            Json::obj([("authority", Json::num(255.0))]),
        )]);
        // 255 do banco é dado não confiável: capa em 120 (UA-01).
        assert_eq!(authority_from_explain(&j), Some(120));

        // Forma na raiz.
        let j = Json::obj([("authority", Json::num(120.0))]);
        assert_eq!(authority_from_explain(&j), Some(120));

        // Forma `content[0].text` com o documento JSON dentro.
        let doc = "{\"authority\": 60, \"meta\": {\"authority\": 99}}";
        let j = Json::obj([(
            "content",
            Json::Arr(vec![Json::obj([
                ("text", Json::str(doc)),
                ("type", Json::str("text")),
            ])]),
        )]);
        assert_eq!(authority_from_explain(&j), Some(60));

        // Sem autoridade: desconhecido, não zero inventado.
        let j = Json::obj([("foo", Json::str("bar"))]);
        assert_eq!(authority_from_explain(&j), None);
    }
}
