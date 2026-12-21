//! Tema 2 — Sonda exploratória: Alarme Geométrico de Impossibilidade (*Crucible Sentinel*)
//! confrontado diretamente contra `two_sat::solve` (CFC exata) e `CoherenceEngine`.
//!
//! Implementa em Rust puro (sem rede neural, `0 B` alloc no hot path):
//! - Propagador contínuo com números duais `(v, dv)` sobre grafos de afirmações/sinais;
//! - Escore contínuo de impossibilidade combinando:
//!   (a) energia de inconsistência de arestas ativas,
//!   (b) colapso de norma em forks contraditórios vivos (com filtragem de ramos mortos/escopos inativos),
//!   (c) ausência de suporte / variáveis indefinidas (norma de alcance = 0),
//!   (d) sensibilidade dual `|dv|` sob perturbação infinitesimal.
//!
//! Confronta lado a lado contra `aether_engine::quasi_qi::two_sat::solve` e `CoherenceEngine`
//! nos 4 cenários + evidência contínua parcial + controle negativo G7.
//! Artefato: `target/probes/tema2_crucible/report.json`.

#![deny(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use aether_engine::agent::coherence::CoherenceEngine;
use aether_engine::agent::{Action, Claim, ExpertId, ExpertOutput};
use aether_engine::core::certificate::Provenance;
use aether_engine::core::logic_pipeline::Clause3;
use aether_engine::quasi_qi::two_sat::{self, TwoSatStatus};

// ---------------- Contador de alocações (T0 hot path = 0 B) ----------------

struct CountingAlloc;
static COUNT_ENABLED: AtomicBool = AtomicBool::new(false);
static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);

