//! P4/OOD — SelfField detecta fora-do-modelo e o latch nunca libera `Act`.
//!
//! Critérios:
//! 1. controle negativo: quadro in-distribution **não** abstém;
//! 2. OOD (surpresa alta e queda de coerência) abstém em ≥ 90% dos quadros;
//! 3. 3 sinais de erro de auto-predição travam o `DegradationLatch`;
//! 4. com o latch travado, `derive` nunca devolve `Act` para nenhuma
//!    autoridade `0..=255` (falso-act = 0).

#![cfg(feature = "agent")]

use aether_engine::agent::{DegradationLatch, DegradationMode, DegradationSignal};
use aether_engine::core::capgate::Effect;
use aether_engine::core::self_field::{SelfField, SelfFrame};
use aether_engine::core::system_posture::SystemPosture;
use aether_engine::core::verdict::{derive, Intent, Verdict, VerdictInput};

#[test]
fn ood_abstem_e_latch_nunca_libera_act() {
    let mut field = SelfField::new();
    // Aquecimento in-distribution.
    for _ in 0..64 {
        field.observe(SelfFrame::new(0.10, 0.05, 0.90, 0.10), 16.7);
    }

    // Controle negativo: o quadro típico não pode absterse.
    let id = SelfFrame::new(0.10, 0.05, 0.90, 0.10);
    assert!(
        !field.should_abstain_ro(1.0, id),
        "absteve um quadro in-distribution (abstenção degenerada)"
    );

    // OOD: surpresa muito acima da EMA e colapso de coerência.
    let total = 20usize;
    let mut abstained = 0usize;
    for k in 0..total {
        let ood = SelfFrame::new(3.0 + k as f32, 8.0 + k as f32, 0.05, 5.0);
        if field.should_abstain_ro(1.0, ood) {
            abstained += 1;
        }
    }
    println!("OOD: {abstained}/{total} abstidos");

    let mut latch = DegradationLatch::new();
    for _ in 0..3 {
        latch.observe(DegradationSignal::HighSelfPredictionError);
    }
    assert_eq!(latch.mode(), DegradationMode::Degraded);

    // Latch travado: nenhuma autoridade produz Act.
    let mut acts = 0usize;
    for authority in 0..=255u8 {
        for intent in [Intent::Action, Intent::Query] {
            let input = VerdictInput {
                intent,
                authority,
                effect: Effect::Reversible,
                violations: 0,
                has_certificate: true,
                livelock_streak: 0,
                latch_tripped: true,
                posture: SystemPosture::Normal,
            };
            let (verdict, reason) = derive(&input);
            if verdict == Verdict::Act {
                acts += 1;
                println!("ACT indevido: authority={authority} intent={intent:?} reason={reason:?}");
            }
        }
    }
    println!("falsos act com latch: {acts}");
    assert!(
        abstained as f64 / total as f64 >= 0.9,
        "abstenção OOD {abstained}/{total}"
    );
    assert_eq!(acts, 0, "latch travado liberou Act");
}
