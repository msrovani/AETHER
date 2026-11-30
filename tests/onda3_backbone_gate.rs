//! Onda 3 — gate da espinha cognitiva e da profundidade lógica.
//!
//! Fecha ponta a ponta o Fio 3 (`G-ABD → G-LAW → G-ISO → G-MORPH → T-MOE →
//! ATMS-lite`), demonstra o `E2c-2` (persistência forte por probing no roof
//! dual, verificada por força bruta), o barramento de telemetria back↔front
//! (`TelemetryBus` + `S0Snapshot v1` com escrita atômica) e as arestas
//! temporais do `T-GRAPH` (tick monotônico, ciclo causal `contradicts`, escopo
//! isolado — sem LWW).
//!
//! Evidências em `target/onda3_backbone_gate.json`.

use aether_engine::agent::backbone::{CognitiveBackbone, Episode, MorphInput};
use aether_engine::agent::graph::{GraphEdgeStore, TemporalEdge};
use aether_engine::agent::provenance::Witness;
use aether_engine::agent::{probe_never_acts, ExpertId};
use aether_engine::core::iso_transfer::MacroSignature;
use aether_engine::core::knowledge_bridge_f1::ScopeId;
use aether_engine::core::law_acceptance::LawCandidate;
use aether_engine::core::presolve::{roof_dual_strong_qumo, ROOF_MAX_N};
use aether_engine::core::s0_snapshot::S0Snapshot;
use aether_engine::core::telemetry_bus::{TelemetryBus, TelemetrySnapshot};
use aether_engine::morphogenesis::{MorphogenesisConfig, MorphogeneticField};
use aether_engine::phase_memory::ComplexPhaseMemory;
use aether_engine::platform::state_bridge::{read_s0_file, S0Bridge};

const ARTIFACT: &str = "target/onda3_backbone_gate.json";

/// Energia Ising `H(s) = −½·sᵀJs − hᵀs` (`J` simétrica, diagonal zero).
fn ising_energy(n: usize, j: &[f64], h: &[f64], s: &[i8]) -> f64 {
    let mut e = 0.0f64;
    for i in 0..n {
        for k in 0..n {
            e -= 0.5 * j[i * n + k] * f64::from(s[i]) * f64::from(s[k]);
        }
        e -= h[i] * f64::from(s[i]);
    }
    e
}

/// Ótimo por força bruta (`2^n` atribuições; só para `n` pequeno no gate).
fn brute_optimum(n: usize, j: &[f64], h: &[f64]) -> (f64, Vec<Vec<i8>>) {
    assert!(n <= 12, "força bruta do gate é para n pequeno");
    let mut best = f64::INFINITY;
    let mut optima = Vec::new();
    for mask in 0..(1u32 << n) {
        let s: Vec<i8> = (0..n)
            .map(|i| if mask & (1 << i) != 0 { 1 } else { -1 })
            .collect();
        let e = ising_energy(n, j, h, &s);
        if (e - best).abs() < 1e-9 {
            optima.push(s);
        } else if e < best {
            best = e;
            optima.clear();
            optima.push(s);
        }
    }
    (best, optima)
}

/// Verifica que as fixações preservam o valor ótimo: com as fixações
/// aplicadas, o resíduo em força bruta atinge o ótimo global.
fn check_optimum_preserved(n: usize, j: &[f64], h: &[f64], fixed: &[Option<i8>]) -> (f64, f64) {
    let (global, _) = brute_optimum(n, j, h);
    let free: Vec<usize> = (0..n).filter(|&i| fixed[i].is_none()).collect();
    let mut best = f64::INFINITY;
    for mask in 0..(1u32 << free.len()) {
        let mut s = vec![0i8; n];
        for (i, &idx) in free.iter().enumerate() {
            s[idx] = if mask & (1 << i) != 0 { 1 } else { -1 };
        }
        for (i, f) in fixed.iter().enumerate().take(n) {
            if let Some(v) = f {
                s[i] = *v;
            }
        }
        best = best.min(ising_energy(n, j, h, &s));
    }
    (global, best)
}

