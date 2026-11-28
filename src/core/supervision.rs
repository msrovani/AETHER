//! Schema **fixo** de supervisão (`aether.supervision/1`).
//!
//! Cinco campos, sempre os mesmos, sempre na mesma ordem. A regra é: só entra
//! métrica que **não** pode ser melhorada sem fazer o sistema funcionar melhor.
//! Por isso cada campo é `Option`: quando não há medição, o JSON publica `null`
//! em vez de um zero que pareceria bom.
//!
//! | Campo | O que mede | Como enganá-lo |
//! |---|---|---|
//! | `invariant_proof_latency_us` | mediana do custo real de `Certificate::decide` | não dá: é tempo de CPU medido |
//! | `false_act_rate` | `acts / runs` do agente | agir nunca (piora o resto) |
//! | `abstention_coverage` | `abstentions / runs` | abster sempre (derruba `false_act_rate` **e** a cobertura de resposta) |
//! | `calibrated_horizon_steps` | passos com erro held-out `< ε` | precisa de held-out real |
//! | `mdl_compression_gain` | `1 − MDL/bruto` de uma lei aceita | precisa de lei que comprime |
//!
//! `false_act_rate` e `abstention_coverage` são um par: publicar um sem o outro
//! é o truque clássico (abster-se de tudo zera erros). O schema obriga os dois.

use crate::core::certificate::{Certificate, Provenance};
use crate::core::law_acceptance::LawCandidate;

/// Identificador do schema (mudar layout = nova versão).
pub const SUPERVISION_SCHEMA: &str = "aether.supervision/1";

/// Snapshot de supervisão com layout fixo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SupervisionSnapshot {
    /// Mediana do custo de uma prova de invariante (`Certificate::decide`).
    pub invariant_proof_latency_us: Option<f64>,
    /// `acts / runs` (`None` sem execuções).
    pub false_act_rate: Option<f64>,
    /// `abstentions / runs` (`None` sem execuções).
    pub abstention_coverage: Option<f64>,
    /// Passos com erro held-out abaixo de `ε` (só com avaliação real).
    pub calibrated_horizon_steps: Option<u32>,
    /// `1 − mdl_bits/raw_bits` de uma lei aceita (`None` sem lei).
    pub mdl_compression_gain: Option<f64>,
}

impl SupervisionSnapshot {
    /// Snapshot vazio (todos os campos `null`).
    pub fn empty() -> Self {
        Self::default()
    }

    /// Deriva as taxas de contadores do agente.
    ///
    /// Sem `runs`, as taxas ficam `None` — zero execuções não é "0% de erro".
    pub fn from_counts(acts: u64, abstentions: u64, runs: u64) -> Self {
        let mut s = Self::empty();
        if runs > 0 {
            s.false_act_rate = Some(acts as f64 / runs as f64);
            s.abstention_coverage = Some(abstentions as f64 / runs as f64);
        }
        s
    }

    /// Define o horizonte calibrado (medido em held-out).
    pub fn with_horizon(mut self, steps: u32) -> Self {
        self.calibrated_horizon_steps = Some(steps);
        self
    }

    /// Define o ganho de compressão a partir de uma lei candidata.
    ///
    /// Só aceita lei que passou no crivo: publicar ganho de uma lei recusada
    /// seria vender compressão inexistente.
    pub fn with_law(mut self, law: &LawCandidate) -> Self {
        if law.accept().is_ok() {
            let raw = law.raw_bits();
            if raw > 0.0 {
                self.mdl_compression_gain = Some((1.0 - law.mdl_bits() / raw).clamp(0.0, 1.0));
            }
        }
        self
    }

    /// Define a latência medida da prova de invariante.
    pub fn with_invariant_latency(mut self, us: f64) -> Self {
        if us.is_finite() && us >= 0.0 {
            self.invariant_proof_latency_us = Some(us);
        }
        self
    }

