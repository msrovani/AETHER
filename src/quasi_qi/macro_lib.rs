//! Biblioteca de abstrações macro com MDL de duas partes (T3 do plano).
//!
//! Uma lei unitária custa `16` bits (índice + sinal). Uma **macro** é uma
//! definição reutilizável: paga uma vez `32` bits de cabeçalho de definição mais
//! `24` bits por termo, e depois `8` bits por uso. Com `u` usos de uma macro de
//! `k` termos, o MDL compara
//!
//! ```text
//! macro: 32 (header) + 32 (def) + 24·k + 8·u
//! plano: 16·k·u
//! ```
//!
//! e aceita quando a macro é menor **e** o erro held-out fica abaixo de `0,04`.
//! Nada aqui promove autoridade: o resultado é evidência para `cite`/`propose`,
//! nunca `act` (que exige autoridade ≥128 e suporte ≥0,5).

use crate::agent::abstract_backtrack::{satisfies, Dpll, LinearInvariant, Search};
use crate::agent::law_pruning::{discover_invariants, invariant_verified_on};
use crate::core::logic_pipeline::Clause3;

/// Linguagem de descrição versionada do MDL macro.
pub const MACRO_DESCRIPTION_LANGUAGE: &str = "aether-macro-desc/1";
/// Cabeçalho do artefato de biblioteca.
pub const MACRO_HEADER_BITS: f64 = 32.0;
/// Custo fixo de uma definição (id + rhs).
pub const MACRO_DEF_BITS: f64 = 32.0;
/// Custo por termo de uma definição (índice 8 + coeficiente 16).
pub const MACRO_TERM_BITS: f64 = 24.0;
/// Custo por uso de uma macro já definida.
pub const MACRO_USE_BITS: f64 = 8.0;
/// Custo de uma lei unitária plana (índice 8 + sinal 8).
pub const FLAT_LAW_BITS: f64 = 16.0;
/// Erro held-out máximo para aceitar a biblioteca.
pub const MACRO_HELD_OUT_MAX_ERR: f64 = 0.04;

/// Por que a biblioteca foi recusada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroReject {
    /// Held-out acima do teto.
    HeldOut,
    /// A descrição macro não é menor que a plana.
    Mdl,
    /// Entrada não finita.
    NonFinite,
}

/// Metrologia de uma biblioteca de macros.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MacroCandidate {
    /// Erro em episódios não usados no aprendizado.
    pub held_out_err: f64,
    /// Macros na biblioteca.
    pub macros: u32,
    /// Termos somados em todas as macros.
    pub terms: u32,
    /// Usos totais das macros em instâncias held-out.
    pub uses: u32,
    /// Soma de termos por uso verificado (custo plano equivalente).
    pub term_uses: u32,
    /// Fração de nós restantes após a poda.
    pub residual: f64,
    /// Episódios de treino.
    pub samples: u32,
}

impl MacroCandidate {
    /// Bits do modelo macro.
    pub fn model_bits(&self) -> f64 {
        MACRO_HEADER_BITS
            + f64::from(self.macros) * MACRO_DEF_BITS
            + f64::from(self.terms) * MACRO_TERM_BITS
    }

    /// Bits do resíduo na escala dos dados brutos.
    pub fn residual_bits(&self) -> f64 {
        self.residual.clamp(0.0, 1.0) * self.raw_bits()
    }

    /// Bits dos episódios brutos substituídos.
    pub fn raw_bits(&self) -> f64 {
        f64::from(self.samples) * 2.0 * 32.0
    }

    /// Comprimento total em duas partes.
    pub fn mdl_bits(&self) -> f64 {
        self.model_bits() + self.residual_bits()
    }

    /// Custo equivalente em leis unitárias planas.
    ///
    /// Um uso de macro de `k` termos substitui `k` leis unitárias: a
    /// contabilidade plana é `term_uses × 16`, não `usos × 16`.
    pub fn flat_bits(&self) -> f64 {
        f64::from(self.term_uses) * FLAT_LAW_BITS
    }

    /// As duas condições estão satisfeitas?
    pub fn accept(&self) -> Result<(), MacroReject> {
        if !(self.held_out_err.is_finite()
            && self.residual.is_finite()
            && (0.0..=1.0).contains(&self.residual))
        {
            return Err(MacroReject::NonFinite);
        }
        if self.held_out_err < 0.0 || self.held_out_err >= MACRO_HELD_OUT_MAX_ERR {
            return Err(MacroReject::HeldOut);
        }
        if self.mdl_bits() >= self.flat_bits() {
            return Err(MacroReject::Mdl);
        }
        Ok(())
    }
}

/// Uma macro aprendida: invariante linear + suporte observado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroLaw {
    /// Invariante `Σ c_i x_i = rhs`.
    pub invariant: LinearInvariant,
    /// Testemunhos que a sustentaram.
    pub support: u32,
}

/// Biblioteca de macros.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroLibrary {
    laws: Vec<MacroLaw>,
}

impl MacroLibrary {
    /// Biblioteca vazia.
    pub fn new() -> Self {
        Self::default()
    }

    /// Aprende invariantes recorrentes nos testemunhos.
    ///
    /// Só entram invariantes **minimais**: se `{a,b,c}` já é invariante, a união
    /// `{a,b,c,d,e,f}` é redundante e pagar duas definições no MDL não se
    /// justifica. `discover_invariants` devolve em ordem crescente de termos,
    /// então a filtragem é uma passada.
    pub fn learn(witnesses: &[Vec<i8>], max_terms: usize) -> Self {
        let support = witnesses.len() as u32;
        // Split de validação dentro do treino: descobre na primeira parte e
        // mantém só o que também vale na segunda. Invariante coincidente (que
        // só existe nos testemunhos vistos) não vira macro.
        let split = if witnesses.len() >= 4 {
            witnesses.len() * 2 / 3
        } else {
            witnesses.len()
        };
        let (fit, check) = witnesses.split_at(split);
        let kept: Vec<LinearInvariant> = discover_invariants(fit, max_terms)
            .into_iter()
            .filter(|inv| {
                check.iter().all(|w| {
                    let sum: i64 = inv
                        .terms
                        .iter()
                        .map(|&(v, c)| {
                            if w.get(v).copied().unwrap_or(1) > 0 {
                                c
                            } else {
                                0
                            }
                        })
                        .sum();
                    sum == inv.rhs
                })
            })
            .collect();
        let laws = kept
            .into_iter()
            .map(|invariant| MacroLaw { invariant, support })
            .collect();
        Self { laws }
    }

