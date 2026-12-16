//! JEPA donor + good-view protocol (pesquisa; feature `jepa_donor`).
//!
//! Implementa apenas os elos de borda do plano
//! `docs/PLANO_INCLUSAO_JEPA_AETHER.md`:
//!
//! * porta [`SemanticDonor`] com era/dimensão checadas por [`EmbedPort`];
//! * doador stub determinístico para gates offline;
//! * validador de manifesto de *good views* para o V7;
//! * resíduo de alinhamento por Procrustes ortogonal (invariante a rotação);
//! * ranking de doadores por amostras por alinhamento;
//! * proposta de [`PolicyMemory`] que mantém JEPA fora do núcleo.
//!
//! Invariantes: o núcleo nunca tokeniza, não há treino por gradiente e nenhuma
//! autoridade derivada passa de [`JEPA_DONOR_AUTH_CAP`] (`120`). `255` é
//! exclusivo do canal HITL.

use super::embed::{EmbedEra, EmbedPort, EmbedVector};
use super::language::{GoalSchema, LanguageCaps, LanguageError, LanguagePort, ParserPort, Style};
use super::policy::PolicyMemory;
use super::tool::{Goal, Risk};
use super::Claim;
use crate::core::knowledge_bridge_f1::{DraftRecord, ScopeId};
use crate::core::knowledge_fusion::{FusionLedger, Gist};
use crate::core::s0_snapshot::{Divergence, S0Snapshot};

/// Teto de autoridade para fatos derivados de JEPA (quarentena).
pub const JEPA_DONOR_AUTH_CAP: u8 = 120;

/// Chave da política que mantém JEPA na borda.
pub const JEPA_POLICY_KEY: &str = "jepa.donor_only";

/// Regra auditável (não é prompt).
pub const JEPA_POLICY_VALUE: &str =
    "JEPA entra como doador/pesquisa na borda; nunca no core, nunca como tokenizer ou pesos no nucleo.";