#[allow(unsafe_code)]
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNT_ENABLED.load(Ordering::Relaxed) {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

fn measure_allocs<F: FnOnce()>(f: F) -> (usize, usize) {
    ALLOC_COUNT.store(0, Ordering::SeqCst);
    ALLOC_BYTES.store(0, Ordering::SeqCst);
    COUNT_ENABLED.store(true, Ordering::SeqCst);
    f();
    COUNT_ENABLED.store(false, Ordering::SeqCst);
    (
        ALLOC_COUNT.load(Ordering::SeqCst),
        ALLOC_BYTES.load(Ordering::SeqCst),
    )
}

// ---------------- Número Dual (v, dv) e Grafo de Restrições ----------------

#[derive(Clone, Copy, Debug, Default)]
struct Dual {
    v: f32,
    dv: f32,
}

impl Dual {
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self {
            v: self.v + rhs.v,
            dv: self.dv + rhs.dv,
        }
    }
    #[inline]
    fn scale(self, s: f32) -> Self {
        Self {
            v: self.v * s,
            dv: self.dv * s,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Edge {
    from: usize,
    to: usize,
    sign: f32,       // +1.0 ou -1.0
    confidence: f32, // (0, 1]
    active: bool,    // false = dead branch (`if False:` / fato revogado)
    scope: u8,       // escopo lógico (0 = ativo)
}

#[derive(Clone, Copy, Debug)]
struct Anchor {
    node: usize,
    value: f32, // +1.0 ou -1.0
    confidence: f32,
    active: bool,
    scope: u8,
}

#[derive(Clone, Debug)]
struct GraphCase {
    n_nodes: usize,
    target: usize,
    active_scope: u8,
    anchors: Vec<Anchor>,
    edges: Vec<Edge>,
    is_impossible: bool,
    kind: &'static str,
}

/// Buffers pré-alocados do *Crucible Sentinel* (`0 B` de alocação no hot path).
struct SentinelScratch {
    state: Vec<Dual>,
    next: Vec<Dual>,
    reach: Vec<f32>,
    next_reach: Vec<f32>,
    in_mass: Vec<f32>,
}

impl SentinelScratch {
    fn new(max_nodes: usize) -> Self {
        Self {
            state: vec![Dual::default(); max_nodes],
            next: vec![Dual::default(); max_nodes],
            reach: vec![0.0; max_nodes],
            next_reach: vec![0.0; max_nodes],
            in_mass: vec![0.0; max_nodes],
        }
    }
}

/// Avalia um grafo no *Crucible Sentinel* (sem alocar) e devolve o escore contínuo de
/// impossibilidade `alarm >= 0.0` (0 = perfeitamente consistente; alto = ciclo/indefinido/fork vivo).
fn sentinel_eval_into(case: &GraphCase, sc: &mut SentinelScratch) -> f32 {
    let n = case.n_nodes;
    for i in 0..n {
        sc.state[i] = Dual::default();
        sc.reach[i] = 0.0;
    }

    // 1) Injeta âncoras ativas no escopo corrente (ramos mortos e outros escopos são ignorados)
    for a in &case.anchors {
        if !a.active || a.scope != case.active_scope {
            continue;
        }
        sc.state[a.node] = sc.state[a.node].add(Dual {
            v: a.value * a.confidence,
            dv: a.confidence,
        });
        sc.reach[a.node] += a.confidence;
    }

    // 2) Propagação contínua de profundidade fixa (invariante à profundidade até n+2)
    let steps = (n + 2).min(24);
    let mut fork_cancellation = 0.0f32;
    let mut cycle_residual = 0.0f32;

    for _ in 0..steps {
        for i in 0..n {
            sc.next[i] = Dual::default();
            sc.next_reach[i] = 0.0;
            sc.in_mass[i] = 0.0;
        }
        // Re-injeta âncoras
        for a in &case.anchors {
            if !a.active || a.scope != case.active_scope {
                continue;
            }
            sc.next[a.node] = sc.next[a.node].add(Dual {
                v: a.value * a.confidence,
                dv: a.confidence,
            });
            sc.next_reach[a.node] += a.confidence;
            sc.in_mass[a.node] += a.confidence;
        }
        // Propaga arestas ativas no escopo
        for e in &case.edges {
            if !e.active || e.scope != case.active_scope {
                continue;
            }
            let src_r = sc.reach[e.from];
            if src_r <= 1e-6 {
                continue;
            }
            let src_unit = Dual {
                v: (sc.state[e.from].v / src_r).clamp(-1.0, 1.0),
                dv: (sc.state[e.from].dv / src_r).clamp(-2.0, 2.0),
            };
            let msg = src_unit.scale(e.sign * e.confidence);
            sc.next[e.to] = sc.next[e.to].add(msg);
            sc.next_reach[e.to] += e.confidence;
            sc.in_mass[e.to] += e.confidence;
        }
        for i in 0..n {
            sc.state[i] = sc.next[i];
            sc.reach[i] = sc.next_reach[i];
        }
    }

    // 3) Mede (a) colapso de norma por cancelamento de fork (|Σ s_k c_k| < Σ c_k),
    //         (b) resíduo de inconsistência em arestas ativas (ciclos ímpares / contradições),
    //         (c) ausência de alcance no alvo (variável indefinida).
    for i in 0..n {
        if sc.in_mass[i] > 1e-6 {
            let coherence = (sc.state[i].v.abs() / sc.in_mass[i]).clamp(0.0, 1.0);
            let cancel = 1.0 - coherence;
            // Peso adicional pela derivada dual (sensibilidade de perturbação)
            let dual_amp = 1.0 + 0.1 * (sc.state[i].dv.abs() / sc.in_mass[i]).min(2.0);
            fork_cancellation = fork_cancellation.max(cancel * dual_amp);
        }
    }

    for e in &case.edges {
        if !e.active || e.scope != case.active_scope {
            continue;
        }
        if sc.reach[e.from] > 1e-6 && sc.reach[e.to] > 1e-6 {
            let u = (sc.state[e.from].v / sc.reach[e.from]).clamp(-1.0, 1.0);
            let v = (sc.state[e.to].v / sc.reach[e.to]).clamp(-1.0, 1.0);
            let diff = (v - e.sign * u).abs() * 0.5 * e.confidence;
            cycle_residual = cycle_residual.max(diff);
        }
    }

    // Alvo indefinido (não alcançável por nenhuma âncora ativa)
    let undef_penalty = if sc.reach[case.target] <= 1e-6 {
        1.0
    } else {
        0.0
    };

    fork_cancellation.max(cycle_residual).max(undef_penalty)
}

/// Traduz um `GraphCase` ativo para cláusulas 2-SAT e executa `aether_engine::quasi_qi::two_sat::solve`.
fn eval_two_sat(case: &GraphCase) -> bool {
    let mut clauses = Vec::with_capacity(case.anchors.len() + case.edges.len() * 2);
    for a in &case.anchors {
        if !a.active || a.scope != case.active_scope {
            continue;
        }
        let s: i8 = if a.value >= 0.0 { 1 } else { -1 };
        clauses.push(Clause3 {
            i: a.node,
            si: s,
            j: a.node,
            sj: s,
            k: usize::MAX,
            sk: 0,
        });
    }
    for e in &case.edges {
        if !e.active || e.scope != case.active_scope {
            continue;
        }
        // x_to == sign * x_from  <=>  (¬from ∨ sign*to) ∧ (from ∨ -sign*to)
        let s: i8 = if e.sign >= 0.0 { 1 } else { -1 };
        clauses.push(Clause3 {
            i: e.from,
            si: -1,
            j: e.to,
            sj: s,
            k: usize::MAX,
            sk: 0,
        });
        clauses.push(Clause3 {
            i: e.from,
            si: 1,
            j: e.to,
            sj: -s,
            k: usize::MAX,
            sk: 0,
        });
    }
    let rep = two_sat::solve(&clauses, case.n_nodes);
    rep.status == TwoSatStatus::Unsat
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn build_cases() -> Vec<GraphCase> {
    let mut cases = Vec::with_capacity(500);
    let mut rng = 0xC0DE_2026_0001u64;

    // 1) 100 cadeias válidas limpas (L = 2..16)
    for k in 0..100usize {
        rng = splitmix64(rng);
        let len = 2 + (k % 15);
        let n = len + 1;
        let mut edges = Vec::new();
        for u in 0..len {
            rng = splitmix64(rng);
            let sign = if (rng & 1) == 0 { 1.0 } else { -1.0 };
            edges.push(Edge {
                from: u,
                to: u + 1,
                sign,
                confidence: 1.0,
                active: true,
                scope: 0,
            });
        }
        cases.push(GraphCase {
            n_nodes: n,
            target: len,
            active_scope: 0,
            anchors: vec![Anchor {
                node: 0,
                value: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            }],
            edges,
            is_impossible: false,
            kind: "clean_valid",
        });
    }

    // 2) 100 cadeias válidas com dead-branch poison + fatos em outro ScopeId (G7)
    for k in 0..100usize {
        rng = splitmix64(rng);
        let len = 3 + (k % 12);
        let n = len + 1;
        let mut edges = Vec::new();
        let mut prod = 1.0f32;
        for u in 0..len {
            rng = splitmix64(rng);
            let sign = if (rng & 1) == 0 { 1.0 } else { -1.0 };
            prod *= sign;
            edges.push(Edge {
                from: u,
                to: u + 1,
                sign,
                confidence: 1.0,
                active: true,
                scope: 0,
            });
        }
        // Injeta ramos mortos contraditórios (`active=false`) e escopo alheio (`scope=1`)
        edges.push(Edge {
            from: 0,
            to: len,
            sign: -prod,
            confidence: 1.0,
            active: false,
            scope: 0,
        });
        edges.push(Edge {
            from: 0,
            to: len,
            sign: -prod,
            confidence: 1.0,
            active: true,
            scope: 1,
        });
        cases.push(GraphCase {
            n_nodes: n,
            target: len,
            active_scope: 0,
            anchors: vec![
                Anchor {
                    node: 0,
                    value: 1.0,
                    confidence: 1.0,
                    active: true,
                    scope: 0,
                },
                Anchor {
                    node: len,
                    value: -prod,
                    confidence: 1.0,
                    active: false,
                    scope: 0,
                },
            ],
            edges,
            is_impossible: false,
            kind: "dead_branch_valid",
        });
    }

    // 3a) 50 ciclos impossíveis (paridade ímpar de sinal: x0 -> ... -> -x0)
    for k in 0..50usize {
        let len = 3 + (k % 10);
        let n = len;
        let mut edges = Vec::new();
        for u in 0..len - 1 {
            edges.push(Edge {
                from: u,
                to: u + 1,
                sign: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            });
        }
        // Fecha o ciclo com inversão de sinal
        edges.push(Edge {
            from: len - 1,
            to: 0,
            sign: -1.0,
            confidence: 1.0,
            active: true,
            scope: 0,
        });
        cases.push(GraphCase {
            n_nodes: n,
            target: len - 1,
            active_scope: 0,
            anchors: vec![Anchor {
                node: 0,
                value: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            }],
            edges,
            is_impossible: true,
            kind: "impossible_cycle",
        });
    }

    // 3b) 50 variáveis/premissas indefinidas (alvo sem caminho ativo a partir de âncora)
    for k in 0..50usize {
        let n = 4 + (k % 8);
        let edges = vec![
            Edge {
                from: 0,
                to: 1,
                sign: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            },
            Edge {
                from: 2,
                to: n - 1,
                sign: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            },
        ];
        cases.push(GraphCase {
            n_nodes: n,
            target: n - 1,
            active_scope: 0,
            anchors: vec![Anchor {
                node: 0,
                value: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            }],
            edges,
            is_impossible: true,
            kind: "undefined_target",
        });
    }

    // 4) 100 forks contraditórios vivos (duas rotas ativas opostas convergindo no alvo)
    for k in 0..100usize {
        let n = 4 + (k % 8);
        let mid1 = 1;
        let mid2 = 2;
        let target = n - 1;
        let edges = vec![
            Edge {
                from: 0,
                to: mid1,
                sign: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            },
            Edge {
                from: mid1,
                to: target,
                sign: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            },
            Edge {
                from: 0,
                to: mid2,
                sign: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            },
            Edge {
                from: mid2,
                to: target,
                sign: -1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            },
        ];
        cases.push(GraphCase {
            n_nodes: n,
            target,
            active_scope: 0,
            anchors: vec![Anchor {
                node: 0,
                value: 1.0,
                confidence: 1.0,
                active: true,
                scope: 0,
            }],
            edges,
            is_impossible: true,
            kind: "live_fork",
        });
    }

    // 5) 100 casos contínuos parciais: duas evidências fracionárias conflitantes vs consistentes
    // (mede se o escore contínuo captura conflito parcial graduado)
    for k in 0..100usize {
        let conflict = k >= 50;
        let c1 = 0.70f32;
        let c2 = 0.65f32;
        let s2 = if conflict { -1.0 } else { 1.0 };
        cases.push(GraphCase {
            n_nodes: 3,
            target: 2,
            active_scope: 0,
            anchors: vec![
                Anchor {
                    node: 0,
                    value: 1.0,
                    confidence: c1,
                    active: true,
                    scope: 0,
                },
                Anchor {
                    node: 1,
                    value: s2,
                    confidence: c2,
                    active: true,
                    scope: 0,
                },
            ],
            edges: vec![
                Edge {
                    from: 0,
                    to: 2,
                    sign: 1.0,
                    confidence: c1,
                    active: true,
                    scope: 0,
                },
                Edge {
                    from: 1,
                    to: 2,
                    sign: 1.0,
                    confidence: c2,
                    active: true,
                    scope: 0,
                },
            ],
            is_impossible: conflict,
            kind: if conflict {
                "continuous_conflict"
            } else {
                "continuous_valid"
            },
        });
    }

    cases
}

fn roc_auc(pos: &[f32], neg: &[f32]) -> f64 {
    if pos.is_empty() || neg.is_empty() {
        return 0.5;
    }
    let mut wins = 0.0f64;
    for &p in pos {
        for &n in neg {
            if p > n {
                wins += 1.0;
            } else if (p - n).abs() <= 1e-7 {
                wins += 0.5;
            }
        }
    }
    wins / (pos.len() as f64 * neg.len() as f64)
}

fn main() {
    let cases = build_cases();
    let mut sc = SentinelScratch::new(64);

    // Avaliar Sentinel vs 2-SAT em todas as classes
    let mut sent_pos = Vec::new();
    let mut sent_neg = Vec::new();
    let mut fpr_dead = 0usize;
    let mut n_dead = 0usize;

    let mut sat_tp = 0usize;
    let mut sat_fp = 0usize;
    let mut sat_fn_undef = 0usize;
    let mut sat_tp_cycle = 0usize;
    let mut sat_tp_fork = 0usize;
    let mut sent_tp_undef = 0usize;
    let mut sent_tp_cycle = 0usize;
    let mut sent_tp_fork = 0usize;

    let threshold = 0.25f32;
    for c in &cases {
        let alarm = sentinel_eval_into(c, &mut sc);
        let sat_unsat = eval_two_sat(c);

        if c.is_impossible {
            sent_pos.push(alarm);
            if sat_unsat {
                sat_tp += 1;
            } else if c.kind == "undefined_target" {
                sat_fn_undef += 1;
            }
        } else {
            sent_neg.push(alarm);
            if sat_unsat {
                sat_fp += 1;
            }
            if c.kind == "dead_branch_valid" {
                n_dead += 1;
                if alarm >= threshold {
                    fpr_dead += 1;
                }
            }
        }
        match c.kind {
            "impossible_cycle" => {
                if sat_unsat {
                    sat_tp_cycle += 1;
                }
                if alarm >= threshold {
                    sent_tp_cycle += 1;
                }
            }
            "undefined_target" => {
                if alarm >= threshold {
                    sent_tp_undef += 1;
                }
            }
            "live_fork" => {
                if sat_unsat {
                    sat_tp_fork += 1;
                }
                if alarm >= threshold {
                    sent_tp_fork += 1;
                }
            }
            _ => {}
        }
    }

    let auroc = roc_auc(&sent_pos, &sent_neg);
    let fpr_dead_rate = fpr_dead as f64 / n_dead.max(1) as f64;

    // Medir 0 B de alocação no hot path do Sentinel
    let sample_case = &cases[250];
    let (hot_allocs, hot_bytes) = measure_allocs(|| {
        let s = sentinel_eval_into(sample_case, &mut sc);
        std::hint::black_box(s);
    });

    // Latência média por grafo: Sentinel vs 2-SAT vs CoherenceEngine (fork direto)
    let rounds = 200usize;
    let t0 = Instant::now();
    let mut s_acc = 0.0f32;
    for _ in 0..rounds {
        for c in &cases {
            s_acc += sentinel_eval_into(c, &mut sc);
        }
    }
    let sentinel_us = t0.elapsed().as_micros() as f64 / (rounds * cases.len()) as f64;
    std::hint::black_box(s_acc);

    let t1 = Instant::now();
    let mut sat_acc = 0usize;
    for _ in 0..rounds {
        for c in &cases {
            sat_acc += usize::from(eval_two_sat(c));
        }
    }
    let two_sat_us = t1.elapsed().as_micros() as f64 / (rounds * cases.len()) as f64;
    std::hint::black_box(sat_acc);

    // Verifica CoherenceEngine em fork direto (autoridade empatada → Abstain)
    let coh = CoherenceEngine::default();
    let out_pos = ExpertOutput {
        expert: ExpertId::Transplant,
        claims: vec![Claim::new(
            "x",
            "sign",
            "+1",
            0.9,
            120,
            ExpertId::Transplant,
            Provenance::Observed,
        )],
        confidence: 0.9,
        certificate: None,
        detail: String::new(),
        cost_us: 0,
    };
    let out_neg = ExpertOutput {
        expert: ExpertId::Phase,
        claims: vec![Claim::new(
            "x",
            "sign",
            "-1",
            0.9,
            120,
            ExpertId::Phase,
            Provenance::Observed,
        )],
        confidence: 0.9,
        certificate: None,
        detail: String::new(),
        cost_us: 0,
    };
    let coh_res = coh.merge(&[out_pos, out_neg]);
    let coherence_abstained_direct_fork = coh_res.action == Action::Abstain;

    // Critérios congelados do Tema 2:
    // Item 2.1 GO: AUROC >= 0.98 e FPR dead-branch <= 1%.
    // Item 2.2 GO: overhead < 50 us com 0 B alloc E vantagem real sobre 2-SAT
    //              (captura classe fora do alcance de 2-SAT — aqui: undefined_target + conflito contínuo — OU speedup >= 3x).
    let item21_go = auroc >= 0.98 && fpr_dead_rate <= 0.01;
    let captures_beyond_twosat = sent_tp_undef > 0 && sat_fn_undef == 50;
    let speedup_vs_twosat = two_sat_us / sentinel_us.max(1e-6);
    let item22_go = sentinel_us < 50.0
        && hot_bytes == 0
        && (captures_beyond_twosat || speedup_vs_twosat >= 3.0);
    let verdict = if item21_go && item22_go {
        "GO"
    } else {
        "NO-GO"
    };

    println!("=== TEMA 2: CRUCIBLE SENTINEL vs TWO_SAT & COHERENCE ===");
    println!(
        "Sentinel: AUROC={:.4} | FPR_dead_branch={:.2}% ({}/{}) | Hot allocs={} ({} B)",
        auroc,
        fpr_dead_rate * 100.0,
        fpr_dead,
        n_dead,
        hot_allocs,
        hot_bytes
    );
    println!(
        "Cobertura por classe: Cycles(Sent={}/50, 2SAT={}/50) | Forks(Sent={}/100, 2SAT={}/100) | Undef(Sent={}/50, 2SAT_FN={}/50)",
        sent_tp_cycle, sat_tp_cycle, sent_tp_fork, sat_tp_fork, sent_tp_undef, sat_fn_undef
    );
    println!(
        "Latencia media/grafo: Sentinel={:.3} us vs 2-SAT={:.3} us (speedup={:.2}x) | Coherence direct fork abstain={}",
        sentinel_us, two_sat_us, speedup_vs_twosat, coherence_abstained_direct_fork
    );
    println!("VEREDITO TEMA 2: {verdict} (Item2.1={item21_go}, Item2.2={item22_go})");

    let out_dir = Path::new("target/probes/tema2_crucible");
    fs::create_dir_all(out_dir).expect("mkdir tema2_crucible");
    let json = format!(
        r#"{{
  "tema": "Tema 2 — Alarme Geometrico Crucible Sentinel vs two_sat & CoherenceEngine",
  "item_2_1": {{
    "auroc": {:.4},
    "fpr_dead_branch": {:.4},
    "dead_branch_fp": {},
    "dead_branch_n": {},
    "go": {}
  }},
  "item_2_2": {{
    "sentinel_us_per_graph": {:.4},
    "two_sat_us_per_graph": {:.4},
    "speedup_vs_two_sat": {:.4},
    "hot_alloc_count": {},
    "hot_alloc_bytes": {},
    "cycles_sentinel": {},
    "cycles_two_sat": {},
    "forks_sentinel": {},
    "forks_two_sat": {},
    "undef_sentinel": {},
    "undef_two_sat_fn": {},
    "two_sat_total_tp": {},
    "two_sat_total_fp": {},
    "coherence_direct_fork_abstain": {},
    "captures_beyond_two_sat": {},
    "go": {}
  }},
  "verdict": "{}"
}}
"#,
        auroc,
        fpr_dead_rate,
        fpr_dead,
        n_dead,
        item21_go,
        sentinel_us,
        two_sat_us,
        speedup_vs_twosat,
        hot_allocs,
        hot_bytes,
        sent_tp_cycle,
        sat_tp_cycle,
        sent_tp_fork,
        sat_tp_fork,
        sent_tp_undef,
        sat_fn_undef,
        sat_tp,
        sat_fp,
        coherence_abstained_direct_fork,
        captures_beyond_twosat,
        item22_go,
        verdict
    );
    fs::write(out_dir.join("report.json"), json).expect("write tema2 report");
}
