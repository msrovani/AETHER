//! M5 denso em caminho T2 opt-in (I6.2, caminho C).
//!
//! O modo denso (Modern Hopfield / DenseAM) aumenta a capacidade de memória de
//! fase de forma exponencial, ao custo `O(P·D)` por iteração. Ele **não** entra
//! no T0 nem muda o default do M5: só roda com `AETHER_M5_DENSE=1`.
//!
//! O A5 (Hier MoE) permanece **off**: o flip do default é decisão de produto
//! separada e exige HITL.

use std::time::Instant;

use crate::phase_memory::{dense_recall, HoneycombMemory};

/// Variável de ambiente que liga o modo denso.
pub const M5_ENV: &str = "AETHER_M5_DENSE";

/// Interpreta o valor da flag (testável sem tocar o ambiente).
pub fn enabled_from_value(v: Option<&str>) -> bool {
    matches!(
        v.map(|s| s.trim().to_ascii_lowercase()),
        Some(ref s) if matches!(s.as_str(), "1" | "true" | "yes" | "on")
    )
}

/// Lê a flag do ambiente.
pub fn enabled_from_env() -> bool {
    enabled_from_value(std::env::var(M5_ENV).ok().as_deref())
}

/// Configuração da corrida densa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M5Config {
    /// Padrões armazenados.
    pub patterns: usize,
    /// Dimensão de fase.
    pub dim: usize,
    /// Inverso da temperatura do softmax.
    pub lambda: f32,
    /// Iterações de recall.
    pub iters: usize,
    /// Oculta 1 a cada `occlusion` posições.
    pub occlusion: usize,
    /// Semente.
    pub seed: u64,
}

impl Default for M5Config {
    fn default() -> Self {
        Self {
            patterns: 128,
            dim: 160,
            lambda: 32.0,
            iters: 40,
            occlusion: 4,
            seed: 0x5EED,
        }
    }
}

/// Resultado medido do modo denso.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M5Report {
    /// Padrões armazenados.
    pub patterns: usize,
    /// Dimensão.
    pub dim: usize,
    /// Erro angular médio nas posições ocultas (rad).
    pub mean_angular_err: f32,
    /// Recuperou dentro de 0,15 rad?
    pub recalled: bool,
    /// Latência do recall (ms).
    pub latency_ms: f64,
    /// Capacidade da memória honeycomb de referência.
    pub honeycomb_capacity: usize,
    /// Fração de bacia medida (alvo `[0,0]`).
    pub honeycomb_basin: f64,
}

