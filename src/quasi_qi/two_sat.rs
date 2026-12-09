//! 2-SAT certificado sobre o resíduo binário de uma instância CNF.
//!
//! O solver do AETHER devolve `Unknown` quando o orçamento estoura; uma
//! instância UNSAT só pode ser declarada com prova. Este módulo dá a prova mais
//! barata que existe para CNF: se todas as cláusulas (ou o subconjunto binário)
//! formam uma 2-SAT insatisfatível, o grafo de implicações tem `x` e `¬x` na
//! mesma componente fortemente conexa e o núcleo UNSAT é extraído por exclusão.
//!
//! O resultado é **sound para UNSAT**: cláusulas mais largas só podem restringir,
//! nunca relaxar; se o resíduo binário já é UNSAT, a fórmula inteira é UNSAT.
//! Para SAT o resultado é completo só quando não há cláusulas mais largas
//! ([`TwoSatStatus::Sat`]); com elas, [`TwoSatStatus::SatResidual`] diz apenas
//! que o resíduo binário é satisfatível.

use crate::core::logic_pipeline::Clause3;

/// O que a análise provou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TwoSatStatus {
    /// Subconjunto binário insatisfatível ⇒ a fórmula inteira é UNSAT.
    Unsat,
    /// Todas as cláusulas são binárias e a fórmula é satisfatível.
    Sat,
    /// O resíduo binário é satisfatível, mas há cláusulas mais largas.
    SatResidual,
}

/// Relatório auditável de uma passada 2-SAT.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwoSatReport {
    /// Prova obtida.
    pub status: TwoSatStatus,
    /// Atribuição que satisfaz o resíduo binário (vazia em UNSAT).
    pub assignment: Vec<i8>,
    /// Índices das cláusulas do núcleo UNSAT (vazio quando SAT).
    pub core: Vec<usize>,
    /// Cláusulas efetivamente binárias (após deduplicação).
    pub binary_clauses: usize,
    /// Cláusulas com mais de duas variáveis distintas (ignoradas).
    pub wide_clauses: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bin {
    index: usize,
    a: usize,
    b: usize,
}

/// Codifica o literal `(var, sign)` como nó do grafo de implicações.
///
/// O bit 0 é 1 para literal positivo; a negação é `node ^ 1`.
#[inline]
fn lit_node(var: usize, sign: i8) -> usize {
    2 * var + usize::from(sign > 0)
}

enum Classified {
    Binary(usize, usize),
    Tautology,
    TooWide,
}

fn classify(c: &Clause3) -> Classified {
    let mut lits: Vec<(usize, i8)> = Vec::new();
    for idx in 0..c.len() {
        let (v, s) = c.lit(idx);
        if let Some(&(_, prev)) = lits.iter().find(|&&(u, _)| u == v) {
            if prev != s {
                return Classified::Tautology;
            }
        } else {
            lits.push((v, s));
            if lits.len() > 2 {
                return Classified::TooWide;
            }
        }
    }
    match lits.as_slice() {
        [] => Classified::Tautology,
        [(v, s)] => Classified::Binary(lit_node(*v, *s), lit_node(*v, *s)),
        [(v, s), (u, t)] => Classified::Binary(lit_node(*v, *s), lit_node(*u, *t)),
        _ => Classified::TooWide,
    }
}

fn collect(clauses: &[Clause3]) -> (Vec<Bin>, usize) {
    let mut bins = Vec::new();
    let mut wide = 0usize;
    for (index, c) in clauses.iter().enumerate() {
        match classify(c) {
            Classified::Binary(a, b) => bins.push(Bin { index, a, b }),
            Classified::Tautology => {}
            Classified::TooWide => wide += 1,
        }
    }
    (bins, wide)
}

fn adjacency(bins: &[Bin], nodes: usize) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let mut adj = vec![Vec::new(); nodes];
    let mut radj = vec![Vec::new(); nodes];
    for bin in bins {
        for (from, to) in [(bin.a ^ 1, bin.b), (bin.b ^ 1, bin.a)] {
            adj[from].push(to);
            radj[to].push(from);
        }
    }
    (adj, radj)
}