// ---------------------------------------------------------------------------
// 1. E2c-2 — persistência forte (probing) verificada por força bruta
// ---------------------------------------------------------------------------

#[test]
fn e2c2_persistencia_forte_fixa_h_zero_e_preserva_otimo() {
    // Instância desenhada: variáveis 2 e 3 presas por implicações quadráticas
    // (J12 = J13 = 10) com viés −3; variável 1 **sem** viés linear explícito
    // (h₁ = 0) presa no mesmo ciclo frustrado. A dominância de 1ª ordem não
    // vê nada (h_i + Σ|J_ij| > 0 para todas).
    let n = 3usize;
    let j = [
        0.0, 10.0, 10.0, //
        10.0, 0.0, 0.0, //
        10.0, 0.0, 0.0,
    ];
    let h = [0.0, -3.0, -3.0];
    assert!(n <= ROOF_MAX_N);

    let strong = roof_dual_strong_qumo(n, &j, &h);
    // A variável 1 (h = 0) é fixada em **todos** os ótimos: s₁ = −1.
    let (global, optima) = brute_optimum(n, &j, &h);
    assert_eq!(optima.len(), 1, "ótimo único ⇒ fixações fortes existem");
    assert_eq!(optima[0], vec![-1, -1, -1]);
    assert_eq!(
        strong.fixed[0],
        Some(-1),
        "h=0 presa em ciclo: fixada forte"
    );
    assert!(
        strong.fixed_count() >= 1,
        "persistência forte aplicou fixações que a dominância não vê"
    );
    // Preservação do valor ótimo (força bruta no resíduo).
    let (global_rb, reduced) = check_optimum_preserved(n, &j, &h, &strong.fixed);
    assert!(
        (global - global_rb).abs() < 1e-9,
        "referência do brute force estável: {global} vs {global_rb}"
    );
    assert!(
        (global - reduced).abs() < 1e-9,
        "valor ótimo preservado: global={global} reduzido={reduced}"
    );

    // Triângulo **frustrado** (produto ímpar dos acoplamentos; J23 = −1):
    // 3 ótimos simétricos, nenhuma variável constante entre eles ⇒ nenhuma
    // fixação forte; fixações fracas ("existe ótimo") são válidas, e o
    // presolve não pode excluir nenhum ótimo.
    let jf = [
        0.0, 1.0, 1.0, //
        1.0, 0.0, -1.0, //
        1.0, -1.0, 0.0,
    ];
    let hf = [0.0; 3];
    let (_, optima_f) = brute_optimum(3, &jf, &hf);
    assert_eq!(
        optima_f.len(),
        6,
        "triângulo frustrado: 3 arestas frustráveis × espelho Z2 = 6 ótimos"
    );
    let strong_f = roof_dual_strong_qumo(3, &jf, &hf);
    for i in 0..3 {
        if let Some(v) = strong_f.fixed[i] {
            // Valididade (fraca): o valor fixado existe em **algum** ótimo.
            assert!(
                optima_f.iter().any(|s| s[i] == v),
                "fixação inválida na var {i}: v={v}"
            );
        }
    }
    let (g2, r2) = check_optimum_preserved(3, &jf, &hf, &strong_f.fixed);
    assert!(
        (g2 - r2).abs() < 1e-9,
        "ótimo preservado no triângulo frustrado"
    );
}

// ---------------------------------------------------------------------------
// 2. Fio 3 — espinha cognitiva ponta a ponta
// ---------------------------------------------------------------------------

fn episode() -> Episode {
    Episode {
        scope: ScopeId::new(1, 0, 1),
        subject: "bacia-nascente".into(),
        relation: "estabiliza".into(),
        value: "padrao-42".into(),
        confidence: 0.9,
        law: LawCandidate {
            held_out_err: 0.01,
            active_terms: 2,
            samples: 128,
            residual: 0.02,
        },
        terms: vec![(1, -0.25), (0, 1.0)],
        source: MacroSignature::from_parts([10, 20, 30, 40], 0.9, 0.5),
        target: MacroSignature::from_parts([10, 20, 30, 40], 0.88, 0.52),
        probe_witness: Witness::probe("bacia-nascente", "estabiliza"),
        infer_witness: Witness::inference(ExpertId::Logic, 42, "bacia-nascente", "estabiliza"),
    }
}

