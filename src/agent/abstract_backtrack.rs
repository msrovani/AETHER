//! G-ABD vertical (v0) — escalada abstrativa com testemunho único.
//!
//! Quando a resposta direta abstém, sobe-se um conjunto de abstrações
//! (`q1..qk`, `k ≤ 4`), certifica-se cada uma e resolve-se a **conjunção** com
//! um único testemunho. O veredito só é `Certified` se o testemunho reconstrói a
//! pergunta sem trivialidade; caso contrário sai `Propose` (fronteira ausente),
//! `Vacuous` (a abstração já continha a resposta), `Refine` (núcleo UNSAT) ou
//! `Abstain`.
//!
//! Invariantes:
//! * `Unsat` só com prova completa (DPLL exaustivo dentro do teto de nós);
//!   estouro de teto é [`JointUnknown`], nunca UNSAT.
//! * Autoridade: 0 testemunhas → 96; 1 → 120; ≥2 cadeias disjuntas → 128;
//!   255 só HITL ([`crate::agent::provenance::corroborate`]).
//! * Tudo em `T2`; nenhum `unsafe`.
//!
//! O adaptador de `Goal`/`Claim` para cláusulas ([`Clause3`]) é a fronteira
//! futura: esta v0 opera no nível do núcleo lógico.

use crate::agent::abd::{AbdReason, ABD_PROBE_AUTH_CAP};
use crate::agent::degradation::{DegradationLatch, DegradationSignal, Mode};
use crate::agent::provenance::{corroborate, Witness};
use crate::agent::tool::AUTHORITY_QUARANTINE;
use crate::core::canonical::CanonicalHasher;
use crate::core::logic_pipeline::Clause3;

/// Profundidade máxima da escalada.
pub const MAX_ABSTRACTIONS: usize = 4;

/// Teto de nós do DPLL por checagem (orçamento de T2).
pub const JOINT_NODE_CAP: usize = 200_000;

/// Uma abstração da pergunta: cláusulas sobre o espaço-base comum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abstraction {
    /// Degrau (0 = caso concreto; ≥1 = abstração).
    pub level: u8,
    /// Restrições sobre o espaço-base.
    pub clauses: Vec<Clause3>,
}

impl Abstraction {
    /// Abstração de um degrau com suas cláusulas.
    pub fn new(level: u8, clauses: Vec<Clause3>) -> Self {
        Self { level, clauses }
    }
}

/// Por que a conjunção não foi decidida.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JointUnknown {
    /// Nenhuma abstração foi adicionada.
    NoAbstractions,
    /// O DPLL estourou o teto de nós: não há prova nem testemunha.
    NodeCap,
}

/// Resultado da conjunção.
#[derive(Clone, Debug, PartialEq)]
pub enum JointOutcome {
    /// Testemunha única que satisfaz todas as abstrações.
    Sat {
        /// Atribuição completa sobre o espaço-base.
        witness: Vec<i8>,
        /// Digest canônico do testemunho (auditoria).
        digest: [u8; 32],
    },
    /// Conjunto insatisfatível **provado**, com núcleo minimal.
    Unsat {
        /// Índices (em `q1..qk`) do núcleo minimal.
        core: Vec<usize>,
    },
    /// Indecidido dentro do orçamento.
    Unknown(JointUnknown),
}

/// Resultado da descida `w → q`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reconstruct {
    /// `w` satisfaz `q` e não é trivial.
    Ok,
    /// A abstração já implica `q`: perdeu informação discriminativa.
    Vague,
    /// `w` não satisfaz `q`.
    Wrong,
    /// Variáveis de contorno que nenhuma abstração tocou.
    Missing(Vec<String>),
}

