//! Borda semântica calibrada: `BGE-M3 1024` → ZCA → fases `D=160`.
//!
//! O `T0` não conhece este módulo. Aqui vive o experimento `T2`:
//!
//! 1. **ZCA completo** ([`Zca`]) sobre o corpus de embeddings — nunca
//!    branqueamento diagonal (já NO-GO).
//! 2. **Projeção determinística** `1024 → 320` por matriz Rademacher esparsa
//!    (32 toques por saída, semente fixa), lida como `(re, im)` e convertida
//!    em `160` fases unitárias.
//! 3. **Fusão offline** `P = projeção ∘ ZCA` (mais o viés da média): a consulta
//!    vira um único produto matriz-vetor `320 × 1024`, sem materializar o
//!    vetor branqueado de 1024. Matematicamente idêntico ao ZCA seguido da
//!    projeção; só muda o custo (uma passada em vez de duas).
//! 4. **Memória associativa** [`SHopMemory`] dos padrões de suporte: o recall
//!    devolve o suporte vencedor e o alinhamento da pista `cue_best_m`.
//! 5. **Calibração** Platt + `ECE`/`Brier` ([`Calibration`]) para transformar
//!    `cue_best_m` em probabilidade de "tem suporte" e escolher o limiar OOD.
//!
//! `recall` não aloca: a matriz fundida é construída no `fit` e a saída de
//! `160` fases é um array de pilha.

use crate::quasi_qi::m5_dense::SHOP_DIM;
use crate::quasi_qi::zca::{Zca, ZcaError};

/// Dimensão da era `BGE-M3` (encaixada).
pub const SEM_DIM: usize = 1024;
/// Saídas complexas da projeção antes do pareamento (`2 × 160`).
const SEM_PROJ: usize = 2 * SHOP_DIM;
/// Toques por saída da projeção esparsa.
const SEM_TAPS: usize = 32;
/// Suportes máximos na memória S-Hop.
pub const SEM_MAX_SUPPORTS: usize = 32;

/// Produto interno `f32` com 16 acumuladores independentes (vetorizável).
#[inline]
fn dot16(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let mut acc = [0.0f32; 16];
    let chunks = n / 16;
    for c in 0..chunks {
        let x = &a[c * 16..c * 16 + 16];
        let y = &b[c * 16..c * 16 + 16];
        for k in 0..16 {
            acc[k] += x[k] * y[k];
        }
    }
    let mut sum = 0.0f32;
    for v in acc {
        sum += v;
    }
    for i in chunks * 16..n {
        sum += a[i] * b[i];
    }
    sum
}

/// Calibração de probabilidades com `ECE` e `Brier`.
#[derive(Clone, Debug, Default)]
pub struct Calibration {
    bins: [Bin; 10],
    n: u64,
    brier_sum: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Bin {
    n: u64,
    p_sum: f64,
    y_sum: f64,
}

impl Calibration {
    /// Calibração vazia.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra uma predição `p ∈ [0,1]` e o desfecho observado.
    pub fn observe(&mut self, p: f64, y: bool) {
        let p = if p.is_finite() {
            p.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let idx = ((p * 10.0) as usize).min(9);
        let bin = &mut self.bins[idx];
        bin.n += 1;
        bin.p_sum += p;
        bin.y_sum += if y { 1.0 } else { 0.0 };
        self.n += 1;
        let yv = if y { 1.0 } else { 0.0 };
        self.brier_sum += (p - yv) * (p - yv);
    }

    /// Amostras registradas.
    pub fn len(&self) -> u64 {
        self.n
    }

    /// `true` sem amostras.
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// `ECE` (média ponderada por bin do |confiança − acerto|).
    pub fn ece(&self) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        self.bins
            .iter()
            .filter(|b| b.n > 0)
            .map(|b| {
                let mean_p = b.p_sum / b.n as f64;
                let mean_y = b.y_sum / b.n as f64;
                (b.n as f64 / self.n as f64) * (mean_p - mean_y).abs()
            })
            .sum()
    }

    /// Escore de Brier.
    pub fn brier(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.brier_sum / self.n as f64
        }
    }
}

/// Calibração de Platt (`p = σ(a·s + b)`) por gradiente descendente fixo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Platt {
    /// Inclinação.
    pub a: f64,
    /// Viés.
    pub b: f64,
}

impl Platt {
    /// Ajusta sobre escores e rótulos (determinístico, 500 passos).
    pub fn fit(scores: &[f64], labels: &[bool]) -> Self {
        let (mut a, mut b) = (1.0f64, 0.0f64);
        let lr = 0.5f64;
        let n = scores.len().max(1) as f64;
        for _ in 0..500 {
            let (mut ga, mut gb) = (0.0, 0.0);
            for (s, y) in scores.iter().zip(labels) {
                let p = sigmoid(a * *s + b);
                let e = p - if *y { 1.0 } else { 0.0 };
                ga += e * *s;
                gb += e;
            }
            a -= lr * ga / n;
            b -= lr * gb / n;
        }
        Self { a, b }
    }