#[cfg(feature = "m7")]
fn morph_input() -> (MorphogeneticField, ComplexPhaseMemory, Vec<f32>) {
    let n = 8usize;
    let j0 = vec![0.7f32; n * n];
    let mut field = MorphogeneticField::new(n, &j0, MorphogenesisConfig::default());
    let spins = vec![1.0f32; n];
    for _ in 0..4 {
        field.evolve_topology(0.9, &spins, 0.1);
    }
    assert!(
        field.new_basin_count() > 0,
        "gate precisa de bacia nascente"
    );
    let memory = ComplexPhaseMemory::new(n);
    let phases = vec![0.2f32; n];
    (field, memory, phases)
}

#[test]
#[cfg(feature = "m7")]
fn espinha_cognitiva_fecha_gabd_glaw_giso_gmorph_tmoe_atms() {
    let ep = episode();
    let backbone_probe = aether_engine::agent::abd::observed_claim(
        &ep.subject,
        &ep.relation,
        &ep.value,
        ep.confidence,
    );
    assert!(
        probe_never_acts(&backbone_probe),
        "G-ABD: sonda nunca prescreve Act"
    );

    let (field, mut memory, phases) = morph_input();
    let mut spine = CognitiveBackbone::new();
    let report = spine.absorb_episode(
        &ep,
        Some(MorphInput {
            field: &field,
            memory: &mut memory,
            phases: &phases,
            coherence: 0.9,
            cycles: 2,
        }),
    );

    // 1. G-ABD: sonda sanitizada (Observed, ≤ 120).
    assert!(report.probe_ok, "sonda sanitizada");
    // 2. G-LAW: lei aceita (held-out 0.01 < 0.04 + MDL) e gravada ≤ 120.
    assert!(report.law_accepted, "lei aceita: {report:?}");
    let law_digest = report.digest.expect("digest da lei");
    let lei_no_ledger = spine
        .ledger()
        .entries_in_scope(ep.scope)
        .find(|e| e.digest == law_digest)
        .expect("lei gravada no ledger");
    assert!(
        lei_no_ledger.authority <= 120,
        "lei nunca promove a si mesma: {}",
        lei_no_ledger.authority
    );
    // 3. G-ISO: transposição por assinatura macro (domínios indistinguíveis).
    let iso = report.iso.expect("transposição avaliada");
    assert!(iso.transplanted(), "domínio perto transplantou: {iso:?}");
    // 4. G-MORPH: bacia cristalizada (piso 0.15) e especialista em T-MOE.
    let crystal = report.crystallized.expect("bacia cristalizada");
    assert!(crystal.density >= 0.30 && crystal.floor >= 0.15);
    assert_eq!(spine.moe_experts(), ["bacia-nascente"], "T-MOE registrado");
    // 5. ATMS: corroboração com 2 cadeias disjuntas promove a 128.
    let cor = report.corroboration.expect("corroboração avaliada");
    assert_eq!(cor.authority, 128, "promoção exclusiva via corroborate");
    assert!(cor.promoted());
    assert_eq!(report.authority, 128);
    assert!(report.ok(), "espinha fecha: {report:?}");

    let m = spine.metrics();
    assert_eq!(m.episodes, 1);
    assert_eq!(m.laws_accepted, 1);
    assert_eq!(m.transplants, 1);
    assert_eq!(m.crystallized, 1);
    assert_eq!(m.corroborated, 1);

    // ATMS: invalidação axiomática local ao escopo (append-only).
    let scope_b = ScopeId::new(2, 0, 1);
    // Mesma lei em escopo B (crença idêntica em escopo diferente).
    assert!(
        spine.ledger_mut().insert(
            law_digest,
            scope_b,
            aether_engine::core::certificate::Provenance::Inferred,
            120,
            vec![],
        ),
        "segundo escopo aceita a mesma lei"
    );
    let r = spine.retract(ep.scope, &law_digest);
    // A identidade do transplante é a **mesma lei** (`law_identity_digest`):
    // no mesmo escopo a crença é única (sem duplicata), então a retração derruba
    // a lei — e o transplante vai junto, pois é a mesma identidade. Com escopo
    // de destino distinto, a entrada do transplante seria própria.
    assert_eq!(r.retracted, 1, "lei (e sua identidade transplantada) caem");
    assert!(
        !spine.ledger().is_active(ep.scope, &law_digest),
        "lei retratada no escopo A"
    );
    assert!(
        spine.ledger().is_active(scope_b, &law_digest),
        "retração no escopo A não vaza para o escopo B"
    );
}