/// Entrada aceita por um doador.
#[derive(Clone, Copy, Debug)]
pub enum DonorInput<'a> {
    /// Texto vindo da borda: o doador pode tokenizar, o núcleo nunca.
    Text(&'a str),
    /// Vetor já produzido pelo host (sidecar/embed server).
    Vector(&'a [f32]),
}

/// Porta de doador semântico externo.
///
/// O doador vive na borda (`T2`), devolve vetor tipado com era e nunca decide
/// sozinho: a autoridade máxima é [`JEPA_DONOR_AUTH_CAP`].
pub trait SemanticDonor: std::fmt::Debug {
    /// Era declarada do vetor.
    fn era(&self) -> &EmbedEra;

    /// Produz (ou aceita) um vetor da era.
    fn donor(&self, input: DonorInput<'_>) -> Result<EmbedVector, String>;

    /// Teto de autoridade do fato derivado.
    fn authority_cap(&self) -> u8 {
        JEPA_DONOR_AUTH_CAP
    }
}

/// Doador stub determinístico: hash dos bytes → vetor normalizado.
///
/// Não é semântico e não substitui um modelo: serve para exercitar o harness
/// offline (era, dim, fallback, gate) sem rede e sem download.
#[derive(Clone, Debug)]
pub struct HashDonor {
    era: EmbedEra,
}

impl HashDonor {
    /// Cria o stub para uma era declarada.
    pub fn new(era: EmbedEra) -> Self {
        Self { era }
    }
}

impl SemanticDonor for HashDonor {
    fn era(&self) -> &EmbedEra {
        &self.era
    }

    fn donor(&self, input: DonorInput<'_>) -> Result<EmbedVector, String> {
        if self.era.dim == 0 {
            return Err("era com dim 0".into());
        }
        match input {
            DonorInput::Text(text) => {
                let vector = EmbedVector {
                    era: self.era.clone(),
                    values: hash_vector(text, self.era.dim),
                };
                vector.validate()?;
                Ok(vector)
            }
            DonorInput::Vector(values) => {
                let vector = EmbedVector {
                    era: self.era.clone(),
                    values: values.to_vec(),
                };
                vector.validate()?;
                Ok(vector)
            }
        }
    }
}

/// Doador que só aceita vetores já calculados pelo host.
///
/// É o encaixe para o sidecar (`tools/embed_server.py`) ou qualquer encoder
/// externo: o núcleo recebe números, nunca texto tokenizado.
#[derive(Clone, Debug)]
pub struct HostDonor {
    port: EmbedPort,
    era: EmbedEra,
}

impl HostDonor {
    /// Exige porta ligada e era compatível com a ativa.
    pub fn new(port: EmbedPort, era: EmbedEra) -> Result<Self, String> {
        if !port.enabled {
            return Err("T-EMB off: doador host exige EmbedPort ligado".into());
        }
        if let Some(active) = &port.era {
            if active.model_id != era.model_id || active.dim != era.dim {
                return Err(format!(
                    "era mismatch: active={}/{} got={}/{}",
                    active.model_id, active.dim, era.model_id, era.dim
                ));
            }
        }
        Ok(Self { port, era })
    }
}

impl SemanticDonor for HostDonor {
    fn era(&self) -> &EmbedEra {
        &self.era
    }

    fn donor(&self, input: DonorInput<'_>) -> Result<EmbedVector, String> {
        match input {
            DonorInput::Text(_) => {
                Err("doador host: codificação de texto é da borda; passe DonorInput::Vector".into())
            }
            DonorInput::Vector(values) => self.port.accept(self.era.clone(), values.to_vec()),
        }
    }
}

fn hash_vector(text: &str, dim: usize) -> Vec<f32> {
    let mut state: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut out = vec![0.0f32; dim];
    let mut norm = 0.0f32;
    for (i, slot) in out.iter_mut().enumerate() {
        let mut x = state ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
        x ^= x >> 33;
        let value = ((x >> 40) as f32 / 16_777_216.0) - 0.5;
        *slot = value;
        norm += value * value;
    }
    if norm > 0.0 {
        let inv = norm.sqrt().recip();
        for slot in &mut out {
            *slot *= inv;
        }
    }
    out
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

/// Backend conceitual do [`LanguagePort`]: valida o texto contra protótipos
/// de conceito antes de delegar ao parser; a geração continua template.
///
/// É uma camada de borda, sem LLM e sem gradiente. OOV ou similaridade baixa
/// devolve [`LanguageError::Oov`] (o host deve abster/`ask`), nunca um chute.
#[derive(Debug)]
pub struct ConceptPort {
    parser: ParserPort,
    donor: HashDonor,
    prototypes: Vec<(String, Vec<f32>)>,
    min_similarity: f32,
}

impl ConceptPort {
    /// Cria o backend com os conceitos conhecidos e o limiar de aceitação.
    pub fn new(concepts: &[&str], min_similarity: f32) -> Result<Self, String> {
        if concepts.is_empty() {
            return Err("ConceptPort sem conceitos".into());
        }
        if !(0.0..=1.0).contains(&min_similarity) {
            return Err("min_similarity fora de [0,1]".into());
        }
        let donor = HashDonor::new(EmbedEra {
            model_id: "concept/hash".into(),
            dim: 64,
        });
        let mut prototypes = Vec::with_capacity(concepts.len());
        for concept in concepts {
            let vector = donor.donor(DonorInput::Text(concept))?;
            prototypes.push(((*concept).to_string(), vector.values));
        }
        Ok(Self {
            parser: ParserPort::new(),
            donor,
            prototypes,
            min_similarity,
        })
    }

    /// Conceitos registrados.
    pub fn concepts(&self) -> usize {
        self.prototypes.len()
    }

    /// Melhor conceito e similaridade para um texto.
    pub fn best_concept(&self, text: &str) -> Result<(String, f32), String> {
        let probe = self.donor.donor(DonorInput::Text(text))?;
        let mut best: Option<(String, f32)> = None;
        for (name, prototype) in &self.prototypes {
            let similarity = cosine(&probe.values, prototype);
            if best
                .as_ref()
                .map_or(true, |(_, current)| similarity > *current)
            {
                best = Some((name.clone(), similarity));
            }
        }
        best.ok_or_else(|| "sem protótipos".to_string())
    }
}

impl LanguagePort for ConceptPort {
    fn parse(&mut self, text: &str, schema: &GoalSchema) -> Result<Goal, LanguageError> {
        match self.best_concept(text) {
            Ok((_concept, similarity)) if similarity >= self.min_similarity => {
                self.parser.parse(text, schema)
            }
            _ => Err(LanguageError::Oov),
        }
    }

    fn generate(&mut self, claims: &[Claim], style: Style) -> Result<String, LanguageError> {
        self.parser.generate(claims, style)
    }

    fn caps(&self) -> LanguageCaps {
        LanguageCaps {
            cost: 0.5,
            risk: Risk::Low,
            latency_ms_p99: 2,
            needs_model: false,
        }
    }
}

/// Uma observação de uma cena (frame, legenda, áudio, …).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// Cena a que a observação pertence.
    pub scene_id: String,
    /// Captura física de origem (câmera/instante/legenda).
    pub capture_id: String,
    /// Modalidade (`image`, `text`, `audio`, …).
    pub modality: String,
}

/// Manifesto de observações para montar pares positivos.
#[derive(Clone, Debug, Default)]
pub struct SceneManifest {
    /// Observações declaradas.
    pub observations: Vec<Observation>,
}

/// Resultado da validação do manifesto.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewReport {
    /// Cenas distintas.
    pub scenes: usize,
    /// Observações totais.
    pub observations: usize,
    /// Pares de cenas iguais com capturas diferentes (good views).
    pub positive_pairs: usize,
    /// Pares de cenas iguais com a mesma captura (bad views).
    pub rejected_pairs: usize,
    /// Cenas sem ao menos duas capturas distintas.
    pub ambiguous_scenes: Vec<String>,
}

impl SceneManifest {
    /// Valida o manifesto e conta pares good/bad.
    pub fn validate(&self) -> Result<ViewReport, String> {
        if self.observations.is_empty() {
            return Err("manifesto vazio".into());
        }
        for obs in &self.observations {
            if obs.scene_id.trim().is_empty()
                || obs.capture_id.trim().is_empty()
                || obs.modality.trim().is_empty()
            {
                return Err("observacao sem scene_id/capture_id/modality".into());
            }
        }
        let mut scenes: Vec<&str> = self
            .observations
            .iter()
            .map(|o| o.scene_id.as_str())
            .collect();
        scenes.sort_unstable();
        scenes.dedup();
        let mut report = ViewReport {
            scenes: scenes.len(),
            observations: self.observations.len(),
            ..ViewReport::default()
        };
        for scene in &scenes {
            let obs: Vec<&Observation> = self
                .observations
                .iter()
                .filter(|o| o.scene_id == *scene)
                .collect();
            let mut captures: Vec<&str> = obs.iter().map(|o| o.capture_id.as_str()).collect();
            captures.sort_unstable();
            captures.dedup();
            if captures.len() < 2 {
                report.ambiguous_scenes.push((*scene).to_string());
            }
            for i in 0..obs.len() {
                for j in (i + 1)..obs.len() {
                    if obs[i].capture_id == obs[j].capture_id {
                        report.rejected_pairs += 1;
                    } else {
                        report.positive_pairs += 1;
                    }
                }
            }
        }
        report.ambiguous_scenes.sort();
        Ok(report)
    }

    /// Pares positivos: mesma cena, capturas distintas.
    pub fn positives(&self) -> Vec<(&Observation, &Observation)> {
        let mut out = Vec::new();
        for i in 0..self.observations.len() {
            for j in (i + 1)..self.observations.len() {
                let a = &self.observations[i];
                let b = &self.observations[j];
                if a.scene_id == b.scene_id && a.capture_id != b.capture_id {
                    out.push((a, b));
                }
            }
        }
        out
    }

    /// Divide por cena: as últimas `holdout` cenas (ordem estável) vão para
    /// avaliação; nenhuma cena aparece nos dois lados.
    pub fn split_by_scene(&self, holdout: usize) -> (SceneManifest, SceneManifest) {
        let mut scenes: Vec<String> = self
            .observations
            .iter()
            .map(|o| o.scene_id.clone())
            .collect();
        scenes.sort();
        scenes.dedup();
        let holdout = holdout.min(scenes.len());
        let cut = scenes.len() - holdout;
        let test: std::collections::BTreeSet<&str> =
            scenes[cut..].iter().map(String::as_str).collect();
        let mut train = SceneManifest::default();
        let mut eval = SceneManifest::default();
        for obs in &self.observations {
            if test.contains(obs.scene_id.as_str()) {
                eval.observations.push(obs.clone());
            } else {
                train.observations.push(obs.clone());
            }
        }
        (train, eval)
    }
}

/// Limiares do gate V7 (world-model/JEPA-like da visão).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V7Gate {
    /// Pares good-view mínimos.
    pub min_positive_pairs: usize,
    /// Resíduo RMS máximo após a melhor rotação.
    pub max_residual: f32,
    /// Fração mínima de observações com parceiro de outra captura.
    pub min_scene_coverage: f32,
}

