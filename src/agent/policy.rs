//! Memória de **política** durável, separada da memória factual.
//!
//! Fato é evidência (nunca instrução). Política é uma regra de comportamento:
//! só pode chegar a `255` com sanção HITL verificada pelo **segredo do
//! servidor** (`Authority::hitl(token_ok)`), nunca por campo do corpo nem por
//! aprovação em chat. Sem token, a proposta fica no teto aprendido (`120`) e
//! **não** substitui uma política já sancionada.

use crate::core::authority::{Authority, HITL, TETHERED};

/// Entrada de política.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyEntry {
    /// Chave estável (ex.: `"memoria.escopo"`).
    pub key: String,
    /// Regra em texto curto (não é prompt; é política auditável).
    pub value: String,
    /// Autoridade efetiva (`<= 120` proposta; `255` sancionada).
    pub authority: u8,
}

impl PolicyEntry {
    /// Foi sancionada por humano?
    pub fn is_sanctioned(&self) -> bool {
        self.authority == HITL
    }
}

/// Conjunto de políticas do organismo.
#[derive(Clone, Debug, Default)]
pub struct PolicyMemory {
    entries: Vec<PolicyEntry>,
}

impl PolicyMemory {
    /// Vazia.
    pub fn new() -> Self {
        Self::default()
    }

    /// Políticas guardadas.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` sem políticas.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Leitura por chave.
    pub fn get(&self, key: &str) -> Option<&PolicyEntry> {
        self.entries.iter().find(|e| e.key == key)
    }

    /// `true` se a chave existe com autoridade > 0 e valor booleano `1`, `true`, `yes` ou `on`.
    pub fn flag(&self, key: &str) -> bool {
        self.get(key).is_some_and(|e| {
            e.authority > 0
                && matches!(
                    e.value.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "on"
                )
        })
    }

    /// Políticas sancionadas por HITL.
    pub fn sanctioned(&self) -> usize {
        self.entries.iter().filter(|e| e.is_sanctioned()).count()
    }

    /// Maior autoridade presente.
    pub fn max_authority(&self) -> u8 {
        self.entries.iter().map(|e| e.authority).max().unwrap_or(0)
    }

