//! T-LLM — a **borda** de linguagem do AETHER (LLM opt-in, nunca o motor).
//!
//! O motor continua pós-token: quem decide é o trio (T-NL-IN → MoE →
//! T-NL-OUT). Esta tomada só existe para o caso em que a prosa precisa ser
//! natural (chat), e faz isso sob três travas:
//!
//! 1. **Opt-in declarado**: `AETHER_LLM=1` + `AETHER_LLM_CMD` (prog concreto,
//!    sem shell — mesma regra de `backend.rs`).
//! 2. **Ancoragem**: o prompt carrega **só** as claims (sujeito/relação/valor/
//!    fonte). Contexto (`system`/histórico) é estilo, não fato.
//! 3. **Juíz P2**: a saída passa por `certify_utterance` — se os slots ou a
//!    fonte não aparecerem no texto, a prosa é rejeitada e o template
//!    extrativo assume. Autoridade da fala nunca passa de
//!    [`AUTHORITY_QUARANTINE`] (120); `act` segue exigindo HITL.
//!
//! Sem backend configurado a tomada é `off` honesta: `enabled() == false` e o
//! turno não muda de comportamento.

use crate::agent::backend::{parse_cmd, run_backend, BACKEND_MAX_STDOUT};
use crate::agent::language::{
    GoalSchema, LanguageCaps, LanguageError, LanguagePort, ParserPort, Style,
};
use crate::agent::modality::ModalConfig;
use crate::agent::tool::{Risk, AUTHORITY_QUARANTINE};
use crate::agent::{Claim, Goal};
use crate::json::Json;

/// Cap de autoridade da prosa de borda (quarentena: nunca fala como humano).
pub const LLM_AUTH_CAP: u8 = AUTHORITY_QUARANTINE;

/// Teto de tokens pedido ao sidecar (`AETHER_LLM_MAX_TOKENS`).
pub const LLM_DEFAULT_MAX_TOKENS: u32 = 256;

/// Teto de caracteres aceitos na resposta (prosa curta; nada de despejo).
pub const LLM_MAX_CHARS: usize = 2000;

/// Instrução de ancoragem — sempre a última palavra do system prompt.
const ANCHOR_RULE: &str = "[regra AETHER] Responda em até 3 frases, em português. \
Use literalmente o sujeito, a relação e o valor de cada fato abaixo e cite a fonte \
no formato `fonte=<rótulo>`. Não acrescente fato que não esteja na lista; se a \
lista não responder, diga `não sei`.";

/// System prompt quando o cliente não manda persona.
const DEFAULT_SYSTEM: &str = "Você é a borda de linguagem do AETHER. O motor é \
determinístico e só fala o que tem evidência.";

/// Porta T-LLM (sidecar externo, opt-in).
#[derive(Clone, Debug)]
pub struct LlmPort {
    cfg: ModalConfig,
    max_tokens: u32,
    system: Option<String>,
    history: Vec<(String, String)>,
    question: String,
    /// Último erro do backend (diagnóstico; nunca vira fato).
    pub last_error: Option<String>,
}

impl Default for LlmPort {
    fn default() -> Self {
        Self::from_env()
    }
}

impl LlmPort {
    /// Lê `AETHER_LLM`, `AETHER_LLM_CMD`, `AETHER_LLM_TIMEOUT_MS` e
    /// `AETHER_LLM_MAX_TOKENS`. Sem feature gate: o gate é o env + o backend.
    pub fn from_env() -> Self {
        let cfg = ModalConfig::from_env("LLM", true);
        let max_tokens = std::env::var("AETHER_LLM_MAX_TOKENS")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| *n > 0)
            .unwrap_or(LLM_DEFAULT_MAX_TOKENS);
        Self {
            cfg,
            max_tokens,
            system: None,
            history: Vec::new(),
            question: String::new(),
            last_error: None,
        }
    }

    /// Ligada **e** com backend concreto (env sozinho não finge LLM).
    pub fn enabled(&self) -> bool {
        self.cfg.enabled && self.cfg.cmd.is_some()
    }

    /// Contexto do turno: persona + histórico + pergunta (só estilo).
    pub fn with_context(
        mut self,
        system: Option<&str>,
        history: &[(String, String)],
        question: &str,
    ) -> Self {
        self.system = system
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        self.history = history.to_vec();
        self.question = question.to_string();
        self
    }

    /// Teto de autoridade da fala gerada (quarentena).
    pub fn auth_cap(&self) -> u8 {
        LLM_AUTH_CAP
    }

    fn system_prompt(&self) -> String {
        match &self.system {
            Some(persona) => format!("{persona}\n\n{ANCHOR_RULE}"),
            None => format!("{DEFAULT_SYSTEM}\n\n{ANCHOR_RULE}"),
        }
    }

    /// Payload JSON enviado ao sidecar (stdin; nunca argv).
    fn payload(&self, claims: &[Claim], style: Style) -> String {
        let facts: Vec<String> = claims
            .iter()
            .map(|c| {
                format!(
                    "- sujeito={} relação={} valor={} fonte={} (auth={})",
                    c.subject,
                    c.relation,
                    c.value,
                    c.source.label(),
                    c.authority
                )
            })
            .collect();
        let mut messages: Vec<Json> = self
            .history
            .iter()
            .map(|(role, content)| {
                Json::obj([
                    ("role", Json::str(role.as_str())),
                    ("content", Json::str(content.as_str())),
                ])
            })
            .collect();
        let prompt = format!(
            "Pergunta: {}\n\nFatos verificados:\n{}\n\nEscreva a resposta usando exatamente estes fatos.",
            self.question,
            facts.join("\n")
        );
        messages.push(Json::obj([
            ("role", Json::str("user")),
            ("content", Json::str(prompt.as_str())),
        ]));
        Json::obj([
            ("system", Json::str(self.system_prompt().as_str())),
            ("messages", Json::Arr(messages)),
            ("max_tokens", Json::num(f64::from(self.max_tokens))),
            ("style", Json::str(style_label(style))),
        ])
        .to_text()
    }

    /// Chama o sidecar (prog concreto; timeout; stdout limitado).
    fn run(&self, payload: &str) -> Result<String, String> {
        let cmd = self
            .cfg
            .cmd
            .as_deref()
            .ok_or_else(|| "T-LLM sem AETHER_LLM_CMD (prog concreto)".to_string())?;
        let (prog, args) = parse_cmd(cmd)?;
        let out = run_backend(
            &prog,
            &args,
            Some(payload),
            self.cfg.timeout_ms,
            BACKEND_MAX_STDOUT,
        )?;
        let raw = String::from_utf8_lossy(&out);
        let text = clean(&raw);
        if text.is_empty() {
            return Err("T-LLM: saída vazia".into());
        }
        Ok(text)
    }
}