    /// Descarta invariantes que contêm outro já mantido (redundância de MDL).
    ///
    /// Roda **depois** da verificação: um par coincidente não pode eliminar a
    /// tripla verdadeira que o contém.
    pub fn minimize(&mut self) {
        let support = self.laws_support();
        let mut kept: Vec<LinearInvariant> = Vec::new();
        for inv in self.laws.drain(..).map(|l| l.invariant) {
            let redundant = kept.iter().any(|o| {
                o.terms.len() < inv.terms.len()
                    && o.terms
                        .iter()
                        .all(|(v, _)| inv.terms.iter().any(|(u, _)| u == v))
            });
            if !redundant {
                kept.push(inv);
            }
        }
        self.laws = kept
            .into_iter()
            .map(|invariant| MacroLaw { invariant, support })
            .collect();
    }

    fn laws_support(&self) -> u32 {
        self.laws.iter().map(|l| l.support).max().unwrap_or(0)
    }

    /// Macros correntes.
    pub fn laws(&self) -> &[MacroLaw] {
        &self.laws
    }

    /// Número de macros.
    pub fn len(&self) -> usize {
        self.laws.len()
    }

    /// Biblioteca vazia?
    pub fn is_empty(&self) -> bool {
        self.laws.is_empty()
    }

    /// Termos somados em todas as macros.
    pub fn terms(&self) -> u32 {
        self.laws
            .iter()
            .map(|l| l.invariant.terms.len() as u32)
            .sum()
    }

    /// Bits da descrição (sem usos).
    pub fn definition_bits(&self) -> f64 {
        MACRO_HEADER_BITS
            + self.laws.len() as f64 * MACRO_DEF_BITS
            + f64::from(self.terms()) * MACRO_TERM_BITS
    }

    /// Mantém só macros implicadas por **todas** as instâncias dadas.
    ///
    /// Testemunho sozinho engana: o DPLL determinístico devolve sempre a mesma
    /// solução, e padrões acidentais dela parecem invariantes. A verificação
    /// por instância (`F ∧ ¬inv` UNSAT) é o crivo sound.
    pub fn retain_verified(&mut self, instances: &[Vec<Clause3>], n: usize, node_cap: usize) {
        self.laws.retain(|l| {
            instances
                .iter()
                .all(|q| invariant_verified_on(&l.invariant, q, n, node_cap))
        });
    }

    /// Macros verificadas **nesta** instância (`F ⇒ inv` por enumeração sound).
    pub fn verified_on(
        &self,
        clauses: &[Clause3],
        n: usize,
        node_cap: usize,
    ) -> Vec<LinearInvariant> {
        self.laws
            .iter()
            .map(|l| &l.invariant)
            .filter(|inv| invariant_verified_on(inv, clauses, n, node_cap))
            .cloned()
            .collect()
    }

    /// Compõe pares de macros em classes **distintas** do e-graph e mantém só
    /// as diferenças verificadas em todas as instâncias dadas.
    ///
    /// O e-graph é o crivo de equivalência: pares na mesma classe são a mesma
    /// restrição (não geram candidato) e as derivadas são deduplicadas por
    /// classe. Devolve quantas foram acrescentadas.
    pub fn compose_verified(
        &mut self,
        instances: &[Vec<Clause3>],
        n: usize,
        node_cap: usize,
        max_new: usize,
    ) -> usize {
        use crate::quasi_qi::egraph::{EGraph, Expr};

        fn expr_of(inv: &LinearInvariant) -> Expr {
            let mut sum: Option<Expr> = None;
            for &(v, c) in &inv.terms {
                let term = Expr::Mul(
                    Box::new(Expr::Atom(c.unsigned_abs() as u16)),
                    Box::new(Expr::Atom(v as u16)),
                );
                sum = Some(match sum {
                    None => term,
                    Some(acc) => Expr::Add(Box::new(acc), Box::new(term)),
                });
            }
            sum.unwrap_or(Expr::Atom(0))
        }

        let base: Vec<LinearInvariant> = self.laws.iter().map(|l| l.invariant.clone()).collect();
        if base.len() < 2 {
            return 0;
        }
        let support = self.laws_support();
        let mut eg = EGraph::new();
        let roots: Vec<usize> = base.iter().map(|inv| eg.add_expr(&expr_of(inv))).collect();
        eg.saturate(1_000);

        let mut candidates: Vec<LinearInvariant> = Vec::new();
        for i in 0..base.len() {
            for j in (i + 1)..base.len() {
                if eg.find(roots[i]) == eg.find(roots[j]) {
                    continue;
                }
                let mut merged: Vec<(usize, i64)> = Vec::new();
                for (v, c) in base[i]
                    .terms
                    .iter()
                    .map(|(v, c)| (*v, *c))
                    .chain(base[j].terms.iter().map(|(v, c)| (*v, -c)))
                {
                    match merged.iter_mut().find(|(u, _)| *u == v) {
                        Some((_, acc)) => *acc += c,
                        None => merged.push((v, c)),
                    }
                }
                merged.retain(|(_, c)| *c != 0);
                merged.sort_unstable();
                if merged.is_empty() {
                    continue;
                }
                let inv = LinearInvariant {
                    terms: merged,
                    rhs: base[i].rhs - base[j].rhs,
                };
                if base.iter().chain(candidates.iter()).any(|o| *o == inv) {
                    continue;
                }
                if instances
                    .iter()
                    .all(|q| invariant_verified_on(&inv, q, n, node_cap))
                {
                    candidates.push(inv);
                }
            }
        }

        // Dedupe por equivalência no e-graph.
        let cand_roots: Vec<usize> = candidates
            .iter()
            .map(|inv| eg.add_expr(&expr_of(inv)))
            .collect();
        eg.saturate(2_000);
        let mut seen: Vec<usize> = Vec::new();
        let mut added = 0usize;
        for (inv, root) in candidates.iter().zip(&cand_roots) {
            if added >= max_new {
                break;
            }
            let class = eg.find(*root);
            if seen.contains(&class) {
                continue;
            }
            seen.push(class);
            self.laws.push(MacroLaw {
                invariant: inv.clone(),
                support,
            });
            added += 1;
        }
        added
    }
}