impl Default for V7Gate {
    fn default() -> Self {
        Self {
            min_positive_pairs: 2,
            max_residual: 0.25,
            min_scene_coverage: 0.5,
        }
    }
}

/// Medição do gate V7.
#[derive(Clone, Debug, PartialEq)]
pub struct V7Report {
    /// Contagem de views.
    pub view: ViewReport,
    /// Resíduo de Procrustes entre os dois lados pareados.
    pub residual: f32,
    /// Fração de observações com parceiro de outra captura.
    pub scene_coverage: f32,
    /// Todos os limiares foram satisfeitos?
    pub passed: bool,
}

/// Avalia um par de embeddings good-view contra os limiares do V7.
///
/// `a` e `b` são as linhas pareadas dos pares positivos do manifesto (mesma
/// ordem de [`SceneManifest::positives`]). O gate exige manifesto sem pares
/// da mesma captura e sem cena ambígua; cena ambígua é `abstain`, não chute.
pub fn evaluate_v7(
    manifest: &SceneManifest,
    a: &[Vec<f32>],
    b: &[Vec<f32>],
    gate: &V7Gate,
) -> Result<V7Report, String> {
    let view = manifest.validate()?;
    if !view.ambiguous_scenes.is_empty() {
        return Err(format!(
            "V7: cena(s) ambígua(s) sem duas capturas: {:?}",
            view.ambiguous_scenes
        ));
    }
    if view.rejected_pairs > 0 {
        return Err(format!(
            "V7: {} par(es) da mesma captura (bad view)",
            view.rejected_pairs
        ));
    }
    if a.len() != view.positive_pairs || b.len() != view.positive_pairs {
        return Err(format!(
            "V7: esperados {} pares positivos, recebidos a={} b={}",
            view.positive_pairs,
            a.len(),
            b.len()
        ));
    }
    let mut covered = 0usize;
    for obs in &manifest.observations {
        if manifest
            .observations
            .iter()
            .any(|other| other.scene_id == obs.scene_id && other.capture_id != obs.capture_id)
        {
            covered += 1;
        }
    }
    let scene_coverage = covered as f32 / manifest.observations.len() as f32;
    let residual = procrustes_residual(a, b)?;
    let passed = view.positive_pairs >= gate.min_positive_pairs
        && residual <= gate.max_residual
        && scene_coverage >= gate.min_scene_coverage;
    Ok(V7Report {
        view,
        residual,
        scene_coverage,
        passed,
    })
}

/// Resíduo RMS mínimo entre dois conjuntos de embeddings após a melhor
/// rotação ortogonal (Procrustes).
///
/// É a métrica de "mesma representação a menos de uma rotação" do artigo,
/// aplicada como avaliação de doadores. Não é certificado de verdade e não
/// decide autoridade.
pub fn procrustes_residual(a: &[Vec<f32>], b: &[Vec<f32>]) -> Result<f32, String> {
    if a.len() != b.len() || a.is_empty() {
        return Err("A e B precisam ter o mesmo número de linhas (>0)".into());
    }
    let n = a.len();
    let k = a[0].len();
    if k == 0 {
        return Err("dimensão 0".into());
    }
    if n < k {
        return Err(format!("precisa de n >= k (n={n}, k={k})"));
    }
    for row in a.iter().chain(b.iter()) {
        if row.len() != k {
            return Err("linhas com dimensões diferentes".into());
        }
    }
    let mut a64: Vec<Vec<f64>> = a
        .iter()
        .map(|r| r.iter().map(|x| f64::from(*x)).collect())
        .collect();
    let mut b64: Vec<Vec<f64>> = b
        .iter()
        .map(|r| r.iter().map(|x| f64::from(*x)).collect())
        .collect();
    center_rows(&mut a64);
    center_rows(&mut b64);

    // M = Bᵀ A  (k×k)
    let mut m = vec![vec![0.0f64; k]; k];
    for row in 0..n {
        for i in 0..k {
            for j in 0..k {
                m[i][j] += b64[row][i] * a64[row][j];
            }
        }
    }
    // MᵀM = V Σ² Vᵀ
    let mut mtm = vec![vec![0.0f64; k]; k];
    for i in 0..k {
        for j in 0..k {
            let mut acc = 0.0f64;
            for row in m.iter() {
                acc += row[i] * row[j];
            }
            mtm[i][j] = acc;
        }
    }
    let (eigvals, v) = jacobi_eigen(mtm);
    // U = M V Σ⁻¹ (colunas), com fallback para V em singularidade.
    let mut u = vec![vec![0.0f64; k]; k];
    for c in 0..k {
        let sigma = eigvals[c].max(0.0).sqrt();
        if sigma > 1e-12 {
            for i in 0..k {
                let mut acc = 0.0f64;
                for j in 0..k {
                    acc += m[i][j] * v[j][c];
                }
                u[i][c] = acc / sigma;
            }
        } else {
            for i in 0..k {
                u[i][c] = v[i][c];
            }
        }
    }
    orthonormalize(&mut u);
    // Q = U Vᵀ
    let mut q = vec![vec![0.0f64; k]; k];
    for i in 0..k {
        for j in 0..k {
            for c in 0..k {
                q[i][j] += u[i][c] * v[j][c];
            }
        }
    }
    let mut ss = 0.0f64;
    for row in 0..n {
        for i in 0..k {
            let mut rotated = 0.0f64;
            for j in 0..k {
                rotated += b64[row][j] * q[j][i];
            }
            let diff = a64[row][i] - rotated;
            ss += diff * diff;
        }
    }
    Ok((ss / n as f64).sqrt() as f32)
}

