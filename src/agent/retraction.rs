//! `ATMS-lite` — retração dirigida por dependência, sem apagar história.
//!
//! Uma crença `Inferred` existe **porque** outra crença a sustenta. Se a base
//! axiomática cai, tudo que depende dela precisa cair junto — mas o ledger é
//! append-only: nada é removido. A retração marca `active = false` com o motivo
//! (`retracted_by`), e a linha continua lá para auditoria.
//!
//! # Regras
//!
//! * Só `Provenance::Inferred` é retratável por dependência. `Observed`,
//!   `Transplanted`, `Axiomatic` e `Human` não somem porque um axioma caiu:
//!   observação não deixa de ter acontecido.
//! * A retração é **transitiva**: cai o axioma, caem os inferidos que o citam,
//!   caem os inferidos que citam esses, e assim por diante.
//! * A retração é **local ao escopo** (`ScopeId`): retirar um axioma do
//!   organismo `1` não toca nas crenças do organismo `2`, mesmo com o mesmo
//!   digest. Escopo é fronteira epistêmica, não etiqueta.
//! * Não existe "des-retração" silenciosa: reinserir um digest retratado é
//!   recusado, porque isso reescreveria a história.

use crate::core::certificate::Provenance;
use crate::core::knowledge_bridge_f1::ScopeId;

/// Crença registrada no ledger com suas dependências.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetractionEntry {
    /// Digest canônico da crença ([`super::identity::claim_digest`]).
    pub digest: [u8; 32],
    /// Escopo (organismo/run/app) da crença.
    pub scope: ScopeId,
    /// Proveniência (decide se é retratável).
    pub provenance: Provenance,
    /// Autoridade no momento da inserção.
    pub authority: u8,
    /// Digests dos quais esta crença depende.
    pub deps: Vec<[u8; 32]>,
    /// `false` = retratada (histórico preservado).
    pub active: bool,
    /// Digest do axioma que a derrubou (`None` = ativa).
    pub retracted_by: Option<[u8; 32]>,
}

/// Relatório de uma retração.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Retraction {
    /// Crenças que passaram de ativa para retratada nesta chamada.
    pub retracted: usize,
    /// A base já estava inativa (nada a fazer).
    pub already_inactive: bool,
    /// Crenças ativas restantes no escopo.
    pub active_in_scope: usize,
}

/// Ledger de crenças com retração por dependência (append-only).
#[derive(Clone, Debug, Default)]
pub struct RetractionLedger {
    entries: Vec<RetractionEntry>,
    /// Total histórico de inserções (nunca decresce).
    inserted: u64,
    /// Total de retratações aplicadas (inclui transitivas).
    retractions: u64,
}

impl RetractionLedger {
    /// Ledger vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra uma crença. `false` se o digest já existe no escopo ou se ele
    /// já foi retratado (não se reescreve história).
    pub fn insert(
        &mut self,
        digest: [u8; 32],
        scope: ScopeId,
        provenance: Provenance,
        authority: u8,
        deps: Vec<[u8; 32]>,
    ) -> bool {
        if self
            .entries
            .iter()
            .any(|e| e.scope == scope && e.digest == digest)
        {
            return false;
        }
        self.entries.push(RetractionEntry {
            digest,
            scope,
            provenance,
            authority,
            deps,
            active: true,
            retracted_by: None,
        });
        self.inserted += 1;
        true
    }

    /// Crença está ativa?
    pub fn is_active(&self, scope: ScopeId, digest: &[u8; 32]) -> bool {
        self.entries
            .iter()
            .find(|e| e.scope == scope && e.digest == *digest)
            .is_some_and(|e| e.active)
    }

    /// Crenças ativas no escopo.
    pub fn active_in_scope(&self, scope: ScopeId) -> usize {
        self.entries
            .iter()
            .filter(|e| e.scope == scope && e.active)
            .count()
    }

    /// Entradas do escopo (histórico, ativas e retratadas).
    pub fn entries_in_scope(&self, scope: ScopeId) -> impl Iterator<Item = &RetractionEntry> {
        self.entries.iter().filter(move |e| e.scope == scope)
    }

    /// Total de entradas (o histórico nunca encolhe).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Ledger vazio?
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Inserções e retratações acumuladas.
    pub fn counters(&self) -> (u64, u64) {
        (self.inserted, self.retractions)
    }

