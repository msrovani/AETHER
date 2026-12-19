//! T-DEC — status da tomada DecisionPort/Vega para hub e CLI.
//!
//! Feature off → stub honesto (`engine_unavailable` / degraded). Não panica.

use super::policy::PolicyMemory;
use crate::json::Json;

/// Chave de política do opt-in do T-DEC/Vega (env `AETHER_VEGA`/`VEGA_MODEL` vence).
pub const VEGA_POLICY_KEY: &str = "dec.vega";

/// Snapshot de telemetria da tomada T-DEC (sem prosa/pixels no T0).
#[derive(Clone, Debug)]
pub struct DecTomadaStatus {
    /// Tomada inventariada.
    pub tomada: &'static str,
    /// Feature/opt-in ativo?
    pub enabled: bool,
    /// Degradado (stub ou engine down)?
    pub degraded: bool,
    /// Motivo estável.
    pub reason: String,
    /// Backend (`stub` | `vega` | `and_gate`).
    pub backend: &'static str,
}

impl DecTomadaStatus {
    /// Default seguro: off → stub.
    pub fn stub_off() -> Self {
        Self {
            tomada: "T-DEC",
            enabled: false,
            degraded: true,
            reason: "engine_unavailable".into(),
            backend: "stub",
        }
    }

    /// Opt-in Vega anunciado (host confirma wiring real).
    pub fn vega_opt_in(degraded: bool, reason: impl Into<String>) -> Self {
        Self {
            tomada: "T-DEC",
            enabled: true,
            degraded,
            reason: reason.into(),
            backend: "vega",
        }
    }

    /// Lê env `AETHER_VEGA=1` / `VEGA_MODEL` para anunciar estado (sem importar PyO3).
    pub fn from_env() -> Self {
        Self::from_env_with(None)
    }

    /// Versão com política durável: `env > política > default(false)`.
    ///
    /// `AETHER_VEGA` presente decide (inclusive `0`/`false`/`off`/`no` desliga
    /// mesmo com `VEGA_MODEL` setado); sem `AETHER_VEGA`, `VEGA_MODEL` não
    /// vazio liga; sem ambas, a política `dec.vega` decide.
    pub fn from_env_with(policy: Option<&PolicyMemory>) -> Self {
        let opt_in = if let Ok(v) = std::env::var("AETHER_VEGA") {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        } else if let Ok(m) = std::env::var("VEGA_MODEL") {
            !m.trim().is_empty()
        } else {
            policy.is_some_and(|p| p.flag(VEGA_POLICY_KEY))
        };
        if !opt_in {
            return Self::stub_off();
        }
        Self::vega_opt_in(false, "opt_in_declared")
    }

    /// JSON para hub / Detalhe.
    pub fn to_json(&self) -> Json {
        Json::obj([
            ("tomada", Json::str(self.tomada)),
            ("enabled", Json::Bool(self.enabled)),
            ("degraded", Json::Bool(self.degraded)),
            ("reason", Json::str(&self.reason)),
            ("backend", Json::str(self.backend)),
            ("false_act_confident", Json::num(0.0)),
        ])
    }

    /// Linha curta para coluna Detalhe do hub.
    pub fn detail_line(&self) -> String {
        format!(
            "{} backend={} enabled={} degraded={} reason={}",
            self.tomada, self.backend, self.enabled, self.degraded, self.reason
        )
    }

    /// Onda 3A: espelha o status no formato sem alocação do
    /// [`crate::core::telemetry_bus::TelemetrySnapshot`] (o `reason` é
    /// truncado no teto de 48 bytes).
    pub fn lite(&self) -> crate::core::telemetry_bus::TomadaStatusLite {
        let mut l = crate::core::telemetry_bus::TomadaStatusLite::new(self.tomada, self.backend)
            .with_reason(&self.reason);
        l.enabled = self.enabled;
        l.degraded = self.degraded;
        l
    }

    /// Onda 3A: reconstrói o status a partir do formato do barramento.
    pub fn from_lite(lite: &crate::core::telemetry_bus::TomadaStatusLite) -> Self {
        Self {
            tomada: lite.tomada,
            enabled: lite.enabled,
            degraded: lite.degraded,
            reason: lite.reason().to_string(),
            backend: lite.backend,
        }
    }
}

/// Serializa testes de `AETHER_VEGA`/`VEGA_MODEL` entre módulos e restaura no drop.
#[cfg(test)]
pub(crate) mod test_env {
    use std::sync::{Mutex, MutexGuard};

    static LOCK: Mutex<()> = Mutex::new(());

    pub(crate) struct VegaEnv {
        _guard: MutexGuard<'static, ()>,
        old_vega: Option<String>,
        old_model: Option<String>,
    }

    impl VegaEnv {
        /// Limpa as duas variáveis e segura o lock global até o drop.
        pub(crate) fn clear() -> Self {
            let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let old_vega = std::env::var("AETHER_VEGA").ok();
            let old_model = std::env::var("VEGA_MODEL").ok();
            std::env::remove_var("AETHER_VEGA");
            std::env::remove_var("VEGA_MODEL");
            Self {
                _guard: guard,
                old_vega,
                old_model,
            }
        }

        pub(crate) fn set_vega(&self, value: &str) {
            std::env::set_var("AETHER_VEGA", value);
        }

        pub(crate) fn set_model(&self, value: &str) {
            std::env::set_var("VEGA_MODEL", value);
        }
    }

    impl Drop for VegaEnv {
        fn drop(&mut self) {
            match &self.old_vega {
                Some(v) => std::env::set_var("AETHER_VEGA", v),
                None => std::env::remove_var("AETHER_VEGA"),
            }
            match &self.old_model {
                Some(v) => std::env::set_var("VEGA_MODEL", v),
                None => std::env::remove_var("VEGA_MODEL"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_off_e_degraded() {
        let s = DecTomadaStatus::stub_off();
        assert!(s.degraded);
        assert!(!s.enabled);
        assert_eq!(s.reason, "engine_unavailable");
        assert!(s.detail_line().contains("T-DEC"));
    }

    #[test]
    fn politica_vega_com_env_vencendo() {
        let env = test_env::VegaEnv::clear();
        let mut mem = PolicyMemory::new();
        assert_eq!(mem.propose(VEGA_POLICY_KEY, "1"), 120);
        let on = DecTomadaStatus::from_env_with(Some(&mem));
        assert!(on.enabled);
        assert_eq!(on.backend, "vega");
        assert!(!DecTomadaStatus::from_env().enabled);
        env.set_vega("0");
        assert!(!DecTomadaStatus::from_env_with(Some(&mem)).enabled);
    }

    #[test]
    fn aether_vega_zero_vence_vega_model_e_model_vazio_fica_off() {
        let env = test_env::VegaEnv::clear();
        env.set_model("");
        assert!(!DecTomadaStatus::from_env_with(None).enabled);
        env.set_model("   ");
        assert!(!DecTomadaStatus::from_env_with(None).enabled);
        env.set_model("foo");
        assert!(DecTomadaStatus::from_env_with(None).enabled);
        env.set_vega("0");
        assert!(!DecTomadaStatus::from_env_with(None).enabled);
        env.set_vega("off");
        assert!(!DecTomadaStatus::from_env_with(None).enabled);
        env.set_vega("on");
        assert!(DecTomadaStatus::from_env_with(None).enabled);
    }
}