fn center_rows(m: &mut [Vec<f64>]) {
    let n = m.len();
    if n == 0 {
        return;
    }
    let k = m[0].len();
    for j in 0..k {
        let mut mean = 0.0f64;
        for row in m.iter() {
            mean += row[j];
        }
        mean /= n as f64;
        for row in m.iter_mut() {
            row[j] -= mean;
        }
    }
}

fn mean_of(rows: &[Vec<f32>]) -> Vec<f64> {
    let dim = rows.first().map_or(0, Vec::len);
    let mut mean = vec![0.0f64; dim];
    if rows.is_empty() {
        return mean;
    }
    for row in rows {
        for (j, x) in row.iter().enumerate() {
            mean[j] += f64::from(*x);
        }
    }
    for m in &mut mean {
        *m /= rows.len() as f64;
    }
    mean
}

fn centered64(rows: &[Vec<f32>], mean: &[f64]) -> Vec<Vec<f64>> {
    rows.iter()
        .map(|row| {
            row.iter()
                .zip(mean.iter())
                .map(|(x, m)| f64::from(*x) - m)
                .collect()
        })
        .collect()
}

fn covariance(centered: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = centered.len();
    let dim = centered.first().map_or(0, Vec::len);
    let mut cov = vec![vec![0.0f64; dim]; dim];
    if n == 0 {
        return cov;
    }
    for row in centered {
        for i in 0..dim {
            for j in i..dim {
                cov[i][j] += row[i] * row[j];
            }
        }
    }
    for i in 0..dim {
        for j in i..dim {
            let value = cov[i][j] / n as f64;
            cov[i][j] = value;
            cov[j][i] = value;
        }
    }
    cov
}

fn cross_covariance(a: &[Vec<f64>], b: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = a.len();
    let ra = a.first().map_or(0, Vec::len);
    let rb = b.first().map_or(0, Vec::len);
    let mut cov = vec![vec![0.0f64; rb]; ra];
    if n == 0 {
        return cov;
    }
    for row in 0..n {
        for i in 0..ra {
            for j in 0..rb {
                cov[i][j] += a[row][i] * b[row][j];
            }
        }
    }
    for row in cov.iter_mut() {
        for value in row.iter_mut() {
            *value /= n as f64;
        }
    }
    cov
}

fn matmul(a: &[Vec<f64>], b: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let rows = a.len();
    let inner = a.first().map_or(0, Vec::len);
    let cols = b.first().map_or(0, Vec::len);
    let mut out = vec![vec![0.0f64; cols]; rows];
    for i in 0..rows {
        for k in 0..inner {
            let aik = a[i][k];
            if aik == 0.0 {
                continue;
            }
            for j in 0..cols {
                out[i][j] += aik * b[k][j];
            }
        }
    }
    out
}

fn transpose(a: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let rows = a.len();
    let cols = a.first().map_or(0, Vec::len);
    let mut out = vec![vec![0.0f64; rows]; cols];
    for (i, row) in a.iter().enumerate() {
        for (j, value) in row.iter().enumerate() {
            out[j][i] = *value;
        }
    }
    out
}

/// Whitening a partir da covariância: `W` (`r×d`) e autovalores mantidos.
fn whiten(cov: &[Vec<f64>]) -> (Vec<Vec<f64>>, Vec<f64>) {
    let (vals, vecs) = jacobi_eigen(cov.to_vec());
    let max = vals.first().copied().unwrap_or(0.0).max(0.0);
    let eps = (max * 1e-9).max(1e-12);
    let keep: Vec<(usize, f64)> = vals
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, v)| *v > eps)
        .collect();
    let mut w = vec![vec![0.0f64; cov.len()]; keep.len()];
    for (out, (idx, value)) in keep.iter().enumerate() {
        let inv = value.sqrt().recip();
        for j in 0..cov.len() {
            w[out][j] = vecs[j][*idx] * inv;
        }
    }
    (w, keep.iter().map(|(_, v)| *v).collect())
}

/// JEPA espectral **sem gradiente**: solução de forma fechada (CCA) para o
/// caso linear whitened, coerente com a Proposição 1 do artigo.
///
/// O AETHER proíbe backprop no núcleo; este learner resolve o problema por
/// estatística de segunda ordem (whitening + decomposição espectral), não por
/// descida de gradiente. É laboratório (`T2`), não hot path.
#[derive(Clone, Debug)]
pub struct SpectralJepa {
    mean_x: Vec<f64>,
    mean_y: Vec<f64>,
    proj_x: Vec<Vec<f64>>,
    proj_y: Vec<Vec<f64>>,
    correlations: Vec<f64>,
}

