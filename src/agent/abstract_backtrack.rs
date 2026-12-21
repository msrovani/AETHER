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
use crate::agent::answer_contract::{reconstruct, AnswerContract, Eps, ReconstructClaim};
use crate::agent::degradation::{DegradationLatch, DegradationSignal, Mode};
use crate::agent::provenance::{corroborate, Witness};
use crate::agent::tool::AUTHORITY_QUARANTINE;
use crate::agent::{Claim, ExpertId};
use crate::core::canonical::CanonicalHasher;
use crate::core::certificate::Provenance;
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

/// Modo do teste de não-trivialidade da reconstrução.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconstructMode {
    /// Abstração é relaxação: o conjunto não pode implicar `q`.
    Relaxation,
    /// Decomposição: o conjunto pode implicar `q`, mas nenhuma parte isolada pode.
    Decomposition,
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
    ///
    /// `q` entra só como delimitador de variáveis (a semântica CEGAR é
    /// abstrações-primeiro; a pergunta é checada na reconstrução). Para exigir
    /// as restrições da pergunta **junto** do testemunho, use
    /// [`Self::joint_with_base`].
    pub fn joint(&self, q: &[Clause3]) -> JointOutcome {
        self.solve_joint(q, &[])
    }

    /// Resolve `base ∧ q1 ∧ … ∧ qk` num único testemunho.
    ///
    /// É o modo do *lift* RG: a relação macro↔micro e as restrições da pergunta
    /// compartilham o mesmo espaço de atribuição.
    pub fn joint_with_base(&self, base: &[Clause3]) -> JointOutcome {
        self.solve_joint(&[], base)
    }

    fn solve_joint(&self, q: &[Clause3], base: &[Clause3]) -> JointOutcome {
        if self.abstractions.is_empty() {
            return JointOutcome::Unknown(JointUnknown::NoAbstractions);
        }
        let n = n_vars_of(q, Some(&self.abstractions)).max(n_vars_of(base, None));
        let mut clauses = base.to_vec();
        clauses.extend(conjoin(&self.abstractions, None));
        let (search, witness, _) = Dpll::new(&clauses, n, self.node_cap).solve();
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
            let (search, _, _) = Dpll::new(&clauses, n, self.node_cap).solve();
            if search == Search::Unsat {
                core = trial;
            } else {
                i += 1;
            }
        }
        core
    }

    /// Mede se `w` instancia `q` sem perder informação discriminativa
    /// (modo [`ReconstructMode::Relaxation`]).
    pub fn reconstruct(&self, w: &[i8], q: &[Clause3]) -> Reconstruct {
        self.reconstruct_in(w, q, ReconstructMode::Relaxation)
    }

    /// Como [`Self::reconstruct`], com o modo explícito.
    ///
    /// * `Relaxation`: a união das abstrações não pode implicar `q`.
    /// * `Decomposition`: a união pode implicar `q` (é o objetivo), mas
    ///   **nenhuma abstração isolada** pode implicar `q`.
    pub fn reconstruct_in(&self, w: &[i8], q: &[Clause3], mode: ReconstructMode) -> Reconstruct {
        if !satisfies(q, w) {
            return Reconstruct::Wrong;
        }
        let n = n_vars_of(q, Some(&self.abstractions));
        let vague = match mode {
            ReconstructMode::Relaxation => {
                let check = negated_check(&self.abstractions, None, q);
                Dpll::new(&check, n, self.node_cap).solve().0 == Search::Unsat
            }
            ReconstructMode::Decomposition => (0..self.abstractions.len()).any(|i| {
                let check = negated_check(&self.abstractions, Some(&[i]), q);
                Dpll::new(&check, n, self.node_cap).solve().0 == Search::Unsat
            }),
        };
        if vague {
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

    /// Decide combinando a conjunção com o contrato de resposta (L1).
    ///
    /// O testemunho (atribuição sobre variáveis-base) é projetado em claims por
    /// [`VariableKey`] e comparado ao [`AnswerContract`] com `ε` tipado.
    pub fn decide_contract(
        &mut self,
        q: &[Clause3],
        key: &VariableKey,
        contract: &AnswerContract,
        eps: &Eps,
        witnesses: &[Witness],
    ) -> VerticalDecision {
        let base = if witnesses.is_empty() {
            AUTHORITY_QUARANTINE
        } else {
            ABD_PROBE_AUTH_CAP
        };
        let authority = corroborate(base, witnesses).authority;
        match self.joint(q) {
            JointOutcome::Sat { witness, digest } => {
                let claims = key.project(&witness);
                match reconstruct(contract, &claims, eps) {
                    ReconstructClaim::Ok => VerticalDecision::Certified {
                        witness,
                        authority,
                        digest,
                    },
                    ReconstructClaim::Under(missing) => {
                        VerticalDecision::Propose { missing, authority }
                    }
                    ReconstructClaim::Over => VerticalDecision::Vacuous { authority },
                    ReconstructClaim::Wrong(_) => VerticalDecision::Abstain {
                        reason: "wrong_claim",
                    },
                }
            }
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

/// Cláusulas que impõem `macro ↔ maioria(a, b, c)`.
///
/// É o tijolo do *lift* RG: a variável macro é **definida** por uma função das
/// micro, então o testemunho micro projeta no macro sem abrir um segundo espaço
/// de busca. Seis cláusulas: `M → ≥2` e `¬M → ≥2 falsos`.
pub fn majority_link(macro_var: usize, micro: &[usize; 3]) -> Vec<Clause3> {
    let m = macro_var;
    let [a, b, c] = *micro;
    vec![
        Clause3::new3(m, -1, a, 1, b, 1),
        Clause3::new3(m, -1, a, 1, c, 1),
        Clause3::new3(m, -1, b, 1, c, 1),
        Clause3::new3(m, 1, a, -1, b, -1),
        Clause3::new3(m, 1, a, -1, c, -1),
        Clause3::new3(m, 1, b, -1, c, -1),
    ]
}

/// Mapeia cada variável-base a `(sujeito, relação)` e ao texto de verdade.
///
/// É o adaptador mínimo entre o testemunho do solver (`[i8]`) e as claims do
/// contrato de resposta. O índice `j` do vetor é a variável `j` do espaço-base.
#[derive(Clone, Debug)]
pub struct VariableKey {
    /// `(sujeito, relação)` por variável.
    pub vars: Vec<(String, String)>,
    /// Texto do valor quando a variável é verdadeira.
    pub true_value: String,
    /// Texto do valor quando a variável é falsa.
    pub false_value: String,
}

impl VariableKey {
    /// Chave com valores canônicos `"1"`/`"0"`.
    pub fn new(vars: Vec<(String, String)>) -> Self {
        Self {
            vars,
            true_value: "1".into(),
            false_value: "0".into(),
        }
    }

    /// Projeta o testemunho em claims (`Provenance::Inferred`, autoridade 120).
    pub fn project(&self, w: &[i8]) -> Vec<Claim> {
        self.vars
            .iter()
            .enumerate()
            .map(|(j, (s, r))| {
                let v = if w.get(j).copied().unwrap_or(1) > 0 {
                    self.true_value.clone()
                } else {
                    self.false_value.clone()
                };
                Claim::new(
                    s.clone(),
                    r.clone(),
                    v,
                    1.0,
                    ABD_PROBE_AUTH_CAP,
                    ExpertId::Logic,
                    Provenance::Inferred,
                )
            })
            .collect()
    }
}

/// `abstrações(keep) ∧ ¬q` em CNF (para o teste de implicação).
fn negated_check(abs: &[Abstraction], keep: Option<&[usize]>, q: &[Clause3]) -> Vec<Clause3> {
    let mut check = conjoin(abs, keep);
    for c in q {
        for idx in 0..c.len() {
            let (v, s) = c.lit(idx);
            check.push(Clause3::new2(v, -s, v, -s));
        }
    }
    check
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
pub(crate) fn satisfies(clauses: &[Clause3], w: &[i8]) -> bool {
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

/// Invariante linear sobre variáveis booleanas (`x ∈ {0,1}`): `Σ c_i x_i = rhs`.
///
/// Coeficientes e `rhs` são inteiros: a propagação de intervalo é exata, sem
/// erro de ponto flutuante. A soundness depende de o invariante ser **implicado
/// pela fórmula** (o chamador verifica antes de usar).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinearInvariant {
    /// `(variável, coeficiente)` sem variável repetida.
    pub terms: Vec<(usize, i64)>,
    /// Lado direito da igualdade.
    pub rhs: i64,
}

/// Efeito de um invariante sobre a atribuição parcial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvState {
    /// Nenhuma atribuição completa satisfaz o invariante.
    Conflict,
    /// A variável só pode ter este valor (`1` = verdadeira, `-1` = falsa).
    Forced(usize, i8),
    /// Ainda não decide.
    Undecided,
}

/// Propaga um invariante linear: `min/max` exatos sobre as variáveis livres.
pub(crate) fn inv_propagate(inv: &LinearInvariant, assign: &[i8]) -> InvState {
    let (mut min, mut max) = (0i64, 0i64);
    let mut free: Vec<(usize, i64)> = Vec::new();
    for &(v, c) in &inv.terms {
        match assign.get(v).copied().unwrap_or(0) {
            1 => {
                min += c;
                max += c;
            }
            -1 => {}
            _ => {
                free.push((v, c));
                if c >= 0 {
                    max += c;
                } else {
                    min += c;
                }
            }
        }
    }
    if inv.rhs < min || inv.rhs > max {
        return InvState::Conflict;
    }
    for (v, c) in free {
        let (lo0, hi0) = (min - c.min(0), max - c.max(0));
        let can0 = inv.rhs >= lo0 && inv.rhs <= hi0;
        let (lo1, hi1) = (min - c.min(0) + c, max - c.max(0) + c);
        let can1 = inv.rhs >= lo1 && inv.rhs <= hi1;
        match (can0, can1) {
            (false, true) => return InvState::Forced(v, 1),
            (true, false) => return InvState::Forced(v, -1),
            (false, false) => return InvState::Conflict,
            _ => {}
        }
    }
    InvState::Undecided
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Search {
    Sat,
    Unsat,
    Unknown,
}

/// DPLL exaustivo com teto de nós e propagação de unidades.
///
/// `Unsat` só é devolvido quando a árvore inteira foi fechada; estourar o teto
/// devolve `Unknown`. É a única fonte sound de impossibilidade desta v0.
pub(crate) struct Dpll<'a> {
    clauses: &'a [Clause3],
    assign: Vec<i8>,
    trail: Vec<usize>,
    nodes: usize,
    node_cap: usize,
    invariants: Vec<LinearInvariant>,
    order: Vec<usize>,
}

impl<'a> Dpll<'a> {
    pub(crate) fn new(clauses: &'a [Clause3], n: usize, node_cap: usize) -> Self {
        Self {
            clauses,
            assign: vec![0; n],
            trail: Vec::new(),
            nodes: 0,
            node_cap: node_cap.max(1),
            invariants: Vec::new(),
            order: Vec::new(),
        }
    }

    /// Anexa invariantes lineares (já provados implicados) à busca.
    pub(crate) fn with_invariants(mut self, invariants: &[LinearInvariant]) -> Self {
        self.invariants = invariants.to_vec();
        self
    }

    /// Prioriza estas variáveis na ramificação; as demais seguem a ordem natural.
    pub(crate) fn with_order(mut self, order: &[usize]) -> Self {
        self.order = order.to_vec();
        self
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
            // Invariantes lineares: mesma disciplina de fixpoint das unidades.
            for ii in 0..self.invariants.len() {
                match inv_propagate(&self.invariants[ii], &self.assign) {
                    InvState::Conflict => return true,
                    InvState::Forced(v, s) => {
                        if self.assign[v] == -s {
                            return true;
                        }
                        if self.assign[v] == 0 {
                            self.assign[v] = s;
                            self.trail.push(v);
                            changed = true;
                        }
                    }
                    InvState::Undecided => {}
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
        let next = self
            .order
            .iter()
            .copied()
            .find(|&i| i < self.assign.len() && self.assign[i] == 0)
            .or_else(|| (0..self.assign.len()).find(|&i| self.assign[i] == 0));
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

    pub(crate) fn solve(mut self) -> (Search, Vec<i8>, usize) {
        let r = self.search();
        let nodes = self.nodes;
        (r, self.assign, nodes)
    }
}

// ---------------------------------------------------------------------------
// CEGAR com relaxações (L3/L4 do plano "quase QI")
// ---------------------------------------------------------------------------

/// Gerador determinístico de abstrações por **relaxação**.
///
/// Cada abstração mantém um subconjunto das cláusulas de `q`: a conjunção fica
/// mais fraca, logo `q ⇒ q_i` (condição necessária). Se a conjunção das
/// relaxações é UNSAT, `q` é UNSAT; se é SAT, o testemunho ainda precisa ser
/// checado em `q`.
#[derive(Clone, Debug)]
pub struct RelaxationGenerator {
    state: u64,
    strategy: RelaxStrategy,
}

/// Política de escolha das relaxações.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelaxStrategy {
    /// Subconjunto aleatório de cláusulas.
    Random,
    /// Projeção: mantém cláusulas cujas variáveis caem num subconjunto sorteado.
    VarSubset,
    /// Janela local: mantém cláusulas cujas variáveis cabem numa janela de `W`
    /// variáveis consecutivas (estrutura de cadeia/bloco).
    VarWindow,
}

/// Largura da janela em [`RelaxStrategy::VarWindow`].
pub const VAR_WINDOW: usize = 4;

impl RelaxationGenerator {
    /// Gerador aleatório com semente determinística.
    pub fn new(seed: u64) -> Self {
        Self::with_strategy(seed, RelaxStrategy::Random)
    }

    /// Gerador com política explícita.
    pub fn with_strategy(seed: u64, strategy: RelaxStrategy) -> Self {
        Self {
            state: seed | 1,
            strategy,
        }
    }

    fn next(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// `k` relaxações de `q`: cada uma mantém um subconjunto das cláusulas.
    pub fn generate(&mut self, q: &[Clause3], k: usize) -> Vec<Abstraction> {
        let n = n_vars_of(q, None);
        let mut out = Vec::with_capacity(k);
        for _ in 0..k {
            let subset: Vec<bool> = (0..n).map(|_| self.next() & 1 == 1).collect();
            let win_start = if self.strategy == RelaxStrategy::VarWindow {
                (self.next() as usize) % n.max(1)
            } else {
                0
            };
            let mut clauses = Vec::with_capacity(q.len());
            for c in q {
                let keep = match self.strategy {
                    RelaxStrategy::Random => self.next() & 1 == 1,
                    RelaxStrategy::VarSubset => (0..c.len()).all(|idx| {
                        let (v, _) = c.lit(idx);
                        subset.get(v).copied().unwrap_or(true)
                    }),
                    RelaxStrategy::VarWindow => (0..c.len()).all(|idx| {
                        let (v, _) = c.lit(idx);
                        v >= win_start && v < win_start + VAR_WINDOW
                    }),
                };
                if keep {
                    clauses.push(*c);
                }
            }
            if clauses.is_empty() && !q.is_empty() {
                clauses.push(q[(self.next() as usize) % q.len()]);
            }
            out.push(Abstraction::new(1, clauses));
        }
        out
    }
}

/// Resultado do laço CEGAR.
#[derive(Clone, Debug, PartialEq)]
pub enum CegarOutcome {
    /// Testemunho que satisfaz `q`.
    Sat {
        /// Atribuição.
        witness: Vec<i8>,
        /// Rodadas até achar.
        rounds: usize,
        /// Nós de DPLL gastos.
        nodes: usize,
    },
    /// `q` provado insatisfatível (as relaxações eram UNSAT e `q ⇒ relax`).
    Unsat {
        /// Rodadas.
        rounds: usize,
        /// Nós.
        nodes: usize,
    },
    /// Orçamento esgotado.
    Unknown {
        /// Rodadas.
        rounds: usize,
        /// Nós.
        nodes: usize,
    },
}

/// Primeira cláusula de `q` violada por `w`.
fn first_violated(q: &[Clause3], w: &[i8]) -> Option<Clause3> {
    q.iter().copied().find(|c| {
        !(0..c.len()).any(|idx| {
            let (v, s) = c.lit(idx);
            w.get(v).copied().unwrap_or(1) == s
        })
    })
}

/// CEGAR sobre relaxações de `q`, com orçamento **total** de nós.
///
/// Cada rodada resolve a conjunção corrente; um testemunho que viola `q` é
/// eliminado acrescentando a cláusula violada (que `q` já implica). `Unsat` só
/// é declarado quando o DPLL fecha a árvore dentro do orçamento.
pub fn cegar_solve(
    q: &[Clause3],
    k: usize,
    max_rounds: usize,
    node_cap: usize,
    seed: u64,
) -> CegarOutcome {
    cegar_solve_with(q, k, max_rounds, node_cap, seed, RelaxStrategy::Random)
}

/// Como [`cegar_solve`], com política de relaxação explícita.
pub fn cegar_solve_with(
    q: &[Clause3],
    k: usize,
    max_rounds: usize,
    node_cap: usize,
    seed: u64,
    strategy: RelaxStrategy,
) -> CegarOutcome {
    let n = n_vars_of(q, None);
    let mut gen = RelaxationGenerator::with_strategy(seed, strategy);
    let mut relax = conjoin(&gen.generate(q, k.max(1)), None);
    let mut nodes = 0usize;
    let mut remaining = node_cap;
    for round in 1..=max_rounds {
        if remaining == 0 {
            return CegarOutcome::Unknown {
                rounds: round - 1,
                nodes,
            };
        }
        let (search, witness, used) = Dpll::new(&relax, n, remaining).solve();
        nodes += used;
        remaining = remaining.saturating_sub(used);
        match search {
            Search::Sat => {
                if satisfies(q, &witness) {
                    return CegarOutcome::Sat {
                        witness,
                        rounds: round,
                        nodes,
                    };
                }
                // Refinamento em bloco: todas as cláusulas de q violadas pelo
                // testemunho entram de uma vez (cada uma era necessária e
                // elimina esta testemunha). Menos rodadas que uma por vez.
                let mut added = 0usize;
                for c in q {
                    if first_violated(std::slice::from_ref(c), &witness).is_some() {
                        relax.push(*c);
                        added += 1;
                    }
                }
                if added == 0 {
                    return CegarOutcome::Sat {
                        witness,
                        rounds: round,
                        nodes,
                    };
                }
            }
            Search::Unsat => {
                return CegarOutcome::Unsat {
                    rounds: round,
                    nodes,
                }
            }
            Search::Unknown => {
                return CegarOutcome::Unknown {
                    rounds: round,
                    nodes,
                }
            }
        }
    }
    CegarOutcome::Unknown {
        rounds: max_rounds,
        nodes,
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
        let (r, _, _) = Dpll::new(&clauses, 2, 10_000).solve();
        assert_eq!(r, Search::Unsat);
        // Com teto mínimo, a mesma instância não pode ser declarada UNSAT.
        let (r, _, _) = Dpll::new(&clauses, 2, 1).solve();
        assert_ne!(r, Search::Unsat);
    }

    #[test]
    fn dpll_encontra_testemunho() {
        let clauses = [Clause3::new2(0, 1, 1, 1), unit(0, -1)];
        let (r, w, _) = Dpll::new(&clauses, 2, 10_000).solve();
        assert_eq!(r, Search::Sat);
        assert!(satisfies(&clauses, &w));
    }

    /// Invariante de §8: SAT ⇒ o testemunho satisfaz; UNSAT ⇒ a enumeração
    /// bruta (n ≤ 12) concorda. O teto de nós nunca pode virar veredito.
    #[test]
    fn dpll_concorda_com_enumeracao_bruta_ate_12_variaveis() {
        let mut x = 0xD9E1_1u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..100 {
            let n = 1 + (next() % 12) as usize;
            let m = (next() % (4 * n as u64 + 1)) as usize;
            let mut clauses = random_3sat(n, m, next());
            // Cláusulas unitárias: o caso mais sensível da propagação.
            if next() % 2 == 0 {
                let v = (next() as usize) % n;
                let s = if next() & 1 == 0 { 1 } else { -1 };
                clauses.push(unit(v, s));
            }
            let brute_sat = (0u32..1 << n).any(|bits| {
                let w: Vec<i8> = (0..n)
                    .map(|i| if bits >> i & 1 == 1 { 1 } else { -1 })
                    .collect();
                satisfies(&clauses, &w)
            });
            let (r, w, nodes) = Dpll::new(&clauses, n, 200_000).solve();
            match r {
                Search::Sat => {
                    assert!(
                        satisfies(&clauses, &w),
                        "modelo não satisfaz: n={n} m={}",
                        clauses.len()
                    );
                    assert!(brute_sat, "DPLL SAT mas enumeração UNSAT: n={n}");
                }
                Search::Unsat => assert!(
                    !brute_sat,
                    "DPLL UNSAT mas enumeração achou modelo: n={n} m={}",
                    clauses.len()
                ),
                Search::Unknown => {
                    panic!(
                        "orçamento estourou: n={n} m={} nodes={nodes}",
                        clauses.len()
                    )
                }
            }
        }
    }

    #[test]
    fn ordem_de_ramificacao_preserva_resposta() {
        let n = 8;
        let clauses = random_3sat(n, 30, 0x5151);
        let (r0, w0, _) = Dpll::new(&clauses, n, 50_000).solve();
        let order: Vec<usize> = (0..n).rev().collect();
        let (r1, w1, _) = Dpll::new(&clauses, n, 50_000).with_order(&order).solve();
        assert_eq!(r0, r1);
        if r0 == Search::Sat {
            assert!(satisfies(&clauses, &w0));
            assert!(satisfies(&clauses, &w1));
        }
    }

    fn random_3sat(n: usize, m: usize, seed: u64) -> Vec<Clause3> {
        let mut x = seed | 1;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut out = Vec::with_capacity(m);
        while out.len() < m {
            let a = (next() as usize) % n;
            let mut b = (next() as usize) % n;
            let mut c = (next() as usize) % n;
            if a == b {
                b = (b + 1) % n;
            }
            if c == a || c == b {
                c = (c + 1) % n;
                if c == a || c == b {
                    c = (c + 1) % n;
                }
            }
            let sa = if next() & 1 == 1 { 1 } else { -1 };
            let sb = if next() & 1 == 1 { 1 } else { -1 };
            let sc = if next() & 1 == 1 { 1 } else { -1 };
            out.push(Clause3::new3(a, sa, b, sb, c, sc));
        }
        out
    }

    /// Compara DPLL direto × CEGAR no mesmo orçamento; devolve
    /// `(direto, cegar, nós_direto, nós_cegar)`. Sempre valida soundness.
    fn compare_cegar(
        n: usize,
        cap: usize,
        seeds: u64,
        strategy: RelaxStrategy,
    ) -> (usize, usize, usize, usize) {
        let m = (4.3 * n as f64).round() as usize;
        let (mut direct, mut cegar) = (0usize, 0usize);
        let (mut direct_nodes, mut cegar_nodes) = (0usize, 0usize);
        for seed in 0..seeds {
            let q = random_3sat(n, m, 0xCE00 + seed);
            let nv = n_vars_of(&q, None);
            let (ds, dw, dn) = Dpll::new(&q, nv, cap).solve();
            if ds == Search::Sat {
                assert!(satisfies(&q, &dw));
                direct += 1;
                direct_nodes += dn;
            }
            match cegar_solve_with(&q, 4, 8, cap, seed, strategy) {
                CegarOutcome::Sat { witness, nodes, .. } => {
                    assert!(satisfies(&q, &witness), "CEGAR devolveu testemunho falso");
                    cegar += 1;
                    cegar_nodes += nodes;
                }
                CegarOutcome::Unsat { nodes, .. } => {
                    let (big, _, _) = Dpll::new(&q, nv, 10_000_000).solve();
                    assert_eq!(big, Search::Unsat, "CEGAR declarou UNSAT falso");
                    cegar_nodes += nodes;
                }
                CegarOutcome::Unknown { .. } => {}
            }
        }
        (direct, cegar, direct_nodes, cegar_nodes)
    }

    #[test]
    fn cegar_sound_e_compara_com_dpll_direto() {
        let cap = 2_000usize;
        let (direct, cegar, dn, cn) = compare_cegar(16, cap, 30, RelaxStrategy::Random);
        eprintln!("n=16 aleatório: direto={direct} cegar={cegar} nós direto={dn} cegar={cn}");
        assert!(
            cegar >= direct,
            "CEGAR pior que DPLL direto: {cegar} < {direct}"
        );

        let (d2, c2, dn2, cn2) = compare_cegar(16, cap, 30, RelaxStrategy::VarSubset);
        eprintln!("n=16 var-subset: direto={d2} cegar={c2} nós direto={dn2} cegar={cn2}");
        let (d3, c3, dn3, cn3) = compare_cegar(16, cap, 30, RelaxStrategy::VarWindow);
        eprintln!("n=16 var-window: direto={d3} cegar={c3} nós direto={dn3} cegar={cn3}");

        // Regime maior: onde o DPLL direto encosta no teto. Medido, não promovido.
        let (direct32, cegar32, dn32, cn32) = compare_cegar(32, 20_000, 20, RelaxStrategy::Random);
        eprintln!(
            "n=32 aleatório: direto={direct32} cegar={cegar32} nós direto={dn32} cegar={cn32}"
        );
        let (d32, c32, dn32b, cn32b) = compare_cegar(32, 20_000, 20, RelaxStrategy::VarSubset);
        eprintln!("n=32 var-subset: direto={d32} cegar={c32} nós direto={dn32b} cegar={cn32b}");
    }

    #[test]
    fn relaxacoes_sao_necessarias() {
        // q ⇒ relaxação: toda atribuição que satisfaz q satisfaz cada qi.
        let q = [
            Clause3::new2(0, 1, 1, 1),
            Clause3::new2(0, -1, 1, -1),
            Clause3::new2(1, 1, 2, -1),
        ];
        let mut gen = RelaxationGenerator::new(7);
        for a in gen.generate(&q, 4) {
            for x in [1i8, -1] {
                for y in [1i8, -1] {
                    for z in [1i8, -1] {
                        let w = [x, y, z];
                        if satisfies(&q, &w) {
                            assert!(satisfies(&a.clauses, &w), "relaxação não é necessária");
                        }
                    }
                }
            }
        }
    }
}