fn next(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

/// Executa a corrida densa; `None` quando a flag está off ou a config é inválida.
pub fn run(cfg: M5Config, enabled: bool) -> Option<M5Report> {
    if !enabled || cfg.patterns == 0 || cfg.dim == 0 || cfg.occlusion == 0 {
        return None;
    }
    let mut seed = cfg.seed | 1;
    let patterns: Vec<Vec<f32>> = (0..cfg.patterns)
        .map(|_| {
            (0..cfg.dim)
                .map(|_| next(&mut seed) * std::f32::consts::TAU)
                .collect()
        })
        .collect();
    let target = cfg.patterns / 2;
    let cue: Vec<Option<f32>> = patterns[target]
        .iter()
        .enumerate()
        .map(|(j, &p)| {
            if j % cfg.occlusion == 0 {
                None
            } else {
                Some(p)
            }
        })
        .collect();

    let t = Instant::now();
    let got = dense_recall(&patterns, &cue, cfg.lambda, cfg.iters);
    let latency_ms = t.elapsed().as_secs_f64() * 1000.0;

    let mut err = 0.0f32;
    let mut count = 0usize;
    for (j, c) in cue.iter().enumerate() {
        if c.is_none() {
            let d = (got[j] - patterns[target][j]).rem_euclid(std::f32::consts::TAU);
            err += d.min(std::f32::consts::TAU - d);
            count += 1;
        }
    }
    let mean_angular_err = if count == 0 { 0.0 } else { err / count as f32 };

    let mut honey = HoneycombMemory::new(4, 5).expect("honeycomb 4×5");
    let honeycomb_capacity = honey.capacity();
    let honeycomb_basin = honey.basin_fraction(&[0, 0], 10, cfg.seed);

    Some(M5Report {
        patterns: cfg.patterns,
        dim: cfg.dim,
        mean_angular_err,
        recalled: mean_angular_err < 0.15,
        latency_ms,
        honeycomb_capacity,
        honeycomb_basin,
    })
}

// ---------------------------------------------------------------------------
// S-Hop / DenseAM de alta ordem em D=160 (experimento de capacidade)
// ---------------------------------------------------------------------------

/// Dimensão canônica do experimento S-Hop.
pub const SHOP_DIM: usize = 160;
/// Padrões máximos armazenados.
pub const SHOP_MAX_K: usize = 32;
/// Iterações máximas do recall.
pub const SHOP_MAX_ITERS: usize = 10;
/// Tolerância de convergência (componentes complexas).
pub const SHOP_EPS: f32 = 1e-6;

/// Leitura de um recall S-Hop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SHopRecall {
    /// Índice do padrão vencedor no estado final.
    pub best: usize,
    /// Alinhamento do vencedor (`[-1, 1]`) no estado final.
    pub best_m: f32,
    /// Alinhamento máximo calculado na **pista** (antes da dinâmica): é a
    /// evidência de que a consulta se parece com algum padrão.
    pub cue_best_m: f32,
    /// Margem da pista (1º − 2º alinhamento): evidência de que a consulta
    /// identifica **um** padrão, não apenas se aproxima de algum.
    pub cue_margin: f32,
    /// Iterações executadas.
    pub iters: usize,
    /// Convergiu sem ciclo-limite.
    pub converged: bool,
    /// Detectou alternância de período 2 (A, B, A).
    pub cyclic: bool,
}

/// Memória associativa densa de alta ordem com buffers fixos.
///
/// Guarda os padrões como fasores unitários pré-computados (`re`, `im`) e
/// executa o recall com arrays de pilha: **zero alocação** no laço.
pub struct SHopMemory {
    pre: [[f32; SHOP_DIM]; SHOP_MAX_K],
    pim: [[f32; SHOP_DIM]; SHOP_MAX_K],
    k: usize,
    beta: f32,
}

impl std::fmt::Debug for SHopMemory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SHopMemory")
            .field("k", &self.k)
            .field("beta", &self.beta)
            .field("dim", &SHOP_DIM)
            .finish()
    }
}

impl SHopMemory {
    /// Cria a memória a partir de `K` padrões de fase (`1..=SHOP_MAX_K`).
    pub fn new(patterns: &[[f32; SHOP_DIM]], beta: f32) -> Option<Self> {
        if patterns.is_empty() || patterns.len() > SHOP_MAX_K {
            return None;
        }
        if !beta.is_finite() || beta <= 0.0 {
            return None;
        }
        let mut mem = Self {
            pre: [[0.0; SHOP_DIM]; SHOP_MAX_K],
            pim: [[0.0; SHOP_DIM]; SHOP_MAX_K],
            k: patterns.len(),
            beta,
        };
        for (mu, pattern) in patterns.iter().enumerate() {
            for (j, phase) in pattern.iter().enumerate() {
                mem.pre[mu][j] = phase.cos();
                mem.pim[mu][j] = phase.sin();
            }
        }
        Some(mem)
    }

    /// Padrões armazenados.
    pub fn len(&self) -> usize {
        self.k
    }

    /// `true` sem padrões (nunca acontece após `new`; satisfaz o lint).
    pub fn is_empty(&self) -> bool {
        self.k == 0
    }

    /// Inverso da temperatura.
    pub fn beta(&self) -> f32 {
        self.beta
    }

