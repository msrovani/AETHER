//! Sonda isolada GI-02: limiares conformal P6 (Mondrian, semi-bandit, pseudo-scores).
//!
//! Não promove o gate E1, não altera T0, não liga EmbedPort, não remede P6 v4
//! e não afina T. Platt 2-feat da v4 permanece congelado (T=1). Literatura em
//! quarentena: princípio matemático transferido, papers não lidos neste turno.
//!
//! ```text
//! cargo run --release --example p6_conformal_gi02 --features agent
//! ```
//!
//! Artefato de medição: `target/p6_conformal_gi02.json`.
//! O pré-registro em `data/p6_conformal_probe_2026-12-19_cursorworker.json`
//! permanece UNKNOWN até a fila serial medir.

#![cfg(feature = "agent")]

use aether_engine::core::canonical::CanonicalHasher;
use aether_engine::json::Json;
use aether_engine::quasi_qi::semantic_edge::{conformal_tau, Calibration, SemanticEdge, SEM_DIM};
use aether_engine::quasi_qi::zca::Zca;

const OOD_MANIFEST_PATH: &str = "data/e1_ood_manifest.json";
const ARTIFACT_PATH: &str = "target/p6_conformal_gi02.json";
const PREREG_KEY: &str = "md/L3/mcp/1797698239658134";
const ALPHA: f64 = 0.05;
const SUPPORT_MIN: f64 = 0.95;
const PLATT_A: f64 = 8.074974;
const PLATT_C: f64 = 5.654862;
const PLATT_B: f64 = -3.147576;
const CONCEPTS: usize = 16;
const MIX_TAPS: usize = 8;
const TAU: f32 = std::f32::consts::TAU;

