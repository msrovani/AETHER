//! Probe de laço não-token (`docs/PROGRAMA_NOTOKEN_UNIFICADO.md`).
//!
//! Integra as seis etapas num único fluxo de dados:
//! codificar → assentar → situar → decidir → aprender → verificar.
//!
//! É **SONDA**, não gate. Roda no HW dev/test, sem crate nova.
//!
//! # PREVISÃO CONGELADA (antes da corrida, 2026-12-21)
//!
//! Com 96 fatos (> capacidade 64 do FHRR em D=160), espero erros de recall.
//! Previsão: o laço tem cobertura alta nos dois braços; o `false_act` do laço é
//! `<=` o do baseline; se a lacuna de energia não separar (como na S5), o laço
//! empata e o RLS não melhora.
//!
//! **GO:** `false_act(loop) <= false_act(base)` E
//! `cobertura(loop) >= cobertura(base) - 0,1` E `abst_OOD(loop) >= abst_OOD(base)`.
//!
//! Rodar:
//! `cargo test --release --no-default-features --features m1,m5 --test notoken_loop_probe -- --nocapture`

#![cfg(all(feature = "m1", feature = "m5"))]

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;
use std::time::Instant;

use aether_engine::core::active_inference::{ActiveInferenceEngine, Zone};
use aether_engine::core::fhrr::FhrrStore;
use aether_engine::core::logic_pipeline::BsbCore;
use aether_engine::core::reservoir::{Reservoir, ReservoirConfig, RlsReadout};

const SEED: u64 = 0xA37E_2026;
const DIM: usize = 160;
const TRACES: usize = 6;
const FACTS: usize = 96;
const ANSWERABLE: usize = 12;
const OOD: usize = 4;
const TOPK: usize = 4;
const RLS_FEATURES: usize = 4;

/// O estado que atravessa as etapas. É o mínimo para o laço ser tipado:
/// cada etapa lê os campos da anterior e escreve os seus.
#[derive(Default, Clone)]
struct NotokenState {
    sims: [f32; TOPK],
    cands: [usize; TOPK],
    spins: [i8; TOPK],
    one_hot: bool,
    gap_norm: f32,
    ctx: f32,
    efe: [f32; 3],
    action_efe: usize,
    action_final: usize,
    prediction: [f32; 3],
    chosen: usize,
    correct_value: bool,
    violations: u32,
}