impl LanguagePort for LlmPort {
    fn parse(&mut self, text: &str, schema: &GoalSchema) -> Result<Goal, LanguageError> {
        // A borda não interpreta: quem parseia continua sendo o T-NL-IN.
        ParserPort::new().parse(text, schema)
    }

    fn generate(&mut self, claims: &[Claim], style: Style) -> Result<String, LanguageError> {
        if claims.is_empty() || !self.enabled() {
            return Err(LanguageError::Empty);
        }
        let payload = self.payload(claims, style);
        match self.run(&payload) {
            Ok(text) => {
                self.last_error = None;
                Ok(text)
            }
            Err(e) => {
                self.last_error = Some(e);
                Err(LanguageError::Empty)
            }
        }
    }

    fn caps(&self) -> LanguageCaps {
        LanguageCaps {
            // Custo relativo alto (modelo), risco médio: fala com P2 na frente.
            cost: 3.0,
            risk: Risk::Medium,
            latency_ms_p99: self.cfg.timeout_ms.min(u64::from(u32::MAX)) as u32,
            needs_model: true,
        }
    }
}

fn style_label(style: Style) -> &'static str {
    match style {
        Style::Factual => "factual",
        Style::Compact => "compact",
    }
}

/// Limpa a saída do sidecar: sem cercas Markdown, sem linhas vazias nas
/// pontas, truncada em [`LLM_MAX_CHARS`] caracteres.
fn clean(raw: &str) -> String {
    let mut text = raw.trim().to_string();
    if text.starts_with("```") {
        text = text.lines().skip(1).collect::<Vec<_>>().join("\n");
        if let Some(pos) = text.rfind("```") {
            text.truncate(pos);
        }
    }
    let text = text.trim();
    if text.chars().count() <= LLM_MAX_CHARS {
        text.to_string()
    } else {
        text.chars().take(LLM_MAX_CHARS).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::certificate::Provenance;

    fn claim() -> Claim {
        Claim::new(
            "brasil",
            "capital",
            "brasilia",
            0.9,
            96,
            crate::agent::ExpertId::Transplant,
            Provenance::Inferred,
        )
    }

    #[test]
    fn off_sem_backend_e_honesto() {
        let _env_lock = crate::test_env::env_test_lock();
        std::env::remove_var("AETHER_LLM");
        std::env::remove_var("AETHER_LLM_CMD");
        let mut port = LlmPort::from_env();
        assert!(!port.enabled(), "sem env não liga");
        assert!(matches!(
            port.generate(&[claim()], Style::Factual),
            Err(LanguageError::Empty)
        ));
        std::env::set_var("AETHER_LLM", "1");
        std::env::remove_var("AETHER_LLM_CMD");
        let port = LlmPort::from_env();
        assert!(!port.enabled(), "env sem backend não liga");
        std::env::remove_var("AETHER_LLM");
    }

    #[test]
    fn payload_carrega_slots_e_fonte() {
        let port =
            LlmPort::from_env().with_context(Some("persona do organismo"), &[], "qual a capital?");
        let payload = port.payload(&[claim()], Style::Factual);
        assert!(payload.contains("sujeito=brasil"));
        assert!(payload.contains("relação=capital"));
        assert!(payload.contains("valor=brasilia"));
        assert!(payload.contains("fonte="));
        assert!(payload.contains("persona do organismo"));
        assert!(payload.contains("regra AETHER"));
    }

    #[test]
    fn clean_tira_cerca_e_trunca() {
        assert_eq!(clean("  ```\nok\n```  "), "ok");
        assert_eq!(clean(""), "");
        let long = "a".repeat(LLM_MAX_CHARS + 10);
        assert_eq!(clean(&long).chars().count(), LLM_MAX_CHARS);
    }
}