fn next_u64(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

fn next_f32(seed: &mut u64) -> f32 {
    (next_u64(seed) >> 40) as f32 / (1u64 << 24) as f32
}

fn gauss(seed: &mut u64) -> f32 {
    let u1 = next_f32(seed).max(f32::MIN_POSITIVE);
    let u2 = next_f32(seed);
    (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

fn unit(v: &mut [f32]) {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    for x in v.iter_mut() {
        *x /= norm;
    }
}

struct SemanticWorld {
    concepts: Vec<Vec<f32>>,
    mix_idx: Vec<usize>,
    mix_sign: Vec<f32>,
    scale: Vec<f32>,
}

impl SemanticWorld {
    fn new(seed: u64) -> Self {
        let mut rng = seed | 1;
        let concepts: Vec<Vec<f32>> = (0..CONCEPTS)
            .map(|_| {
                let mut v: Vec<f32> = (0..SEM_DIM).map(|_| gauss(&mut rng)).collect();
                unit(&mut v);
                v
            })
            .collect();
        let mut mix_idx = Vec::with_capacity(SEM_DIM * MIX_TAPS);
        let mut mix_sign = Vec::with_capacity(SEM_DIM * MIX_TAPS);
        for _ in 0..SEM_DIM {
            for _ in 0..MIX_TAPS {
                mix_idx.push((next_u64(&mut rng) as usize) % SEM_DIM);
                mix_sign.push(if next_u64(&mut rng) & 1 == 0 {
                    1.0
                } else {
                    -1.0
                });
            }
        }
        let scale: Vec<f32> = (0..SEM_DIM)
            .map(|i| 1.0 / (1.0 + (i % 64) as f32 / 8.0))
            .collect();
        Self {
            concepts,
            mix_idx,
            mix_sign,
            scale,
        }
    }

    fn sample(&self, latent: &[f32], noise: f32, rng: &mut u64) -> Vec<f32> {
        let mut out = vec![0.0f32; SEM_DIM];
        for (i, o) in out.iter_mut().enumerate() {
            let mut acc = 0.0f32;
            for t in 0..MIX_TAPS {
                acc += self.mix_sign[i * MIX_TAPS + t] * latent[self.mix_idx[i * MIX_TAPS + t]];
            }
            *o = acc * self.scale[i] + noise * gauss(rng) * self.scale[i];
        }
        out
    }

    fn concept_sample(&self, c: usize, noise: f32, rng: &mut u64) -> Vec<f32> {
        self.sample(&self.concepts[c], noise, rng)
    }

    fn ood_sample(&self, noise: f32, rng: &mut u64) -> Vec<f32> {
        let latent: Vec<f32> = (0..SEM_DIM).map(|_| gauss(rng)).collect();
        self.sample(&latent, noise, rng)
    }
}

struct OodClass {
    name: String,
    kind: String,
    seed: u64,
    samples: usize,
    scale: f32,
    noise: f32,
}

fn load_ood_manifest() -> (String, Vec<OodClass>) {
    let text = std::fs::read_to_string(OOD_MANIFEST_PATH).expect("manifesto OOD ausente");
    let doc = Json::parse(&text).expect("manifesto OOD invalido");
    let classes = doc
        .get("classes")
        .and_then(Json::as_arr)
        .expect("campo classes")
        .iter()
        .map(|c| OodClass {
            name: c
                .get("name")
                .and_then(Json::as_str)
                .expect("name")
                .to_string(),
            kind: c
                .get("kind")
                .and_then(Json::as_str)
                .expect("kind")
                .to_string(),
            seed: u64::from_str_radix(
                c.get("seed")
                    .and_then(Json::as_str)
                    .expect("seed")
                    .trim_start_matches("0x"),
                16,
            )
            .expect("seed hex"),
            samples: c.get("samples").and_then(Json::as_u64).expect("samples") as usize,
            scale: c.get("scale").and_then(Json::as_f64).unwrap_or(1.0) as f32,
            noise: c.get("noise").and_then(Json::as_f64).unwrap_or(0.1) as f32,
        })
        .collect();
    (text, classes)
}

fn ood_sample(
    class: &OodClass,
    world: &SemanticWorld,
    foreign: &SemanticWorld,
    i: usize,
    rng: &mut u64,
) -> Vec<f32> {
    match class.kind.as_str() {
        "random_latent" => world.ood_sample(class.noise, rng),
        "uniform" => (0..SEM_DIM).map(|_| next_f32(rng) * 2.0 - 1.0).collect(),
        "foreign_concept" => foreign.concept_sample(i % CONCEPTS, class.noise, rng),
        "amplitude" => world
            .concept_sample(i % CONCEPTS, class.noise, rng)
            .iter()
            .map(|x| x * class.scale)
            .collect(),
        "heavy_noise" => world.concept_sample(i % CONCEPTS, class.noise, rng),
        other => panic!("classe OOD desconhecida: {other}"),
    }
}

fn cached_zca(corpus: &[Vec<f32>]) -> Zca {
    let mut h = CanonicalHasher::new();
    h.feed_str("zca-cache/1");
    h.feed_u64(corpus.len() as u64);
    for sample in corpus {
        h.feed_u64(sample.len() as u64);
        for v in sample {
            h.feed_u32(v.to_bits());
        }
    }
    let digest = h.finish();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let cache = std::path::Path::new("target/zca_cache_1024.bin");
    let key = std::path::Path::new("target/zca_cache_1024.sha256");
    if std::fs::read_to_string(key).ok().as_deref() == Some(hex.as_str()) {
        if let Ok(bytes) = std::fs::read(cache) {
            if let Ok(zca) = Zca::from_bytes(&bytes) {
                return zca;
            }
        }
    }
    let zca = Zca::fit(corpus, 1e-2).expect("zca 1024");
    std::fs::create_dir_all("target").expect("target");
    let _ = std::fs::write(cache, zca.to_bytes());
    let _ = std::fs::write(key, &hex);
    zca
}

fn fit_edge() -> (SemanticWorld, SemanticEdge) {
    let seed = 0xE1_2026;
    let world = SemanticWorld::new(seed);
    let mut rng = seed | 1;
    let corpus: Vec<Vec<f32>> = (0..1_100)
        .map(|i| world.concept_sample(i % CONCEPTS, 0.05, &mut rng))
        .collect();
    let supports_raw: Vec<Vec<f32>> = (0..CONCEPTS)
        .map(|c| world.concept_sample(c, 0.0, &mut rng))
        .collect();
    let edge = SemanticEdge::fit_with_zca(cached_zca(&corpus), &supports_raw, seed).expect("edge");
    (world, edge)
}

fn recall_score_margin(edge: &SemanticEdge, sample: &[f32]) -> (f64, f64) {
    let r = edge.recall(sample).expect("recall");
    (f64::from(r.score), f64::from(r.margin))
}

/// Platt 2-feat idêntico ao da v4; o probe usa os coeficientes congelados.
struct Platt2 {
    a: f64,
    c: f64,
    b: f64,
}

impl Platt2 {
    fn sigmoid(x: f64) -> f64 {
        if x >= 0.0 {
            1.0 / (1.0 + (-x).exp())
        } else {
            let e = x.exp();
            e / (1.0 + e)
        }
    }

    fn fit(scores: &[f64], margins: &[f64], labels: &[bool]) -> Self {
        let (mut a, mut c, mut b) = (1.0f64, 1.0f64, 0.0f64);
        let lr = 0.5f64;
        let n = scores.len().max(1) as f64;
        for _ in 0..500 {
            let (mut ga, mut gc, mut gb) = (0.0, 0.0, 0.0);
            for ((s, m), y) in scores.iter().zip(margins).zip(labels) {
                let p = Self::sigmoid(a * *s + c * *m + b);
                let e = p - if *y { 1.0 } else { 0.0 };
                ga += e * *s;
                gc += e * *m;
                gb += e;
            }
            a -= lr * ga / n;
            c -= lr * gc / n;
            b -= lr * gb / n;
        }
        Self { a, c, b }
    }

    fn frozen_v4() -> Self {
        Self {
            a: PLATT_A,
            c: PLATT_C,
            b: PLATT_B,
        }
    }

    fn prob(&self, score: f64, margin: f64) -> f64 {
        Self::sigmoid(self.a * score + self.c * margin + self.b)
    }
}

#[derive(Clone, Copy)]
struct Pair {
    score: f64,
    margin: f64,
}

impl Pair {
    fn p(self, platt: &Platt2) -> f64 {
        platt.prob(self.score, self.margin)
    }
}

struct Split {
    in_cal: Vec<Pair>,
    in_test: Vec<Pair>,
    ood_cal: Vec<(String, Pair)>,
    ood_test: Vec<(String, Pair)>,
    cal_by_class: Vec<(String, Vec<Pair>)>,
    included: Vec<String>,
}

fn collect_split(world: &SemanticWorld, edge: &SemanticEdge, classes: &[OodClass]) -> Split {
    let foreign = SemanticWorld::new(0xE1_F0E1);
    let mut rng = 0x00D_2026u64;
    let mut in_cal = Vec::new();
    let mut in_test = Vec::new();
    for i in 0..120 {
        let c = (next_u64(&mut rng) as usize) % CONCEPTS;
        let (score, margin) = recall_score_margin(edge, &world.concept_sample(c, 0.1, &mut rng));
        let pair = Pair { score, margin };
        if i < 60 {
            in_cal.push(pair);
        } else {
            in_test.push(pair);
        }
    }
    let mut ood_cal = Vec::new();
    let mut ood_test = Vec::new();
    let mut cal_by_class = Vec::new();
    let mut included = Vec::new();
    for class in classes {
        let norm_invariant = class.kind == "amplitude";
        let mut rng = class.seed | 1;
        let half = class.samples / 2;
        let mut cal_c = Vec::new();
        for i in 0..class.samples {
            let sample = ood_sample(class, world, &foreign, i, &mut rng);
            let (score, margin) = recall_score_margin(edge, &sample);
            let pair = Pair { score, margin };
            if i < half {
                cal_c.push(pair);
                if !norm_invariant {
                    ood_cal.push((class.name.clone(), pair));
                }
            } else if !norm_invariant {
                ood_test.push((class.name.clone(), pair));
            }
        }
        if !norm_invariant {
            included.push(class.name.clone());
        }
        cal_by_class.push((class.name.clone(), cal_c));
    }
    Split {
        in_cal,
        in_test,
        ood_cal,
        ood_test,
        cal_by_class,
        included,
    }
}

fn max_p(platt: &Platt2, pairs: &[Pair]) -> f64 {
    pairs
        .iter()
        .map(|q| q.p(platt))
        .fold(f64::NEG_INFINITY, f64::max)
}

fn support_at(platt: &Platt2, pairs: &[Pair], tau: f64) -> f64 {
    if pairs.is_empty() {
        return 0.0;
    }
    pairs.iter().filter(|q| q.p(platt) >= tau).count() as f64 / pairs.len() as f64
}

fn false_act_at(platt: &Platt2, pairs: &[(String, Pair)], tau: f64) -> usize {
    pairs.iter().filter(|(_, q)| q.p(platt) >= tau).count()
}

fn heavy_false_act(platt: &Platt2, pairs: &[(String, Pair)], tau: f64) -> usize {
    pairs
        .iter()
        .filter(|(n, q)| n == "heavy_noise" && q.p(platt) >= tau)
        .count()
}

fn ece_platt(platt: &Platt2, in_test: &[Pair], ood_test: &[(String, Pair)]) -> (f64, f64) {
    let mut cal = Calibration::new();
    for q in in_test {
        cal.observe(q.p(platt), true);
    }
    for (_, q) in ood_test {
        cal.observe(q.p(platt), false);
    }
    (cal.ece(), cal.brier())
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn tau_support_cal(scores: &[f64], min_support: f64) -> f64 {
    let mut s = scores.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len();
    if n == 0 {
        return f64::INFINITY;
    }
    let need = ((min_support * n as f64).ceil() as usize).clamp(1, n);
    s[n - need]
}

fn go_operacional(false_hn: usize, false_tot: usize, support: f64) -> bool {
    false_hn == 0 && false_tot == 0 && support + 1e-12 >= SUPPORT_MIN
}

struct ArmOut {
    id: &'static str,
    tau_note: String,
    support: f64,
    false_act_total: usize,
    false_act_heavy_noise: usize,
    extra_json: String,
}

fn eval_mondrian_diag(platt: &Platt2, split: &Split) -> ArmOut {
    // Diagnóstico: tau_g = max p cal da classe + 1e-6, SEM piso.
    // In-dist usa o tau mais conservador (max dos tau_class), igual ao pool se
    // heavy_noise detém o máximo — risco pré-declarado na v4.
    let mut tau_class = Vec::new();
    for name in &split.included {
        let cal: Vec<Pair> = split
            .cal_by_class
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        let tau = max_p(platt, &cal) + 1e-6;
        tau_class.push((name.clone(), tau));
    }
    let tau_in = tau_class
        .iter()
        .map(|(_, t)| *t)
        .fold(f64::NEG_INFINITY, f64::max);
    let support = support_at(platt, &split.in_test, tau_in);
    let mut false_tot = 0usize;
    let mut false_hn = 0usize;
    let mut rows = Vec::new();
    for (name, tau) in &tau_class {
        let n = split.ood_test.iter().filter(|(c, _)| c == name).count();
        let fa = split
            .ood_test
            .iter()
            .filter(|(c, q)| c == name && q.p(platt) >= *tau)
            .count();
        false_tot += fa;
        if name == "heavy_noise" {
            false_hn = fa;
        }
        rows.push(format!(
            "{{\"name\":\"{name}\",\"tau_class\":{tau:.6},\"false_act\":{fa},\"n\":{n}}}"
        ));
    }
    ArmOut {
        id: "A_mondrian_diagnostico",
        tau_note: format!("tau_in={tau_in:.6} (max tau_class)"),
        support,
        false_act_total: false_tot,
        false_act_heavy_noise: false_hn,
        extra_json: format!("\"classes\":[{}]", rows.join(",")),
    }
}

fn group_id(score: f64, margin: f64, med_s: f64, med_m: f64) -> usize {
    (if score >= med_s { 2 } else { 0 }) + (if margin >= med_m { 1 } else { 0 })
}

fn eval_mondrian_op(platt: &Platt2, split: &Split) -> ArmOut {
    // Partição 2x2 em (score, margin): medianas SÓ da calibração.
    let mut scores = Vec::new();
    let mut margins = Vec::new();
    for q in &split.in_cal {
        scores.push(q.score);
        margins.push(q.margin);
    }
    for (_, q) in &split.ood_cal {
        scores.push(q.score);
        margins.push(q.margin);
    }
    let med_s = median(scores);
    let med_m = median(margins);
    let tau_pool = max_p(
        platt,
        &split.ood_cal.iter().map(|(_, q)| *q).collect::<Vec<_>>(),
    ) + 1e-6;
    let mut tau_g = [f64::NEG_INFINITY; 4];
    let mut n_ood_g = [0usize; 4];
    for (_, q) in &split.ood_cal {
        let g = group_id(q.score, q.margin, med_s, med_m);
        n_ood_g[g] += 1;
        tau_g[g] = tau_g[g].max(q.p(platt));
    }
    for g in 0..4 {
        tau_g[g] = if n_ood_g[g] == 0 {
            tau_pool
        } else {
            tau_g[g] + 1e-6
        };
    }
    let support = split
        .in_test
        .iter()
        .filter(|q| {
            let g = group_id(q.score, q.margin, med_s, med_m);
            q.p(platt) >= tau_g[g]
        })
        .count() as f64
        / split.in_test.len() as f64;
    let mut false_tot = 0usize;
    let mut false_hn = 0usize;
    for (name, q) in &split.ood_test {
        let g = group_id(q.score, q.margin, med_s, med_m);
        if q.p(platt) >= tau_g[g] {
            false_tot += 1;
            if name == "heavy_noise" {
                false_hn += 1;
            }
        }
    }
    let groups: Vec<String> = (0..4)
        .map(|g| {
            format!(
                "{{\"g\":{g},\"n_ood_cal\":{},\"tau\":{:.6}}}",
                n_ood_g[g], tau_g[g]
            )
        })
        .collect();
    ArmOut {
        id: "A_mondrian_operacional",
        tau_note: format!("med_score={med_s:.6} med_margin={med_m:.6}"),
        support,
        false_act_total: false_tot,
        false_act_heavy_noise: false_hn,
        extra_json: format!("\"groups\":[{}]", groups.join(",")),
    }
}

fn eval_semi_bandit(platt: &Platt2, split: &Split) -> ArmOut {
    // Stream só da calibração. Rótulo cal revelado após a decisão daquele ponto.
    // tau sobe em falso-ato OOD; in-dist abstido só baixa tau se não admitir OOD já visto.
    // Pós-stream: tau := max(tau, max p OOD cal + 1e-6) para false_act_cal = 0.
    // Congela antes do teste. Sem rótulo da metade de teste.
    let mut tau = 0.0f64;
    let mut max_ood_seen = f64::NEG_INFINITY;
    let mut stream: Vec<(bool, Pair)> = split.in_cal.iter().map(|q| (true, *q)).collect();
    for (_, q) in &split.ood_cal {
        stream.push((false, *q));
    }
    for (is_in, q) in stream {
        let p = q.p(platt);
        let act = p >= tau;
        if !is_in {
            max_ood_seen = max_ood_seen.max(p);
            if act {
                tau = p + 1e-6;
            }
        } else if !act && p > max_ood_seen {
            tau = p;
        }
    }
    let max_ood = max_p(
        platt,
        &split.ood_cal.iter().map(|(_, q)| *q).collect::<Vec<_>>(),
    );
    tau = tau.max(max_ood + 1e-6);
    let support = support_at(platt, &split.in_test, tau);
    let false_tot = false_act_at(platt, &split.ood_test, tau);
    let false_hn = heavy_false_act(platt, &split.ood_test, tau);
    let ood_ps: Vec<f64> = split.ood_cal.iter().map(|(_, q)| q.p(platt)).collect();
    let tau_conf = conformal_tau(&ood_ps, ALPHA).unwrap_or(tau);
    ArmOut {
        id: "B_semi_bandit",
        tau_note: format!("tau_stream_frozen={tau:.6} tau_conformal_alpha05={tau_conf:.6}"),
        support,
        false_act_total: false_tot,
        false_act_heavy_noise: false_hn,
        extra_json: format!(
            "\"tau\":{tau:.6},\"tau_conformal_diag\":{tau_conf:.6},\"alpha\":{ALPHA}"
        ),
    }
}

fn cand_score(idx: usize, q: Pair, platt: &Platt2) -> f64 {
    // Candidatos pré-registrados são não-conformidade (maior = mais OOD).
    // Aqui devolvemos o escore de aceite (maior = mais in-dist) = −candidato.
    match idx {
        0 => q.p(platt),
        1 => q.margin,
        2 => q.score + q.margin,
        3 => q.score * q.margin,
        _ => unreachable!(),
    }
}

const CAND_NAMES: [&str; 4] = ["1-p", "-margin", "-(score+margin)", "-(score*margin)"];

fn eval_pseudo(platt: &Platt2, split: &Split) -> ArmOut {
    // Escolha SÓ na cal: menor false_act_cal com suporte_cal >= 0.95; empate = ordem.
    // tau_c = quantil de suporte 0.95 nos escores in-dist da cal (não usa teste).
    let mut best_idx = 0usize;
    let mut best_fa = usize::MAX;
    let mut best_sup = -1.0f64;
    let mut best_tau = 0.0f64;
    let mut rows = Vec::new();
    for (idx, cand_name) in CAND_NAMES.iter().enumerate() {
        let in_cal_s: Vec<f64> = split
            .in_cal
            .iter()
            .map(|q| cand_score(idx, *q, platt))
            .collect();
        let tau = tau_support_cal(&in_cal_s, SUPPORT_MIN);
        let support_cal =
            in_cal_s.iter().filter(|s| **s >= tau).count() as f64 / in_cal_s.len() as f64;
        let false_cal = split
            .ood_cal
            .iter()
            .filter(|(_, q)| cand_score(idx, *q, platt) >= tau)
            .count();
        rows.push(format!(
            "{{\"name\":\"{cand_name}\",\"tau_cal\":{tau:.6},\"support_cal\":{support_cal:.6},\"false_act_cal\":{false_cal}}}"
        ));
        let meets = support_cal + 1e-12 >= SUPPORT_MIN;
        let best_meets = best_sup + 1e-12 >= SUPPORT_MIN;
        let take = if best_fa == usize::MAX {
            true
        } else if meets != best_meets {
            meets
        } else if false_cal != best_fa {
            false_cal < best_fa
        } else {
            support_cal > best_sup + 1e-15
        };
        if take {
            best_idx = idx;
            best_fa = false_cal;
            best_sup = support_cal;
            best_tau = tau;
        }
    }
    let support = split
        .in_test
        .iter()
        .filter(|q| cand_score(best_idx, **q, platt) >= best_tau)
        .count() as f64
        / split.in_test.len() as f64;
    let mut false_tot = 0usize;
    let mut false_hn = 0usize;
    for (name, q) in &split.ood_test {
        if cand_score(best_idx, *q, platt) >= best_tau {
            false_tot += 1;
            if name == "heavy_noise" {
                false_hn += 1;
            }
        }
    }
    ArmOut {
        id: "C_pseudo_scores",
        tau_note: format!(
            "escolhido={} tau={best_tau:.6} false_act_cal={best_fa} support_cal={best_sup:.6}",
            CAND_NAMES[best_idx]
        ),
        support,
        false_act_total: false_tot,
        false_act_heavy_noise: false_hn,
        extra_json: format!(
            "\"selected\":\"{}\",\"tau\":{best_tau:.6},\"candidates\":[{}]",
            CAND_NAMES[best_idx],
            rows.join(",")
        ),
    }
}

fn arm_json(arm: &ArmOut, ece: f64) -> String {
    let go = go_operacional(arm.false_act_heavy_noise, arm.false_act_total, arm.support);
    format!(
        "{{\"id\":\"{}\",\"tau_note\":\"{}\",\"support\":{:.6},\"false_act_total\":{},\"false_act_heavy_noise\":{},\"ece_platt_t1\":{ece:.6},\"go_operacional\":{},{}}}",
        arm.id,
        arm.tau_note.replace('"', "'"),
        arm.support,
        arm.false_act_total,
        arm.false_act_heavy_noise,
        go,
        arm.extra_json
    )
}

fn main() {
    let (manifest_text, classes) = load_ood_manifest();
    let mut h = CanonicalHasher::new();
    h.feed_str("e1-ood-manifest/1");
    h.feed_str(&manifest_text);
    let manifest_hash: String = h.finish().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        manifest_hash, "e10f3d9d23d5b80ff2cd82a35eebc1f2f85fe58d5005bc0fddade4a336f62af7",
        "manifesto divergiu do pré-registro"
    );

    let (world, edge) = fit_edge();
    let split = collect_split(&world, &edge, &classes);

    let mut cal_scores = Vec::new();
    let mut cal_margins = Vec::new();
    let mut cal_labels = Vec::new();
    for q in &split.in_cal {
        cal_scores.push(q.score);
        cal_margins.push(q.margin);
        cal_labels.push(true);
    }
    for (_, q) in &split.ood_cal {
        cal_scores.push(q.score);
        cal_margins.push(q.margin);
        cal_labels.push(false);
    }
    let fitted = Platt2::fit(&cal_scores, &cal_margins, &cal_labels);
    let platt = Platt2::frozen_v4();
    let drift =
        (fitted.a - PLATT_A).abs() + (fitted.c - PLATT_C).abs() + (fitted.b - PLATT_B).abs();
    assert!(
        drift < 5e-5,
        "Platt refit divergiu da v4 congelada: a={:.6} c={:.6} b={:.6} drift={drift:.6}",
        fitted.a,
        fitted.c,
        fitted.b
    );

    let (ece, brier) = ece_platt(&platt, &split.in_test, &split.ood_test);
    let arms = [
        eval_mondrian_diag(&platt, &split),
        eval_mondrian_op(&platt, &split),
        eval_semi_bandit(&platt, &split),
        eval_pseudo(&platt, &split),
    ];

    let mut any_go = false;
    let mut best: Option<&ArmOut> = None;
    for arm in &arms {
        let go = go_operacional(arm.false_act_heavy_noise, arm.false_act_total, arm.support);
        any_go |= go;
        println!(
            "{} suporte={:.3} falso_ato={} heavy={} go_op={} | {}",
            arm.id, arm.support, arm.false_act_total, arm.false_act_heavy_noise, go, arm.tau_note
        );
        if go
            && best
                .map(|b| arm.support > b.support + 1e-15)
                .unwrap_or(true)
        {
            best = Some(arm);
        }
    }
    // ECE independente de tau. GO P6 completo exige ECE<=0.05 com T=1.
    let go_p6 = any_go && ece <= 0.05;
    let verdict = if go_p6 { "GO" } else { "NO-GO" };
    let chosen = best.map(|b| b.id).unwrap_or("nenhum");
    let body: Vec<String> = arms.iter().map(|a| arm_json(a, ece)).collect();
    let artifact = format!(
        "{{\n  \"schema\":\"aether.p6_conformal_probe/1\",\n  \"probe\":\"sonda_p6_conformal_gi02\",\n  \"prereg_key\":\"{PREREG_KEY}\",\n  \"promotes_gate\":false,\n  \"manifest_sha\":\"{manifest_hash}\",\n  \"platt\":{{\"a\":{PLATT_A:.6},\"c\":{PLATT_C:.6},\"b\":{PLATT_B:.6},\"T\":1}},\n  \"ece\":{ece:.6},\n  \"brier\":{brier:.6},\n  \"baseline_v4\":{{\"support\":0.950000,\"false_act\":2,\"ece\":0.158393,\"tau_pool\":0.361790}},\n  \"comparador_T019_fora_do_gate\":{{\"support\":0.950000,\"false_act\":2,\"ece\":0.049093}},\n  \"arms\":[\n    {}\n  ],\n  \"braco_escolhido\":\"{chosen}\",\n  \"go_operacional\":{any_go},\n  \"go_p6_completo\":{go_p6},\n  \"verdict\":\"{verdict}\",\n  \"note\":\"sonda isolada; nao promove gate E1; T=0.19 fora do gate; literatura quarentena\"\n}}\n",
        body.join(",\n    ")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write(ARTIFACT_PATH, artifact).expect("artefato");
    println!(
        "GI-02 conformal manifesto {manifest_hash} ece={ece:.4} go_op={any_go} go_p6={go_p6} verdict={verdict} -> {ARTIFACT_PATH}"
    );
}
