//! ZCA com guarda de posto (I5.0, caminho B).
//!
//! ZCA é a transformação simétrica que branqueia os dados:
//! `W = V Λ^{-1/2} Vᵀ`, aplicada a `x − μ`. Diferente do whitening diagonal
//! (já medido como NO-GO), o ZCA remove também as correlações cruzadas sem
//! rodar os eixos.
//!
//! A guarda central é o motivo do NO-GO anterior: com `n_samples < dim` a
//! covariância é rank-deficiente e o branqueamento é mal condicionado. Aqui a
//! recusa é tipada ([`ZcaError::InsufficientSamples`]) e a regularização `ε`
//! mantém o resultado finito quando um autovalor é nulo.
//!
//! Autovalores por Jacobi cíclico: correto e simples; `O(d³)` por varredura,
//! adequado ao laboratório T2, não ao laço.

/// Erro do ZCA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZcaError {
    /// Corpus vazio ou amostra sem dimensão.
    Empty,
    /// Amostras com dimensões diferentes.
    DimMismatch {
        /// Recebido.
        got: usize,
        /// Esperado.
        want: usize,
    },
    /// Menos amostras que dimensões: covariância rank-deficiente.
    InsufficientSamples {
        /// Amostras.
        have: usize,
        /// Dimensão.
        need: usize,
    },
    /// Valor não finito.
    NonFinite,
    /// Entrada de tamanho errado no `transform`.
    TransformDim {
        /// Recebido.
        got: usize,
        /// Esperado.
        want: usize,
    },
}

impl ZcaError {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::DimMismatch { .. } => "dim_mismatch",
            Self::InsufficientSamples { .. } => "insufficient_samples",
            Self::NonFinite => "non_finite",
            Self::TransformDim { .. } => "transform_dim",
        }
    }
}

/// Branqueador ZCA ajustado.
#[derive(Clone, Debug, PartialEq)]
pub struct Zca {
    mean: Vec<f64>,
    matrix: Vec<f64>,
    dim: usize,
}

#[allow(clippy::needless_range_loop)]
fn covariance(samples: &[Vec<f32>], mean: &[f64], d: usize) -> Vec<f64> {
    let mut c = vec![0.0f64; d * d];
    for s in samples {
        for i in 0..d {
            let xi = f64::from(s[i]) - mean[i];
            for j in i..d {
                let xj = f64::from(s[j]) - mean[j];
                c[i * d + j] += xi * xj;
            }
        }
    }
    let inv = 1.0 / samples.len().max(1) as f64;
    for i in 0..d {
        for j in i..d {
            let v = c[i * d + j] * inv;
            c[i * d + j] = v;
            c[j * d + i] = v;
        }
    }
    c
}

