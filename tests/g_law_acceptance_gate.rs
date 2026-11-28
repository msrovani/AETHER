//! F3 / G-LAW — gate das três condições de aceitação de lei.
//!
//! 1. **Held-out**: equação ajustada em `SINDY_WINDOW` amostras prevê `dx/dt` em
//!    episódios inéditos com erro `< 0,04`;
//! 2. **MDL duas partes**: `modelo + resíduo < episódios brutos`, contra a
//!    linguagem versionada `aether-law-desc/1`;
//! 3. **Não-regressão**: lei nova entra com `auth ≤ 120`; conflito com lei
//!    verificada (`≥ 200`) gera `contradicts` e escala para HITL — nunca
//!    sobrescreve (sem LWW).

#![cfg(feature = "m1")]

use aether_engine::core::koopman_sindy::{SindyEquationDiscoverer, SINDY_WINDOW};
use aether_engine::core::law_acceptance::{
    law_authority, on_conflict, LawCandidate, LawMerge, LawReject, LAW_AUTH_CAP,
    LAW_DESCRIPTION_LANGUAGE, LAW_DESCRIPTION_VERSION, LAW_HELD_OUT_MAX_ERR,
};

const OMEGA2: f64 = 0.25;
/// Passo de integração. `dt = 1` com `ω = 0,5` **não** é Euler estável (fator
/// `|1 + 0,5i| ≈ 1,118` por passo): a série diverge e o clamp em `[-1,1]`
/// destrói a identificação. `dt = 0,1` mantém a órbita no regime linear.
const DT: f32 = 0.1;

#[test]
fn g_law_aceita_lei_com_held_out_mdl_e_sem_lww() {
    // ------------------------------------------------------------ treino
    let mut sindy = SindyEquationDiscoverer::streaming(DT, 0.02).expect("sindy");
    let mut x = 0.7f32;
    let mut v = 0.0f32;
    for _ in 0..SINDY_WINDOW {
        sindy.push([x, v]);
        let (nx, nv) = (x + DT * v, v - DT * OMEGA2 as f32 * x);
        x = nx;
        v = nv;
    }
    let residual = sindy.fit_window().expect("fit") as f64;
    assert!(residual.is_finite(), "resíduo não finito");

    // --------------------------------------------------------- held-out
    // Episódios inéditos: continua a mesma dinâmica sem reajustar.
    let mut err = 0.0f64;
    let mut n = 0u32;
    for _ in 0..64 {
        let truth = [v as f64, -OMEGA2 * x as f64];
        let pred = sindy.rhs([x as f64, v as f64]);
        err += (pred[0] - truth[0]).abs().max((pred[1] - truth[1]).abs());
        n += 1;
        let (nx, nv) = (x + DT * v, v - DT * OMEGA2 as f32 * x);
        x = nx;
        v = nv;
    }
    let held_out = err / f64::from(n);
    eprintln!(
        "sindy resid={residual} held_out={held_out} coef={:?}",
        sindy.coefficients()
    );
    assert!(
        held_out < LAW_HELD_OUT_MAX_ERR,
        "held-out {held_out} >= {LAW_HELD_OUT_MAX_ERR}"
    );

    // --------------------------------------------------------------- MDL
    let active = sindy
        .coefficients()
        .iter()
        .flatten()
        .filter(|c| c.abs() > 1e-9)
        .count() as u32;
    let cand = LawCandidate {
        held_out_err: held_out,
        active_terms: active,
        samples: SINDY_WINDOW as u32,
        residual: residual.clamp(0.0, 1.0),
    };
    assert_eq!(
        cand.accept(),
        Ok(()),
        "lei deveria ser aceita: {}",
        cand.to_json()
    );
    assert!(cand.mdl_bits() < cand.raw_bits());
    assert_eq!(LAW_DESCRIPTION_LANGUAGE, "aether-law-desc/1");
    assert_eq!(LAW_DESCRIPTION_VERSION, 1);

    // Controles negativos: o gate recusa o que não passa.
    let mut bad = cand;
    bad.held_out_err = LAW_HELD_OUT_MAX_ERR;
    assert_eq!(bad.accept(), Err(LawReject::HeldOut));
    let mut bloated = cand;
    bloated.active_terms = (cand.samples * 4) as u32; // modelo maior que os dados
    assert_eq!(bloated.accept(), Err(LawReject::Mdl));

    // --------------------------------------------------- não-regressão
    assert_eq!(law_authority(255), LAW_AUTH_CAP);
    assert_eq!(law_authority(120), 120);
    assert_eq!(law_authority(96), 96);
    assert_eq!(
        on_conflict(120),
        LawMerge::Contradicts {
            escalate_hitl: false
        }
    );
    assert_eq!(
        on_conflict(200),
        LawMerge::Contradicts {
            escalate_hitl: true
        }
    );

    let artifact = format!(
        "{{\"gate\":\"F3/G-LAW\",\"version\":{:?},\"ok\":true,\"law\":{}}}\n",
        env!("CARGO_PKG_VERSION"),
        cand.to_json()
    );
    let _ = std::fs::create_dir_all("target");
    std::fs::write("target/g_law_acceptance_gate.json", artifact).expect("artefato");
}