impl SpectralJepa {
    /// Ajusta `k` direções canônicas entre duas vistas pareadas.
    pub fn fit(x: &[Vec<f32>], y: &[Vec<f32>], k: usize) -> Result<Self, String> {
        if x.len() != y.len() || x.len() < 2 {
            return Err("vistas precisam do mesmo n >= 2".into());
        }
        let dx = x.first().map_or(0, Vec::len);
        let dy = y.first().map_or(0, Vec::len);
        if dx == 0 || dy == 0 || x.iter().any(|r| r.len() != dx) || y.iter().any(|r| r.len() != dy)
        {
            return Err("linhas com dimensões inconsistentes".into());
        }
        let mean_x = mean_of(x);
        let mean_y = mean_of(y);
        let cx = centered64(x, &mean_x);
        let cy = centered64(y, &mean_y);
        let cov_x = covariance(&cx);
        let cov_y = covariance(&cy);
        let cross = cross_covariance(&cx, &cy);
        let (wx, _) = whiten(&cov_x);
        let (wy, _) = whiten(&cov_y);
        if wx.is_empty() || wy.is_empty() {
            return Err("variância zero em uma das vistas".into());
        }
        let m = matmul(&matmul(&wx, &cross), &transpose(&wy));
        let mtm = matmul(&transpose(&m), &m);
        let (svals, v) = jacobi_eigen(mtm);
        let k = k.min(wx.len()).min(wy.len()).min(x.len() - 1);
        if k == 0 {
            return Err("k efetivo = 0".into());
        }
        let rx = m.len();
        let ry = m.first().map_or(0, Vec::len);
        let mut u = vec![vec![0.0f64; k]; rx];
        for c in 0..k {
            let sigma = svals[c].max(0.0).sqrt();
            if sigma > 1e-12 {
                for i in 0..rx {
                    u[i][c] = (0..ry).map(|j| m[i][j] * v[j][c]).sum::<f64>() / sigma;
                }
            } else {
                for (i, row) in u.iter_mut().enumerate() {
                    row[c] = if i == c { 1.0 } else { 0.0 };
                }
            }
        }
        let mut vk = vec![vec![0.0f64; ry]; k];
        for c in 0..k {
            for j in 0..ry {
                vk[c][j] = v[j][c];
            }
        }
        let proj_x = matmul(&transpose(&u), &wx);
        let proj_y = matmul(&vk, &wy);
        Ok(Self {
            mean_x,
            mean_y,
            proj_x,
            proj_y,
            correlations: (0..k).map(|c| svals[c].max(0.0).sqrt()).collect(),
        })
    }

    /// Dimensão latente efetiva.
    pub fn dim(&self) -> usize {
        self.proj_x.len()
    }

    /// Correlações canônicas (decrescentes).
    pub fn correlations(&self) -> &[f64] {
        &self.correlations
    }

    /// Codifica a vista `x` no espaço latente.
    pub fn encode_x(&self, row: &[f32]) -> Result<Vec<f32>, String> {
        encode_projection(row, &self.mean_x, &self.proj_x)
    }

    /// Codifica a vista `y` no espaço latente.
    pub fn encode_y(&self, row: &[f32]) -> Result<Vec<f32>, String> {
        encode_projection(row, &self.mean_y, &self.proj_y)
    }
}

fn encode_projection(row: &[f32], mean: &[f64], proj: &[Vec<f64>]) -> Result<Vec<f32>, String> {
    if row.len() != mean.len() {
        return Err(format!("dim {} != {}", row.len(), mean.len()));
    }
    Ok(proj
        .iter()
        .map(|weights| {
            weights
                .iter()
                .zip(row.iter())
                .zip(mean.iter())
                .map(|((w, x), m)| w * (f64::from(*x) - m))
                .sum::<f64>() as f32
        })
        .collect())
}

fn orthonormalize(u: &mut [Vec<f64>]) {
    let k = u.len();
    for c in 0..k {
        for prev in 0..c {
            let dot: f64 = u.iter().map(|row| row[c] * row[prev]).sum();
            for row in u.iter_mut() {
                row[c] -= dot * row[prev];
            }
        }
        let norm: f64 = u.iter().map(|row| row[c] * row[c]).sum();
        if norm.sqrt() < 1e-12 {
            for (r, row) in u.iter_mut().enumerate() {
                row[c] = if r == c { 1.0 } else { 0.0 };
            }
            for prev in 0..c {
                let dot: f64 = u.iter().map(|row| row[c] * row[prev]).sum();
                for row in u.iter_mut() {
                    row[c] -= dot * row[prev];
                }
            }
        }
        let norm: f64 = u.iter().map(|row| row[c] * row[c]).sum();
        let inv = norm.sqrt().recip();
        for row in u.iter_mut() {
            row[c] *= inv;
        }
    }
}

/// Autovalores/autovetores de matriz simétrica por Jacobi cíclico.
///
/// Devolve autovalores em ordem decrescente; `vecs[r][c]` é a linha `r` do
/// autovetor `c`.
fn jacobi_eigen(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0.0f64; n]; n];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _sweep in 0..100 {
        let mut off = 0.0f64;
        for (p, row) in a.iter().enumerate() {
            for value in row.iter().skip(p + 1) {
                off += value * value;
            }
        }
        if off < 1e-24 {
            break;
        }
        for p in 0..n {
            for q in (p + 1)..n {
                if a[p][q].abs() < 1e-18 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in a.iter_mut() {
                    let akp = row[p];
                    let akq = row[q];
                    row[p] = c * akp - s * akq;
                    row[q] = s * akp + c * akq;
                }
                {
                    let (before, after) = a.split_at_mut(q);
                    let row_p = &mut before[p];
                    let row_q = &mut after[0];
                    for (x, y) in row_p.iter_mut().zip(row_q.iter_mut()) {
                        let apk = *x;
                        let aqk = *y;
                        *x = c * apk - s * aqk;
                        *y = s * apk + c * aqk;
                    }
                }
                {
                    let (before, after) = v.split_at_mut(q);
                    let row_p = &mut before[p];
                    let row_q = &mut after[0];
                    for (x, y) in row_p.iter_mut().zip(row_q.iter_mut()) {
                        let vkp = *x;
                        let vkq = *y;
                        *x = c * vkp - s * vkq;
                        *y = s * vkp + c * vkq;
                    }
                }
            }
        }
    }
    let mut off_final = 0.0f64;
    for (p, row) in a.iter().enumerate() {
        for value in row.iter().skip(p + 1) {
            off_final += value * value;
        }
    }
    debug_assert!(
        off_final < 1e-12,
        "jacobi nao convergiu: off={off_final} a={a:?}"
    );
    let mut eig: Vec<(f64, usize)> = (0..n).map(|i| (a[i][i], i)).collect();
    eig.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap_or(std::cmp::Ordering::Equal));
    let vals = eig.iter().map(|x| x.0).collect();
    let mut vecs = vec![vec![0.0f64; n]; n];
    for (out, (_val, idx)) in eig.iter().enumerate() {
        for r in 0..n {
            // `v` acumula Vᵀ; as colunas de V (linhas de Vᵀ) são autovetores.
            vecs[r][out] = v[*idx][r];
        }
    }
    (vals, vecs)
}