/// Resultado da medição de uma biblioteca num currículo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MacroReport {
    /// Macros na biblioteca.
    pub macros: usize,
    /// Termos somados.
    pub terms: usize,
    /// Aplicações verificadas.
    pub verified: usize,
    /// Nós sem a biblioteca.
    pub nodes_before: usize,
    /// Nós com a biblioteca.
    pub nodes_after: usize,
    /// Resolvidas sem a biblioteca.
    pub solved_before: usize,
    /// Resolvidas com a biblioteca.
    pub solved_after: usize,
    /// Respostas inconsistentes (tem de ser 0).
    pub unsound: usize,
    /// Metrologia MDL.
    pub candidate: MacroCandidate,
    /// O MDL aceitou?
    pub accepted: bool,
}

fn witness_of(q: &[Clause3], n: usize, node_cap: usize) -> Option<Vec<i8>> {
    let (r, w, _) = Dpll::new(q, n, node_cap).solve();
    if r == Search::Sat {
        Some(w)
    } else {
        None
    }
}

/// Aprende macro-invariantes na partição de treino e mede na held-out.
pub fn measure_macro_library(
    instances: &[Vec<Clause3>],
    n: usize,
    train: usize,
    node_cap: usize,
    max_terms: usize,
) -> MacroReport {
    assert!(train < instances.len(), "precisa de treino e held-out");
    let witnesses: Vec<Vec<i8>> = instances[..train]
        .iter()
        .filter_map(|q| witness_of(q, n, node_cap))
        .collect();
    let mut lib = MacroLibrary::learn(&witnesses, max_terms);
    lib.retain_verified(&instances[..train], n, node_cap);
    lib.minimize();

    let mut rep = MacroReport {
        macros: lib.len(),
        terms: lib.terms() as usize,
        verified: 0,
        nodes_before: 0,
        nodes_after: 0,
        solved_before: 0,
        solved_after: 0,
        unsound: 0,
        candidate: MacroCandidate {
            held_out_err: 0.0,
            macros: lib.len() as u32,
            terms: lib.terms(),
            uses: 0,
            term_uses: 0,
            residual: 1.0,
            samples: train as u32,
        },
        accepted: false,
    };

    for q in &instances[train..] {
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.nodes_before += n0;
        rep.solved_before += usize::from(r0 == Search::Sat);

        let verified = lib.verified_on(q, n, node_cap);
        rep.verified += verified.len();
        rep.candidate.uses += verified.len() as u32;
        rep.candidate.term_uses += verified
            .iter()
            .map(|inv| inv.terms.len() as u32)
            .sum::<u32>();
        let (r1, w1, n1) = Dpll::new(q, n, node_cap).with_invariants(&verified).solve();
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

    let checks = (lib.len() * (instances.len() - train)).max(1);
    let bad = checks.saturating_sub(rep.verified);
    rep.candidate.held_out_err = bad as f64 / checks as f64;
    rep.candidate.residual = if rep.nodes_before == 0 {
        1.0
    } else {
        (rep.nodes_after as f64 / rep.nodes_before as f64).clamp(0.0, 1.0)
    };
    rep.accepted = rep.candidate.accept().is_ok();
    rep
}

/// Nós de DPLL somados aplicando a biblioteca a cada instância.
pub fn search_nodes_with(
    lib: &MacroLibrary,
    instances: &[Vec<Clause3>],
    n: usize,
    node_cap: usize,
) -> usize {
    instances
        .iter()
        .map(|q| {
            let verified = lib.verified_on(q, n, node_cap);
            Dpll::new(q, n, node_cap)
                .with_invariants(&verified)
                .solve()
                .2
        })
        .sum()
}

/// Ordem de ramificação guiada pelas macros: variável em mais invariantes primeiro.
pub fn branching_order(lib: &MacroLibrary, n: usize) -> Vec<usize> {
    let mut count = vec![0u32; n];
    for law in &lib.laws {
        for &(v, _) in &law.invariant.terms {
            if v < n {
                count[v] += 1;
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&v| (std::cmp::Reverse(count[v]), v));
    order
}

/// Nós de DPLL com a ordem guiada pelas macros.
pub fn search_nodes_with_order(
    lib: &MacroLibrary,
    instances: &[Vec<Clause3>],
    n: usize,
    node_cap: usize,
) -> usize {
    let order = branching_order(lib, n);
    instances
        .iter()
        .map(|q| {
            let verified = lib.verified_on(q, n, node_cap);
            Dpll::new(q, n, node_cap)
                .with_invariants(&verified)
                .with_order(&order)
                .solve()
                .2
        })
        .sum()
}

/// Comparação entre ordem natural e ordem guiada pelas macros.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BranchReport {
    /// Nós com a ordem natural.
    pub nodes_default: usize,
    /// Nós com a ordem das macros.
    pub nodes_macro_order: usize,
}

/// Mede as duas ordens na mesma família.
pub fn measure_branching(
    lib: &MacroLibrary,
    instances: &[Vec<Clause3>],
    n: usize,
    node_cap: usize,
) -> BranchReport {
    BranchReport {
        nodes_default: search_nodes_with(lib, instances, n, node_cap),
        nodes_macro_order: search_nodes_with_order(lib, instances, n, node_cap),
    }
}

fn uf_find(parent: &mut [usize], x: usize) -> usize {
    let mut r = x;
    while parent[r] != r {
        r = parent[r];
    }
    let mut c = x;
    while parent[c] != r {
        let next = parent[c];
        parent[c] = r;
        c = next;
    }
    r
}

fn uf_union(parent: &mut [usize], a: usize, b: usize) {
    let (ra, rb) = (uf_find(parent, a), uf_find(parent, b));
    if ra != rb {
        parent[rb] = ra;
    }
}

/// Componentes de variáveis ligados por cláusulas **e** macros.
pub fn variable_components(
    clauses: &[Clause3],
    lib: &MacroLibrary,
    n: usize,
) -> (Vec<usize>, usize) {
    let mut parent: Vec<usize> = (0..n).collect();
    for c in clauses {
        let (v0, _) = c.lit(0);
        for k in 1..c.len() {
            let (v, _) = c.lit(k);
            uf_union(&mut parent, v0, v);
        }
    }
    for law in lib.laws() {
        if let Some(&(v0, _)) = law.invariant.terms.first() {
            for &(v, _) in &law.invariant.terms[1..] {
                uf_union(&mut parent, v0, v);
            }
        }
    }
    let mut root_to_id = vec![usize::MAX; n];
    let mut comp = vec![0usize; n];
    let mut count = 0usize;
    for v in 0..n {
        let r = uf_find(&mut parent, v);
        if root_to_id[r] == usize::MAX {
            root_to_id[r] = count;
            count += 1;
        }
        comp[v] = root_to_id[r];
    }
    (comp, count)
}

fn project_component(
    clauses: &[Clause3],
    id: usize,
    comp_of: &[usize],
    n: usize,
) -> (Vec<Clause3>, usize) {
    let vars: Vec<usize> = (0..n).filter(|&v| comp_of[v] == id).collect();
    let mut map = vec![usize::MAX; n];
    for (new, &old) in vars.iter().enumerate() {
        map[old] = new;
    }
    let out = clauses
        .iter()
        .filter(|c| comp_of[c.lit(0).0] == id)
        .map(|c| {
            let lits: Vec<(usize, i8)> = (0..c.len())
                .map(|k| (map[c.lit(k).0], c.lit(k).1))
                .collect();
            match lits.as_slice() {
                [(a, sa)] => Clause3::new2(*a, *sa, *a, *sa),
                [(a, sa), (b, sb)] => Clause3::new2(*a, *sa, *b, *sb),
                _ => Clause3::new3(
                    lits[0].0, lits[0].1, lits[1].0, lits[1].1, lits[2].0, lits[2].1,
                ),
            }
        })
        .collect();
    (out, vars.len())
}

/// Placar da decomposição por componentes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ComponentReport {
    /// Instâncias.
    pub instances: usize,
    /// Maior número de componentes vista.
    pub max_components: usize,
    /// Nós resolvendo a fórmula inteira.
    pub nodes_whole: usize,
    /// Nós resolvendo componente a componente.
    pub nodes_split: usize,
    /// Resolvidas (SAT) inteira.
    pub solved_whole: usize,
    /// Resolvidas (SAT) por partes.
    pub solved_split: usize,
    /// Divergências (tem de ser 0).
    pub unsound: usize,
}

impl ComponentReport {
    /// Redução de nós (`0` se não houve).
    pub fn reduction(&self) -> f64 {
        if self.nodes_whole == 0 {
            0.0
        } else {
            1.0 - self.nodes_split as f64 / self.nodes_whole as f64
        }
    }
}

/// Mede a decomposição por componentes contra resolver a fórmula inteira.
pub fn measure_components(
    lib: &MacroLibrary,
    instances: &[Vec<Clause3>],
    n: usize,
    node_cap: usize,
) -> ComponentReport {
    let mut rep = ComponentReport::default();
    for q in instances {
        rep.instances += 1;
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.nodes_whole += n0;
        rep.solved_whole += usize::from(r0 == Search::Sat);

        let (comp_of, k) = variable_components(q, lib, n);
        rep.max_components = rep.max_components.max(k);
        let mut total = 0usize;
        let mut r1 = Search::Sat;
        // Curto-circuito: componente UNSAT/Unknown encerra o resto (o todo
        // também pararia), então somar todas as componentes seria injusto.
        for id in 0..k {
            let (proj, kk) = project_component(q, id, &comp_of, n);
            if kk == 0 {
                continue;
            }
            let (r, _, nodes) = Dpll::new(&proj, kk, node_cap).solve();
            total += nodes;
            if r != Search::Sat {
                r1 = r;
                break;
            }
        }
        rep.nodes_split += total;
        rep.solved_split += usize::from(r1 == Search::Sat);
        if (r0 == Search::Sat && r1 == Search::Unsat) || (r0 == Search::Unsat && r1 == Search::Sat)
        {
            rep.unsound += 1;
        }
    }
    rep
}

/// Resultado da eliminação de uma variável por resolução.
#[derive(Clone, Debug, PartialEq)]
pub enum ElimResult {
    /// Fórmula reduzida (equisatisfatível).
    Clauses(Vec<Clause3>),
    /// Resolvente vazio: a fórmula é UNSAT.
    Unsat,
    /// Passaria do teto de cláusulas ou de 3 literais.
    TooBig,
}

/// Elimina `v` por resolução (Davis–Putnam), com teto de cláusulas.
pub fn eliminate_var(clauses: &[Clause3], v: usize, cap: usize) -> ElimResult {
    let mut pos = Vec::new();
    let mut neg = Vec::new();
    let mut rest = Vec::new();
    for c in clauses {
        let (mut has_pos, mut has_neg) = (false, false);
        for k in 0..c.len() {
            let (u, s) = c.lit(k);
            if u == v {
                if s > 0 {
                    has_pos = true;
                } else {
                    has_neg = true;
                }
            }
        }
        if has_pos && has_neg {
            // tautologia: descartada
        } else if has_pos {
            pos.push(*c);
        } else if has_neg {
            neg.push(*c);
        } else {
            rest.push(*c);
        }
    }
    let mut out = rest;
    for p in &pos {
        for q in &neg {
            let mut lits: Vec<(usize, i8)> = Vec::new();
            let mut taut = false;
            for c in [p, q] {
                for k in 0..c.len() {
                    let (u, s) = c.lit(k);
                    if u == v {
                        continue;
                    }
                    if let Some(&(_, prev)) = lits.iter().find(|&&(w, _)| w == u) {
                        if prev != s {
                            taut = true;
                        }
                    } else {
                        lits.push((u, s));
                    }
                }
            }
            if taut {
                continue;
            }
            let clause = match lits.as_slice() {
                [] => return ElimResult::Unsat,
                [(a, sa)] => Clause3::new2(*a, *sa, *a, *sa),
                [(a, sa), (b, sb)] => Clause3::new2(*a, *sa, *b, *sb),
                [(a, sa), (b, sb), (c, sc)] => Clause3::new3(*a, *sa, *b, *sb, *c, *sc),
                _ => return ElimResult::TooBig,
            };
            if !out.contains(&clause) {
                out.push(clause);
                if out.len() > cap {
                    return ElimResult::TooBig;
                }
            }
        }
    }
    ElimResult::Clauses(out)
}

/// Saída da reescrita por macros.
#[derive(Clone, Debug, PartialEq)]
pub enum RewriteOutcome {
    /// Fórmula reduzida + variáveis eliminadas (com a invariante que as reconstrói).
    Reduced {
        /// Cláusulas restantes.
        clauses: Vec<Clause3>,
        /// `(variável, invariante)` na ordem de eliminação.
        eliminated: Vec<(usize, LinearInvariant)>,
    },
    /// A eliminação provou UNSAT (resolvente vazio).
    ProvedUnsat,
    /// Nada foi eliminado.
    Aborted,
}

/// Reescreve eliminando variáveis de macro (coeficiente ±1), até `max_elim`.
pub fn rewrite_with_macros(
    clauses: &[Clause3],
    lib: &MacroLibrary,
    n: usize,
    max_elim: usize,
    clause_cap: usize,
) -> RewriteOutcome {
    let order = branching_order(lib, n);
    let mut cur = clauses.to_vec();
    let mut eliminated: Vec<(usize, LinearInvariant)> = Vec::new();
    for v in order {
        if eliminated.len() >= max_elim {
            break;
        }
        let Some(inv) = lib
            .laws()
            .iter()
            .map(|l| &l.invariant)
            .find(|inv| inv.terms.iter().any(|&(u, c)| u == v && c.abs() == 1))
            .cloned()
        else {
            continue;
        };
        match eliminate_var(&cur, v, clause_cap) {
            ElimResult::Clauses(next) => {
                cur = next;
                eliminated.push((v, inv));
            }
            ElimResult::Unsat => return RewriteOutcome::ProvedUnsat,
            ElimResult::TooBig => {}
        }
    }
    if eliminated.is_empty() {
        RewriteOutcome::Aborted
    } else {
        RewriteOutcome::Reduced {
            clauses: cur,
            eliminated,
        }
    }
}

fn reconstruct(w: &mut [i8], eliminated: &[(usize, LinearInvariant)]) -> bool {
    for (v, inv) in eliminated.iter().rev() {
        let mut sum = 0i64;
        let mut coef = 0i64;
        for &(u, c) in &inv.terms {
            if u == *v {
                coef = c;
            } else {
                sum += c * i64::from(w.get(u).copied().unwrap_or(1) > 0);
            }
        }
        if coef == 0 {
            return false;
        }
        let rhs = inv.rhs - sum;
        if rhs % coef != 0 {
            return false;
        }
        w[*v] = if rhs / coef == 1 { 1 } else { -1 };
    }
    true
}

/// Placar da reescrita.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RewriteReport {
    /// Instâncias.
    pub instances: usize,
    /// Instâncias efetivamente reescritas.
    pub rewritten: usize,
    /// Variáveis eliminadas no total.
    pub eliminated: usize,
    /// Nós antes.
    pub nodes_before: usize,
    /// Nós depois.
    pub nodes_after: usize,
    /// Resolvidas antes.
    pub solved_before: usize,
    /// Resolvidas depois.
    pub solved_after: usize,
    /// Divergências (tem de ser 0).
    pub unsound: usize,
}