/// Jacobi cíclico: devolve `(autovalores, autovetores por coluna)`.
#[allow(clippy::needless_range_loop)]
fn jacobi(a: &mut [f64], n: usize, max_sweeps: usize) -> (Vec<f64>, Vec<f64>) {
    let mut v = vec![0.0f64; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    for _ in 0..max_sweeps {
        let mut off = 0.0;
        for p in 0..n {
            for q in (p + 1)..n {
                off += a[p * n + q] * a[p * n + q];
            }
        }
        if off < 1e-24 {
            break;
        }
        for p in 0..n {
            for q in (p + 1)..n {
                let apq = a[p * n + q];
                if apq.abs() < 1e-15 {
                    continue;
                }
                let app = a[p * n + p];
                let aqq = a[q * n + q];
                let theta = (aqq - app) / (2.0 * apq);
                let t = if theta >= 0.0 {
                    1.0 / (theta + (1.0 + theta * theta).sqrt())
                } else {
                    -1.0 / (-theta + (1.0 + theta * theta).sqrt())
                };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = t * c;
                for k in 0..n {
                    let akp = a[k * n + p];
                    let akq = a[k * n + q];
                    a[k * n + p] = c * akp - s * akq;
                    a[k * n + q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let apk = a[p * n + k];
                    let aqk = a[q * n + k];
                    a[p * n + k] = c * apk - s * aqk;
                    a[q * n + k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let vkp = v[k * n + p];
                    let vkq = v[k * n + q];
                    v[k * n + p] = c * vkp - s * vkq;
                    v[k * n + q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let eig: Vec<f64> = (0..n).map(|i| a[i * n + i]).collect();
    (eig, v)
}

impl Zca {
    /// Ajusta `W = V diag(1/√max(λ,ε)) Vᵀ` e a média.
    pub fn fit(samples: &[Vec<f32>], eps: f64) -> Result<Self, ZcaError> {
        let Some(first) = samples.first() else {
            return Err(ZcaError::Empty);
        };
        let d = first.len();
        if d == 0 {
            return Err(ZcaError::Empty);
        }
        for s in samples {
            if s.len() != d {
                return Err(ZcaError::DimMismatch {
                    got: s.len(),
                    want: d,
                });
            }
            if s.iter().any(|v| !v.is_finite()) {
                return Err(ZcaError::NonFinite);
            }
        }
        if samples.len() < d {
            return Err(ZcaError::InsufficientSamples {
                have: samples.len(),
                need: d,
            });
        }
        let eps = if eps.is_finite() && eps > 0.0 {
            eps
        } else {
            1e-6
        };
        let mut mean = vec![0.0f64; d];
        for s in samples {
            for (m, v) in mean.iter_mut().zip(s.iter()) {
                *m += f64::from(*v);
            }
        }
        for m in &mut mean {
            *m /= samples.len() as f64;
        }
        let mut cov = covariance(samples, &mean, d);
        let (eig, vecs) = jacobi(&mut cov, d, 50);
        let mut matrix = vec![0.0f64; d * d];
        for i in 0..d {
            for j in 0..d {
                let mut acc = 0.0;
                for k in 0..d {
                    let scale = 1.0 / eig[k].max(eps).sqrt();
                    acc += vecs[i * d + k] * scale * vecs[j * d + k];
                }
                matrix[i * d + j] = acc;
            }
        }
        Ok(Self {
            mean,
            matrix,
            dim: d,
        })
    }

    /// Dimensão esperada.
    pub fn dim(&self) -> usize {
        self.dim
    }

    /// Média do corpus.
    pub fn mean(&self) -> &[f64] {
        &self.mean
    }

    /// Matriz `W` em ordem de linha.
    pub fn matrix(&self) -> &[f64] {
        &self.matrix
    }

    /// Aplica o branqueamento.
    pub fn transform(&self, x: &[f32]) -> Result<Vec<f32>, ZcaError> {
        let mut out = vec![0.0f32; self.dim];
        self.transform_into(x, &mut out)?;
        Ok(out)
    }

    /// Aplica o branqueamento em buffer pré-alocado.
    pub fn transform_into(&self, x: &[f32], out: &mut [f32]) -> Result<(), ZcaError> {
        if x.len() != self.dim {
            return Err(ZcaError::TransformDim {
                got: x.len(),
                want: self.dim,
            });
        }
        if out.len() != self.dim {
            return Err(ZcaError::TransformDim {
                got: out.len(),
                want: self.dim,
            });
        }
        for (i, slot) in out.iter_mut().enumerate() {
            let row = &self.matrix[i * self.dim..(i + 1) * self.dim];
            let mut acc = 0.0f64;
            for (&w, (&xj, &mj)) in row.iter().zip(x.iter().zip(self.mean.iter())) {
                acc += w * (f64::from(xj) - mj);
            }
            *slot = acc as f32;
        }
        Ok(())
    }
    /// Serializa `mean` + `matrix` em little-endian (cache do `T2`).
    ///
    /// Formato: magic `AETHERZ1`, `dim: u32`, `dim` f64 de média e
    /// `dim × dim` f64 da matriz.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + self.dim * 8 + self.dim * self.dim * 8);
        out.extend_from_slice(b"AETHERZ1");
        out.extend_from_slice(&(self.dim as u32).to_le_bytes());
        for v in &self.mean {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in &self.matrix {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    /// Reconstrói de [`Self::to_bytes`], validando magic, dimensão e finitude.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ZcaError> {
        if bytes.len() < 12 || &bytes[..8] != b"AETHERZ1" {
            return Err(ZcaError::Empty);
        }
        let dim =
            u32::from_le_bytes(bytes[8..12].try_into().map_err(|_| ZcaError::Empty)?) as usize;
        let expected = 12 + dim * 8 + dim * dim * 8;
        if dim == 0 || bytes.len() != expected {
            return Err(ZcaError::DimMismatch {
                got: bytes.len(),
                want: expected,
            });
        }
        let mut mean = Vec::with_capacity(dim);
        let mut matrix = Vec::with_capacity(dim * dim);
        let mut off = 12;
        for _ in 0..dim {
            let raw: [u8; 8] = bytes[off..off + 8].try_into().expect("8 bytes");
            mean.push(f64::from_le_bytes(raw));
            off += 8;
        }
        for _ in 0..dim * dim {
            let raw: [u8; 8] = bytes[off..off + 8].try_into().expect("8 bytes");
            matrix.push(f64::from_le_bytes(raw));
            off += 8;
        }
        if mean.iter().chain(matrix.iter()).any(|v| !v.is_finite()) {
            return Err(ZcaError::NonFinite);
        }
        Ok(Self { mean, matrix, dim })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RNG determinístico para amostras sintéticas.
    fn rng(seed: u64) -> impl FnMut() -> f64 {
        let mut x = seed | 1;
        move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn normal(next: &mut impl FnMut() -> f64) -> f64 {
        let u1 = next().max(1e-12);
        let u2 = next();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }

    /// Amostras de uma mistura linear de gaussianas.
    fn correlated(n: usize, d: usize, seed: u64) -> Vec<Vec<f32>> {
        let mut next = rng(seed);
        (0..n)
            .map(|_| {
                let z: Vec<f64> = (0..d).map(|_| normal(&mut next)).collect();
                (0..d)
                    .map(|i| {
                        let mut v = 0.0;
                        for (j, zj) in z.iter().enumerate() {
                            let diag = if i == j { 1.5 } else { 0.0 };
                            v += (1.0 + 0.3 * ((i + j) % 3) as f64 + diag) * zj;
                        }
                        v as f32
                    })
                    .collect()
            })
            .collect()
    }

    fn covariance_of(samples: &[Vec<f32>]) -> Vec<f64> {
        let d = samples[0].len();
        let mut mean = vec![0.0f64; d];
        for s in samples {
            for (m, v) in mean.iter_mut().zip(s.iter()) {
                *m += f64::from(*v);
            }
        }
        for m in &mut mean {
            *m /= samples.len() as f64;
        }
        covariance(samples, &mean, d)
    }

    #[test]
    fn bytes_roundtrip_preserva_branqueamento() {
        let samples = correlated(64, 8, 0xBEEF);
        let zca = Zca::fit(&samples, 1e-6).expect("zca");
        let back = Zca::from_bytes(&zca.to_bytes()).expect("bytes");
        assert_eq!(zca, back);
        let x = [0.5f32; 8];
        let mut a = [0.0f32; 8];
        let mut b = [0.0f32; 8];
        zca.transform_into(&x, &mut a).expect("a");
        back.transform_into(&x, &mut b).expect("b");
        assert_eq!(a, b);
        assert!(Zca::from_bytes(b"nope").is_err());
    }

    #[test]
    fn recusa_corpus_menor_que_a_dimensao() {
        let samples = vec![vec![0.0f32; 3], vec![1.0; 3]];
        assert_eq!(
            Zca::fit(&samples, 1e-6),
            Err(ZcaError::InsufficientSamples { have: 2, need: 3 })
        );
    }

    #[test]
    fn recusa_corpus_vazio_e_dimensao_zero() {
        assert_eq!(Zca::fit(&[], 1e-6), Err(ZcaError::Empty));
        assert_eq!(Zca::fit(&[Vec::new()], 1e-6), Err(ZcaError::Empty));
    }

    #[test]
    fn recusa_dimensoes_misturadas_e_nao_finitas() {
        let mix = vec![vec![0.0f32; 2], vec![0.0f32; 3], vec![0.0f32; 2]];
        assert_eq!(
            Zca::fit(&mix, 1e-6),
            Err(ZcaError::DimMismatch { got: 3, want: 2 })
        );
        let bad = vec![vec![f32::NAN; 2], vec![0.0; 2]];
        assert_eq!(Zca::fit(&bad, 1e-6), Err(ZcaError::NonFinite));
    }

    #[test]
    fn branqueia_para_covariancia_identidade() {
        let d = 4;
        let samples = correlated(300, d, 0x5EED);
        let z = Zca::fit(&samples, 1e-9).expect("zca");
        let transformed: Vec<Vec<f32>> = samples
            .iter()
            .map(|s| z.transform(s).expect("transform"))
            .collect();
        let cov = covariance_of(&transformed);
        for i in 0..d {
            assert!(
                (cov[i * d + i] - 1.0).abs() < 0.05,
                "diag {i} = {}",
                cov[i * d + i]
            );
            for j in (i + 1)..d {
                assert!(
                    cov[i * d + j].abs() < 0.05,
                    "off ({i},{j}) = {}",
                    cov[i * d + j]
                );
            }
        }
    }

    #[test]
    fn media_transformada_e_aproximadamente_zero() {
        let samples = correlated(100, 3, 0xBEEF);
        let z = Zca::fit(&samples, 1e-9).expect("zca");
        let mut mean = vec![0.0f64; 3];
        for s in &samples {
            let t = z.transform(s).expect("t");
            for (m, v) in mean.iter_mut().zip(t.iter()) {
                *m += f64::from(*v);
            }
        }
        for m in &mut mean {
            *m /= samples.len() as f64;
            assert!(m.abs() < 0.05, "média residual {m}");
        }
    }

    #[test]
    fn autovetores_sao_ortogonais() {
        let d = 6;
        let samples = correlated(50, d, 0x1234);
        let cov_of = covariance_of(&samples);
        let mut cov = cov_of;
        let (_, vecs) = jacobi(&mut cov, d, 50);
        for i in 0..d {
            for j in 0..d {
                let dot: f64 = (0..d).map(|k| vecs[k * d + i] * vecs[k * d + j]).sum();
                let want = if i == j { 1.0 } else { 0.0 };
                assert!((dot - want).abs() < 1e-8, "VᵀV({i},{j}) = {dot}");
            }
        }
    }

    #[test]
    fn reconstrucao_de_matriz_simetrica() {
        let d = 5;
        let samples = correlated(40, d, 0x99);
        let original = covariance_of(&samples);
        let mut a = original.clone();
        let (eig, vecs) = jacobi(&mut a, d, 50);
        for i in 0..d {
            for j in 0..d {
                let mut acc = 0.0;
                for k in 0..d {
                    acc += vecs[i * d + k] * eig[k] * vecs[j * d + k];
                }
                assert!((acc - original[i * d + j]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn epsilon_regulariza_autovalor_nulo() {
        // Rank 1 (amostras repetidas), dim 3, n ≥ dim: sem ε o autovalor 0 explode.
        let samples = vec![
            vec![1.0f32, 2.0, 3.0],
            vec![1.0, 2.0, 3.0],
            vec![1.0, 2.0, 3.0],
        ];
        let z = Zca::fit(&samples, 1e-6).expect("zca regularizado");
        let out = z.transform(&[1.0, 2.0, 3.0]).expect("transform");
        assert!(out.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn transform_valida_dimensao() {
        let samples = correlated(20, 3, 7);
        let z = Zca::fit(&samples, 1e-9).expect("zca");
        assert_eq!(
            z.transform(&[0.0; 2]),
            Err(ZcaError::TransformDim { got: 2, want: 3 })
        );
        let mut out = [0.0f32; 2];
        assert_eq!(
            z.transform_into(&[0.0; 3], &mut out),
            Err(ZcaError::TransformDim { got: 2, want: 3 })
        );
    }

    #[test]
    fn deterministico() {
        let samples = correlated(60, 4, 0xABC);
        assert_eq!(Zca::fit(&samples, 1e-9), Zca::fit(&samples, 1e-9));
    }
}