/// Conflito tipado entre dois doadores (nunca resolvido por "mais novo").
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DonorConflict {
    /// O registro veio de outro escopo.
    ScopeMismatch {
        /// Escopo esperado.
        expected: ScopeId,
        /// Escopo recebido.
        got: ScopeId,
    },
    /// Era/dimensão incompatível (não misturar embeddings).
    EraMismatch {
        /// Modelo ativo.
        active_model: String,
        /// Dimensão ativa.
        active_dim: usize,
        /// Modelo recebido.
        incoming_model: String,
        /// Dimensão recebida.
        incoming_dim: usize,
    },
    /// Divergência de snapshot (tick antigo ou mesmo tick com digest diferente).
    Snapshot(Divergence),
}

/// Classifica um conflito de doador na ordem escopo → era → snapshot.
///
/// Usa o contrato tipado de cada dono: `ScopeId` para isolamento e
/// [`S0Snapshot::reconcile`] para o estado. Não há resolução por LWW.
pub fn classify_donor_conflict(
    expected: ScopeId,
    got: ScopeId,
    active: &EmbedEra,
    incoming: &EmbedEra,
    prev: &S0Snapshot,
    next: &S0Snapshot,
) -> Option<DonorConflict> {
    if expected != got {
        return Some(DonorConflict::ScopeMismatch { expected, got });
    }
    if active.model_id != incoming.model_id || active.dim != incoming.dim {
        return Some(DonorConflict::EraMismatch {
            active_model: active.model_id.clone(),
            active_dim: active.dim,
            incoming_model: incoming.model_id.clone(),
            incoming_dim: incoming.dim,
        });
    }
    next.reconcile(prev).map(DonorConflict::Snapshot)
}

/// Fusão de registros de doadores sobre o [`FusionLedger`].
///
/// Contradição (mesma chave/escopo/camada, payload diferente) vira *gist* e
/// supersede explícito; não é "merge-on-read".
#[derive(Debug, Default)]
pub struct DonorFusion {
    ledger: FusionLedger,
}

impl DonorFusion {
    /// Ledger vazio.
    pub fn new() -> Self {
        Self {
            ledger: FusionLedger::new(),
        }
    }

    /// Estagia um registro drenado.
    pub fn stage(&mut self, record: DraftRecord) {
        self.ledger.stage(record);
    }

    /// Consolida o lote; devolve quantos registros entraram como novos.
    pub fn commit(&mut self) -> usize {
        self.ledger.commit_run()
    }

    /// Quantos registros foram substituídos (cada um deixou um gist).
    pub fn superseded(&self) -> u64 {
        self.ledger.superseded()
    }

    /// Gists das versões substituídas.
    pub fn gists(&self) -> &[Gist] {
        self.ledger.gists()
    }
}

/// Custo de um doador: amostras vistas e alinhamento medido.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DonorScore {
    /// Amostras de treino.
    pub samples: u64,
    /// Alinhamento medido (ex.: `1 - resíduo`).
    pub alignment: f32,
}

impl DonorScore {
    /// Amostras por unidade de alinhamento (menor é melhor).
    pub fn samples_per_alignment(self) -> Option<f32> {
        if self.alignment > 0.0 {
            Some(self.samples as f32 / self.alignment)
        } else {
            None
        }
    }
}

/// Ordena doadores por amostras por alinhamento (melhor primeiro).
pub fn rank_donors(scores: &[(String, DonorScore)]) -> Vec<(String, f32)> {
    let mut rows: Vec<(String, f32)> = scores
        .iter()
        .filter_map(|(name, score)| {
            score
                .samples_per_alignment()
                .map(|ratio| (name.clone(), ratio))
        })
        .collect();
    rows.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    rows
}

/// Política inicial: JEPA só como doador (proposta em `120`).
pub fn jepa_donor_policy() -> PolicyMemory {
    let mut memory = PolicyMemory::new();
    memory.propose(JEPA_POLICY_KEY, JEPA_POLICY_VALUE);
    memory
}

#[cfg(test)]
mod tests {
    use super::*;

    fn era(dim: usize) -> EmbedEra {
        EmbedEra {
            model_id: "test/jepa-stub".into(),
            dim,
        }
    }

    #[test]
    fn hash_donor_e_deterministico_e_normalizado() {
        let donor = HashDonor::new(era(8));
        let a = donor.donor(DonorInput::Text("gato")).expect("a");
        let b = donor.donor(DonorInput::Text("gato")).expect("b");
        let c = donor.donor(DonorInput::Text("gata")).expect("c");
        assert_eq!(a, b);
        assert_ne!(a.values, c.values);
        assert_eq!(a.values.len(), 8);
        let norm: f32 = a.values.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
        assert_eq!(donor.authority_cap(), JEPA_DONOR_AUTH_CAP);
    }

    #[test]
    fn host_donor_so_aceita_vetor_da_era() {
        let port = EmbedPort {
            enabled: true,
            era: Some(era(4)),
        };
        let donor = HostDonor::new(port, era(4)).expect("host");
        assert!(donor.donor(DonorInput::Text("oi")).is_err());
        assert!(donor.donor(DonorInput::Vector(&[1.0, 0.0])).is_err());
        assert!(donor
            .donor(DonorInput::Vector(&[1.0, 0.0, 0.0, 0.0]))
            .is_ok());
    }

    #[test]
    fn host_donor_exige_porta_ligada() {
        assert!(HostDonor::new(EmbedPort::off(), era(4)).is_err());
    }

    fn obs(scene: &str, capture: &str) -> Observation {
        Observation {
            scene_id: scene.into(),
            capture_id: capture.into(),
            modality: "text".into(),
        }
    }

