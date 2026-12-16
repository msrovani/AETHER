//! Gate da trilha JEPA (feature `jepa_donor`).
//!
//! Congela os invariantes do plano `docs/PLANO_INCLUSAO_JEPA_AETHER.md`:
//! doador na borda, autoridade de quarentena, good views sem crop, alinhamento
//! por rotação e ranking por eficiência amostral. Sem a feature, nada compila.

#![cfg(feature = "jepa_donor")]

use aether_engine::agent::embed::{EmbedEra, EmbedPort};
use aether_engine::agent::jepa::{
    evaluate_v7, jepa_donor_policy, procrustes_residual, rank_donors, DonorInput, DonorScore,
    HashDonor, HostDonor, Observation, SceneManifest, SemanticDonor, SpectralJepa, V7Gate,
    JEPA_DONOR_AUTH_CAP, JEPA_POLICY_KEY, JEPA_POLICY_VALUE,
};

fn era(dim: usize) -> EmbedEra {
    EmbedEra {
        model_id: "test/jepa-gate".into(),
        dim,
    }
}

#[test]
fn donor_authority_is_quarantine_and_policy_needs_hitl_for_255() {
    let donor = HashDonor::new(era(8));
    assert_eq!(donor.authority_cap(), JEPA_DONOR_AUTH_CAP);
    assert_eq!(JEPA_DONOR_AUTH_CAP, 120);
    let mut policy = jepa_donor_policy();
    assert_eq!(policy.get(JEPA_POLICY_KEY).expect("policy").authority, 120);
    assert_eq!(
        policy.sanction(JEPA_POLICY_KEY, JEPA_POLICY_VALUE, false),
        120
    );
    assert_eq!(policy.sanctioned(), 0);
    assert_eq!(
        policy.sanction(JEPA_POLICY_KEY, JEPA_POLICY_VALUE, true),
        255
    );
    assert_eq!(policy.sanctioned(), 1);
}

#[test]
fn host_donor_accepts_only_host_vectors_of_the_active_era() {
    let port = EmbedPort {
        enabled: true,
        era: Some(era(4)),
    };
    let donor = HostDonor::new(port, era(4)).expect("doador host");
    assert!(donor.donor(DonorInput::Text("oi")).is_err());
    assert!(donor.donor(DonorInput::Vector(&[1.0, 0.0])).is_err());
    let ok = donor
        .donor(DonorInput::Vector(&[1.0, 0.0, 0.0, 0.0]))
        .expect("vetor da era");
    assert_eq!(ok.values.len(), 4);
    assert!(HostDonor::new(EmbedPort::off(), era(4)).is_err());
}

#[test]
fn good_views_gate_rejects_same_capture() {
    let manifest = SceneManifest {
        observations: vec![
            Observation {
                scene_id: "cena".into(),
                capture_id: "camera-1".into(),
                modality: "image".into(),
            },
            Observation {
                scene_id: "cena".into(),
                capture_id: "camera-2".into(),
                modality: "text".into(),
            },
            Observation {
                scene_id: "cena".into(),
                capture_id: "camera-1".into(),
                modality: "image".into(),
            },
        ],
    };
    let report = manifest.validate().expect("manifesto");
    assert_eq!(report.positive_pairs, 2);
    assert_eq!(report.rejected_pairs, 1);
    assert!(report.ambiguous_scenes.is_empty());
    assert_eq!(manifest.positives().len(), 2);
}

#[test]
fn rotation_metric_is_invariant_and_discriminates() {
    let a = vec![
        vec![1.0f32, 0.5],
        vec![-0.3, 0.8],
        vec![0.7, -0.6],
        vec![0.2, 0.3],
    ];
    // rotação de 90°: (x, y) -> (-y, x)
    let b: Vec<Vec<f32>> = a.iter().map(|r| vec![-r[1], r[0]]).collect();
    let aligned = procrustes_residual(&a, &b).expect("alinhado");
    assert!(aligned < 1e-4, "residual={aligned}");
    let c: Vec<Vec<f32>> = a.iter().map(|r| vec![r[0] * 2.0 + 1.0, -r[1]]).collect();
    let apart = procrustes_residual(&a, &c).expect("diferente");
    assert!(apart > 1e-3, "residual={apart}");
}

#[test]
fn donor_ranking_prefers_samples_per_alignment() {
    let scores = vec![
        (
            "grande".to_string(),
            DonorScore {
                samples: 900_000_000,
                alignment: 0.11,
            },
        ),
        (
            "pequeno".to_string(),
            DonorScore {
                samples: 21_600_000,
                alignment: 0.11,
            },
        ),
        (
            "nulo".to_string(),
            DonorScore {
                samples: 1,
                alignment: 0.0,
            },
        ),
    ];
    let ranked = rank_donors(&scores);
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[0].0, "pequeno");
    assert_eq!(ranked[1].0, "grande");
}

#[test]
fn v7_gate_aligns_no_gradient_spectral_jepa() {
    let manifest = SceneManifest {
        observations: vec![
            Observation {
                scene_id: "s1".into(),
                capture_id: "c1".into(),
                modality: "text".into(),
            },
            Observation {
                scene_id: "s1".into(),
                capture_id: "c2".into(),
                modality: "text".into(),
            },
            Observation {
                scene_id: "s2".into(),
                capture_id: "c3".into(),
                modality: "text".into(),
            },
            Observation {
                scene_id: "s2".into(),
                capture_id: "c4".into(),
                modality: "text".into(),
            },
        ],
    };
    let x = vec![
        vec![1.0f32, 0.0, 0.5],
        vec![0.0, 1.0, -0.5],
        vec![0.5, 0.5, 1.0],
        vec![-1.0, 0.2, 0.3],
    ];
    let a = [[1.0f32, 0.2, 0.0], [0.0, 1.0, 0.3], [0.3, 0.0, 1.0]];
    let y: Vec<Vec<f32>> = x
        .iter()
        .map(|row| {
            (0..3)
                .map(|i| (0..3).map(|j| row[j] * a[j][i]).sum())
                .collect()
        })
        .collect();
    let model = SpectralJepa::fit(&x, &y, 2).expect("fit sem gradiente");
    let pairs = [
        (
            model.encode_x(&x[0]).expect("x0"),
            model.encode_y(&y[1]).expect("y1"),
        ),
        (
            model.encode_x(&x[2]).expect("x2"),
            model.encode_y(&y[3]).expect("y3"),
        ),
    ];
    let left: Vec<Vec<f32>> = pairs.iter().map(|p| p.0.clone()).collect();
    let right: Vec<Vec<f32>> = pairs.iter().map(|p| p.1.clone()).collect();
    let report = evaluate_v7(&manifest, &left, &right, &V7Gate::default()).expect("v7");
    assert!(report.passed, "{report:?}");
}
