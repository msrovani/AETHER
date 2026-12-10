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
        .map(|(j, &p)| if j % cfg.occlusion == 0 { None } else { Some(p) })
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
            (a.patterns, a.dim, a.recalled, a.honeycomb_capacity, a.honeycomb_basin),
            (b.patterns, b.dim, b.recalled, b.honeycomb_capacity, b.honeycomb_basin)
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