    /// JSON de layout fixo (ordem das chaves = ordem dos campos).
    pub fn to_json(&self) -> String {
        format!(
            "{{\"schema\":{:?},\"invariant_proof_latency_us\":{},\"false_act_rate\":{},\"abstention_coverage\":{},\"calibrated_horizon_steps\":{},\"mdl_compression_gain\":{}}}",
            SUPERVISION_SCHEMA,
            opt_f64(self.invariant_proof_latency_us, 3),
            opt_f64(self.false_act_rate, 6),
            opt_f64(self.abstention_coverage, 6),
            self.calibrated_horizon_steps
                .map_or_else(|| "null".to_string(), |v| v.to_string()),
            opt_f64(self.mdl_compression_gain, 6),
        )
    }

    /// Escreve o `.meta.json` de supervisão (layout fixo + procedência).
    pub fn write_meta(&self, path: impl AsRef<std::path::Path>) -> std::io::Result<()> {
        let body = format!(
            "{{\"schema\":{:?},\"kind\":\"supervision\",\"source\":\"src/core/supervision.rs\",\"snapshot\":{}}}\n",
            SUPERVISION_SCHEMA,
            self.to_json()
        );
        std::fs::write(path, body)
    }
}

fn opt_f64(value: Option<f64>, decimals: usize) -> String {
    match value {
        Some(v) if v.is_finite() => format!("{v:.decimals$}"),
        _ => "null".to_string(),
    }
}

/// Mede a latência de uma prova de invariante (mediana de `n` chamadas).
///
/// A prova é real: `Certificate::new(0,1,0,1,Observed).decide(200, 0.5)` — o
/// mesmo caminho que a matriz 2D usa para decidir. `n = 0` devolve `None`.
pub fn measure_invariant_proof_latency_us(n: u32) -> Option<f64> {
    if n == 0 {
        return None;
    }
    let cert = Certificate::new(0.0, 1.0, 0, 1.0, Provenance::Observed);
    let mut samples = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let t0 = std::time::Instant::now();
        let decision = cert.decide(200, 0.5);
        samples.push(t0.elapsed().as_nanos() as f64 / 1_000.0);
        std::hint::black_box(decision);
    }
    samples.sort_by(|a, b| a.total_cmp(b));
    Some(samples[samples.len() / 2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::law_acceptance::LawCandidate;

    #[test]
    fn json_tem_layout_fixo_com_nulls() {
        let json = SupervisionSnapshot::empty().to_json();
        assert!(json.starts_with("{\"schema\":\"aether.supervision/1\""));
        assert_eq!(json.matches("null").count(), 5);
        assert!(json.ends_with('}'));
    }

    #[test]
    fn sem_runs_as_taxas_sao_null_nao_zero() {
        let s = SupervisionSnapshot::from_counts(0, 0, 0);
        assert_eq!(s.false_act_rate, None);
        assert_eq!(s.abstention_coverage, None);
        let s = SupervisionSnapshot::from_counts(2, 8, 10);
        assert_eq!(s.false_act_rate, Some(0.2));
        assert_eq!(s.abstention_coverage, Some(0.8));
    }

    #[test]
    fn so_lei_aceita_publica_ganho_de_mdl() {
        let good = LawCandidate {
            held_out_err: 0.01,
            active_terms: 2,
            samples: 128,
            residual: 0.02,
        };
        let mut bad = good;
        bad.held_out_err = 0.9;
        let s = SupervisionSnapshot::empty().with_law(&good).with_law(&bad);
        let gain = s.mdl_compression_gain.expect("ganho de lei aceita");
        assert!(gain > 0.9 && gain <= 1.0, "ganho={gain}");
    }

    #[test]
    fn latencia_de_prova_e_medida_de_verdade() {
        let us = measure_invariant_proof_latency_us(64).expect("medida");
        assert!((0.0..1_000.0).contains(&us), "us={us}");
    }
}
