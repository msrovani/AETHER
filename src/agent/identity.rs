//! Identidade canônica de crenças (`Claim`) — chave de deduplicação.
//!
//! Duas descobertas independentes da mesma afirmação (dois nós, duas sondas,
//! duas leis) **não** podem inflar a contagem: a chave é o digest `sha256` da
//! forma canônica ([`crate::core::canonical`]), não a posição no vetor nem o
//! timestamp de chegada.
//!
//! A forma canônica cobre exatamente os campos que definem a afirmação:
//! `subject`, `relation`, `value`, `confidence` (quantizada em `1e-6`),
//! `authority`, `source` e `provenance`. Autoridade **entra** no digest de
//! propósito: a mesma afirmação com autoridade diferente é uma crença
//! diferente (uma é hipótese, a outra é fato corroborado).

use crate::core::canonical::CanonicalHasher;
use crate::core::knowledge_bridge_f1::ScopeId;

use super::Claim;
#[cfg(test)]
use super::ExpertId;

/// Raiz epistêmica ausente: observação direta, sem origem única.
///
/// É sentinela (não `0`) porque índices de fato legítimos começam em `0`.
pub const NO_ROOT: u64 = u64::MAX;

/// Digest canônico de uma `Claim`.
pub fn claim_digest(claim: &Claim) -> [u8; 32] {
    let mut h = CanonicalHasher::new();
    h.feed_str("aether-claim/1");
    h.feed_str(claim.subject.trim());
    h.feed_str(claim.relation.trim());
    h.feed_str(claim.value.trim());
    h.feed_f32(claim.confidence);
    h.feed_u8(claim.authority);
    h.feed_u8(claim.source.code());
    h.feed_u8(claim.provenance.code());
    h.finish()
}

/// Digest do grupo `(sujeito, relação)` — a chave de coalescing da sonda.
pub fn group_digest(subject: &str, relation: &str) -> [u8; 32] {
    let mut h = CanonicalHasher::new();
    h.feed_str("aether-group/1");
    h.feed_str(subject.trim());
    h.feed_str(relation.trim());
    h.finish()
}

/// Digest de identidade de uma testemunha de proveniência.
///
/// `root` é a origem concreta (id do sensor, id do axioma, id do ledger). Com
/// raiz presente, a identidade é **`(scope, root)`**: duas inferências sobre a
/// mesma raiz produzem o mesmo digest mesmo vindo de especialistas diferentes
/// ou de saltos diferentes, e portanto contam como uma cadeia só.
///
/// Sem raiz ([`NO_ROOT`]), a identidade é sensorial:
/// `(scope, provenance, source, subject, relation)` — dois sensores físicos
/// distintos continuam sendo duas testemunhas.
pub fn chain_digest(
    scope: ScopeId,
    provenance: u8,
    source: u8,
    root: u64,
    subject: &str,
    relation: &str,
) -> [u8; 32] {
    let mut h = CanonicalHasher::new();
    h.feed_str("aether-chain/2");
    h.feed_scope(scope.organism_id, scope.run_id, scope.app_tag);
    if root != NO_ROOT {
        // Independência é da raiz epistêmica, não da fonte nem do grupo.
        h.feed_str("root");
        h.feed_u64(root);
    } else {
        // Observação direta: fonte + pergunta definem a testemunha.
        h.feed_str("sensor");
        h.feed_u8(provenance);
        h.feed_u8(source);
        h.feed_str(subject.trim());
        h.feed_str(relation.trim());
    }
    h.finish()
}

/// Índice de crenças por digest (dedup).
///
/// `Vec` de digests, não `HashMap`: `[u8;32]` como chave não precisa de hasher
/// externo, e a ordem de inserção é a ordem do ledger (auditável).
#[derive(Clone, Debug, Default)]
pub struct ClaimIndex {
    seen: Vec<[u8; 32]>,
    duplicates: u64,
}

impl ClaimIndex {
    /// Índice vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insere a claim; devolve `false` se o digest já existia (duplicata).
    pub fn insert(&mut self, claim: &Claim) -> bool {
        let digest = claim_digest(claim);
        if self.seen.contains(&digest) {
            self.duplicates += 1;
            return false;
        }
        self.seen.push(digest);
        true
    }

    /// Já viu este digest?
    pub fn contains(&self, digest: &[u8; 32]) -> bool {
        self.seen.contains(digest)
    }

    /// Crenças distintas.
    pub fn len(&self) -> usize {
        self.seen.len()
    }

    /// Índice vazio?
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }

    /// Quantas inserções foram descartadas por duplicidade.
    pub fn duplicates(&self) -> u64 {
        self.duplicates
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::ExpertId;
    use crate::core::certificate::Provenance;

    fn claim(value: &str, authority: u8) -> Claim {
        Claim::new(
            "Brasil",
            "capital",
            value,
            0.9,
            authority,
            ExpertId::Memory,
            Provenance::Observed,
        )
    }

    #[test]
    fn mesma_crenca_mesmo_digest_e_dedup() {
        let mut index = ClaimIndex::new();
        assert!(index.insert(&claim("Brasília", 96)));
        assert!(!index.insert(&claim("Brasília", 96)), "duplicata");
        assert_eq!(index.len(), 1);
        assert_eq!(index.duplicates(), 1);
        // Autoridade diferente = crença diferente.
        assert!(index.insert(&claim("Brasília", 128)));
        assert_eq!(index.len(), 2);
        // Valor diferente = crença diferente.
        assert!(index.insert(&claim("Rio", 96)));
        assert_eq!(index.len(), 3);
    }

    #[test]
    fn ruido_de_ponto_flutuante_nao_cria_crenca_nova() {
        let mut a = claim("Brasília", 96);
        let mut b = claim("Brasília", 96);
        a.subject = " Brasil ".into();
        b.subject = "Brasil".into();
        a.confidence = 0.9;
        b.confidence = 0.9 + 1e-9;
        assert_eq!(claim_digest(&a), claim_digest(&b));
    }
}
