//! Frente 2 — gates `G-ISO` (transposição analógica) e `G-MORPH` (cristalização).
//!
//! `G-ISO`: um `ScopeId` inédito cuja assinatura macro é indistinguível
//! (`dist < τ_iso`) recebe a lei compatível como candidata em quarentena
//! (`auth ≤ 120`, `Provenance::Transplanted`), mas **só depois** de passar pelo
//! crivo de `law_acceptance` (held-out `< 0,04` + MDL contra
//! `aether-law-desc/1`). Domínio distante ⇒ `Abstain` (`false_act = 0`).
//!
//! `G-MORPH`: uma bacia nascente só vira memória se houver estrutura
//! (`density > 0,30`), coerência local (`≥ 0,60`) e piso (`≥ 0,15`), e a
//! gravação não toca `homeostatic_density`.

#![cfg(feature = "m1")]

use std::f32::consts::TAU;

use aether_engine::core::certificate::Provenance;
use aether_engine::core::iso_transfer::{
    transfer, IsoOutcome, IsoReject, MacroSignature, AUTH_TRANSPLANT_CAP, AUTH_TRANSPLANT_FLOOR,
    TAU_ISO,
};
use aether_engine::core::law_acceptance::LawCandidate;
use aether_engine::core::morph_crystallize::{
    crystallize_basin, CrystalReject, BIN_DENSITY_MIN, CRYSTAL_MIN_COHERENCE, MIN_DENSITY_FLOOR,
};
use aether_engine::core::renormalization::RenormalizationHierarchy;
use aether_engine::morphogenesis::{MorphogenesisConfig, MorphogeneticField};
use aether_engine::phase_memory::ComplexPhaseMemory;

const MICRO: usize = 64;

fn hierarchy(phases: &[f32]) -> RenormalizationHierarchy {
    let mut h = RenormalizationHierarchy::new(MICRO).expect("micro=64");
    h.forward(phases).expect("forward 64 fases");
    h
}

/// Padrão de fase relacional (o que um domínio tem de estrutura, sem IDs).
fn smooth_pattern() -> Vec<f32> {
    (0..MICRO)
        .map(|i| (TAU * i as f32 / MICRO as f32).cos())
        .collect()
}

/// Domínio estruturalmente distante (alternância antissimétrica).
fn distant_pattern() -> Vec<f32> {
    (0..MICRO)
        .map(|i| {
            if i % 2 == 0 {
                0.0
            } else {
                std::f32::consts::PI
            }
        })
        .collect()
}

fn accepted_law() -> LawCandidate {
    LawCandidate {
        held_out_err: 0.01,
        active_terms: 2,
        samples: 128,
        residual: 0.02,
    }
}

#[test]
fn g_iso_transplanta_zero_shot_so_com_crivo_mdl() {
    // Dois escopos com a mesma estrutura relacional (IDs diferentes não
    // entram na assinatura) ⇒ distância zero.
    let source = MacroSignature::from_hierarchy(&hierarchy(&smooth_pattern()), 0.85);
    let target = MacroSignature::from_hierarchy(&hierarchy(&smooth_pattern()), 0.85);
    let distance = source.distance(&target);
    assert!(
        distance < TAU_ISO,
        "mesma estrutura deveria ficar abaixo de τ_iso: {distance}"
    );

    let terms = [(1u8, -0.25f64), (0u8, 1.0f64)];
    let outcome = transfer(&source, &target, &accepted_law(), &terms);
    match outcome {
        IsoOutcome::Transplanted {
            digest,
            authority,
            provenance,
            distance,
        } => {
            assert_eq!(provenance, Provenance::Transplanted);
            assert!(
                (AUTH_TRANSPLANT_FLOOR..=AUTH_TRANSPLANT_CAP).contains(&authority),
                "autoridade fora da quarentena: {authority}"
            );
            assert_eq!(authority, AUTH_TRANSPLANT_CAP, "teto nunca é 128+");
            assert!(digest.iter().any(|b| *b != 0), "digest vazio");
            assert!(distance < TAU_ISO);
        }
        other => panic!("transposição legítima recusada: {other:?}"),
    }
    assert!(!outcome.abstains());

    let artifact = format!(
        "{{\"gate\":\"G-ISO\",\"tau_iso\":{TAU_ISO},\"distance\":{distance:.4},\"authority\":{AUTH_TRANSPLANT_CAP},\"provenance\":\"Transplanted\",\"held_out_max_err\":0.04,\"mdl_language\":\"aether-law-desc/1\",\"ok\":true}}\n"
    );
    std::fs::write("target/g_iso_gate.json", artifact).expect("artefato G-ISO");
}

