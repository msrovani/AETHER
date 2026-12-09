//! Candidato → verificador determinístico (I4.3).
//!
//! O gerador (oráculo CPU agora, kernel GPU depois) propõe um estado binário;
//! o verificador só o aceita se a fórmula base mais as unidades do palpite for
//! satisfatível e o testemunho **realmente** satisfizer a base. `Unsat` refuta,
//! `Unknown` (teto de nós) não decide e nunca vira aceite.
//!
//! A fonte é intercambiável: o contrato é `base + palpite -> veredito`.

use crate::agent::abstract_backtrack::{satisfies, Dpll, Search};
use crate::core::logic_pipeline::Clause3;

/// Veredito do verificador para um palpite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuessVerdict {
    /// O palpite estende a um modelo; testemunho completo devolvido.
    Certified {
        /// Atribuição que satisfaz a base.
        witness: Vec<i8>,
    },
    /// O palpite contradiz a base (ou não estende).
    Refuted,
    /// Orçamento esgotado: não decide.
    Unknown,
}

/// Veredito + custo em nós de DPLL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedGuess {
    /// Decisão.
    pub verdict: GuessVerdict,
    /// Nós gastos.
    pub nodes: usize,
}

/// Verifica um palpite `state` restringindo as variáveis `vars`.
///
/// `n` é o espaço de variáveis do solver; `node_cap` é o teto de T2.
pub fn verify_guess(
    base: &[Clause3],
    state: &[i8],
    vars: &[usize],
    n: usize,
    node_cap: usize,
) -> VerifiedGuess {
    let mut q = base.to_vec();
    for &v in vars {
        if let Some(&s) = state.get(v) {
            q.push(Clause3::new2(v, s, v, s));
        }
    }
    let (search, witness, nodes) = Dpll::new(&q, n, node_cap).solve();
    let verdict = match search {
        Search::Sat if satisfies(base, &witness) => GuessVerdict::Certified { witness },
        Search::Sat => GuessVerdict::Unknown,
        Search::Unsat => GuessVerdict::Refuted,
        Search::Unknown => GuessVerdict::Unknown,
    };
    VerifiedGuess { verdict, nodes }
}

/// Placar de um lote de palpites.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VerifyReport {
    /// Palpites submetidos.
    pub candidates: usize,
    /// Certificados (com testemunho válido).
    pub certified: usize,
    /// Refutados.
    pub refuted: usize,
    /// Indecididos pelo teto.
    pub unknown: usize,
    /// Certificados cujo testemunho não satisfaz a base (tem de ser 0).
    pub unsound: usize,
    /// Nós de DPLL somados.
    pub solver_nodes: usize,
}

/// Roda o pipeline sobre vários estados.
pub fn run_guess_pipeline(
    base: &[Clause3],
    states: &[Vec<i8>],
    vars: &[usize],
    n: usize,
    node_cap: usize,
) -> VerifyReport {
    let mut rep = VerifyReport {
        candidates: states.len(),
        ..Default::default()
    };
    for state in states {
        let out = verify_guess(base, state, vars, n, node_cap);
        rep.solver_nodes += out.nodes;
        match out.verdict {
            GuessVerdict::Certified { witness } => {
                rep.certified += 1;
                if !satisfies(base, &witness) {
                    rep.unsound += 1;
                }
            }
            GuessVerdict::Refuted => rep.refuted += 1,
            GuessVerdict::Unknown => rep.unknown += 1,
        }
    }
    rep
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
    fn palpite_consistente_e_certificado() {
        let base = [Clause3::new2(0, 1, 1, 1)];
        let out = verify_guess(&base, &[1, 1], &[0], 2, 20_000);
        match out.verdict {
            GuessVerdict::Certified { witness } => assert!(satisfies(&base, &witness)),
            other => panic!("esperava certificado, veio {other:?}"),
        }
    }

    #[test]
    fn palpite_contraditorio_e_refutado() {
        let base = [unit(0, 1)];
        assert_eq!(
            verify_guess(&base, &[-1], &[0], 1, 20_000).verdict,
            GuessVerdict::Refuted
        );
    }

    #[test]
    fn teto_de_nos_vira_unknown() {
        // UNSAT que exige decisão: com teto 1 não pode ser declarado.
        let base = [
            Clause3::new2(0, 1, 1, 1),
            Clause3::new2(0, 1, 1, -1),
            Clause3::new2(0, -1, 1, 1),
            Clause3::new2(0, -1, 1, -1),
        ];
        assert_eq!(
            verify_guess(&base, &[1], &[0], 2, 1).verdict,
            GuessVerdict::Unknown
        );
    }

    #[test]
    fn placar_soma_os_candidatos() {
        let base = [Clause3::new2(0, 1, 1, 1)];
        let states = vec![vec![1, 1], vec![-1, 1], vec![-1, -1]];
        let rep = run_guess_pipeline(&base, &states, &[0, 1], 2, 20_000);
        assert_eq!(rep.candidates, 3);
        assert_eq!(rep.certified + rep.refuted + rep.unknown, 3);
    }

    #[test]
    fn nenhum_certificado_invalido_em_cem_palpites() {
        let mut next = rng(0x4A3);
        let base: Vec<Clause3> = (0..6)
            .map(|_| {
                let a = (next() as usize) % 4;
                let b = (next() as usize) % 4;
                let sa = if next() & 1 == 1 { 1 } else { -1 };
                let sb = if next() & 1 == 1 { 1 } else { -1 };
                Clause3::new2(a, sa, b, sb)
            })
            .collect();
        let states: Vec<Vec<i8>> = (0..100)
            .map(|_| {
                (0..4)
                    .map(|_| if next() & 1 == 1 { 1 } else { -1 })
                    .collect()
            })
            .collect();
        let rep = run_guess_pipeline(&base, &states, &[0, 1, 2, 3], 4, 20_000);
        assert_eq!(rep.unsound, 0);
    }

    #[test]
    fn pipeline_e_deterministico() {
        let base = [Clause3::new2(0, 1, 1, -1), Clause3::new2(1, 1, 2, 1)];
        let states = vec![vec![1, 1, 1], vec![-1, 1, -1]];
        assert_eq!(
            run_guess_pipeline(&base, &states, &[0, 1, 2], 3, 20_000),
            run_guess_pipeline(&base, &states, &[0, 1, 2], 3, 20_000)
        );
    }
}
