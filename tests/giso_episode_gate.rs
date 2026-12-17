//! Gate de integração do G-ISO em produção (I2.4).
//!
//! Caminho completo com instância **real**: SATLIB `uf20-91` → invariante
//! certificada (backbone provado por `F ∧ ¬inv` UNSAT) → [`TransferEpisode`]
//! → [`RgGisoMonitor`]. O monitor só transplanta com a CNF de destino; sem
//! episódio, abstém. T0 intocado: tudo aqui é T2.
#![cfg(feature = "agent")]

use aether_engine::agent::abstract_backtrack::LinearInvariant;
use aether_engine::agent::law_pruning::invariant_verified_on;
use aether_engine::core::iso_transfer::MacroSignature;
use aether_engine::core::law_acceptance::LawCandidate;
use aether_engine::quasi_qi::dimacs;
use aether_engine::quasi_qi::giso::{GisoAbstain, GisoDecision, TransferEpisode};
use aether_engine::quasi_qi::rg_shadow::{RgDecision, RgGisoMonitor, RgObservation, RG_AUTH_CAP};

const NODE_CAP: usize = 200_000;

fn observation(signature: [u16; 4]) -> RgObservation {
    RgObservation {
        frame: 1,
        macro_order: 0.90,
        alignment: 0.50,
        signature,
        decision: RgDecision::Cite,
        authority: RG_AUTH_CAP,
        cost_us: 1.0,
    }
}

#[test]
fn episodio_real_do_dimacs_certifica_e_abstem() {
    // Acha a primeira instância SATLIB com backbone provável (x_v = valor).
    let mut found = None;
    for entry in std::fs::read_dir("data/external/satlib").expect("corpus SATLIB") {
        let path = entry.expect("entrada").path();
        if path.extension().and_then(|e| e.to_str()) != Some("cnf") {
            continue;
        }
        let Ok(inst) = dimacs::parse_file(&path) else {
            continue;
        };
        for v in 0..inst.n {
            for value in [1i64, 0] {
                let inv = LinearInvariant {
                    terms: vec![(v, 1)],
                    rhs: value,
                };
                if invariant_verified_on(&inv, &inst.clauses, inst.n, NODE_CAP) {
                    found = Some((path.clone(), inst.clone(), v, value));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (path, inst, var, value) = found.expect("nenhuma instancia SATLIB com backbone provavel");
    assert!(inst.clauses.len() >= 20, "instancia pequena demais");

    let signature = [
        inst.n as u16,
        inst.clauses.len() as u16,
        var as u16,
        value as u16,
    ];
    let source = MacroSignature::from_parts(signature, 0.90, 0.50);
    let target = MacroSignature::from_parts(signature, 0.88, 0.52);
    let law = LawCandidate {
        held_out_err: 0.0,
        active_terms: 1,
        samples: 128,
        residual: 0.0,
    };
    let episode = TransferEpisode {
        source,
        target,
        law,
        terms: vec![(var as u8, 1.0)],
        rhs: value,
        target_clauses: inst.clauses.clone(),
        n: inst.n,
    };
    let obs = observation(signature);
    let mut monitor = RgGisoMonitor::new();

    // 1) Sem fórmula de destino: abstém, autoridade 0.
    let no_formula = monitor.observe(&obs);
    assert!(!no_formula.transplanted());
    assert_eq!(no_formula.authority(), 0);
    assert!(matches!(
        no_formula,
        GisoDecision::Abstain {
            reason: GisoAbstain::InstanceVerification,
            ..
        }
    ));

    // 2) Com o episódio certificado: transplanta em 120.
    let decision = monitor.observe_episode(&obs, Some(&episode), NODE_CAP);
    let (authority, distance) = match decision {
        GisoDecision::Transplant {
            authority,
            distance,
            ..
        } => (authority, distance),
        other => panic!("esperava transplante, veio {other:?}"),
    };
    assert_eq!(authority, 120, "nunca acima do teto autonomo");
    assert!(distance < aether_engine::core::iso_transfer::TAU_ISO);

    // 3) Invariante não implicada: abstém na verificação da instância.
    let wrong = TransferEpisode {
        rhs: 1 - value,
        ..episode
    };
    let rejected = monitor.observe_episode(&obs, Some(&wrong), NODE_CAP);
    assert!(matches!(
        rejected,
        GisoDecision::Abstain {
            reason: GisoAbstain::InstanceVerification,
            ..
        }
    ));

    assert_eq!(monitor.transplanted(), 1);
    assert_eq!(monitor.instance_rejected(), 2);

    let artifact = format!(
        "{{\n  \"schema\":\"aether.giso_episode_gate/1\",\n  \"instance\":\"{}\",\n  \"n\":{},\n  \"clauses\":{},\n  \"backbone\":{{\"var\":{var},\"value\":{value}}},\n  \"transplant_authority\":{authority},\n  \"distance\":{distance:.6},\n  \"tau\":{:.3},\n  \"node_cap\":{NODE_CAP},\n  \"without_formula\":\"abstain\",\n  \"with_episode\":\"transplant\",\n  \"with_unimplied\":\"abstain\"\n}}\n",
        path.to_string_lossy().replace('\\', "/"),
        inst.n,
        inst.clauses.len(),
        aether_engine::core::iso_transfer::TAU_ISO
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/giso_episode_gate.json", artifact).expect("artefato");
    println!(
        "G-ISO episodio: {var} = {value} em {} (n={}, clausulas={}) -> auth {authority}, dist {distance:.3}",
        path.display(),
        inst.n,
        inst.clauses.len()
    );
}
