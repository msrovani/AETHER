//! Evidência de pesquisa em quarentena, com TTL e anti-LWW.
//!
//! O retorno de `research.query` é **dado não confiável**: entra como evidência
//! com autoridade `<= 120` (nunca `255`), tem TTL (web envelhece) e **não
//! sobrescreve** evidência anterior. Vereditos divergentes para a mesma consulta
//! são ligados por `contradicts` no `neural-sgdb` e os dois registros
//! permanecem.
//!
//! O texto gravado é o contrato:
//! `{"kind":"research_evidence","query":…,"verdict":…,"authority":…,
//!   "claims":[…],"fetched_at_unix":…,"scope":…}`.

use crate::core::knowledge_bridge_f1::ScopeId;
use crate::json::Json;
use crate::knowledge::sgdb::{SgdbClient, SgdbError, Transport};

use super::Claim;

/// TTL default da evidência de web (30 dias).
pub const EVIDENCE_TTL_MS: u64 = 30 * 24 * 3600 * 1000;
/// Teto de autoridade da evidência (nunca promove a `128`).
pub const EVIDENCE_AUTH_CAP: u8 = 120;
/// Piso de autoridade (quarentena).
pub const EVIDENCE_AUTH_FLOOR: u8 = 60;
/// Entidade que marca o namespace de pesquisa.
pub const EVIDENCE_ENTITY: &str = "aether/research";

/// Evidência consolidada de um turno de pesquisa.
#[derive(Clone, Debug, PartialEq)]
pub struct ResearchEvidence {
    /// Consulta original.
    pub query: String,
    /// Veredito (`open`/`settled`/…).
    pub verdict: String,
    /// Autoridade efetiva (`60..=120`).
    pub authority: u8,
    /// Claims de pesquisa `(relação, valor, autoridade)`.
    pub claims: Vec<(String, String, u8)>,
}

impl ResearchEvidence {
    /// Extrai a evidência das claims de pesquisa (ignora as demais).
    ///
    /// A autoridade é o máximo das claims capado em [`EVIDENCE_AUTH_CAP`] e
    /// elevado ao piso [`EVIDENCE_AUTH_FLOOR`].
    pub fn from_claims(query_hint: Option<&str>, claims: &[Claim]) -> Option<Self> {
        let research: Vec<&Claim> = claims
            .iter()
            .filter(|c| c.relation.starts_with("research."))
            .collect();
        let first = research.first()?;
        let query = query_hint
            .map(str::to_string)
            .unwrap_or_else(|| first.subject.clone());
        let verdict = research
            .iter()
            .find(|c| c.relation == "research.verdict")
            .map(|c| c.value.clone())
            .unwrap_or_else(|| "open".to_string());
        let authority = research
            .iter()
            .map(|c| c.authority)
            .max()
            .unwrap_or(EVIDENCE_AUTH_FLOOR)
            .clamp(EVIDENCE_AUTH_FLOOR, EVIDENCE_AUTH_CAP);
        Some(Self {
            query,
            verdict,
            authority,
            claims: research
                .iter()
                .map(|c| (c.relation.clone(), c.value.clone(), c.authority))
                .collect(),
        })
    }

    /// Contrato textual gravado no SGDB.
    pub fn to_text(&self, scope: ScopeId, fetched_at_unix: u64) -> String {
        Json::obj([
            ("kind", Json::str("research_evidence")),
            ("query", Json::str(self.query.as_str())),
            ("verdict", Json::str(self.verdict.as_str())),
            ("authority", Json::num(f64::from(self.authority))),
            (
                "claims",
                Json::Arr(
                    self.claims
                        .iter()
                        .map(|(rel, val, auth)| {
                            Json::obj([
                                ("relation", Json::str(rel.as_str())),
                                ("value", Json::str(val.as_str())),
                                ("authority", Json::num(f64::from(*auth))),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("fetched_at_unix", Json::num(fetched_at_unix as f64)),
            (
                "scope",
                Json::obj([
                    ("organism", Json::num(scope.organism_id as f64)),
                    ("run", Json::num(scope.run_id as f64)),
                    ("app", Json::num(scope.app_tag as f64)),
                ]),
            ),
        ])
        .to_text()
    }
}

/// Resultado da persistência.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PersistReport {
    /// Registros gravados.
    pub stored: usize,
    /// Evidências antigas ligadas por `contradicts`.
    pub contradicts: usize,
    /// Autoridade efetiva do que foi gravado.
    pub max_authority: u8,
}

/// Grava a evidência no SGDB com TTL e liga contradições sem apagar nada.
pub fn persist_evidence<T: Transport>(
    client: &mut SgdbClient<T>,
    scope: ScopeId,
    evidence: &ResearchEvidence,
    ttl_ms: Option<u64>,
    fetched_at_unix: u64,
) -> Result<PersistReport, SgdbError> {
    // Evidência anterior da mesma consulta (para o elo `contradicts`).
    let prior = client
        .recall_text(scope, &evidence.query, 8)
        .unwrap_or_default();
    let text = evidence.to_text(scope, fetched_at_unix);
    let authority = evidence
        .authority
        .clamp(EVIDENCE_AUTH_FLOOR, EVIDENCE_AUTH_CAP);
    // Anti-LWW exige append: o default `reinforce` fundiria pelo mesmo nó de
    // entidade e apagaria a evidência anterior. Restaura a config depois.
    let previous_policy = client.config().if_exists.clone();
    client.config_mut().if_exists = "add".to_string();
    let stored = client.remember_text(
        scope,
        &text,
        &[EVIDENCE_ENTITY.to_string()],
        "L3",
        authority,
        ttl_ms,
    );
    client.config_mut().if_exists = previous_policy;
    let key = stored?;
    let mut contradicts = 0usize;
    if let Some(new_key) = key.as_deref() {
        for old in prior {
            let Some(old_key) = old.storage_key.as_deref() else {
                continue;
            };
            let old_verdict = Json::parse(&old.text).ok().and_then(|doc| {
                doc.get("verdict")
                    .and_then(Json::as_str)
                    .map(str::to_string)
            });
            if old_verdict
                .as_deref()
                .is_some_and(|v| v != evidence.verdict)
                && client.associate_contradicts(old_key, new_key).is_ok()
            {
                contradicts += 1;
            }
        }
    }
    Ok(PersistReport {
        stored: usize::from(key.is_some()),
        contradicts,
        max_authority: authority,
    })
}