/// Decisão da sessão vertical.
#[derive(Clone, Debug, PartialEq)]
pub enum VerticalDecision {
    /// Conjunção satisfeita e reconstrução válida.
    Certified {
        /// Testemunho.
        witness: Vec<i8>,
        /// Autoridade (≤ 128; 255 só HITL).
        authority: u8,
        /// Digest canônico.
        digest: [u8; 32],
    },
    /// Faltam variáveis de contorno: pergunta cirúrgica, nunca `Act`.
    Propose {
        /// Slots ausentes.
        missing: Vec<String>,
        /// Autoridade.
        authority: u8,
    },
    /// Abstração vácua.
    Vacuous {
        /// Autoridade.
        authority: u8,
    },
    /// Núcleo insatisfatível: refinar as abstrações do núcleo.
    Refine {
        /// Núcleo minimal.
        core: Vec<usize>,
        /// Autoridade.
        authority: u8,
    },
    /// Orçamento, teto ou latch.
    Abstain {
        /// Motivo estável.
        reason: &'static str,
    },
}

/// Sessão de escalada abstrativa de um turno (T2).
#[derive(Clone, Debug)]
pub struct VerticalSession {
    abstractions: Vec<Abstraction>,
    latch: DegradationLatch,
    node_cap: usize,
}

impl Default for VerticalSession {
    fn default() -> Self {
        Self::new()
    }
}

impl VerticalSession {
    /// Sessão com o teto de nós canônico.
    pub fn new() -> Self {
        Self::with_node_cap(JOINT_NODE_CAP)
    }

    /// Sessão com teto de nós explícito (≥ 1).
    pub fn with_node_cap(node_cap: usize) -> Self {
        Self {
            abstractions: Vec::new(),
            latch: DegradationLatch::new(),
            node_cap: node_cap.max(1),
        }
    }

    /// Adiciona uma abstração; recusa além de [`MAX_ABSTRACTIONS`].
    pub fn push(&mut self, a: Abstraction) -> Result<(), AbdReason> {
        if self.abstractions.len() >= MAX_ABSTRACTIONS {
            return Err(AbdReason::BudgetExhausted);
        }
        self.abstractions.push(a);
        Ok(())
    }

    /// Abstrações correntes.
    pub fn abstractions(&self) -> &[Abstraction] {
        &self.abstractions
    }

    /// Latch de degradação acoplado.
    pub fn latch(&self) -> &DegradationLatch {
        &self.latch
    }

    /// Resolve a conjunção `q1 ∧ … ∧ qk` com um único testemunho.
    pub fn joint(&self, q: &[Clause3]) -> JointOutcome {
        if self.abstractions.is_empty() {
            return JointOutcome::Unknown(JointUnknown::NoAbstractions);
        }
        let n = n_vars_of(q, Some(&self.abstractions));
        let clauses = conjoin(&self.abstractions, None);
        let (search, witness) = Dpll::new(&clauses, n, self.node_cap).solve();
        match search {
            Search::Sat => {
                let digest = digest_of(&witness, self.abstractions.len());
                JointOutcome::Sat { witness, digest }
            }
            Search::Unsat => JointOutcome::Unsat {
                core: self.minimal_core(q),
            },
            Search::Unknown => JointOutcome::Unknown(JointUnknown::NodeCap),
        }
    }

    /// Núcleo minimal (por exclusão) do conjunto provado UNSAT.
    fn minimal_core(&self, q: &[Clause3]) -> Vec<usize> {
        let mut core: Vec<usize> = (0..self.abstractions.len()).collect();
        let n = n_vars_of(q, Some(&self.abstractions));
        let mut i = 0;
        while i < core.len() {
            let mut trial = core.clone();
            trial.remove(i);
            let clauses = conjoin(&self.abstractions, Some(&trial));
            let (search, _) = Dpll::new(&clauses, n, self.node_cap).solve();
            if search == Search::Unsat {
                core = trial;
            } else {
                i += 1;
            }
        }
        core
    }

