//! Gate da "lei que poda a busca": biblioteca aprendida comprime a busca.
//!
//! Família com solução plantada `star` (não incluída como unidades): as
//! instâncias só ficam satisfazíveis pelo `star`, então os literais dele são
//! forçados. A biblioteca aprende os forçados em metade das instâncias, verifica
//! `F ∧ ¬lei` UNSAT na outra metade e mede nós com/sem as leis.
//!
//! Critérios: 0 respostas inconsistentes; nenhuma perda de instâncias
//! resolvidas; `LawCandidate` aceita (held-out + MDL); nós caem.

#![cfg(feature = "agent")]

use aether_engine::agent::{measure_family, LAW_NODE_CAP};
use aether_engine::core::logic_pipeline::Clause3;

/// Instâncias de 3-SAT todas satisfeitas por `star` (nenhuma unidade dele).
fn family(n: usize, m: usize, star: &[i8], count: usize) -> Vec<Vec<Clause3>> {
    let mut x = 0x5EED_1234_ABCDu64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let mut q = Vec::with_capacity(m);
        while q.len() < m {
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
            let clause = Clause3::new3(a, sa, b, sb, c, sc);
            if clause.satisfied(star) {
                q.push(clause);
            }
        }
        out.push(q);
    }
    out
}

#[test]
fn lei_aprendida_poda_a_busca() {
    let n = 20usize;
    let m = 200usize; // bem acima do limiar: busca a unicidade da solução plantada
                      // Todo −1: o ramo +1 (primeiro do DPLL) precisa ser refutado em cada
                      // variável, então a busca sem as leis é cara e as leis pagam.
    let star: Vec<i8> = vec![-1; n];
    let instances = family(n, m, &star, 10);
    let rep = measure_family(&instances, n, 5, LAW_NODE_CAP);
    println!("{rep:?}");

    assert_eq!(rep.unsound, 0, "poda alterou a resposta");
    assert!(
        rep.solved_after >= rep.solved_before,
        "perdeu instâncias: {} -> {}",
        rep.solved_before,
        rep.solved_after
    );
    assert!(
        rep.law_accepted,
        "lei não comprime (MDL {} vs bruto {})",
        rep.law_mdl_bits, rep.law_raw_bits
    );
    assert!(
        rep.nodes_after < rep.nodes_before,
        "sem ganho de nós: {} -> {}",
        rep.nodes_before,
        rep.nodes_after
    );
}