/// Mede a reescrita em cada instância e confere o testemunho reconstruído.
pub fn measure_rewrite(
    lib: &MacroLibrary,
    instances: &[Vec<Clause3>],
    n: usize,
    node_cap: usize,
    max_elim: usize,
) -> RewriteReport {
    let mut rep = RewriteReport::default();
    for q in instances {
        rep.instances += 1;
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.nodes_before += n0;
        rep.solved_before += usize::from(r0 == Search::Sat);
        let outcome = rewrite_with_macros(q, lib, n, max_elim, q.len() * 2);
        let (r1, n1) = match outcome {
            RewriteOutcome::ProvedUnsat => (Search::Unsat, 0),
            RewriteOutcome::Aborted => (r0, n0),
            RewriteOutcome::Reduced {
                clauses,
                eliminated,
            } => {
                rep.rewritten += 1;
                rep.eliminated += eliminated.len();
                let (r1, mut w1, n1) = Dpll::new(&clauses, n, node_cap).solve();
                if r1 == Search::Sat {
                    if !reconstruct(&mut w1, &eliminated) || !satisfies(q, &w1) {
                        rep.unsound += 1;
                    }
                }
                (r1, n1)
            }
        };
        rep.nodes_after += n1;
        rep.solved_after += usize::from(r1 == Search::Sat);
        if (r0 == Search::Sat && r1 == Search::Unsat) || (r0 == Search::Unsat && r1 == Search::Sat)
        {
            rep.unsound += 1;
        }
    }
    rep
}

