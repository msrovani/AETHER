//! Leis que podam a busca (v0) — restrição implicada, verificada por instância.
//!
//! Desenho escolhido entre quatro (ver `docs/ABSTRACAO_CERTIFICADA.md`):
//! uma **lei** é uma restrição que a instância implica. Ela só entra na busca
//! depois de provar `F ∧ ¬lei` UNSAT (poda sound) e só é durável se comprimir:
//! [`LawCandidate::accept`] exige `held_out_err < 0,04` e MDL duas partes.
//!
//! Descoberta: *failed literal probing* (o mesmo mecanismo do presolve) agrega
//! literais forçados entre instâncias de uma família. Nada de gradiente.

use crate::agent::abstract_backtrack::{satisfies, Dpll, Search};
use crate::core::law_acceptance::LawCandidate;
use crate::core::logic_pipeline::Clause3;

/// Suporte mínimo (fração das instâncias de treino) para uma lei sobreviver.
pub const LAW_SUPPORT_MIN: f64 = 0.9;

/// Teto de nós por checagem de lei.
pub const LAW_NODE_CAP: usize = 20_000;

fn unit(v: usize, s: i8) -> Clause3 {
    Clause3::new2(v, s, v, s)
}

/// Uma lei unitária: `v = sign`, sustentada por `support` instâncias.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LawStat {
    /// Variável.
    pub var: usize,
    /// Sinal.
    pub sign: i8,
    /// Instâncias de treino que a forçaram.
    pub support: u32,
}

impl LawStat {
    /// A cláusula unitária correspondente.
    pub fn unit(&self) -> Clause3 {
        unit(self.var, self.sign)
    }
}

/// Biblioteca de leis aprendidas.
#[derive(Clone, Debug, Default)]
pub struct LawLibrary {
    laws: Vec<LawStat>,
}

impl LawLibrary {
    /// Biblioteca vazia.
    pub fn new() -> Self {
        Self::default()
    }

    /// Leis correntes.
    pub fn laws(&self) -> &[LawStat] {
        &self.laws
    }

    /// Número de leis.
    pub fn len(&self) -> usize {
        self.laws.len()
    }

    /// Vazia?
    pub fn is_empty(&self) -> bool {
        self.laws.is_empty()
    }

    fn add(&mut self, var: usize, sign: i8) {
        if let Some(l) = self
            .laws
            .iter_mut()
            .find(|l| l.var == var && l.sign == sign)
        {
            l.support += 1;
        } else {
            self.laws.push(LawStat {
                var,
                sign,
                support: 1,
            });
        }
    }

    /// Descobre literais forçados na instância (failed literal probing).
    ///
    /// Sound: se `F ∧ (v=s)` é UNSAT, então `F ⇒ v=¬s`.
    pub fn observe(&mut self, clauses: &[Clause3], n: usize, node_cap: usize) {
        for v in 0..n {
            let mut forced: Option<i8> = None;
            let mut both = false;
            for s in [1i8, -1i8] {
                let mut probe = clauses.to_vec();
                probe.push(unit(v, s));
                let (r, _, _) = Dpll::new(&probe, n, node_cap).solve();
                if r == Search::Unsat {
                    if forced.is_some() {
                        both = true;
                    } else {
                        forced = Some(-s);
                    }
                }
            }
            // `both` = a instância é UNSAT: não agrega evidência.
            if let Some(s) = forced {
                if !both {
                    self.add(v, s);
                }
            }
        }
    }

    /// Mantém só leis com suporte ≥ `frac` das `instances` observadas.
    pub fn retain_supported(&mut self, instances: u32, frac: f64) {
        let min = (instances as f64 * frac).ceil() as u32;
        self.laws.retain(|l| l.support >= min);
    }

    /// Leis **verificadas nesta instância** (`F ∧ ¬lei` UNSAT), prontas para
    /// acrescentar à busca.
    pub fn verified_on(&self, clauses: &[Clause3], n: usize, node_cap: usize) -> Vec<Clause3> {
        let mut out = Vec::new();
        for l in &self.laws {
            let mut probe = clauses.to_vec();
            probe.push(unit(l.var, -l.sign));
            let (r, _, _) = Dpll::new(&probe, n, node_cap).solve();
            if r == Search::Unsat {
                out.push(l.unit());
            }
        }
        out
    }
}

/// Medida do ganho de poda numa família.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PruneReport {
    /// Instâncias held-out resolvidas (SAT) sem leis.
    pub solved_before: usize,
    /// Instâncias held-out resolvidas com leis verificadas.
    pub solved_after: usize,
    /// Nós de DPLL sem leis.
    pub nodes_before: usize,
    /// Nós de DPLL com leis.
    pub nodes_after: usize,
    /// Leis verificadas aplicadas no total.
    pub laws_verified: usize,
    /// Leis candidatas na biblioteca.
    pub laws_total: usize,
    /// Respostas inconsistentes (tem de ser 0).
    pub unsound: usize,
    /// O agregado passa [`LawCandidate::accept`]?
    pub law_accepted: bool,
    /// Comprimento MDL do agregado.
    pub law_mdl_bits: f64,
    /// Comprimento bruto substituído.
    pub law_raw_bits: f64,
}

/// Treina na primeira metade e mede na segunda.
///
/// `residual` do `LawCandidate` = fração de nós que sobrou após a poda
/// (proxy de compressão da busca).
pub fn measure_family(
    instances: &[Vec<Clause3>],
    n: usize,
    train: usize,
    node_cap: usize,
) -> PruneReport {
    assert!(train < instances.len(), "precisa de treino e held-out");
    let mut lib = LawLibrary::new();
    for q in &instances[..train] {
        lib.observe(q, n, node_cap);
    }
    lib.retain_supported(train as u32, LAW_SUPPORT_MIN);

    let mut rep = PruneReport {
        laws_total: lib.len(),
        ..Default::default()
    };
    let held = (instances.len() - train) as u32;
    for q in &instances[train..] {
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.nodes_before += n0;
        rep.solved_before += usize::from(r0 == Search::Sat);

        let pruned = lib.verified_on(q, n, node_cap);
        rep.laws_verified += pruned.len();
        let mut q2 = q.clone();
        q2.extend_from_slice(&pruned);
        let (r1, w1, n1) = Dpll::new(&q2, n, node_cap).solve();
        rep.nodes_after += n1;
        rep.solved_after += usize::from(r1 == Search::Sat);

        if r1 == Search::Sat && !satisfies(q, &w1) {
            rep.unsound += 1;
        }
        if (r0 == Search::Sat && r1 == Search::Unsat) || (r0 == Search::Unsat && r1 == Search::Sat)
        {
            rep.unsound += 1;
        }
    }

    let checks = rep.laws_total.saturating_mul(held as usize).max(1);
    let bad = checks.saturating_sub(rep.laws_verified);
    let residual = if rep.nodes_before == 0 {
        1.0
    } else {
        (rep.nodes_after as f64 / rep.nodes_before as f64).clamp(0.0, 1.0)
    };
    let cand = LawCandidate {
        held_out_err: bad as f64 / checks as f64,
        active_terms: 1,
        samples: train as u32,
        residual,
    };
    rep.law_accepted = cand.accept().is_ok();
    rep.law_mdl_bits = cand.mdl_bits();
    rep.law_raw_bits = cand.raw_bits();
    rep
}
