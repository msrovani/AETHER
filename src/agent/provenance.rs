//! Independência de cadeias de proveniência e rastro auditável de replay.
//!
//! Autoridade `128` (`AUTHORITY_CORROBORATED`) significa **duas ou mais cadeias
//! independentes**, não duas linhas no mesmo vetor. Este módulo recusa os dois
//! atalhos:
//!
//! * duas sondas sobre o mesmo `(sujeito, relação)` são **a mesma** testemunha
//!   (o coalescing do `abd.rs` já as colapsa em uma);
//! * duas inferências que descendem da **mesma raiz** (mesmo sensor, mesmo
//!   axioma, mesmo nó) são **a mesma** testemunha.
//!
//! A cadeia é o digest `(scope, root)` quando há raiz, e
//! `(scope, provenance, source, sujeito, relação)` na observação direta sem
//! raiz — sem `HashMap`, sem timestamp: identidade por conteúdo.
//!
//! # Rastro de replay
//!
//! Toda execução estocástica precisa ser reproduzível a partir de
//! `(seed_chacha8, input_digest, code_digest)`. [`AuditTrace`] é esse trio mais
//! uma chave de replay derivada; execuções divergentes comparam a chave em vez
//! de comparar saídas.

use crate::agent::tool::AUTHORITY_CORROBORATED;
use crate::agent::{Claim, ExpertId, LEARN_AUTH_CAP};
use crate::core::canonical::CanonicalHasher;
use crate::core::certificate::Provenance;
use crate::core::knowledge_bridge_f1::ScopeId;

use super::identity::chain_digest;

/// Cadeias independentes mínimas para promover a `128`.
pub const MIN_INDEPENDENT_CHAINS: usize = 2;

/// Uma testemunha: uma cadeia de proveniência concreta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Witness {
    /// Digest da cadeia (identidade por conteúdo).
    pub chain: [u8; 32],
    /// Autoridade reivindicada por esta cadeia.
    pub authority: u8,
}

impl Witness {
    /// Testemunha a partir de uma origem concreta.
    pub fn new(
        provenance: Provenance,
        source: ExpertId,
        root: u64,
        subject: &str,
        relation: &str,
    ) -> Self {
        Self::in_scope(
            ScopeId::default(),
            provenance,
            source,
            root,
            subject,
            relation,
        )
    }

    /// Testemunha com escopo explícito: a mesma raiz em organismos diferentes
    /// não é a mesma cadeia epistêmica.
    pub fn in_scope(
        scope: ScopeId,
        provenance: Provenance,
        source: ExpertId,
        root: u64,
        subject: &str,
        relation: &str,
    ) -> Self {
        Self {
            chain: chain_digest(
                scope,
                provenance.code(),
                source.code(),
                root,
                subject,
                relation,
            ),
            authority: 0,
        }
    }

    /// Testemunha de **sonda**: todas as sondas do mesmo pedido são uma só.
    pub fn probe(subject: &str, relation: &str) -> Self {
        Self::new(
            Provenance::Observed,
            ExpertId::Memory,
            probe_root(),
            subject,
            relation,
        )
    }

    /// Testemunha de inferência sobre uma raiz específica.
    pub fn inference(source: ExpertId, root: u64, subject: &str, relation: &str) -> Self {
        Self::new(Provenance::Inferred, source, root, subject, relation)
    }

    /// Declara a autoridade que esta cadeia sustenta.
    pub fn with_authority(mut self, authority: u8) -> Self {
        self.authority = authority;
        self
    }
}

/// Raiz fixa das sondas (o coalescing é a razão de todas colapsarem).
const fn probe_root() -> u64 {
    0xA37E_0000_0000_0050
}

/// Resultado da contagem de testemunhas independentes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corroboration {
    /// Cadeias distintas observadas.
    pub chains: usize,
    /// Autoridade de entrada (a que a crença já tinha).
    pub from: u8,
    /// Autoridade de saída (`128` quando promovida).
    pub authority: u8,
}

impl Corroboration {
    /// Houve promoção para `AUTHORITY_CORROBORATED`?
    pub fn promoted(&self) -> bool {
        self.authority > self.from
    }
}

/// Conta cadeias distintas e decide a autoridade resultante.
///
/// Promoção só existe de `≤ 120` para `128`: uma crença já `≥ 128` não é
/// reduzida nem re-promovida, e uma crença `200`/`255` continua onde está —
/// este módulo nunca **eleva** nada a `200` (isso exige certificado) nem a
/// `255` (só HITL).
pub fn corroborate(authority: u8, witnesses: &[Witness]) -> Corroboration {
    let mut chains: Vec<[u8; 32]> = Vec::with_capacity(witnesses.len());
    for w in witnesses {
        if !chains.contains(&w.chain) {
            chains.push(w.chain);
        }
    }
    let n = chains.len();
    let promoted = authority <= LEARN_AUTH_CAP && n >= MIN_INDEPENDENT_CHAINS;
    Corroboration {
        chains: n,
        from: authority,
        authority: if promoted {
            AUTHORITY_CORROBORATED
        } else {
            authority
        },
    }
}

/// Rastro auditável de uma execução estocástica.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditTrace {
    /// Semente do `ChaCha8` (ou do RNG do nó).
    pub seed: u64,
    /// Digest da entrada exata consumida.
    pub input_digest: [u8; 32],
    /// Digest do código executado (`git` blob/versão + construtor).
    pub code_digest: [u8; 32],
}