    /// Retira a base `axiom` **no escopo** `scope` e propaga por dependência.
    ///
    /// A base pode ser `Axiomatic`/`Observed`/`Human`; o que a retração derruba
    /// são apenas os `Inferred` que dependem dela (direta ou transitivamente).
    /// Crenças `Axiomatic`/`Observed`/`Human` dependentes **não** caem: um
    /// axioma não deixa de ser postulado porque outro caiu.
    pub fn retract(&mut self, scope: ScopeId, axiom: &[u8; 32]) -> Retraction {
        let mut retracted = 0usize;
        let base_active = self
            .entries
            .iter()
            .find(|e| e.scope == scope && e.digest == *axiom)
            .is_some_and(|e| e.active);
        if !base_active {
            return Retraction {
                retracted: 0,
                already_inactive: true,
                active_in_scope: self.active_in_scope(scope),
            };
        }

        // 1. A base sai de circulação.
        for e in self.entries.iter_mut() {
            if e.scope == scope && e.digest == *axiom && e.active {
                e.active = false;
                e.retracted_by = Some(*axiom);
                retracted += 1;
            }
        }

        // 2. Fecho transitivo dos `Inferred` que dependem de algo retratado.
        let mut dead: Vec<[u8; 32]> = vec![*axiom];
        loop {
            let mut changed = false;
            for e in self.entries.iter_mut() {
                if e.scope != scope || !e.active {
                    continue;
                }
                if e.provenance != Provenance::Inferred {
                    continue;
                }
                if e.deps.iter().any(|d| dead.contains(d)) {
                    e.active = false;
                    e.retracted_by = Some(*axiom);
                    dead.push(e.digest);
                    retracted += 1;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }

        self.retractions += retracted as u64;
        Retraction {
            retracted,
            already_inactive: false,
            active_in_scope: self.active_in_scope(scope),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(byte: u8) -> [u8; 32] {
        [byte; 32]
    }

    fn ledger() -> (RetractionLedger, ScopeId, ScopeId) {
        let a = ScopeId::new(1, 0, 1);
        let b = ScopeId::new(2, 0, 1);
        let mut l = RetractionLedger::new();
        // a: axioma A, inferido B (depende de A), inferido C (depende de B),
        //    observado O (depende de A, mas não é inferido).
        assert!(l.insert(d(1), a, Provenance::Axiomatic, 200, vec![]));
        assert!(l.insert(d(2), a, Provenance::Inferred, 120, vec![d(1)]));
        assert!(l.insert(d(3), a, Provenance::Inferred, 120, vec![d(2)]));
        assert!(l.insert(d(4), a, Provenance::Observed, 96, vec![d(1)]));
        // b: mesmo digest do axioma, escopo diferente.
        assert!(l.insert(d(1), b, Provenance::Axiomatic, 200, vec![]));
        assert!(l.insert(d(5), b, Provenance::Inferred, 120, vec![d(1)]));
        (l, a, b)
    }

    #[test]
    fn retracao_e_transitiva_e_preserva_observacao() {
        let (mut l, a, _) = ledger();
        let r = l.retract(a, &d(1));
        assert_eq!(r.retracted, 3, "A + B + C");
        assert!(!l.is_active(a, &d(1)));
        assert!(!l.is_active(a, &d(2)));
        assert!(!l.is_active(a, &d(3)));
        assert!(l.is_active(a, &d(4)), "observação não cai com o axioma");
        assert_eq!(l.len(), 6, "histórico append-only");
        assert_eq!(r.active_in_scope, 1);
    }

    #[test]
    fn escopo_isolado_e_historia_nao_reescrita() {
        let (mut l, a, b) = ledger();
        l.retract(a, &d(1));
        assert!(
            l.is_active(b, &d(5)),
            "retração no organismo 1 não vaza para o 2"
        );
        assert!(l.is_active(b, &d(1)));
        // Reinserir o digest retratado não reativa nem duplica.
        assert!(!l.insert(d(2), a, Provenance::Inferred, 120, vec![d(1)]));
        assert_eq!(l.len(), 6);
        let again = l.retract(a, &d(1));
        assert!(again.already_inactive);
        assert_eq!(again.retracted, 0);
    }
}
