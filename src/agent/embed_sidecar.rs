//! Ponte semântica (espinha **A**): texto → embedding (sidecar) → fases →
//! memória de trabalho.
//!
//! Duas metades independentes e testáveis:
//! * [`EmbedSidecar`] fala o contrato JSON do `tools/embed_server.py` por
//!   stdin/stdout, sem shell e com timeout;
//! * [`SemanticBridge`] recebe embeddings, projeta em `160` fases por um
//!   [`PhaseProjector`] e responde por vizinho mais próximo com margem.
//!
//! Autoridade: o que sai daqui é evidência de borda (`<= 120`), nunca `255`.
//! A era do modelo é declarada pelo chamador; este módulo não rotula BGE/Qwen.

use std::path::PathBuf;

use crate::json::Json;
use crate::quasi_qi::m5_dense::SHOP_DIM;

/// Timeout do sidecar de embedding (ms).
pub const EMBED_TIMEOUT_MS: u64 = 120_000;

/// Lote de embeddings devolvido pelo sidecar.
#[derive(Clone, Debug, PartialEq)]
pub struct EmbedBatch {
    /// Dimensão declarada.
    pub dim: usize,
    /// Um vetor por texto.
    pub vectors: Vec<Vec<f32>>,
}

/// Sidecar de embedding (processo Python do repositório).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbedSidecar {
    script: PathBuf,
}

impl EmbedSidecar {
    /// Sidecar apontando para um script.
    pub fn new(script: impl Into<PathBuf>) -> Self {
        Self {
            script: script.into(),
        }
    }

    /// Script do ambiente (`AETHER_EMBED_SCRIPT`), se configurado.
    pub fn from_env() -> Option<Self> {
        std::env::var("AETHER_EMBED_SCRIPT")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(Self::new)
    }

    /// Script em uso.
    pub fn script(&self) -> &std::path::Path {
        &self.script
    }

    /// Codifica `texts` (o modelo é carregado pelo processo do sidecar).
    pub fn encode(
        &self,
        texts: &[String],
        instruction: Option<&str>,
        dim: Option<usize>,
    ) -> Result<EmbedBatch, String> {
        if texts.is_empty() {
            return Err("texts vazio".into());
        }
        let mut fields = vec![(
            "texts".to_string(),
            Json::Arr(texts.iter().map(|t| Json::str(t.as_str())).collect()),
        )];
        if let Some(instruction) = instruction {
            fields.push(("instruction".into(), Json::str(instruction)));
        }
        if let Some(dim) = dim {
            fields.push(("dim".into(), Json::num(dim as f64)));
        }
        let request = Json::Obj(fields).to_text();
        let out = crate::agent::backend::run_backend(
            "python",
            &[self.script.display().to_string()],
            Some(&request),
            EMBED_TIMEOUT_MS,
            crate::agent::backend::BACKEND_MAX_STDOUT,
        )?;
        parse_batch(&String::from_utf8_lossy(&out))
    }
}

/// Decodifica a resposta JSON do sidecar.
pub fn parse_batch(text: &str) -> Result<EmbedBatch, String> {
    let doc = Json::parse(text.trim()).map_err(|e| format!("json do sidecar: {e}"))?;
    if doc.get("ok").and_then(Json::as_bool) == Some(false) {
        let err = doc.get("error").and_then(Json::as_str).unwrap_or("erro");
        return Err(format!("sidecar: {err}"));
    }
    let dim = doc
        .get("dim")
        .and_then(Json::as_u64)
        .ok_or("sidecar sem dim")? as usize;
    let rows = doc
        .get("vectors")
        .and_then(Json::as_arr)
        .ok_or("sidecar sem vectors")?;
    let mut vectors = Vec::with_capacity(rows.len());
    for row in rows {
        let values = row.as_arr().ok_or("vetor não é array")?;
        let mut v = Vec::with_capacity(values.len());
        for value in values {
            v.push(value.as_f64().ok_or("componente não numérica")? as f32);
        }
        if v.len() != dim {
            return Err(format!("vetor de {} != dim {dim}", v.len()));
        }
        vectors.push(v);
    }
    Ok(EmbedBatch { dim, vectors })
}

/// Projeta um embedding em `160` fases.
pub trait PhaseProjector {
    /// Escreve as fases; `false` se a dimensão não bate.
    fn project(&self, embedding: &[f32], out: &mut [f32; SHOP_DIM]) -> bool;
}

impl PhaseProjector for crate::quasi_qi::semantic_edge::SemanticEdge {
    fn project(&self, embedding: &[f32], out: &mut [f32; SHOP_DIM]) -> bool {
        self.project_into(embedding, out).is_ok()
    }
}

/// Associa rótulos a fases projetadas e responde por vizinho mais próximo.
#[derive(Clone, Debug, Default)]
pub struct SemanticBridge {
    labels: Vec<String>,
    phases: Vec<[f32; SHOP_DIM]>,
}

impl SemanticBridge {
    /// Constrói a partir de embeddings (descarta os que não projetam).
    pub fn from_embeddings<P: PhaseProjector>(projector: &P, items: &[(String, Vec<f32>)]) -> Self {
        let mut labels = Vec::with_capacity(items.len());
        let mut phases = Vec::with_capacity(items.len());
        for (label, embedding) in items {
            let mut out = [0.0f32; SHOP_DIM];
            if projector.project(embedding, &mut out) {
                labels.push(label.clone());
                phases.push(out);
            }
        }
        Self { labels, phases }
    }

    /// Constrói a partir de fases já prontas.
    pub fn from_phases(labels: Vec<String>, phases: Vec<[f32; SHOP_DIM]>) -> Self {
        assert_eq!(labels.len(), phases.len(), "rótulos e fases devem casar");
        Self { labels, phases }
    }

    /// Rótulos indexados.
    pub fn len(&self) -> usize {
        self.labels.len()
    }

    /// `true` sem rótulos.
    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }

    /// Fases de um rótulo.
    pub fn phases(&self, label: &str) -> Option<&[f32; SHOP_DIM]> {
        let idx = self.labels.iter().position(|l| l == label)?;
        self.phases.get(idx)
    }

    /// `(índice, similaridade, margem)` do vizinho mais próximo.
    pub fn nearest(&self, query: &[f32; SHOP_DIM]) -> Option<(usize, f32, f32)> {
        let mut best = 0usize;
        let mut first = f32::NEG_INFINITY;
        let mut second = f32::NEG_INFINITY;
        for (i, pattern) in self.phases.iter().enumerate() {
            let mut acc = 0.0f32;
            for j in 0..SHOP_DIM {
                acc += (query[j] - pattern[j]).cos();
            }
            let score = acc / SHOP_DIM as f32;
            if score > first {
                second = first;
                first = score;
                best = i;
            } else if score > second {
                second = score;
            }
        }
        if self.phases.is_empty() {
            None
        } else {
            Some((best, first, (first - second).max(0.0)))
        }
    }
}