fn finish_order(adj: &[Vec<usize>], start: usize, seen: &mut [bool], order: &mut Vec<usize>) {
    let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
    seen[start] = true;
    while let Some((v, next)) = stack.pop() {
        if next < adj[v].len() {
            stack.push((v, next + 1));
            let u = adj[v][next];
            if !seen[u] {
                seen[u] = true;
                stack.push((u, 0));
            }
        } else {
            order.push(v);
        }
    }
}

fn assign_component(radj: &[Vec<usize>], start: usize, comp: &mut [usize], id: usize) {
    let mut stack = vec![start];
    comp[start] = id;
    while let Some(v) = stack.pop() {
        for &u in &radj[v] {
            if comp[u] == usize::MAX {
                comp[u] = id;
                stack.push(u);
            }
        }
    }
}

/// Componentes fortemente conexas em ordem topológica do grafo original.
fn components(adj: &[Vec<usize>], radj: &[Vec<usize>]) -> Vec<usize> {
    let nodes = adj.len();
    let mut seen = vec![false; nodes];
    let mut order = Vec::with_capacity(nodes);
    for s in 0..nodes {
        if !seen[s] {
            finish_order(adj, s, &mut seen, &mut order);
        }
    }
    let mut comp = vec![usize::MAX; nodes];
    let mut id = 0usize;
    for &s in order.iter().rev() {
        if comp[s] == usize::MAX {
            assign_component(radj, s, &mut comp, id);
            id += 1;
        }
    }
    comp
}

/// `true` se o conjunto de cláusulas binárias é UNSAT.
fn is_unsat(bins: &[Bin], n: usize) -> bool {
    let (adj, radj) = adjacency(bins, 2 * n);
    let comp = components(&adj, &radj);
    (0..n).any(|v| comp[2 * v] == comp[2 * v + 1])
}

/// Núcleo UNSAT minimal por exclusão, em índices de cláusula.
fn minimal_core(bins: &[Bin], n: usize) -> Vec<usize> {
    let mut keep: Vec<usize> = (0..bins.len()).collect();
    let mut i = 0usize;
    while i < keep.len() {
        let trial: Vec<Bin> = keep
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != i)
            .map(|(_, &k)| bins[k])
            .collect();
        if is_unsat(&trial, n) {
            keep.remove(i);
        } else {
            i += 1;
        }
    }
    let mut core: Vec<usize> = keep.iter().map(|&k| bins[k].index).collect();
    core.sort_unstable();
    core
}

fn assignment(comp: &[usize], n: usize) -> Vec<i8> {
    (0..n)
        .map(|v| if comp[2 * v + 1] > comp[2 * v] { 1 } else { -1 })
        .collect()
}