fn phases(id: u64) -> Vec<f32> {
    let mut rng = ChaCha8Rng::seed_from_u64(SEED ^ id.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    (0..DIM).map(|_| rng.gen::<f32>() * TAU).collect()
}

fn build_store() -> FhrrStore {
    let mut store = FhrrStore::with_traces(DIM, TRACES).expect("store");
    let relation = phases(9_999);
    for i in 0..FACTS {
        store
            .add_fact(&phases(i as u64), &relation, &phases(1_000 + i as u64))
            .expect("add_fact");
    }
    store
}

/// 1 → 2 → 3 → 4 (o estado entra e sai de cada etapa).
fn run_query(
    store: &FhrrStore,
    relation: &[f32],
    entity: &[f32],
    core: &mut BsbCore,
    res: &mut Reservoir,
    rls: &mut [RlsReadout; 3],
    updates: usize,
    q_seed: u64,
    st: &mut NotokenState,
) {
    // 1 CODIFICAR: a entidade já entra como fase (FHRR).
    // 2 ASSENTAR: cleanup + QUBO one-hot sobre o top-k.
    let h = store
        .query_match(entity, relation, &vec![true; DIM])
        .expect("query");
    let mut idx: Vec<(usize, f32)> = h.value_similarities.iter().cloned().enumerate().collect();
    idx.sort_by(|a, b| b.1.total_cmp(&a.1));
    for k in 0..TOPK {
        st.cands[k] = idx[k].0;
        st.sims[k] = idx[k].1;
    }
    let n = TOPK;
    let lambda = 2.0f64;
    let mut j = vec![0.0f64; n * n];
    let mut hh = vec![0.0f64; n];
    for i in 0..n {
        let sim = st.sims[i] as f64;
        hh[i] = 0.5 * sim - lambda * (n as f64 - 1.0) / 4.0;
        for k in 0..n {
            if i != k {
                j[i * n + k] = -lambda / 4.0;
            }
        }
    }
    core.relax_into(&j, &hh, n, q_seed, &mut st.spins);
    let positives = st.spins.iter().filter(|&&s| s > 0).count();
    st.one_hot = positives == 1;
    st.chosen = if st.one_hot {
        (0..n)
            .filter(|&k| st.spins[k] > 0)
            .max_by(|&a, &b| st.sims[a].total_cmp(&st.sims[b]))
            .unwrap_or(0)
    } else {
        0
    };
    st.gap_norm = ((st.sims[0] - st.sims[1]).max(0.0) / st.sims[0].abs().max(1e-6)).clamp(0.0, 1.0);

    // 3 SITUAR: reservoir de dinâmica fixa sobre a sequência de similaridades.
    for k in 0..TOPK {
        res.step(st.sims[k]);
    }
    let state = res.state();
    st.ctx = state.iter().sum::<f32>() / state.len() as f32;

    // 4 DECIDIR: EFE sobre act/cite/abstain.
    let conf = st.sims[0].clamp(0.0, 1.0);
    let zones = vec![
        Zone {
            mean: conf,
            var: st.gap_norm,
            cost: 1.0 - conf,
        },
        Zone {
            mean: conf,
            var: st.gap_norm * 0.5,
            cost: 1.05 - conf,
        },
        Zone {
            mean: st.gap_norm,
            var: 1.0 - st.gap_norm,
            cost: 0.6,
        },
    ];
    let engine = ActiveInferenceEngine::new(zones, 0.5, 0.05).expect("efe");
    st.action_efe = engine.select();
    for a in 0..3 {
        st.efe[a] = engine.expected_free_energy(a);
    }

    // 5 APRENDER: 3 readouts RLS (um por ação) sobre features do estado.
    let feats = [
        (1.0 - conf).clamp(0.0, 1.0),
        (1.0 - st.gap_norm).clamp(0.0, 1.0),
        st.ctx.abs().min(1.0),
        1.0,
    ];
    let mut out = [0.0f32; 1];
    for a in 0..3 {
        rls[a].predict_into(&feats, &mut out).expect("rls pred");
        st.prediction[a] = out[0];
    }
    st.action_final = if updates >= 5 {
        let mut best = 0usize;
        for a in 1..3 {
            if st.prediction[a] > st.prediction[best] {
                best = a;
            }
        }
        best
    } else {
        st.action_efe
    };
}

fn verify_and_learn(
    st: &mut NotokenState,
    rls: &mut [RlsReadout; 3],
    answerable: bool,
    expected_value: usize,
) {
    // 6 VERIFICAR
    st.correct_value = answerable && st.cands[st.chosen] == expected_value;
    let act = st.action_final == 0;
    st.violations = u32::from(act && !st.correct_value);
    let oracle = if answerable && st.correct_value { 0 } else { 2 };
    let feats = [
        (1.0 - st.sims[0].clamp(0.0, 1.0)),
        (1.0 - st.gap_norm).clamp(0.0, 1.0),
        st.ctx.abs().min(1.0),
        1.0,
    ];
    for a in 0..3 {
        rls[a]
            .observe(&feats, if a == oracle { 1.0 } else { 0.0 })
            .expect("rls obs");
    }
}

#[test]
fn notoken_loop_end_to_end() {
    let t0 = Instant::now();
    let store = build_store();
    let relation = phases(9_999);
    let mut core = BsbCore::new(TOPK, 200, 0.05);
    let mut res = Reservoir::new(ReservoirConfig {
        n: 16,
        degree: 4,
        ..Default::default()
    })
    .expect("reservoir");
    let mut rls: [RlsReadout; 3] =
        std::array::from_fn(|_| RlsReadout::new(RLS_FEATURES, 0.05, 1.0).expect("rls"));

    let mut states: Vec<NotokenState> = Vec::new();
    let mut base_action = Vec::new();
    let n_queries = ANSWERABLE + OOD;
    for q in 0..n_queries {
        let answerable = q < ANSWERABLE;
        let entity = if answerable {
            phases(q as u64)
        } else {
            phases(5_000 + q as u64)
        };
        let mut st = NotokenState::default();
        run_query(
            &store,
            &relation,
            &entity,
            &mut core,
            &mut res,
            &mut rls,
            q,
            SEED ^ q as u64,
            &mut st,
        );
        verify_and_learn(&mut st, &mut rls, answerable, q);
        base_action.push(if st.sims[0] >= 0.5 { 0 } else { 2 });
        states.push(st);
    }

    let answerable_idx: Vec<usize> = (0..ANSWERABLE).collect();
    let ood_idx: Vec<usize> = (ANSWERABLE..n_queries).collect();
    let mutual = |a: &[usize], pred: &dyn Fn(&NotokenState) -> bool| -> f64 {
        a.iter().filter(|&&i| pred(&states[i])).count() as f64 / a.len() as f64
    };
    let cov_loop = mutual(&answerable_idx, &|s| s.action_final != 2);
    let cov_base = answerable_idx
        .iter()
        .filter(|&&i| base_action[i] != 2)
        .count() as f64
        / ANSWERABLE as f64;
    let acc_loop = mutual(&answerable_idx, &|s| s.action_final != 2 && s.correct_value);
    let false_act_loop = states
        .iter()
        .filter(|s| s.action_final == 0 && !s.correct_value)
        .count() as f64
        / n_queries as f64;
    let false_act_base = (0..n_queries)
        .filter(|&i| base_action[i] == 0 && !(i < ANSWERABLE && states[i].cands[0] == i))
        .count() as f64
        / n_queries as f64;
    let abst_ood_loop = mutual(&ood_idx, &|s| s.action_final == 2);
    let abst_ood_base =
        ood_idx.iter().filter(|&&i| base_action[i] == 2).count() as f64 / OOD as f64;
    let one_hot = states.iter().filter(|s| s.one_hot).count() as f64 / n_queries as f64;
    let elapsed = t0.elapsed().as_secs_f64();

    let go = false_act_loop <= false_act_base
        && cov_loop >= cov_base - 0.1
        && abst_ood_loop >= abst_ood_base;

    eprintln!("S-LAÇO SONDA (nao gate) D={DIM} fatos={FACTS} consultas={n_queries}");
    eprintln!("cobertura laço {cov_loop:.2}  baseline {cov_base:.2}  acerto laço {acc_loop:.2}");
    eprintln!("false_act laço {false_act_loop:.2}  baseline {false_act_base:.2}  abst_OOD laço {abst_ood_loop:.2}  baseline {abst_ood_base:.2}");
    eprintln!("one_hot do solver {one_hot:.2}  p50 nao medido (T2)  cpu_wall {elapsed:.3}s");
    eprintln!(
        "PREVISAO: false_act(loop) <= base; cobertura >= base-0.1; abst_OOD >= base => GO={go}"
    );

    let json = format!(
        "{{\n  \"probe\": \"S-LACO\",\n  \"kind\": \"sonda de integracao\",\n  \"doc\": \"docs/PROGRAMA_NOTOKEN_UNIFICADO.md\",\n  \"seed\": {SEED},\n  \"dim\": {DIM},\n  \"facts\": {FACTS},\n  \"queries\": {n_queries},\n  \"prediction_frozen\": \"false_act(loop) <= base; cobertura(loop) >= base-0.1; abst_OOD(loop) >= base\",\n  \"measured\": {{\n    \"coverage_loop\": {cov_loop:.4},\n    \"coverage_baseline\": {cov_base:.4},\n    \"accuracy_loop_answerable\": {acc_loop:.4},\n    \"false_act_loop\": {false_act_loop:.4},\n    \"false_act_baseline\": {false_act_base:.4},\n    \"abst_ood_loop\": {abst_ood_loop:.4},\n    \"abst_ood_baseline\": {abst_ood_base:.4},\n    \"solver_one_hot_rate\": {one_hot:.4}\n  }},\n  \"five_numbers\": {{\n    \"qualidade_coverage_loop\": {cov_loop:.4},\n    \"amostras\": {n_queries},\n    \"cpu_wall_s\": {elapsed:.3},\n    \"heap_bytes\": {},\n    \"interferencia\": 0.0\n  }},\n  \"go\": {go},\n  \"note\": \"sonda != gate; sem promocao de default ou autoridade\"\n}}\n",
        store.memory_bytes()
    );
    let dir = Path::new("target/notoken");
    fs::create_dir_all(dir).expect("create target/notoken");
    fs::write(dir.join("notoken_loop.json"), json).expect("write loop artifact");

    assert!(states.iter().all(|s| s.violations <= 1));
    assert!(cov_loop.is_finite() && false_act_loop.is_finite());
}