    /// Um passo de recall completo, sem alocar.
    ///
    /// `m_μ = Re⟨z, ξ_μ⟩/D`; `w = softmax(β·m)`; `z̃ = Σ w_μ ξ_μ`; projeta no
    /// círculo (mantém `z_k` se `|z̃_k| < 1e-12`). Para em `‖Δz‖∞ < 1e-6` ou
    /// em [`SHOP_MAX_ITERS`].
    pub fn recall(&self, cue: &[f32; SHOP_DIM]) -> SHopRecall {
        let mut out = [0.0f32; SHOP_DIM];
        self.recall_state(cue, &mut out)
    }

    /// Como [`Self::recall`], mas devolve o estado final em `out` (fases),
    /// permitindo iteração externa (raciocínio latente).
    pub fn recall_state(&self, cue: &[f32; SHOP_DIM], out: &mut [f32; SHOP_DIM]) -> SHopRecall {
        let mut zr = [0.0f32; SHOP_DIM];
        let mut zi = [0.0f32; SHOP_DIM];
        for j in 0..SHOP_DIM {
            zr[j] = cue[j].cos();
            zi[j] = cue[j].sin();
        }
        let mut m = [0.0f32; SHOP_MAX_K];
        let mut w = [0.0f32; SHOP_MAX_K];
        let mut prev = usize::MAX;
        let mut prev2 = usize::MAX;
        let mut cyclic = false;
        let mut converged = false;
        let mut iters = 0usize;
        let mut cue_best_m = f32::NEG_INFINITY;
        let mut cue_second_m = f32::NEG_INFINITY;

        for it in 0..SHOP_MAX_ITERS {
            iters = it + 1;
            // Alinhamento normalizado de fase.
            for mu in 0..self.k {
                let mut acc = 0.0f32;
                for j in 0..SHOP_DIM {
                    acc += zr[j] * self.pre[mu][j] + zi[j] * self.pim[mu][j];
                }
                m[mu] = acc / SHOP_DIM as f32;
            }
            if it == 0 {
                for value in m[..self.k].iter().copied() {
                    if value > cue_best_m {
                        cue_second_m = cue_best_m;
                        cue_best_m = value;
                    } else if value > cue_second_m {
                        cue_second_m = value;
                    }
                }
            }
            // Softmax estável (subtrai o máximo).
            let mx = m[..self.k]
                .iter()
                .copied()
                .fold(f32::NEG_INFINITY, f32::max);
            let mut sum = 0.0f32;
            for mu in 0..self.k {
                let e = (self.beta * (m[mu] - mx)).exp();
                w[mu] = e;
                sum += e;
            }
            let inv = 1.0 / sum.max(f32::MIN_POSITIVE);
            for weight in w.iter_mut().take(self.k) {
                *weight *= inv;
            }
            // Bundle ponderado.
            let mut nr = [0.0f32; SHOP_DIM];
            let mut ni = [0.0f32; SHOP_DIM];
            for mu in 0..self.k {
                let a = w[mu];
                for j in 0..SHOP_DIM {
                    nr[j] += a * self.pre[mu][j];
                    ni[j] += a * self.pim[mu][j];
                }
            }
            // Projeção no círculo + convergência.
            let mut delta = 0.0f32;
            for j in 0..SHOP_DIM {
                let mag = (nr[j] * nr[j] + ni[j] * ni[j]).sqrt();
                let (r, i) = if mag > 1e-12 {
                    (nr[j] / mag, ni[j] / mag)
                } else {
                    (zr[j], zi[j])
                };
                delta = delta.max((r - zr[j]).abs()).max((i - zi[j]).abs());
                zr[j] = r;
                zi[j] = i;
            }
            // Ciclo-limite de período 2 no vencedor discreto.
            let best = (0..self.k)
                .max_by(|a, b| m[*a].total_cmp(&m[*b]))
                .unwrap_or(0);
            if it >= 2 && best == prev2 && best != prev {
                cyclic = true;
            }
            prev2 = prev;
            prev = best;
            if delta < SHOP_EPS {
                converged = true;
                break;
            }
        }

        // Readout final.
        let mut best = 0usize;
        let mut best_m = f32::NEG_INFINITY;
        for mu in 0..self.k {
            let mut acc = 0.0f32;
            for j in 0..SHOP_DIM {
                acc += zr[j] * self.pre[mu][j] + zi[j] * self.pim[mu][j];
            }
            let m = acc / SHOP_DIM as f32;
            if m > best_m {
                best_m = m;
                best = mu;
            }
        }
        for j in 0..SHOP_DIM {
            out[j] = zi[j].atan2(zr[j]);
        }
        SHopRecall {
            best,
            best_m,
            cue_best_m,
            cue_margin: (cue_best_m - cue_second_m).max(0.0),
            iters,
            converged: converged && !cyclic,
            cyclic,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_e_off() {
        assert!(!enabled_from_value(None));
        assert!(!enabled_from_value(Some("0")));
        assert!(!enabled_from_value(Some("false")));
        assert!(run(M5Config::default(), false).is_none());
    }

    #[test]
    fn flag_liga_apenas_valores_explicitos() {
        assert!(enabled_from_value(Some("1")));
        assert!(enabled_from_value(Some("yes")));
        assert!(enabled_from_value(Some(" ON ")));
        assert!(!enabled_from_value(Some("2")));
    }

    #[test]
    fn config_invalida_nao_roda() {
        let cfg = M5Config {
            patterns: 0,
            ..M5Config::default()
        };
        assert!(run(cfg, true).is_none());
    }

    #[test]
    fn recall_denso_supera_oito_padroes() {
        let cfg = M5Config {
            patterns: 64,
            ..M5Config::default()
        };
        let rep = run(cfg, true).expect("ligado");
        assert!(rep.recalled, "erro {:.4} rad", rep.mean_angular_err);
    }

    #[test]
    fn recall_denso_escala_para_128_padroes() {
        let rep = run(M5Config::default(), true).expect("ligado");
        assert!(rep.recalled, "erro {:.4} rad", rep.mean_angular_err);
        assert_eq!(rep.patterns, 128);
    }

    #[test]
    fn relatorio_e_deterministico_sem_a_latencia() {
        let a = run(M5Config::default(), true).expect("a");
        let b = run(M5Config::default(), true).expect("b");
        assert_eq!(
            (
                a.patterns,
                a.dim,
                a.recalled,
                a.honeycomb_capacity,
                a.honeycomb_basin
            ),
            (
                b.patterns,
                b.dim,
                b.recalled,
                b.honeycomb_capacity,
                b.honeycomb_basin
            )
        );
        assert!((a.mean_angular_err - b.mean_angular_err).abs() < 1e-6);
    }

    #[test]
    fn latencia_e_reportada() {
        let rep = run(M5Config::default(), true).expect("ligado");
        assert!(rep.latency_ms.is_finite());
        assert!(rep.latency_ms >= 0.0);
    }

    #[test]
    fn honeycomb_reporta_capacidade_e_bacia() {
        let rep = run(M5Config::default(), true).expect("ligado");
        assert_eq!(rep.honeycomb_capacity, 81);
        // A bacia de alvo arbitrário é problema aberto: registra, não promove.
        assert!(rep.honeycomb_basin.is_finite());
        assert!((0.0..=1.0).contains(&rep.honeycomb_basin));
    }

    #[test]
    fn comparacao_de_ocultacao_e_reportada() {
        let few = run(
            M5Config {
                occlusion: 8,
                ..M5Config::default()
            },
            true,
        )
        .expect("poucas");
        let many = run(
            M5Config {
                occlusion: 2,
                ..M5Config::default()
            },
            true,
        )
        .expect("muitas");
        // Não se afirma monotonicidade: os dois números são medidos e finitos.
        assert!(few.mean_angular_err.is_finite());
        assert!(many.mean_angular_err.is_finite());
        println!(
            "oclusão 1/8: {:.4} rad · 1/2: {:.4} rad",
            few.mean_angular_err, many.mean_angular_err
        );
    }
}