    #[test]
    fn good_views_rejeitam_mesma_captura() {
        let manifest = SceneManifest {
            observations: vec![
                obs("s1", "c1"),
                obs("s1", "c2"),
                obs("s1", "c1"),
                obs("s2", "c9"),
            ],
        };
        let report = manifest.validate().expect("valido");
        assert_eq!(report.scenes, 2);
        assert_eq!(report.positive_pairs, 2); // (c1,c2) x2
        assert_eq!(report.rejected_pairs, 1); // (c1,c1)
        assert_eq!(report.ambiguous_scenes, vec!["s2".to_string()]);
        assert_eq!(manifest.positives().len(), 2);
    }

    #[test]
    fn manifesto_vazio_e_campo_vazio_erram() {
        assert!(SceneManifest::default().validate().is_err());
        let manifest = SceneManifest {
            observations: vec![obs("", "c1")],
        };
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn split_por_cena_nao_vaza() {
        let manifest = SceneManifest {
            observations: vec![
                obs("s1", "c1"),
                obs("s1", "c2"),
                obs("s2", "c3"),
                obs("s2", "c4"),
                obs("s3", "c5"),
                obs("s3", "c6"),
            ],
        };
        let (train, test) = manifest.split_by_scene(1);
        let train_scenes: Vec<&str> = train
            .observations
            .iter()
            .map(|o| o.scene_id.as_str())
            .collect();
        let test_scenes: Vec<&str> = test
            .observations
            .iter()
            .map(|o| o.scene_id.as_str())
            .collect();
        assert_eq!(test_scenes, vec!["s3", "s3"]);
        assert!(!train_scenes.contains(&"s3"));
    }

    fn rotation3(angle: f64) -> [[f64; 3]; 3] {
        let (s, c) = angle.sin_cos();
        [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
    }

    fn sample_rows() -> Vec<Vec<f32>> {
        vec![
            vec![1.0, 0.5, -0.2],
            vec![-0.3, 0.8, 0.4],
            vec![0.7, -0.6, 0.1],
            vec![0.2, 0.3, 0.9],
            vec![-0.9, 0.1, 0.5],
            vec![0.4, -0.4, -0.7],
        ]
    }

    #[test]
    fn procrustes_recupera_rotacao_exata() {
        let a = sample_rows();
        let q = rotation3(0.7);
        let b: Vec<Vec<f32>> = a
            .iter()
            .map(|row| {
                (0..3)
                    .map(|i| (0..3).map(|j| row[j] * q[j][i] as f32).sum::<f32>())
                    .collect()
            })
            .collect();
        let residual = procrustes_residual(&a, &b).expect("residual");
        assert!(residual < 1e-4, "residual={residual}");
    }

    #[test]
    fn procrustes_recupera_permutacao() {
        let a = sample_rows();
        let b: Vec<Vec<f32>> = a.iter().map(|r| vec![r[1], r[2], r[0]]).collect();
        let residual = procrustes_residual(&a, &b).expect("residual");
        assert!(residual < 1e-4, "residual={residual}");
    }

    #[test]
    fn procrustes_nao_e_zero_para_conjuntos_diferentes() {
        let a = sample_rows();
        let b: Vec<Vec<f32>> = a
            .iter()
            .map(|r| vec![r[0] * 0.3 + 0.1, r[1] - 0.7, r[2] * 1.9])
            .collect();
        let residual = procrustes_residual(&a, &b).expect("residual");
        assert!(residual > 1e-3, "residual={residual}");
    }

    #[test]
    fn procrustes_recusa_dims_incompativeis() {
        let a = vec![vec![1.0, 2.0]];
        let b = vec![vec![1.0, 2.0, 3.0]];
        assert!(procrustes_residual(&a, &b).is_err());
    }

    #[test]
    fn jacobi_diagonaliza_simetrica() {
        let a = vec![vec![2.0, 1.0], vec![1.0, 2.0]];
        let (vals, vecs) = jacobi_eigen(a);
        assert!((vals[0] - 3.0).abs() < 1e-9, "vals={vals:?}");
        assert!((vals[1] - 1.0).abs() < 1e-9, "vals={vals:?}");
        // autovetor 0 normalizado
        let norm = (vecs[0][0] * vecs[0][0] + vecs[1][0] * vecs[1][0]).sqrt();
        assert!((norm - 1.0).abs() < 1e-9);
    }

    #[test]
    fn jacobi_3x3_autovetores_satisfazem_av_lambda_v() {
        let a = vec![
            vec![4.0, 1.0, 2.0],
            vec![1.0, 3.0, 0.5],
            vec![2.0, 0.5, 1.0],
        ];
        let (vals, vecs) = jacobi_eigen(a.clone());
        for c in 0..3 {
            for r in 0..3 {
                let av: f64 = (0..3).map(|j| a[r][j] * vecs[j][c]).sum();
                let lv = vals[c] * vecs[r][c];
                assert!(
                    (av - lv).abs() < 1e-6,
                    "c={c} r={r} av={av} lv={lv} vals={vals:?} vecs={vecs:?}"
                );
            }
        }
    }

    #[test]
    fn politica_comeca_em_120_e_255_so_com_hitl() {
        let mut policy = jepa_donor_policy();
        assert_eq!(policy.get(JEPA_POLICY_KEY).expect("policy").authority, 120);
        assert_eq!(
            policy.sanction(JEPA_POLICY_KEY, JEPA_POLICY_VALUE, false),
            120
        );
        assert_eq!(
            policy.sanction(JEPA_POLICY_KEY, JEPA_POLICY_VALUE, true),
            255
        );
        assert_eq!(policy.sanctioned(), 1);
    }

    #[test]
    fn ranking_usa_amostras_por_alinhamento() {
        let scores = vec![
            (
                "grande".to_string(),
                DonorScore {
                    samples: 900_000_000,
                    alignment: 0.11,
                },
            ),
            (
                "pequeno".to_string(),
                DonorScore {
                    samples: 21_600_000,
                    alignment: 0.11,
                },
            ),
            (
                "nulo".to_string(),
                DonorScore {
                    samples: 1,
                    alignment: 0.0,
                },
            ),
        ];
        let ranked = rank_donors(&scores);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].0, "pequeno");
        assert_eq!(ranked[1].0, "grande");
    }

