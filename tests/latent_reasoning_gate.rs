//! Gate da espinha **B**: raciocínio latente iterativo com certificado ou
//! orçamento. O laço nunca se auto-promove: sem o predicado do chamador, ele
//! termina em convergência/orçamento e o rastro diz que não certificou.

#![cfg(feature = "agent")]

use aether_engine::agent::latent_reason::{ExpectedFact, LatentConfig, LatentReasoner};
use aether_engine::quasi_qi::m5_dense::SHOP_DIM;

const TAU: f32 = std::f32::consts::TAU;

fn next(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

fn pattern(seed: &mut u64) -> [f32; SHOP_DIM] {
    std::array::from_fn(|_| next(seed) * TAU)
}

fn noisy(base: &[f32; SHOP_DIM], amplitude: f32, seed: u64) -> [f32; SHOP_DIM] {
    let mut rng = seed | 1;
    std::array::from_fn(|i| base[i] + (next(&mut rng) - 0.5) * amplitude)
}

#[test]
fn raciocinio_converge_e_certifica() {
    let mut rng = 0xA37E_u64;
    let patterns: Vec<[f32; SHOP_DIM]> = (0..5).map(|_| pattern(&mut rng)).collect();
    let cfg = LatentConfig::default();
    let reasoner = LatentReasoner::new(patterns.clone(), cfg).expect("memoria");
    let cue = noisy(&patterns[3], 0.4, 7);
    let certify = ExpectedFact {
        expected: 3,
        min_margin: 0.3,
    };
    let trace = reasoner.reason(&cue, certify);
    assert!(trace.certified, "{trace:?}");
    assert_eq!(trace.best, 3);
    assert!(trace.steps <= cfg.max_steps);
    assert_eq!(trace, reasoner.reason(&cue, certify), "deterministico");
}

fn never(_: &[f32; SHOP_DIM], _: usize, _: f32) -> bool {
    false
}

#[test]
fn sem_certificado_nao_se_autopromove() {
    let mut rng = 1u64;
    let patterns: Vec<[f32; SHOP_DIM]> = (0..5).map(|_| pattern(&mut rng)).collect();
    let reasoner = LatentReasoner::new(patterns, LatentConfig::default()).expect("memoria");
    let cue = pattern(&mut rng);
    let trace = reasoner.reason(&cue, never);
    assert!(!trace.certified, "certificou sem predicado");
    assert!(
        trace.spurious,
        "convergiu para atrator recusado: devia marcar spurious"
    );
    assert!((1..=LatentConfig::default().max_steps).contains(&trace.steps));
    assert!(trace.best_m.is_finite());
    // S-Hop sempre atrai para algum padrão; o certificado é o que recusa o
    // atrator espúrio. O rastro registra a margem observada.
    println!(
        "sem certificado: passos={} convergiu={} melhor={} m={:.3} margem={:.3}",
        trace.steps, trace.converged, trace.best, trace.best_m, trace.margin
    );
}

#[test]
fn certificados_tipados_recusam_atrator_espurio() {
    use aether_engine::agent::latent_reason::{
        Certify, ExpectedFact, SecondRoot, SolverCertificate,
    };
    let dummy = [0.0f32; SHOP_DIM];
    // Margem alta NÃO basta se o atrator não é o esperado.
    assert!(!ExpectedFact {
        expected: 3,
        min_margin: 0.3
    }
    .certify(&dummy, 2, 0.977));
    assert!(ExpectedFact {
        expected: 3,
        min_margin: 0.3
    }
    .certify(&dummy, 3, 0.9));
    assert!(SolverCertificate {
        violations: 0,
        gap: 0.5
    }
    .certify(&dummy, 0, 0.0));
    assert!(!SolverCertificate {
        violations: 1,
        gap: 0.5
    }
    .certify(&dummy, 0, 0.0));
    assert!(!SecondRoot { chains: 1 }.certify(&dummy, 0, 0.0));
    assert!(SecondRoot { chains: 2 }.certify(&dummy, 0, 0.0));
}