/// Analisa `clauses` sobre `n` variáveis.
pub fn solve(clauses: &[Clause3], n: usize) -> TwoSatReport {
    let (bins, wide) = collect(clauses);
    let binary_clauses = bins.len();
    if is_unsat(&bins, n) {
        return TwoSatReport {
            status: TwoSatStatus::Unsat,
            assignment: Vec::new(),
            core: minimal_core(&bins, n),
            binary_clauses,
            wide_clauses: wide,
        };
    }
    let (adj, radj) = adjacency(&bins, 2 * n);
    let comp = components(&adj, &radj);
    TwoSatReport {
        status: if wide == 0 {
            TwoSatStatus::Sat
        } else {
            TwoSatStatus::SatResidual
        },
        assignment: assignment(&comp, n),
        core: Vec::new(),
        binary_clauses,
        wide_clauses: wide,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(v: usize, s: i8) -> Clause3 {
        Clause3::new2(v, s, v, s)
    }

    fn brute_force(clauses: &[Clause3], n: usize) -> bool {
        (0u32..(1u32 << n)).any(|bits| {
            let s: Vec<i8> = (0..n)
                .map(|v| if bits >> v & 1 == 1 { 1 } else { -1 })
                .collect();
            clauses.iter().all(|c| c.satisfied(&s))
        })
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
    fn unidades_contraditorias_provam_unsat() {
        let clauses = [unit(0, 1), unit(0, -1)];
        let r = solve(&clauses, 1);
        assert_eq!(r.status, TwoSatStatus::Unsat);
        assert_eq!(r.core, vec![0, 1]);
    }

    #[test]
    fn cadeia_sat_devolve_atribuicao_valida() {
        // (x∨y) ∧ (¬x∨y) ∧ (x∨¬y)
        let clauses = [
            Clause3::new2(0, 1, 1, 1),
            Clause3::new2(0, -1, 1, 1),
            Clause3::new2(0, 1, 1, -1),
        ];
        let r = solve(&clauses, 2);
        assert_eq!(r.status, TwoSatStatus::Sat);
        assert!(clauses.iter().all(|c| c.satisfied(&r.assignment)));
    }

    #[test]
    fn clausula_larga_impede_claim_de_sat_completo() {
        let clauses = [Clause3::new3(0, 1, 1, 1, 2, 1)];
        let r = solve(&clauses, 3);
        assert_eq!(r.status, TwoSatStatus::SatResidual);
        assert_eq!(r.wide_clauses, 1);
        assert_eq!(r.binary_clauses, 0);
    }

    #[test]
    fn tautologia_nao_entra_no_grafo() {
        let clauses = [Clause3::new2(0, 1, 0, -1)];
        let r = solve(&clauses, 1);
        assert_eq!(r.status, TwoSatStatus::Sat);
        assert_eq!(r.binary_clauses, 0);
    }

    #[test]
    fn concorda_com_forca_bruta_em_instancias_aleatorias() {
        let mut next = rng(0x2_5A7);
        for case in 0..200 {
            let n = 5;
            let m = 8;
            let clauses: Vec<Clause3> = (0..m)
                .map(|_| {
                    let a = (next() as usize) % n;
                    let b = (next() as usize) % n;
                    let sa = if next() & 1 == 1 { 1 } else { -1 };
                    let sb = if next() & 1 == 1 { 1 } else { -1 };
                    Clause3::new2(a, sa, b, sb)
                })
                .collect();
            let r = solve(&clauses, n);
            let bf = brute_force(&clauses, n);
            assert_eq!(
                r.status == TwoSatStatus::Sat,
                bf,
                "caso {case}: 2-SAT divergiu da força bruta"
            );
            if r.status == TwoSatStatus::Sat {
                assert!(clauses.iter().all(|c| c.satisfied(&r.assignment)));
            }
        }
    }

    #[test]
    fn nucleo_e_sound_e_minimal() {
        let clauses = [
            Clause3::new2(0, 1, 1, 1),
            Clause3::new2(0, -1, 1, 1),
            Clause3::new2(0, 1, 1, -1),
            Clause3::new2(0, -1, 1, -1),
            unit(2, 1),
        ];
        let r = solve(&clauses, 3);
        assert_eq!(r.status, TwoSatStatus::Unsat);
        let core: Vec<Clause3> = r.core.iter().map(|&i| clauses[i]).collect();
        assert!(!brute_force(&core, 3), "o núcleo precisa ser UNSAT");
        for drop in 0..core.len() {
            let mut less = core.clone();
            less.remove(drop);
            assert!(
                brute_force(&less, 3),
                "remover a cláusula {drop} do núcleo tem de tornar SAT"
            );
        }
    }

    #[test]
    fn deterministico() {
        let clauses = [
            Clause3::new2(0, 1, 1, -1),
            Clause3::new2(1, 1, 2, -1),
            Clause3::new2(0, -1, 2, 1),
        ];
        assert_eq!(solve(&clauses, 3), solve(&clauses, 3));
    }

    #[test]
    fn n_zero_nao_panica() {
        assert_eq!(solve(&[], 0).status, TwoSatStatus::Sat);
    }
}