    /// Probabilidade calibrada de "tem suporte".
    pub fn prob(&self, score: f64) -> f64 {
        sigmoid(self.a * score + self.b)
    }
}

fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        1.0 / (1.0 + (-x).exp())
    } else {
        let e = x.exp();
        e / (1.0 + e)
    }
}

/// Borda semântica: projeção fundida `ZCA ∘ Rademacher` + suportes.
pub struct SemanticEdge {
    /// `[SEM_PROJ, SEM_DIM]` em ordem C: `projeção ∘ ZCA`.
    fused: Vec<f32>,
    /// Viés por saída (contribuição da média do ZCA).
    bias: [f32; SEM_PROJ],
    /// Suportes no espaço projetado (preserva magnitude).
    support_vecs: Vec<[f32; SEM_PROJ]>,
    seed: u64,
}

/// Leitura semântica: suporte vencedor, similaridade e margem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SemanticRecall {
    /// Índice do suporte vencedor.
    pub best: usize,
    /// Cosseno com o vencedor no espaço projetado.
    pub score: f32,
    /// Margem para o segundo (`>= 0`).
    pub margin: f32,
}

impl std::fmt::Debug for SemanticEdge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SemanticEdge")
            .field("dim", &SEM_DIM)
            .field("projected", &SEM_PROJ)
            .field("supports", &self.support_vecs.len())
            .finish()
    }
}

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

impl SemanticEdge {
    /// Ajusta o ZCA no corpus, funde com a projeção e memoriza os suportes.
    pub fn fit(corpus: &[Vec<f32>], supports: &[Vec<f32>], seed: u64) -> Result<Self, ZcaError> {
        let zca = Zca::fit(corpus, 1e-2)?;
        Self::fit_with_zca(zca, supports, seed)
    }

    /// Como [`Self::fit`], mas com o ZCA já ajustado (cache do `T2`).
    pub fn fit_with_zca(zca: Zca, supports: &[Vec<f32>], seed: u64) -> Result<Self, ZcaError> {
        if supports.is_empty() || supports.len() > SEM_MAX_SUPPORTS {
            return Err(ZcaError::Empty);
        }
        // Varredura de refinamento: toques por saída (default SEM_TAPS).
        let taps = std::env::var("AETHER_SEM_TAPS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|t| *t > 0 && *t <= SEM_DIM)
            .unwrap_or(SEM_TAPS);
        let mut rng = seed | 1;
        let mut proj = vec![0u16; SEM_PROJ * taps];
        for slot in proj.iter_mut() {
            let dim = (next(&mut rng) as usize) % SEM_DIM;
            let sign = if next(&mut rng) & 1 == 0 {
                0u16
            } else {
                0x8000
            };
            *slot = sign | dim as u16;
        }
        // Fusão offline: P = projeção ∘ ZCA; viés = −P·média.
        let matrix = zca.matrix();
        let mean = zca.mean();
        let mut fused = vec![0.0f32; SEM_PROJ * SEM_DIM];
        let mut bias = [0.0f32; SEM_PROJ];
        for o in 0..SEM_PROJ {
            let row = &mut fused[o * SEM_DIM..(o + 1) * SEM_DIM];
            for tap in 0..taps {
                let raw = proj[o * taps + tap];
                let j = (raw & 0x7FFF) as usize;
                let sign = if raw & 0x8000 != 0 { -1.0f32 } else { 1.0f32 };
                let src = &matrix[j * SEM_DIM..(j + 1) * SEM_DIM];
                for (dst, s) in row.iter_mut().zip(src) {
                    *dst += sign * *s as f32;
                }
                bias[o] -= sign * mean[j] as f32;
            }
        }
        let mut edge = Self {
            fused,
            bias,
            support_vecs: Vec::with_capacity(supports.len()),
            seed,
        };
        let mut projected = [0.0f32; SEM_PROJ];
        for support in supports {
            edge.project_raw_into(support, &mut projected)?;
            edge.support_vecs.push(projected);
        }
        Ok(edge)
    }

    /// Dimensão de entrada.
    pub fn dim(&self) -> usize {
        SEM_DIM
    }

    /// Semente da projeção (auditoria).
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Número de suportes.
    pub fn supports(&self) -> usize {
        self.support_vecs.len()
    }

    /// Projeta um embedding no vetor real de `320` dimensões (sem alocar).
    pub fn project_raw_into(
        &self,
        embedding: &[f32],
        out: &mut [f32; SEM_PROJ],
    ) -> Result<(), ZcaError> {
        if embedding.len() != SEM_DIM {
            return Err(ZcaError::TransformDim {
                got: embedding.len(),
                want: SEM_DIM,
            });
        }
        for (o, slot) in out.iter_mut().enumerate() {
            *slot = dot16(&self.fused[o * SEM_DIM..(o + 1) * SEM_DIM], embedding) + self.bias[o];
        }
        Ok(())
    }

    /// Projeta um embedding em `160` fases unitárias (ponte para `SHopMemory`).
    pub fn project_into(
        &self,
        embedding: &[f32],
        phases: &mut [f32; SHOP_DIM],
    ) -> Result<(), ZcaError> {
        let mut acc = [0.0f32; SEM_PROJ];
        self.project_raw_into(embedding, &mut acc)?;
        for (j, phase) in phases.iter_mut().enumerate() {
            *phase = acc[2 * j + 1].atan2(acc[2 * j]);
        }
        Ok(())
    }

    /// Recupera o suporte mais próximo por cosseno no espaço projetado.
    pub fn recall(&self, embedding: &[f32]) -> Result<SemanticRecall, ZcaError> {
        let mut v = [0.0f32; SEM_PROJ];
        self.project_raw_into(embedding, &mut v)?;
        let mut best = 0usize;
        let mut first = f32::NEG_INFINITY;
        let mut second = f32::NEG_INFINITY;
        for (i, support) in self.support_vecs.iter().enumerate() {
            let c = cosine(&v, support);
            if c > first {
                second = first;
                first = c;
                best = i;
            } else if c > second {
                second = c;
            }
        }
        Ok(SemanticRecall {
            best,
            score: first,
            margin: (first - second).max(0.0),
        })
    }
}

/// Cosseno entre dois vetores de mesmo tamanho.
fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    dot / (na.sqrt() * nb.sqrt()).max(1e-12)
}

