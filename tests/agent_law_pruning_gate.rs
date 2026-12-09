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

use aether_engine::agent::{
    measure_curriculum, measure_family, measure_invariants, measure_transfer, LAW_NODE_CAP,
};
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

/// Família com grupos "exatamente um de três" (codificação explícita) + ruído:
/// o invariante `x+y+z=1` é implicado e deve ser descoberto dos testemunhos.
fn exactly_one_family(groups: usize, extra: usize, count: usize) -> Vec<Vec<Clause3>> {
    let n = groups * 3;
    let mut x = 0x1234_5678_9ABCu64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let mut q = Vec::new();
        let mut star = vec![-1i8; n];
        for g in 0..groups {
            let (a, b, c) = (3 * g, 3 * g + 1, 3 * g + 2);
            let pick = (next() as usize) % 3;
            star[a + pick] = 1;
            q.push(Clause3::new3(a, 1, b, 1, c, 1));
            q.push(Clause3::new2(a, -1, b, -1));
            q.push(Clause3::new2(a, -1, c, -1));
            q.push(Clause3::new2(b, -1, c, -1));
        }
        let target = q.len() + extra;
        while q.len() < target {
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
            if clause.satisfied(&star) {
                q.push(clause);
            }
        }
        out.push(q);
    }
    out
}

#[test]
fn biblioteca_comprime_a_busca_ao_longo_do_curriculo() {
    let n = 20usize;
    let star: Vec<i8> = vec![-1; n];
    let instances = family(n, 200, &star, 20);
    let rep = measure_curriculum(&instances, n, 5, LAW_NODE_CAP);
    let (with_lib, without_lib) = rep.tail_means();
    println!(
        "curriculo: cauda com={with_lib:.1} sem={without_lib:.1} leis={} \
         primeiros={:?}",
        rep.laws_after,
        &rep.with_library[..10.min(rep.with_library.len())]
    );
    assert!(
        with_lib <= 0.7 * without_lib,
        "sem compressão: {with_lib:.1} vs {without_lib:.1}"
    );
}

#[test]
fn invariante_linear_poda_sem_mudar_resposta() {
    let groups = 7usize;
    let n = groups * 3;
    let instances = exactly_one_family(groups, 20, 10);
    let rep = measure_invariants(&instances, n, 5, LAW_NODE_CAP, 4);
    println!("{rep:?}");
    assert_eq!(rep.unsound, 0, "invariante alterou a resposta");
    assert!(rep.nodes_after <= rep.nodes_before);
    assert!(
        rep.discovered >= groups,
        "não descobriu os grupos: {}",
        rep.discovered
    );
}

#[test]
fn leis_transferem_por_isomorfismo_estrutural() {
    let n = 20usize;
    let star: Vec<i8> = vec![-1; n];
    let a = family(n, 200, &star, 10);
    // B = A com variáveis permutadas (isomorfismo exato).
    let pi: Vec<usize> = (0..n).map(|i| (i * 7 + 3) % n).collect();
    let b: Vec<Vec<Clause3>> = a
        .iter()
        .map(|q| {
            q.iter()
                .map(|c| {
                    if c.k == usize::MAX {
                        Clause3::new2(pi[c.i], c.si, pi[c.j], c.sj)
                    } else {
                        Clause3::new3(pi[c.i], c.si, pi[c.j], c.sj, pi[c.k], c.sk)
                    }
                })
                .collect()
        })
        .collect();
    let rep = measure_transfer(&a, &b, n, 5, LAW_NODE_CAP, Some(&pi));
    println!("{rep:?}");
    assert!(rep.permutation_found, "isomorfismo não descoberto");
    assert!(
        rep.permutation_exact,
        "mapa descoberto difere do verdadeiro"
    );
    assert_eq!(rep.false_act, 0, "transferência alterou resposta");
    assert!(
        (rep.nodes_after as f64) <= 0.7 * rep.nodes_before as f64,
        "sem compressão em B: {} -> {}",
        rep.nodes_before,
        rep.nodes_after
    );
    std::fs::create_dir_all("target").ok();
    let json = format!(
        "{{\n  \"source\": \"law_transfer\",\n  \"permutation_exact\": {},\n  \"laws\": {},\n  \"verified\": {},\n  \"candidates_before\": {},\n  \"candidates_after\": {},\n  \"false_act\": {}\n}}\n",
        rep.permutation_exact,
        rep.laws,
        rep.verified,
        rep.nodes_before,
        rep.nodes_after,
        rep.false_act
    );
    std::fs::write("target/aether_e2_binding.json", json).expect("artefato E2");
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