impl AuditTrace {
    /// Monta o rastro a partir dos três elementos.
    pub fn new(seed: u64, input: &[u8], code: &[u8]) -> Self {
        let mut hi = CanonicalHasher::new();
        hi.feed_str("aether-input/1");
        hi.feed_u64(input.len() as u64);
        hi.update(input);
        let mut hc = CanonicalHasher::new();
        hc.feed_str("aether-code/1");
        hc.feed_u64(code.len() as u64);
        hc.update(code);
        Self {
            seed,
            input_digest: hi.finish(),
            code_digest: hc.finish(),
        }
    }

    /// Chave de replay: o trio inteiro em um digest.
    pub fn replay_key(&self) -> [u8; 32] {
        let mut h = CanonicalHasher::new();
        h.feed_str("aether-replay/1");
        h.feed_u64(self.seed);
        h.update(&self.input_digest);
        h.update(&self.code_digest);
        h.finish()
    }

    /// Duas execuções são reproduções uma da outra?
    pub fn reproduces(&self, other: &Self) -> bool {
        self.replay_key() == other.replay_key()
    }
}

/// Promove a claim só com corroboração independente (atalho de uso).
pub fn corroborated_claim(mut claim: Claim, witnesses: &[Witness]) -> Claim {
    claim.authority = corroborate(claim.authority, witnesses).authority;
    claim
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::identity::NO_ROOT;

    #[test]
    fn duas_cadeias_independentes_promovem_a_128() {
        let a = Witness::inference(ExpertId::Transplant, 1, "Brasil", "capital");
        let b = Witness::inference(ExpertId::Logic, 2, "Brasil", "capital");
        let c = corroborate(120, &[a, b]);
        assert_eq!(c.chains, 2);
        assert_eq!(c.authority, AUTHORITY_CORROBORATED);
        assert!(c.promoted());
    }

    #[test]
    fn mesma_raiz_ou_duas_sondas_contam_uma_vez() {
        let a = Witness::inference(ExpertId::Transplant, 7, "Brasil", "capital");
        let b = Witness::inference(ExpertId::Transplant, 7, "Brasil", "capital");
        assert_eq!(corroborate(120, &[a, b]).authority, 120);
        let p1 = Witness::probe("Brasil", "capital");
        let p2 = Witness::probe("Brasil", "capital");
        assert_eq!(corroborate(120, &[p1, p2]).chains, 1);
        assert_eq!(corroborate(120, &[p1, p2]).authority, 120);
    }

    #[test]
    fn mesma_raiz_especialistas_diferentes_contam_uma_vez() {
        // Dois especialistas lendo o mesmo documento raiz não são duas
        // testemunhas: a independência é da raiz, não da fonte.
        let a = Witness::inference(ExpertId::Transplant, 7, "Brasil", "capital");
        let b = Witness::inference(ExpertId::Logic, 7, "Brasil", "capital");
        let c = corroborate(120, &[a, b]);
        assert_eq!(c.chains, 1, "mesma raiz = uma cadeia");
        assert_eq!(c.authority, 120, "uma raiz só não promove a 128");
    }

    #[test]
    fn mesma_raiz_multihop_grupos_diferentes_contam_uma_vez() {
        // hop1 = (A, r1, B), hop2 = (B, r2, C): grupos diferentes, mesma raiz.
        let hop1 = Witness::inference(ExpertId::Transplant, 7, "A", "r1");
        let hop2 = Witness::inference(ExpertId::Logic, 7, "B", "r2");
        assert_eq!(corroborate(120, &[hop1, hop2]).chains, 1);

        // Raízes disjuntas continuam promovendo.
        let hop1 = Witness::inference(ExpertId::Transplant, 7, "A", "r1");
        let hop2 = Witness::inference(ExpertId::Logic, 8, "B", "r2");
        let c = corroborate(120, &[hop1, hop2]);
        assert_eq!(c.chains, 2);
        assert_eq!(c.authority, AUTHORITY_CORROBORATED);
    }

    #[test]
    fn sem_raiz_sensores_distintos_continuam_independentes() {
        let a = Witness::new(Provenance::Observed, ExpertId::Phase, NO_ROOT, "x", "y");
        let b = Witness::new(Provenance::Observed, ExpertId::Memory, NO_ROOT, "x", "y");
        let c = corroborate(120, &[a, b]);
        assert_eq!(c.chains, 2, "duas fontes sensoriais = duas testemunhas");
        assert_eq!(c.authority, AUTHORITY_CORROBORATED);
    }

    #[test]
    fn mesma_raiz_em_escopos_diferentes_continua_independente() {
        let s1 = ScopeId::new(1, 0, 1);
        let s2 = ScopeId::new(2, 0, 1);
        let a = Witness::in_scope(
            s1,
            Provenance::Inferred,
            ExpertId::Transplant,
            7,
            "Brasil",
            "capital",
        );
        let b = Witness::in_scope(
            s2,
            Provenance::Inferred,
            ExpertId::Logic,
            7,
            "Brasil",
            "capital",
        );
        assert_eq!(corroborate(120, &[a, b]).chains, 2);
    }

    #[test]
    fn nada_acima_de_120_e_promovido_para_200() {
        let a = Witness::inference(ExpertId::Transplant, 1, "x", "y");
        let b = Witness::inference(ExpertId::Logic, 2, "x", "y");
        assert_eq!(corroborate(200, &[a, b]).authority, 200);
        assert!(!corroborate(200, &[a, b]).promoted());
    }

    #[test]
    fn rastro_de_replay_distingue_semente_e_entrada() {
        let t1 = AuditTrace::new(42, b"input", b"code");
        let t2 = AuditTrace::new(42, b"input", b"code");
        let t3 = AuditTrace::new(43, b"input", b"code");
        assert!(t1.reproduces(&t2));
        assert!(!t1.reproduces(&t3));
        assert_ne!(
            AuditTrace::new(42, b"a", b"code").replay_key(),
            AuditTrace::new(42, b"b", b"code").replay_key()
        );
    }
}