    /// Mede se `w` instancia `q` sem perder informação discriminativa.
    pub fn reconstruct(&self, w: &[i8], q: &[Clause3]) -> Reconstruct {
        if !satisfies(q, w) {
            return Reconstruct::Wrong;
        }
        let n = n_vars_of(q, Some(&self.abstractions));
        // Não-trivialidade: se abstrações ∧ ¬q é UNSAT, q já está contido.
        let mut check = conjoin(&self.abstractions, None);
        for c in q {
            for idx in 0..c.len() {
                let (v, s) = c.lit(idx);
                check.push(Clause3::new2(v, -s, v, -s));
            }
        }
        let (search, _) = Dpll::new(&check, n, self.node_cap).solve();
        if search == Search::Unsat {
            return Reconstruct::Vague;
        }
        // Fronteira: variáveis de q que nenhuma abstração tocou.
        let mut touched = vec![false; n];
        for a in &self.abstractions {
            for c in &a.clauses {
                for idx in 0..c.len() {
                    let (v, _) = c.lit(idx);
                    touched[v] = true;
                }
            }
        }
        let mut seen = vec![false; n];
        let mut missing = Vec::new();
        for c in q {
            for idx in 0..c.len() {
                let (v, _) = c.lit(idx);
                if !touched[v] && !seen[v] {
                    seen[v] = true;
                    missing.push(format!("v{v}"));
                }
            }
        }
        if missing.is_empty() {
            Reconstruct::Ok
        } else {
            Reconstruct::Missing(missing)
        }
    }

    /// Decide o turno: conjunção, reconstrução, autoridade e latch.
    pub fn decide(&mut self, q: &[Clause3], witnesses: &[Witness]) -> VerticalDecision {
        let base = if witnesses.is_empty() {
            AUTHORITY_QUARANTINE
        } else {
            ABD_PROBE_AUTH_CAP
        };
        let authority = corroborate(base, witnesses).authority;
        match self.joint(q) {
            JointOutcome::Sat { witness, digest } => match self.reconstruct(&witness, q) {
                Reconstruct::Ok => VerticalDecision::Certified {
                    witness,
                    authority,
                    digest,
                },
                Reconstruct::Missing(missing) => VerticalDecision::Propose { missing, authority },
                Reconstruct::Vague => VerticalDecision::Vacuous { authority },
                Reconstruct::Wrong => VerticalDecision::Abstain { reason: "wrong" },
            },
            JointOutcome::Unsat { core } => {
                self.latch
                    .observe(DegradationSignal::SustainedContradiction);
                VerticalDecision::Refine { core, authority }
            }
            JointOutcome::Unknown(_) => {
                self.latch.observe(DegradationSignal::LowCertificateGap);
                let reason = if self.latch.mode() == Mode::Degraded {
                    "latch"
                } else {
                    "unknown"
                };
                VerticalDecision::Abstain { reason }
            }
        }
    }
}

/// Concatena as cláusulas das abstrações (todas ou só o subconjunto `keep`).
fn conjoin(abs: &[Abstraction], keep: Option<&[usize]>) -> Vec<Clause3> {
    let mut out = Vec::new();
    match keep {
        Some(ids) => {
            for &i in ids {
                out.extend_from_slice(&abs[i].clauses);
            }
        }
        None => {
            for a in abs {
                out.extend_from_slice(&a.clauses);
            }
        }
    }
    out
}

/// Maior índice de variável citado + 1.
fn n_vars_of(q: &[Clause3], abs: Option<&[Abstraction]>) -> usize {
    let mut n = 0usize;
    let mut scan = |c: &Clause3| {
        for idx in 0..c.len() {
            let (v, _) = c.lit(idx);
            n = n.max(v + 1);
        }
    };
    for c in q {
        scan(c);
    }
    if let Some(abs) = abs {
        for a in abs {
            for c in &a.clauses {
                scan(c);
            }
        }
    }
    n
}

/// Todas as cláusulas satisfeitas por `w`?
fn satisfies(clauses: &[Clause3], w: &[i8]) -> bool {
    clauses.iter().all(|c| {
        (0..c.len()).any(|idx| {
            let (v, s) = c.lit(idx);
            w.get(v).copied().unwrap_or(1) == s
        })
    })
}

/// Digest canônico do testemunho + número de abstrações.
fn digest_of(w: &[i8], k: usize) -> [u8; 32] {
    let mut h = CanonicalHasher::new();
    h.feed_u64(k as u64);
    h.feed_u64(w.len() as u64);
    for v in w {
        h.feed_u8(u8::from(*v > 0));
    }
    h.digest()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Search {
    Sat,
    Unsat,
    Unknown,
}

/// DPLL exaustivo com teto de nós e propagação de unidades.
///
/// `Unsat` só é devolvido quando a árvore inteira foi fechada; estourar o teto
/// devolve `Unknown`. É a única fonte sound de impossibilidade desta v0.
struct Dpll<'a> {
    clauses: &'a [Clause3],
    assign: Vec<i8>,
    trail: Vec<usize>,
    nodes: usize,
    node_cap: usize,
}