/// Quantil conformal de OOD para um limiar de aceitação.
///
/// Dado o escore calibrado de `n` amostras OOD (maior = mais "dentro"),
/// devolve o `k`-ésimo maior escore com `k = ceil((n + 1) · (1 − alpha))`, de
/// modo que a taxa de falso-aceite fique limitada por `alpha` a menos de erro
/// de amostra finita. `None` quando a amostra não permite a garantia
/// (`k > n`) ou `alpha` está fora de `(0, 1)`.
pub fn conformal_tau(ood_scores: &[f64], alpha: f64) -> Option<f64> {
    if ood_scores.is_empty() || !(0.0..1.0).contains(&alpha) {
        return None;
    }
    let n = ood_scores.len();
    let k = (((n + 1) as f64) * (1.0 - alpha)).ceil() as usize;
    if k > n {
        return None;
    }
    let mut sorted: Vec<f64> = ood_scores.to_vec();
    sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    Some(sorted[k - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calibracao_perfeita_zera_ece() {
        let mut cal = Calibration::new();
        for _ in 0..50 {
            cal.observe(1.0, true);
            cal.observe(0.0, false);
        }
        assert!(cal.ece() < 1e-9);
        assert!(cal.brier() < 1e-9);
        assert_eq!(cal.len(), 100);
    }

    #[test]
    fn platt_aprende_a_direcao_do_escore() {
        let scores: Vec<f64> = (0..100).map(|i| i as f64 / 100.0).collect();
        let labels: Vec<bool> = scores.iter().map(|s| *s > 0.5).collect();
        let platt = Platt::fit(&scores, &labels);
        assert!(platt.prob(0.9) > platt.prob(0.1));
        assert!(platt.a > 0.0);
    }

    #[test]
    fn conformal_tau_e_o_k_esimo_maior() {
        // n = 60, alpha = 0,05 => k = ceil(61 * 0,95) = 58 => 58º maior = 3.
        let ood: Vec<f64> = (1..=60).map(f64::from).collect();
        assert_eq!(conformal_tau(&ood, 0.05), Some(3.0));
        // alpha = 0,5 => k = 31 => 31º maior = 30.
        assert_eq!(conformal_tau(&ood, 0.5), Some(30.0));
    }

    #[test]
    fn conformal_tau_amostra_pequena_nao_garante() {
        let ood: Vec<f64> = (1..=20).map(f64::from).collect();
        // k = ceil(21 * 0,99) = 21 > 20.
        assert_eq!(conformal_tau(&ood, 0.01), None);
    }

    #[test]
    fn conformal_tau_alfa_invalido_e_vazio() {
        assert_eq!(conformal_tau(&[], 0.05), None);
        let ood = [0.1, 0.2, 0.3];
        assert_eq!(conformal_tau(&ood, 0.0), None);
        assert_eq!(conformal_tau(&ood, 1.0), None);
        assert_eq!(conformal_tau(&ood, -0.1), None);
    }
}