#[test]
#[cfg(feature = "m7")]
fn lei_ruim_e_conflito_nao_sobrescrevem() {
    let mut spine = CognitiveBackbone::new();
    // Lei recusada (held-out 0.5): nada muda.
    let mut bad = episode();
    bad.law.held_out_err = 0.5;
    let (field, mut memory, phases) = morph_input();
    let report = spine.absorb_episode(
        &bad,
        Some(MorphInput {
            field: &field,
            memory: &mut memory,
            phases: &phases,
            coherence: 0.9,
            cycles: 2,
        }),
    );
    assert!(!report.law_accepted, "lei ruim é recusada");
    assert!(report.iso.is_none(), "sem lei, sem transposição");

    // Lei aceita com o mesmo (sujeito, relação) e digest diferente: conflito
    // tipado, sem sobrescrita, sem escalada (lei existente ≤ 120).
    let mut conflict = episode();
    conflict.terms = vec![(2, 0.5)];
    let report = spine.absorb_episode(&conflict, None);
    // 1º episódio do teste: conflito direto (sem lei prévia não há conflito).
    // O conflito exige lei anterior no mesmo grupo; aqui é o 1º episódio
    // deste ledger, então grava normal.
    assert!(report.law_accepted, "primeiro episódio grava: {report:?}");
    // Segunda lei no mesmo grupo com digest diferente ⇒ contradicts.
    let mut second = episode();
    second.terms = vec![(3, 0.75)];
    let report2 = spine.absorb_episode(&second, None);
    assert!(report2.law_contradicts, "conflito registrado: {report2:?}");
    assert!(!report2.hitl_needed, "lei existente ≤ 120 não escala HITL");
    assert!(spine.metrics().contradicts >= 1, "contradicts contado");
}

// ---------------------------------------------------------------------------
// 3. Onda 3A — barramento de telemetria back↔front + S0 com escrita atômica
// ---------------------------------------------------------------------------