impl<'a> Dpll<'a> {
    fn new(clauses: &'a [Clause3], n: usize, node_cap: usize) -> Self {
        Self {
            clauses,
            assign: vec![0; n],
            trail: Vec::new(),
            nodes: 0,
            node_cap: node_cap.max(1),
        }
    }

    /// Propaga unidades até o fixpoint. `true` = conflito.
    fn propagate(&mut self) -> bool {
        loop {
            let mut changed = false;
            for ci in 0..self.clauses.len() {
                let c = self.clauses[ci];
                let mut sat = false;
                let mut nfree = 0usize;
                let mut last = (0usize, 0i8);
                for idx in 0..c.len() {
                    let (v, s) = c.lit(idx);
                    if self.assign[v] == s {
                        sat = true;
                        break;
                    } else if self.assign[v] == 0 {
                        nfree += 1;
                        last = (v, s);
                    }
                }
                if sat {
                    continue;
                }
                if nfree == 0 {
                    return true;
                }
                if nfree == 1 {
                    let (v, s) = last;
                    if self.assign[v] == -s {
                        return true;
                    }
                    if self.assign[v] == 0 {
                        self.assign[v] = s;
                        self.trail.push(v);
                        changed = true;
                    }
                }
            }
            if !changed {
                return false;
            }
        }
    }

    fn undo(&mut self, checkpoint: usize) {
        while self.trail.len() > checkpoint {
            let v = self.trail.pop().expect("trail não vazio");
            self.assign[v] = 0;
        }
    }

    fn search(&mut self) -> Search {
        self.nodes += 1;
        if self.nodes > self.node_cap {
            return Search::Unknown;
        }
        let checkpoint = self.trail.len();
        if self.propagate() {
            self.undo(checkpoint);
            return Search::Unsat;
        }
        let next = (0..self.assign.len()).find(|&i| self.assign[i] == 0);
        let Some(v) = next else {
            return Search::Sat;
        };
        for val in [1i8, -1i8] {
            let cp = self.trail.len();
            self.assign[v] = val;
            self.trail.push(v);
            match self.search() {
                Search::Sat => return Search::Sat,
                Search::Unknown => {
                    self.undo(cp);
                    return Search::Unknown;
                }
                Search::Unsat => self.undo(cp),
            }
        }
        self.undo(checkpoint);
        Search::Unsat
    }

    fn solve(mut self) -> (Search, Vec<i8>) {
        let r = self.search();
        (r, self.assign)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(v: usize, s: i8) -> Clause3 {
        Clause3::new2(v, s, v, s)
    }

    #[test]
    fn dpll_prova_unsat_e_respeita_o_teto() {
        // (x∨y) ∧ (x∨¬y) ∧ (¬x∨y) ∧ (¬x∨¬y): insatisfatível, exige decisão.
        let clauses = [
            Clause3::new2(0, 1, 1, 1),
            Clause3::new2(0, 1, 1, -1),
            Clause3::new2(0, -1, 1, 1),
            Clause3::new2(0, -1, 1, -1),
        ];
        let (r, _) = Dpll::new(&clauses, 2, 10_000).solve();
        assert_eq!(r, Search::Unsat);
        // Com teto mínimo, a mesma instância não pode ser declarada UNSAT.
        let (r, _) = Dpll::new(&clauses, 2, 1).solve();
        assert_ne!(r, Search::Unsat);
    }

    #[test]
    fn dpll_encontra_testemunho() {
        let clauses = [Clause3::new2(0, 1, 1, 1), unit(0, -1)];
        let (r, w) = Dpll::new(&clauses, 2, 10_000).solve();
        assert_eq!(r, Search::Sat);
        assert!(satisfies(&clauses, &w));
    }
}