/// Resultado da seleção por custo de busca.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchSelection {
    /// Macros candidatas.
    pub candidates: usize,
    /// Macros escolhidas.
    pub selected: usize,
    /// Nós sem nenhuma macro.
    pub nodes_before: usize,
    /// Nós com as escolhidas.
    pub nodes_after: usize,
}

/// Seleciona gananciosamente as macros que mais reduzem nós em validação.
///
/// É a alternativa medida por Cuculich (2026): seleção por **custo de busca**
/// em vez de compressão. Uma macro que não reduz nó não entra, por melhor que
/// seja o MDL dela.
pub fn select_by_search_cost(
    lib: &MacroLibrary,
    instances: &[Vec<Clause3>],
    n: usize,
    node_cap: usize,
    max_macros: usize,
) -> (MacroLibrary, SearchSelection) {
    let baseline = search_nodes_with(&MacroLibrary::new(), instances, n, node_cap);
    let mut chosen: Vec<MacroLaw> = Vec::new();
    let mut current = baseline;
    while chosen.len() < max_macros {
        let mut best: Option<(usize, usize)> = None; // (nós, índice)
        for (i, law) in lib.laws().iter().enumerate() {
            if chosen.iter().any(|s| s.invariant == law.invariant) {
                continue;
            }
            let mut trial = MacroLibrary {
                laws: chosen.clone(),
            };
            trial.laws.push(law.clone());
            let nodes = search_nodes_with(&trial, instances, n, node_cap);
            let better = match best {
                None => true,
                Some((bn, _)) => nodes < bn,
            };
            if nodes < current && better {
                best = Some((nodes, i));
            }
        }
        match best {
            Some((nodes, i)) => {
                chosen.push(lib.laws()[i].clone());
                current = nodes;
            }
            None => break,
        }
    }
    (
        MacroLibrary {
            laws: chosen.clone(),
        },
        SearchSelection {
            candidates: lib.len(),
            selected: chosen.len(),
            nodes_before: baseline,
            nodes_after: current,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(v: usize, s: i8) -> Clause3 {
        Clause3::new2(v, s, v, s)
    }

    fn rng(seed: u64) -> impl FnMut() -> u64 {
        let mut x = seed | 1;
        move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        }
    }

    #[test]
    fn composicao_por_equivalencia_mede_busca() {
        let n = 12;
        let cap = 20_000;
        let family = planted_family(n, 60, 16, 0xC0DE);
        let (train, held) = family.split_at(8);
        let witnesses: Vec<Vec<i8>> = train
            .iter()
            .filter_map(|q| {
                let (_, w, _) = Dpll::new(q, n, cap).solve();
                if satisfies(q, &w) {
                    Some(w)
                } else {
                    None
                }
            })
            .collect();
        let mut lib = MacroLibrary::learn(&witnesses, 4);
        lib.minimize();
        let base_len = lib.len();
        let nodes = |l: &MacroLibrary| -> usize {
            held.iter()
                .map(|q| {
                    let invs = l.verified_on(q, n, cap);
                    Dpll::new(q, n, cap).with_invariants(&invs).solve().2
                })
                .sum()
        };
        let nodes_base = nodes(&lib);
        let added = lib.compose_verified(train, n, cap, 32);
        let nodes_composed = nodes(&lib);
        // Soundness da COMPOSIÇÃO: toda lei nova é implicada pelo treino.
        for law in &lib.laws()[base_len..] {
            assert!(train
                .iter()
                .all(|q| invariant_verified_on(&law.invariant, q, n, cap)));
        }
        let reduction = 1.0 - nodes_composed as f64 / nodes_base.max(1) as f64;
        println!(
            "composicao: base {base_len} leis / {nodes_base} nos · composta {} leis (+{added}) / {nodes_composed} nos · reducao {:.1}%",
            lib.len(),
            reduction * 100.0
        );
        let verdict = if added > 0 && reduction >= 0.30 {
            "GO"
        } else {
            "NO-GO"
        };
        println!("veredito P3 busca: {verdict}");
        // Gate: trava o medido; se virar ganho, atualize aqui e no documento.
        assert_eq!(
            verdict, "NO-GO",
            "P3 busca mudou de veredito: reveja o gate"
        );
    }

    /// Família em que todo testemunho tem `x0=1` e `x1=0` (invariante x0+x1=1).
    fn planted_family(n: usize, m: usize, count: usize, seed: u64) -> Vec<Vec<Clause3>> {
        let star: Vec<i8> = (0..n)
            .map(|v| match v {
                0 => 1,
                1 => -1,
                _ => {
                    if v % 2 == 0 {
                        1
                    } else {
                        -1
                    }
                }
            })
            .collect();
        let mut next = rng(seed);
        (0..count)
            .map(|_| {
                let mut q = vec![unit(0, 1), unit(1, -1)];
                while q.len() < m {
                    let a = (next() as usize) % n;
                    let b = (next() as usize) % n;
                    let c = (next() as usize) % n;
                    let sa = if next() & 1 == 1 { 1 } else { -1 };
                    let sb = if next() & 1 == 1 { 1 } else { -1 };
                    let sc = if next() & 1 == 1 { 1 } else { -1 };
                    let clause = Clause3::new3(a, sa, b, sb, c, sc);
                    if clause.satisfied(&star) {
                        q.push(clause);
                    }
                }
                q
            })
            .collect()
    }

    #[test]
    fn aprende_invariante_recorrente() {
        let fam = planted_family(8, 20, 6, 0xA11CE);
        let witnesses: Vec<Vec<i8>> = fam
            .iter()
            .map(|q| witness_of(q, 8, 20_000).expect("família SAT"))
            .collect();
        let lib = MacroLibrary::learn(&witnesses, 2);
        assert!(
            lib.laws()
                .iter()
                .any(|l| l.invariant.terms.contains(&(0, 1))
                    && l.invariant.terms.contains(&(1, 1))),
            "x0+x1=1 tem de ser descoberto"
        );
    }

    #[test]
    fn sem_recorrencia_biblioteca_nao_inventa() {
        let witnesses = vec![vec![1i8, -1, 1, -1], vec![-1, 1, -1, 1]];
        let lib = MacroLibrary::learn(&witnesses, 2);
        // Nenhum invariante pode valer para os dois testemunhos opostos.
        for law in lib.laws() {
            assert_eq!(law.support, 2);
        }
        assert!(lib.terms() <= 8);
    }

    #[test]
    fn mdl_aceita_com_muitos_usos_e_recusa_com_poucos() {
        let base = MacroCandidate {
            held_out_err: 0.0,
            macros: 1,
            terms: 2,
            uses: 100,
            term_uses: 200,
            residual: 0.5,
            samples: 10,
        };
        assert_eq!(base.accept(), Ok(()));
        let few = MacroCandidate {
            term_uses: 4,
            ..base
        };
        assert_eq!(few.accept(), Err(MacroReject::Mdl));
    }

    #[test]
    fn held_out_acima_do_teto_recusa() {
        let c = MacroCandidate {
            held_out_err: MACRO_HELD_OUT_MAX_ERR,
            macros: 1,
            terms: 2,
            uses: 100,
            term_uses: 200,
            residual: 0.5,
            samples: 10,
        };
        assert_eq!(c.accept(), Err(MacroReject::HeldOut));
    }

    #[test]
    fn entrada_nao_finita_recusa() {
        let c = MacroCandidate {
            held_out_err: f64::NAN,
            macros: 1,
            terms: 2,
            uses: 100,
            term_uses: 200,
            residual: 0.5,
            samples: 10,
        };
        assert_eq!(c.accept(), Err(MacroReject::NonFinite));
    }

    #[test]
    fn mede_familia_plantada_sem_resposta_inconsistente() {
        let fam = planted_family(8, 24, 12, 0xB0B);
        let rep = measure_macro_library(&fam, 8, 6, 20_000, 2);
        assert!(rep.macros > 0, "deve aprender ao menos uma macro");
        assert_eq!(rep.unsound, 0, "invariante verificado não pode ser unsound");
        assert!(rep.verified > 0, "a macro deve verificar na held-out");
    }

    #[test]
    fn verificacao_por_instancia_rejeita_nao_implicado() {
        // A instância força x0=1 e x1=-1; x0+x1=1 vale, x0+x2=1 não é implicado.
        let q = [unit(0, 1), unit(1, -1), Clause3::new2(2, 1, 2, -1)];
        let good = LinearInvariant {
            terms: vec![(0, 1), (1, 1)],
            rhs: 1,
        };
        let bad = LinearInvariant {
            terms: vec![(0, 1), (2, 1)],
            rhs: 1,
        };
        assert!(invariant_verified_on(&good, &q, 3, 20_000));
        assert!(!invariant_verified_on(&bad, &q, 3, 20_000));
    }

    /// Cada grupo de 3 tem exatamente uma variável verdadeira.
    fn exactly_one_family(groups: usize, count: usize, seed: u64) -> Vec<Vec<Clause3>> {
        let n = groups * 3;
        let star: Vec<i8> = (0..n).map(|v| if v % 3 == 0 { 1 } else { -1 }).collect();
        let mut next = rng(seed);
        (0..count)
            .map(|_| {
                let mut q = Vec::new();
                for g in 0..groups {
                    let (a, b, c) = (3 * g, 3 * g + 1, 3 * g + 2);
                    q.push(Clause3::new3(a, 1, b, 1, c, 1));
                    q.push(Clause3::new2(a, -1, b, -1));
                    q.push(Clause3::new2(a, -1, c, -1));
                    q.push(Clause3::new2(b, -1, c, -1));
                }
                for _ in 0..groups * 4 {
                    let a = (next() as usize) % n;
                    let b = (next() as usize) % n;
                    let c = (next() as usize) % n;
                    let sa = if next() & 1 == 1 { 1 } else { -1 };
                    let sb = if next() & 1 == 1 { 1 } else { -1 };
                    let sc = if next() & 1 == 1 { 1 } else { -1 };
                    let clause = Clause3::new3(a, sa, b, sb, c, sc);
                    if clause.satisfied(&star) {
                        q.push(clause);
                    }
                }
                q
            })
            .collect()
    }

    fn sat(clauses: &[Clause3], n: usize) -> bool {
        (0..1u32 << n).any(|mask| {
            let s: Vec<i8> = (0..n)
                .map(|v| if mask >> v & 1 == 1 { 1 } else { -1 })
                .collect();
            clauses.iter().all(|c| c.satisfied(&s))
        })
    }

    #[test]
    fn eliminacao_preserva_satisfatibilidade() {
        let q = [
            Clause3::new2(0, 1, 1, 1),
            Clause3::new2(0, -1, 1, 1),
            Clause3::new2(0, 1, 1, -1),
        ];
        let before = sat(&q, 2);
        match eliminate_var(&q, 0, 100) {
            ElimResult::Clauses(r) => assert_eq!(sat(&r, 2), before),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn eliminacao_em_cadeia_prova_unsat() {
        let q = [
            Clause3::new2(0, 1, 0, 1),
            Clause3::new2(0, -1, 1, 1),
            Clause3::new2(1, -1, 1, -1),
        ];
        let r1 = match eliminate_var(&q, 0, 100) {
            ElimResult::Clauses(r) => r,
            other => panic!("{other:?}"),
        };
        assert_eq!(eliminate_var(&r1, 1, 100), ElimResult::Unsat);
    }

    #[test]
    fn reescrita_por_macro_e_sound_e_medida() {
        let fam = exactly_one_family(4, 60, 0xCAFE);
        let witnesses: Vec<Vec<i8>> = fam[..30]
            .iter()
            .filter_map(|q| {
                let (r, w, _) = Dpll::new(q, 12, 20_000).solve();
                (r == Search::Sat).then_some(w)
            })
            .collect();
        let mut lib = MacroLibrary::learn(&witnesses, 3);
        lib.retain_verified(&fam[..30], 12, 20_000);
        lib.minimize();
        let rep = measure_rewrite(&lib, &fam[30..], 12, 20_000, 4);
        println!("rewrite: {rep:?}");
        assert_eq!(rep.unsound, 0, "reescrita tem de preservar a resposta");
        assert!(rep.rewritten > 0);
        assert!(rep.eliminated > 0);
        // Direção não é afirmada: nesta família a eliminação AUMENTOU os nós
        // (130 -> 249). O número fica no relatório, não vira gate.
    }

    fn block_family(blocks: usize, count: usize, seed: u64) -> Vec<Vec<Clause3>> {
        let mut next = rng(seed);
        (0..count)
            .map(|_| {
                let mut q = Vec::new();
                for g in 0..blocks {
                    let (a, b, c) = (3 * g, 3 * g + 1, 3 * g + 2);
                    q.push(Clause3::new3(a, 1, b, 1, c, 1));
                    q.push(Clause3::new2(a, -1, b, -1));
                    q.push(Clause3::new2(a, -1, c, -1));
                    q.push(Clause3::new2(b, -1, c, -1));
                    for _ in 0..6 {
                        let i = 3 * g + (next() as usize) % 3;
                        let j = 3 * g + (next() as usize) % 3;
                        let s1 = if next() & 1 == 1 { 1 } else { -1 };
                        let s2 = if next() & 1 == 1 { 1 } else { -1 };
                        q.push(Clause3::new2(i, s1, j, s2));
                    }
                }
                q
            })
            .collect()
    }

    #[test]
    fn decomposicao_e_sound_e_medida() {
        let blocks = 6;
        let n = blocks * 3;
        let fam = block_family(blocks, 20, 0xD1CE);
        let witnesses: Vec<Vec<i8>> = fam[..10]
            .iter()
            .filter_map(|q| {
                let (r, w, _) = Dpll::new(q, n, 20_000).solve();
                (r == Search::Sat).then_some(w)
            })
            .collect();
        let mut lib = MacroLibrary::learn(&witnesses, 3);
        lib.retain_verified(&fam[..10], n, 20_000);
        lib.minimize();
        let rep = measure_components(&lib, &fam[10..], n, 20_000);
        println!("components: {rep:?} redução {:.3}", rep.reduction());
        assert_eq!(rep.unsound, 0);
        assert!(
            rep.max_components >= blocks,
            "componentes {}",
            rep.max_components
        );
        // Direção NÃO afirmada: nesta família o split não bateu o DPLL
        // inteiro (38 vs 40 nós). O número fica registrado, não vira gate.
    }

    #[test]
    fn componentes_respeitam_o_escopo_das_macros() {
        let fam = block_family(4, 4, 9);
        let lib = MacroLibrary::new();
        let (comp, k) = variable_components(&fam[0], &lib, 12);
        assert_eq!(k, 4);
        assert_eq!(comp[0], comp[1]);
        assert_ne!(comp[0], comp[3]);
    }

    #[test]
    fn decomposicao_e_deterministica() {
        let fam = block_family(4, 6, 7);
        let lib = MacroLibrary::new();
        assert_eq!(
            measure_components(&lib, &fam, 12, 20_000),
            measure_components(&lib, &fam, 12, 20_000)
        );
    }

    #[test]
    fn ordem_prioriza_variaveis_frequentes() {
        let lib = MacroLibrary {
            laws: vec![
                MacroLaw {
                    invariant: LinearInvariant {
                        terms: vec![(0, 1), (1, 1)],
                        rhs: 1,
                    },
                    support: 1,
                },
                MacroLaw {
                    invariant: LinearInvariant {
                        terms: vec![(0, 1), (2, 1)],
                        rhs: 1,
                    },
                    support: 1,
                },
            ],
        };
        let order = branching_order(&lib, 4);
        assert_eq!(order[0], 0, "variável em mais macros vem primeiro");
        assert_eq!(order.len(), 4);
    }

    #[test]
    fn ordem_guiada_nao_aumenta_nos() {
        let fam = exactly_one_family(4, 60, 0x11);
        let witnesses: Vec<Vec<i8>> = fam[..30]
            .iter()
            .filter_map(|q| {
                let (r, w, _) = Dpll::new(q, 12, 20_000).solve();
                (r == Search::Sat).then_some(w)
            })
            .collect();
        let mut lib = MacroLibrary::learn(&witnesses, 3);
        lib.retain_verified(&fam[..30], 12, 20_000);
        lib.minimize();
        let rep = measure_branching(&lib, &fam[30..], 12, 20_000);
        assert!(rep.nodes_macro_order <= rep.nodes_default);
        println!("branching: {rep:?}");
    }

    #[test]
    fn ordem_e_deterministica() {
        let lib = MacroLibrary {
            laws: vec![MacroLaw {
                invariant: LinearInvariant {
                    terms: vec![(1, 1), (0, 1)],
                    rhs: 1,
                },
                support: 1,
            }],
        };
        assert_eq!(branching_order(&lib, 3), branching_order(&lib, 3));
    }

    #[test]
    fn selecao_por_busca_descarta_macro_sem_ganho() {
        let fam = exactly_one_family(4, 60, 0xBB);
        let witnesses: Vec<Vec<i8>> = fam[..30]
            .iter()
            .filter_map(|q| {
                let (r, w, _) = Dpll::new(q, 12, 20_000).solve();
                (r == Search::Sat).then_some(w)
            })
            .collect();
        let mut lib = MacroLibrary::learn(&witnesses, 3);
        lib.retain_verified(&fam[..30], 12, 20_000);
        lib.minimize();
        let (sel, rep) = select_by_search_cost(&lib, &fam[30..], 12, 20_000, 10);
        assert!(rep.selected <= rep.candidates);
        assert!(rep.nodes_after <= rep.nodes_before);
        assert_eq!(sel.len(), rep.selected);
        // Nesta família o invariante não vai além das cláusulas: nada é selecionado.
        assert_eq!(rep.nodes_after, rep.nodes_before);
        assert_eq!(rep.selected, 0);
    }

    #[test]
    fn familia_estrutural_passa_com_mdl_corrigido() {
        let groups = 4;
        let n = groups * 3;
        // Mais testemunhos de treino: invariantes coincidentes somem.
        let fam = exactly_one_family(groups, 100, 0xAAAA);
        let rep = measure_macro_library(&fam, n, 50, 20_000, 3);
        assert_eq!(rep.unsound, 0, "invariante alterou a resposta");
        assert!(rep.verified > 0, "nenhum invariante verificado");
        // Poda é medida, não assumida: o invariante linear pode não ir além
        // da propagação de unidades que as próprias cláusulas já dão.
        assert!(rep.nodes_after <= rep.nodes_before);
        println!("familia estrutural: {rep:?}");
        assert!(rep.accepted, "MDL corrigido recusou: {:?}", rep.candidate);
    }

    #[test]
    fn yoked_permutado_nao_verifica() {
        let fam = planted_family(8, 24, 8, 0xC0FFEE);
        let witnesses: Vec<Vec<i8>> = fam
            .iter()
            .map(|q| witness_of(q, 8, 20_000).expect("família SAT"))
            .collect();
        let lib = MacroLibrary::learn(&witnesses, 2);
        let q = &fam[0];
        let real = lib.verified_on(q, 8, 20_000).len();
        // Mesmo número de macros, termos permutados: conhecimento irrelevante.
        let yoked = MacroLibrary {
            laws: lib
                .laws()
                .iter()
                .map(|l| MacroLaw {
                    invariant: LinearInvariant {
                        terms: l
                            .invariant
                            .terms
                            .iter()
                            .map(|&(v, c)| ((v + 3) % 8, c))
                            .collect(),
                        rhs: l.invariant.rhs,
                    },
                    support: l.support,
                })
                .collect(),
        };
        let fake = yoked.verified_on(q, 8, 20_000).len();
        assert!(fake <= real, "yoked não pode verificar mais que o real");
    }
}