    fn set(&mut self, key: &str, value: String, authority: u8) -> u8 {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
            // Política sancionada não é rebaixada nem sobrescrita por proposta.
            if entry.is_sanctioned() && authority < HITL {
                return entry.authority;
            }
            entry.value = value;
            entry.authority = authority;
            authority
        } else {
            self.entries.push(PolicyEntry {
                key: key.to_string(),
                value,
                authority,
            });
            authority
        }
    }

    /// Propõe uma política no teto aprendido (`120`). Devolve a autoridade
    /// efetiva (uma política sancionada existente permanece `255`).
    pub fn propose(&mut self, key: &str, value: &str) -> u8 {
        let authority = Authority::from_untrusted_text(TETHERED).raw();
        self.set(key, value.to_string(), authority)
    }

    /// Sanciona uma política: `255` **somente** se `hitl_ok` (o chamador já
    /// verificou o segredo do servidor em tempo constante). Sem token, vale
    /// como proposta `120`.
    pub fn sanction(&mut self, key: &str, value: &str, hitl_ok: bool) -> u8 {
        let authority = Authority::hitl(hitl_ok).raw();
        self.set(key, value.to_string(), authority)
    }

    /// Resolve um valor numérico com precedência `env > política > default`.
    ///
    /// Entradas com `authority == 0` são ignoradas. Kill switches **não** passam
    /// por aqui: continuam exclusivamente em env.
    pub fn effective_u64(&self, key: &str, env_value: Option<u64>, default: u64) -> u64 {
        env_value
            .or_else(|| {
                self.get(key)
                    .filter(|e| e.authority > 0)
                    .and_then(|e| e.value.trim().parse().ok())
            })
            .unwrap_or(default)
    }

    /// Versão `f64` de [`Self::effective_u64`].
    pub fn effective_f64(&self, key: &str, env_value: Option<f64>, default: f64) -> f64 {
        env_value
            .or_else(|| {
                self.get(key)
                    .filter(|e| e.authority > 0)
                    .and_then(|e| e.value.trim().parse().ok())
            })
            .unwrap_or(default)
    }

    /// Serializa para JSON (custódia durável; autoridade preservada).
    pub fn to_json(&self) -> crate::json::Json {
        use crate::json::Json;
        Json::obj([
            ("schema", Json::str("aether.policy_memory/1")),
            (
                "entries",
                Json::Arr(
                    self.entries
                        .iter()
                        .map(|e| {
                            Json::obj([
                                ("key", Json::str(e.key.as_str())),
                                ("value", Json::str(e.value.as_str())),
                                ("authority", Json::num(f64::from(e.authority))),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    /// Carrega de JSON não confiável. Autoridade é capada pela escada
    /// (`from_untrusted_text`, ≤120; só uma sanção HITL explícita posterior
    /// pode marcar `255`).
    pub fn from_json(doc: &crate::json::Json) -> Self {
        let mut out = Self::new();
        let Some(entries) = doc.get("entries").and_then(|v| v.as_arr()) else {
            return out;
        };
        for entry in entries {
            let (Some(key), Some(value)) = (
                entry.get("key").and_then(|v| v.as_str()),
                entry.get("value").and_then(|v| v.as_str()),
            ) else {
                continue;
            };
            let authority = Authority::from_untrusted_text(
                entry
                    .get("authority")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0)
                    .min(255) as u8,
            )
            .raw();
            out.set(key, value.to_string(), authority);
        }
        out
    }
}

/// Variável de ambiente com o caminho do JSON da política durável (opcional).
pub const POLICY_PATH_ENV: &str = "AETHER_POLICY_PATH";

/// Carrega a política durável do caminho em [`POLICY_PATH_ENV`].
///
/// Arquivo é texto não confiável: [`PolicyMemory::from_json`] capa a
/// autoridade em ≤120 (`TETHERED`); `255` só por sanção HITL posterior.
pub fn load_from_env() -> Option<PolicyMemory> {
    load_from_path(std::env::var_os(POLICY_PATH_ENV)?)
}

/// Carrega de um caminho; `None` se ausente, ilegível ou JSON inválido.
pub fn load_from_path(path: impl AsRef<std::path::Path>) -> Option<PolicyMemory> {
    let text = std::fs::read_to_string(path).ok()?;
    let doc = crate::json::Json::parse(&text).ok()?;
    Some(PolicyMemory::from_json(&doc))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempFile(std::path::PathBuf);

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn carrega_politica_de_arquivo_json() {
        let tmp = TempFile(
            std::env::temp_dir().join(format!("aether_policy_test_{}.json", std::process::id())),
        );
        let mut mem = PolicyMemory::new();
        mem.propose("dec.vega", "1");
        std::fs::write(&tmp.0, mem.to_json().to_text()).expect("write");
        let loaded = load_from_path(&tmp.0).expect("load");
        let entry = loaded.get("dec.vega").expect("chave");
        assert_eq!(entry.value, "1");
        assert_eq!(entry.authority, TETHERED);
        assert!(loaded.flag("dec.vega"));
        assert!(!loaded.flag("ausente"));
        assert!(
            load_from_path(std::env::temp_dir().join("aether_policy_nao_existe.json")).is_none()
        );
    }

    #[test]
    fn load_from_path_capa_255_e_200_em_120_e_rejeita_flag_com_auth_zero() {
        let tmp = TempFile(
            std::env::temp_dir().join(format!("aether_policy_cap_{}.json", std::process::id())),
        );
        let raw = r#"{"schema":"aether.policy_memory/1","entries":[
            {"key":"k255","value":"1","authority":255},
            {"key":"k200","value":"true","authority":200},
            {"key":"k0","value":"1","authority":0}
        ]}"#;
        std::fs::write(&tmp.0, raw).expect("write");
        let loaded = load_from_path(&tmp.0).expect("load");
        assert_eq!(loaded.get("k255").expect("k255").authority, TETHERED);
        assert_eq!(loaded.get("k200").expect("k200").authority, TETHERED);
        assert_eq!(loaded.get("k0").expect("k0").authority, 0);
        assert_eq!(loaded.sanctioned(), 0);
        assert!(loaded.flag("k255"));
        assert!(loaded.flag("k200"));
        assert!(!loaded.flag("k0"));
    }

    #[test]
    fn precedencia_env_politica_default() {
        let mut mem = PolicyMemory::new();
        mem.propose("probe_budget", "16");
        assert_eq!(mem.effective_u64("probe_budget", Some(4), 8), 4);
        assert_eq!(mem.effective_u64("probe_budget", None, 8), 16);
        assert_eq!(mem.effective_u64("ausente", None, 8), 8);
        assert_eq!(mem.effective_f64("probe_budget", None, 0.5), 16.0);
    }

    #[test]
    fn effective_rejeita_entrada_com_authority_zero() {
        let raw = r#"{"schema":"aether.policy_memory/1","entries":[
            {"key":"abd.probe_budget","value":"64","authority":0},
            {"key":"sleep.tau","value":"0.95","authority":0},
            {"key":"abd.probe_budget_ok","value":"32","authority":120}
        ]}"#;
        let doc = crate::json::Json::parse(raw).expect("json valido");
        let mem = PolicyMemory::from_json(&doc);
        assert_eq!(mem.effective_u64("abd.probe_budget", None, 8), 8);
        assert_eq!(mem.effective_u64("abd.probe_budget", Some(4), 8), 4);
        assert_eq!(mem.effective_f64("sleep.tau", None, 0.25), 0.25);
        assert_eq!(mem.effective_u64("abd.probe_budget_ok", None, 8), 32);
    }

    #[test]
    fn proposta_fica_em_120_e_sancao_sem_token_tambem() {
        let mut mem = PolicyMemory::new();
        assert_eq!(mem.propose("a", "x"), 120);
        assert_eq!(mem.sanction("b", "y", false), 120);
        assert_eq!(mem.max_authority(), 120);
        assert_eq!(mem.sanctioned(), 0);
    }

    #[test]
    fn sancao_com_token_chega_a_255_e_nao_e_sobrescrita() {
        let mut mem = PolicyMemory::new();
        assert_eq!(mem.sanction("a", "oficial", true), 255);
        assert_eq!(mem.sanctioned(), 1);
        // Proposta posterior não rebaixa a política sancionada.
        assert_eq!(mem.propose("a", "rascunho"), 255);
        assert_eq!(mem.get("a").expect("entrada").value, "oficial");
        // Sanção nova (outro humano) pode atualizar.
        assert_eq!(mem.sanction("a", "oficial-2", true), 255);
        assert_eq!(mem.get("a").expect("entrada").value, "oficial-2");
    }

    #[test]
    fn json_nao_cunha_255_ao_recarregar() {
        let mut mem = PolicyMemory::new();
        mem.sanction("a", "oficial", true);
        let doc = mem.to_json();
        let loaded = PolicyMemory::from_json(&doc);
        // Arquivo é texto não confiável: a autoridade recarregada para em 120.
        assert_eq!(loaded.get("a").expect("entrada").authority, TETHERED);
        assert_eq!(loaded.sanctioned(), 0);
        // Re-sancionar pelo canal HITL devolve 255.
        let mut loaded = loaded;
        assert_eq!(loaded.sanction("a", "oficial", true), 255);
        assert_eq!(loaded.sanctioned(), 1);
    }
}