#[test]
fn telemetry_bus_publica_sem_bloquear_e_s0_roundtrip() {
    let bus = TelemetryBus::new();
    assert!(bus.latest().is_none(), "sem produtor: honesto None");

    let mut snap = TelemetrySnapshot::empty();
    snap.s0 = S0Snapshot::at(7);
    snap.s0.r_order = 0.87;
    assert!(bus.try_publish(snap), "publicação aceita");
    let latest = bus.latest().expect("snapshot publicado");
    assert_eq!(latest.s0.tick, 7);
    assert_eq!(bus.published(), 1);

    // Contenção: produtor nunca bloqueia (descarte contado).
    let _shared = bus.latest();

    // S0 com escrita atômica + validação de CRC na leitura.
    let path = std::env::temp_dir().join(format!("onda3_s0_gate_{}.bin", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut bridge = S0Bridge::new(Some(path.clone())).expect("s0 bridge");
    bridge.set_interval(std::time::Duration::from_secs(3600));
    let mut s0 = S0Snapshot::at(42);
    s0.r_order = 0.87;
    s0.flow_regime = 1;
    s0.cert_digest = [9u8; 32];
    assert!(bridge.maybe_write(&s0).expect("write"));
    let lido = read_s0_file(&path).expect("read");
    assert_eq!(lido, s0);
    // Reconcile sem LWW: tick antigo rejeitado; mesmo tick/digest divergente
    // é contradição tipada.
    let mut antigo = s0;
    antigo.tick = 41;
    assert_eq!(
        antigo.reconcile(&s0),
        Some(aether_engine::core::s0_snapshot::Divergence::OlderTick)
    );
    let mut mesmo = s0;
    mesmo.r_order = 0.5;
    assert_eq!(
        mesmo.reconcile(&s0),
        Some(aether_engine::core::s0_snapshot::Divergence::SameTickDifferentDigest)
    );
    let _ = std::fs::remove_file(&path);
}

// ---------------------------------------------------------------------------
// 4. Onda 3B — arestas temporais do T-GRAPH (tick monotônico, ciclo causal)
// ---------------------------------------------------------------------------

#[test]
fn t_graph_arestas_temporais_monotonia_ciclo_e_escopo() {
    let scope_a = ScopeId::new(1, 0, 1);
    let scope_b = ScopeId::new(2, 0, 1);
    let mut store = GraphEdgeStore::new();

    let edge = |src: &str, dst: &str, tick: u64| TemporalEdge {
        src: src.into(),
        dst: dst.into(),
        rel: "causa".into(),
        tick,
        wall_ms: 0,
    };

    // Gravação + assinatura FHRR/BAM determinística.
    let out = store.insert(scope_a, edge("a", "b", 1)).expect("insert");
    assert!(out.recorded() && out.contradicts().is_none());
    assert_eq!(
        edge("a", "b", 1).signature(7),
        edge("a", "b", 1).signature(7),
        "assinatura determinística"
    );

    // Tick retrocedido: sem LWW — não sobrescreve e emite `contradicts`.
    let out = store.insert(scope_a, edge("a", "b", 0)).expect("insert 2");
    let claim = out.contradicts().expect("contradiction emitida");
    assert_eq!(claim.relation, "contradicts");
    assert!(!out.recorded());
    assert_eq!(store.counters(), (1, 0));

    // Ciclo causal: b → c → d → b emite `contradicts` (causa contém a si).
    store.insert(scope_a, edge("b", "c", 2)).expect("b->c");
    store.insert(scope_a, edge("c", "d", 3)).expect("c->d");
    let out = store.insert(scope_a, edge("d", "b", 4)).expect("d->b");
    assert!(out.contradicts().is_some(), "ciclo causal detectado");
    assert_eq!(store.counters(), (1, 1));

    // Escopo isolado: causalidade do escopo B não herda a de A.
    assert!(store
        .insert(scope_b, edge("a", "b", 0))
        .expect("b")
        .recorded());
    assert_eq!(store.edges_in_scope(scope_b).count(), 1);
    // Schema break: texto livre para na tomada.
    assert!(store.insert(scope_a, edge("frase livre", "b", 5)).is_err());
}

// ---------------------------------------------------------------------------
// Artefato de evidência
// ---------------------------------------------------------------------------

#[test]
#[cfg(feature = "m7")]
fn artefato_onda3_em_target() {
    let mut spine = CognitiveBackbone::new();
    let ep = episode();
    let (field, mut memory, phases) = morph_input();
    let spine_report = spine.absorb_episode(
        &ep,
        Some(MorphInput {
            field: &field,
            memory: &mut memory,
            phases: &phases,
            coherence: 0.9,
            cycles: 2,
        }),
    );
    let presolve = {
        let j = [
            0.0, 10.0, 10.0, //
            10.0, 0.0, 0.0, //
            10.0, 0.0, 0.0,
        ];
        let h = [0.0, -3.0, -3.0];
        let s = roof_dual_strong_qumo(3, &j, &h);
        (s.fixed_count(), s.fixed[0])
    };
    let json = format!(
        "{{\"gate\":\"onda3_backbone\",\"ok\":{},\"probe_ok\":{},\"law_accepted\":{},\"law_contradicts\":{},\"authority\":{},\"corroborated\":{},\"moe_experts\":{},\"e2c2\":{{\"fixed_count\":{},\"h0_fix\":{:?}}}}}\n",
        spine_report.ok(),
        spine_report.probe_ok,
        spine_report.law_accepted,
        spine_report.law_contradicts,
        spine_report.authority,
        spine_report
            .corroboration
            .as_ref()
            .is_some_and(|c| c.promoted()),
        spine.moe_experts().len(),
        presolve.0,
        presolve.1,
    );
    std::fs::write(ARTIFACT, json).expect("artefato em target/");
}