#[test]
fn g_iso_abstem_em_dominio_distante_mesmo_com_lei_boa() {
    let source = MacroSignature::from_hierarchy(&hierarchy(&smooth_pattern()), 0.85);
    let far = MacroSignature::from_hierarchy(&hierarchy(&distant_pattern()), 0.15);
    let outcome = transfer(&source, &far, &accepted_law(), &[(1u8, 0.5f64)]);
    assert!(
        matches!(
            outcome,
            IsoOutcome::Rejected {
                reason: IsoReject::DomainTooFar,
                ..
            }
        ),
        "domínio distante deveria abster: {outcome:?}"
    );
    assert!(outcome.abstains(), "Abstain ⇒ false_act = 0");
}

#[test]
fn g_iso_recusa_lei_sem_held_out_ou_sem_mdl() {
    let sig = MacroSignature::from_hierarchy(&hierarchy(&smooth_pattern()), 0.85);
    let mut bad_held_out = accepted_law();
    bad_held_out.held_out_err = 0.2;
    let mut bad_mdl = accepted_law();
    bad_mdl.active_terms = 2;
    bad_mdl.samples = 2; // 128 bits brutos < modelo de 96 + resíduo
    bad_mdl.residual = 0.9;

    assert!(matches!(
        transfer(&sig, &sig, &bad_held_out, &[(0u8, 1.0f64)]),
        IsoOutcome::Rejected {
            reason: IsoReject::HeldOut,
            ..
        }
    ));
    assert!(matches!(
        transfer(&sig, &sig, &bad_mdl, &[(0u8, 1.0f64)]),
        IsoOutcome::Rejected {
            reason: IsoReject::Mdl,
            ..
        }
    ));
}

fn field() -> (MorphogeneticField, MorphogenesisConfig) {
    // Teto homeostático deliberadamente não nulo: sem isso, "não altera
    // homeostatic_density" seria uma asserção vazia contra zero.
    let mut cfg = MorphogenesisConfig::default();
    cfg.homeostatic_density = 0.60;
    let j0 = vec![0.7f32; 8 * 8];
    (MorphogeneticField::new(8, &j0, cfg), cfg)
}

fn drive_to_basin(field: &mut MorphogeneticField) {
    let spins = vec![1.0f32; 8];
    for _ in 0..4 {
        field.evolve_topology(0.9, &spins, 0.1);
    }
    assert!(field.new_basin_count() > 0, "cenário sem bacia nascente");
    assert!(
        field.density() > BIN_DENSITY_MIN,
        "densidade {} abaixo de {BIN_DENSITY_MIN}",
        field.density()
    );
}

#[test]
fn g_morph_cristaliza_bacia_respeitando_o_piso() {
    let (mut f, cfg) = field();
    drive_to_basin(&mut f);
    let ho_before = cfg.homeostatic_density;
    let floor_before = f.config().min_density_floor;
    let density_before = f.density();

    let mut memory = ComplexPhaseMemory::new(8);
    let phases: Vec<f32> = (0..8).map(|i| 0.1 * i as f32).collect();
    let report = crystallize_basin(&mut f, &mut memory, &phases, 0.8, 2)
        .expect("bacia com coerência alta deveria cristalizar");

    assert_eq!(report.basins, f.new_basin_count().max(report.basins));
    assert!(report.density > BIN_DENSITY_MIN);
    assert!(report.density >= MIN_DENSITY_FLOOR);
    assert_eq!(report.floor, MIN_DENSITY_FLOOR);
    assert!((0.0..=1.0).contains(&report.sparsity_ratio));
    // A gravação não toca a topologia nem o teto homeostático.
    assert_eq!(f.density(), density_before, "cristalizar mudou a densidade");
    assert_eq!(f.config().homeostatic_density, ho_before);
    assert_eq!(f.config().min_density_floor, floor_before);

    let artifact = format!(
        "{{\"gate\":\"G-MORPH\",\"density\":{:.4},\"sparsity_ratio\":{:.4},\"coherence\":{:.2},\"floor\":{:.2},\"basin_density_min\":{BIN_DENSITY_MIN},\"homeostatic_density\":{ho_before:.2},\"ok\":true}}\n",
        report.density, report.sparsity_ratio, report.coherence, report.floor
    );
    std::fs::write("target/g_morph_gate.json", artifact).expect("artefato G-MORPH");
}

#[test]
fn g_morph_recusa_ruido_sem_coerencia_e_entrada_grande() {
    let (mut f, _) = field();
    drive_to_basin(&mut f);
    let mut memory = ComplexPhaseMemory::new(8);
    let phases = vec![0.2f32; 8];

    assert_eq!(
        crystallize_basin(
            &mut f,
            &mut memory,
            &phases,
            CRYSTAL_MIN_COHERENCE - 0.01,
            2
        ),
        Err(CrystalReject::LowCoherence)
    );
    assert_eq!(
        crystallize_basin(&mut f, &mut memory, &vec![0.2f32; 9], 0.8, 2),
        Err(CrystalReject::SizeMismatch)
    );
}