    fn snapshot(tick: u64, cert: [u8; 32]) -> S0Snapshot {
        S0Snapshot {
            tick,
            r_order: 0.5,
            free_energy: 0.1,
            self_field_err: 0.0,
            contradictions: 0,
            flow_regime: 0,
            niche_role: 0,
            flags: 0,
            cert_digest: cert,
        }
    }

    fn record(key: u128, scope: ScopeId, byte: u8) -> DraftRecord {
        use crate::core::knowledge_bridge_f1::{Certificate, Layer};
        DraftRecord {
            key,
            layer: Layer::L4Semantic,
            certificate: Certificate {
                energy: -1.0,
                gap: 0.1,
                violations: 0,
            },
            authority: 120,
            scope,
            tick: 0,
            wall_ms: 1,
            payload: vec![byte; 8],
        }
    }

    #[test]
    fn concept_port_aceita_conhecido_e_abstem_oov() {
        let mut port = ConceptPort::new(&["capital", "sat"], 0.99).expect("concept");
        assert_eq!(port.concepts(), 2);
        // O stub é hash, não semântico: só o texto idêntico ao protótipo é 1.0.
        let (best, similarity) = port.best_concept("capital").expect("best");
        assert_eq!(best, "capital");
        assert!((similarity - 1.0).abs() < 1e-6);
        assert!(matches!(
            port.parse("zzzz qqqq", &GoalSchema::agent_default()),
            Err(LanguageError::Oov)
        ));
        assert_eq!(port.caps().risk, Risk::Low);
        assert!(ConceptPort::new(&[], 0.5).is_err());
        assert!(ConceptPort::new(&["x"], 2.0).is_err());
    }

    #[test]
    fn v7_gate_recusa_crop_e_aceita_rotacao() {
        let manifest = SceneManifest {
            observations: vec![
                obs("s1", "c1"),
                obs("s1", "c2"),
                obs("s2", "c3"),
                obs("s2", "c4"),
            ],
        };
        let a = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let b = vec![vec![0.0, 1.0], vec![-1.0, 0.0]];
        let report = evaluate_v7(&manifest, &a, &b, &V7Gate::default()).expect("v7");
        assert!(report.passed, "{report:?}");
        assert_eq!(report.view.positive_pairs, 2);
        let bad = SceneManifest {
            observations: vec![obs("s1", "c1"), obs("s1", "c1")],
        };
        assert!(evaluate_v7(&bad, &a, &b, &V7Gate::default()).is_err());
    }

    #[test]
    fn conflito_de_doador_e_tipado_sem_lww() {
        let scope = ScopeId::new(1, 0, 1);
        let other = ScopeId::new(2, 0, 1);
        let active = era(4);
        let prev = snapshot(10, [1u8; 32]);
        let next = snapshot(11, [2u8; 32]);
        assert_eq!(
            classify_donor_conflict(scope, scope, &active, &active, &prev, &next),
            None
        );
        assert!(matches!(
            classify_donor_conflict(scope, other, &active, &active, &prev, &next),
            Some(DonorConflict::ScopeMismatch { .. })
        ));
        let other_era = era(8);
        assert!(matches!(
            classify_donor_conflict(scope, scope, &active, &other_era, &prev, &next),
            Some(DonorConflict::EraMismatch { .. })
        ));
        let same_tick = snapshot(11, [3u8; 32]);
        assert_eq!(
            classify_donor_conflict(scope, scope, &active, &active, &next, &same_tick),
            Some(DonorConflict::Snapshot(Divergence::SameTickDifferentDigest))
        );
        let older = snapshot(9, [0u8; 32]);
        assert_eq!(
            classify_donor_conflict(scope, scope, &active, &active, &prev, &older),
            Some(DonorConflict::Snapshot(Divergence::OlderTick))
        );
    }

    #[test]
    fn donor_fusion_supersede_com_gist() {
        let scope = ScopeId::new(1, 0, 1);
        let mut fusion = DonorFusion::new();
        fusion.stage(record(7, scope, 1));
        assert_eq!(fusion.commit(), 1);
        fusion.stage(record(7, scope, 2));
        assert_eq!(fusion.commit(), 0);
        assert_eq!(fusion.superseded(), 1);
        assert_eq!(fusion.gists().len(), 1);
    }

    #[test]
    fn spectral_jepa_alinha_vistas_sem_gradiente() {
        let x = vec![
            vec![1.0, 0.0, 0.5],
            vec![0.0, 1.0, -0.5],
            vec![0.5, 0.5, 1.0],
            vec![-1.0, 0.2, 0.3],
            vec![0.2, -1.0, 0.7],
            vec![0.9, 0.9, -0.9],
            vec![-0.4, -0.4, 0.2],
            vec![0.3, -0.7, -0.1],
        ];
        let a = [[1.0f32, 0.5, 0.0], [0.0, 1.0, 0.3], [0.2, 0.0, 1.0]];
        let y: Vec<Vec<f32>> = x
            .iter()
            .map(|row| {
                (0..3)
                    .map(|i| (0..3).map(|j| row[j] * a[j][i]).sum())
                    .collect()
            })
            .collect();
        let jepa = SpectralJepa::fit(&x, &y, 2).expect("fit");
        assert_eq!(jepa.dim(), 2);
        assert!(jepa.correlations().iter().all(|c| *c > 0.0));
        let ex: Vec<Vec<f32>> = x.iter().map(|r| jepa.encode_x(r).expect("ex")).collect();
        let ey: Vec<Vec<f32>> = y.iter().map(|r| jepa.encode_y(r).expect("ey")).collect();
        let residual = procrustes_residual(&ex, &ey).expect("residual");
        assert!(residual < 0.05, "residual={residual}");
        assert!(SpectralJepa::fit(&x[..2], &y[..1], 1).is_err());
        assert!(jepa.encode_x(&[1.0, 2.0]).is_err());
    }
}
