//! P4: política de ramificação aprendida como **ferramenta** (T2).
//!
//! O núcleo não aprende: uma família de heurísticas estruturais é avaliada
//! offline em instâncias de treino, a melhor é escolhida (meta-seleção
//! determinística) e o DPLL continua sendo a autoridade do veredito.
//!
//! Redução honesta do plano: sem dependências de ML no crate, a "política
//! aprendida" é a seleção de uma heurística entre candidatas declaradas, não
//! uma GNN treinada. Se a seleção não reduzir nós, o item é NO-GO.

use crate::agent::abstract_backtrack::{satisfies, Dpll, Search};
use crate::core::logic_pipeline::Clause3;

/// Heurísticas estruturais candidatas, na ordem de desempate declarada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchPolicy {
    /// Ordem natural (índice).
    Natural,
    /// Variáveis com mais ocorrências primeiro.
    MostOccurrences,
    /// Jeroslow–Wang: maior lado (positivo ou negativo) ponderado por `2^-k`.
    JeroslowWang,
    /// Maior produto `pos × neg` (variável mais "disputada").
    MaxProduct,
}

/// Lista declarada; desempate pela ordem aqui.
pub const POLICIES: [BranchPolicy; 4] = [
    BranchPolicy::Natural,
    BranchPolicy::MostOccurrences,
    BranchPolicy::JeroslowWang,
    BranchPolicy::MaxProduct,
];

impl BranchPolicy {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Natural => "natural",
            Self::MostOccurrences => "most_occurrences",
            Self::JeroslowWang => "jeroslow_wang",
            Self::MaxProduct => "max_product",
        }
    }
}

/// Ordem de variáveis proposta pela política (maior escore primeiro).
pub fn order(policy: BranchPolicy, clauses: &[Clause3], n: usize) -> Vec<usize> {
    let mut pos = vec![0.0f64; n];
    let mut neg = vec![0.0f64; n];
    for c in clauses {
        let weight = 2f64.powi(-(c.len() as i32));
        for idx in 0..c.len() {
            let (v, s) = c.lit(idx);
            if v >= n {
                continue;
            }
            if s > 0 {
                pos[v] += weight;
            } else {
                neg[v] += weight;
            }
        }
    }
    let score = |v: usize| -> f64 {
        match policy {
            BranchPolicy::Natural => -(v as f64),
            BranchPolicy::MostOccurrences => (pos[v] + neg[v]) * 1e6 - v as f64,
            BranchPolicy::JeroslowWang => pos[v].max(neg[v]) * 1e6 - v as f64,
            BranchPolicy::MaxProduct => (pos[v] * neg[v]) * 1e6 - v as f64,
        }
    };
    let mut out: Vec<usize> = (0..n).collect();
    out.sort_by(|&a, &b| {
        score(b)
            .partial_cmp(&score(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// Resultado de uma política numa instância.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolicyRun {
    /// Política usada.
    pub policy: BranchPolicy,
    /// Veredito textual (`sat`/`unsat`/`unknown`).
    pub verdict: &'static str,
    /// Testemunho satisfaz a CNF quando SAT.
    pub witness_ok: bool,
    /// Nós visitados.
    pub nodes: usize,
}

fn label(r: Search) -> &'static str {
    match r {
        Search::Sat => "sat",
        Search::Unsat => "unsat",
        Search::Unknown => "unknown",
    }
}

/// Roda a política numa instância (o DPLL certifica).
pub fn run_policy(
    policy: BranchPolicy,
    clauses: &[Clause3],
    n: usize,
    node_cap: usize,
) -> PolicyRun {
    let ord = order(policy, clauses, n);
    let (r, w, nodes) = Dpll::new(clauses, n, node_cap)
        .with_order(&ord)
        .solve();
    PolicyRun {
        policy,
        verdict: label(r),
        witness_ok: r != Search::Sat || satisfies(clauses, &w),
        nodes,
    }
}

/// Escolha da política: menor total de nós no treino (empate pela ordem
/// declarada em [`POLICIES`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    /// Política escolhida.
    pub chosen: BranchPolicy,
    /// Total de nós por política, na ordem declarada.
    pub totals: Vec<(BranchPolicy, usize)>,
}

/// Seleciona a política no treino.
pub fn select_policy(train: &[(Vec<Clause3>, usize)], node_cap: usize) -> Selection {
    let mut totals = Vec::with_capacity(POLICIES.len());
    for policy in POLICIES {
        let total: usize = train
            .iter()
            .map(|(clauses, n)| run_policy(policy, clauses, *n, node_cap).nodes)
            .sum();
        totals.push((policy, total));
    }
    let chosen = totals
        .iter()
        .min_by_key(|(_, nodes)| *nodes)
        .map(|(p, _)| *p)
        .unwrap_or(BranchPolicy::Natural);
    Selection { chosen, totals }
}

/// Relatório pareado em held-out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeldOutReport {
    /// Instâncias medidas.
    pub instances: usize,
    /// Nós com a ordem natural.
    pub nodes_natural: usize,
    /// Nós com a política escolhida.
    pub nodes_chosen: usize,
    /// Respostas inconsistentes (tem de ser 0).
    pub unsound: usize,
    /// Todos os vereditos coincidem com o braço natural.
    pub all_agree: bool,
}

impl HeldOutReport {
    /// Redução relativa de nós (negativa = pior).
    pub fn reduction(&self) -> f64 {
        1.0 - self.nodes_chosen as f64 / self.nodes_natural.max(1) as f64
    }
}

/// Mede a política escolhida contra a ordem natural em held-out.
pub fn evaluate(
    policy: BranchPolicy,
    instances: &[(Vec<Clause3>, usize)],
    node_cap: usize,
) -> HeldOutReport {
    let mut rep = HeldOutReport {
        instances: instances.len(),
        all_agree: true,
        ..Default::default()
    };
    for (clauses, n) in instances {
        let base = run_policy(BranchPolicy::Natural, clauses, *n, node_cap);
        let chosen = run_policy(policy, clauses, *n, node_cap);
        rep.nodes_natural += base.nodes;
        rep.nodes_chosen += chosen.nodes;
        if base.verdict != chosen.verdict {
            rep.all_agree = false;
        }
        if !chosen.witness_ok {
            rep.unsound += 1;
        }
    }
    rep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> (Vec<Clause3>, usize) {
        (
            vec![
                Clause3::new2(0, 1, 1, 1),
                Clause3::new2(0, 1, 1, -1),
                Clause3::new2(0, -1, 1, 1),
            ],
            2,
        )
    }

    #[test]
    fn ordem_e_permutacao_deterministica() {
        let (clauses, n) = tiny();
        for p in POLICIES {
            let o = order(p, &clauses, n);
            assert_eq!(o.len(), n);
            let mut sorted = o.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..n).collect::<Vec<_>>());
            assert_eq!(o, order(p, &clauses, n));
        }
    }

    #[test]
    fn politica_certifica_o_veredito() {
        let (clauses, n) = tiny();
        for p in POLICIES {
            let r = run_policy(p, &clauses, n, 20_000);
            assert_eq!(r.verdict, "sat");
            assert!(r.witness_ok);
            assert!(r.nodes >= 1);
        }
    }

    #[test]
    fn selecao_e_deterministica_e_declara_totais() {
        let (clauses, n) = tiny();
        let train = vec![(clauses, n)];
        let a = select_policy(&train, 20_000);
        let b = select_policy(&train, 20_000);
        assert_eq!(a, b);
        assert_eq!(a.totals.len(), POLICIES.len());
    }
}
