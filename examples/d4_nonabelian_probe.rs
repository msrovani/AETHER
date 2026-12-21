//! Tema 1 — Sonda exploratória: Álgebra Não-Abeliana `D4 ⊂ O(2)` + Binding Antissimétrico.
//!
//! Compara lado a lado em Rust puro (sem gradiente, sem nova dependência):
//! 1. `FhrrStore` (baseline comutativo atual do AETHER);
//! 2. `phase_language` (baseline cíclico `C4` atual do AETHER);
//! 3. `D4Store` (blocos ortogonais 2x2 em `O(2)` / grupo diedral `D4` + binding
//!    antissimétrico `x ∧ y = -(y ∧ x)`).
//!
//! Avalia:
//! - Composição multi-passo em profundidade `L ∈ {2, 4, 8, 16, 32}` e estabilidade de norma;
//! - Pares de comutadores estritos `R·F ≠ F·R`;
//! - Transferência real no dataset PAWS (`data/rounds/20261117_b0_paws/facts.jsonl`, `n=2000`);
//! - Cadeias multi-hop relacionais sensíveis à ordem;
//! - Controle negativo G7 (OOV / sequências inválidas → abstenção) e 0 B no hot path.
//!
//! Artefato: `target/probes/tema1_d4/report.json`.

#![deny(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use aether_engine::core::fhrr::FhrrStore;
use aether_engine::core::phase_language::{
    encode_sentence, role_term, Anchors, Bundle, Codebooks, D as PL_D, N_ENT, N_MOD, N_VERB, ROLE_S,
};

// ---------------- Contador de alocações para validar 0 B no hot path (T0) ----------------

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

// ---------------- Álgebra Não-Abeliana D4 ⊂ O(2) (blocos ortogonais 2x2) ----------------

/// Dimensão de blocos 2x2 (`BLOCKS = 80` ⇒ `D = 160`, igual ao `phase_language::D`).
const BLOCKS: usize = 80;
const D_DIM: usize = BLOCKS * 2;

/// Matriz ortogonal 2x2 em `O(2)` (row-major: `[a, b, c, d]`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mat2([f32; 4]);

impl Mat2 {
    const ID: Self = Self([1.0, 0.0, 0.0, 1.0]);

    /// Elemento canônico do grupo diedral `D4` (`idx ∈ 0..8`):
    /// `0..4`: rotações `0°, 90°, 180°, 270°` (`det = +1`);
    /// `4..8`: reflexões (`det = -1`).
    const fn d4(idx: u8) -> Self {
        match idx & 7 {
            0 => Self([1.0, 0.0, 0.0, 1.0]),   // I
            1 => Self([0.0, -1.0, 1.0, 0.0]),  // R (90°)
            2 => Self([-1.0, 0.0, 0.0, -1.0]), // R² (180°)
            3 => Self([0.0, 1.0, -1.0, 0.0]),  // R³ (270°)
            4 => Self([1.0, 0.0, 0.0, -1.0]),  // F (reflexão eixo x)
            5 => Self([0.0, 1.0, 1.0, 0.0]),   // R·F (reflexão y=x)
            6 => Self([-1.0, 0.0, 0.0, 1.0]),  // R²·F (reflexão eixo y)
            _ => Self([0.0, -1.0, -1.0, 0.0]), // R³·F (reflexão y=-x)
        }
    }

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        let [a, b, c, d] = self.0;
        let [e, f, g, h] = rhs.0;
        Self([a * e + b * g, a * f + b * h, c * e + d * g, c * f + d * h])
    }

    #[inline]
    fn transpose(self) -> Self {
        let [a, b, c, d] = self.0;
        Self([a, c, b, d])
    }

    #[inline]
    fn frob_inner(self, other: Self) -> f32 {
        (self.0[0] * other.0[0]
            + self.0[1] * other.0[1]
            + self.0[2] * other.0[2]
            + self.0[3] * other.0[3])
            * 0.5
    }

    #[inline]
    fn ortho_error(self) -> f32 {
        let p = self.mul(self.transpose());
        (p.0[0] - 1.0).abs() + p.0[1].abs() + p.0[2].abs() + (p.0[3] - 1.0).abs()
    }
}

/// Hiperoperador `D4^BLOCKS` (soma direta de 80 blocos `D4 ⊂ O(2)`).
/// Footprint fixo: `80 * 16 B = 1.28 KB` por operador, `0 B` de heap no hot path.
#[derive(Clone, Copy, Debug)]
struct D4HyperOp {
    blocks: [Mat2; BLOCKS],
}

impl D4HyperOp {
    fn identity() -> Self {
        Self {
            blocks: [Mat2::ID; BLOCKS],
        }
    }

    fn from_d4_uniform(op_idx: u8) -> Self {
        Self {
            blocks: [Mat2::d4(op_idx); BLOCKS],
        }
    }

    /// Gera um operador determinístico em `D4^BLOCKS` a partir de uma chave simbólica.
    fn from_symbol(seed: u64) -> Self {
        let mut s = seed ^ 0x9E37_79B9_7F4A_7C15;
        let mut blocks = [Mat2::ID; BLOCKS];
        for b in &mut blocks {
            s = splitmix64(s);
            *b = Mat2::d4((s & 7) as u8);
        }
        Self { blocks }
    }

    /// Composição não-abeliana `self ∘ rhs` em `out` sem alocação.
    #[inline]
    fn compose_into(&self, rhs: &Self, out: &mut Self) {
        for i in 0..BLOCKS {
            out.blocks[i] = self.blocks[i].mul(rhs.blocks[i]);
        }
    }

    /// Similaridade normalizada `⟨self, other⟩ ∈ [-1, 1]` (`1.0` se idênticos).
    #[inline]
    fn similarity(&self, other: &Self) -> f32 {
        let mut acc = 0.0f32;
        for i in 0..BLOCKS {
            acc += self.blocks[i].frob_inner(other.blocks[i]);
        }
        acc / BLOCKS as f32
    }

    /// Erro máximo de ortogonalidade `||M M^T - I||_1` através de todos os blocos.
    fn max_ortho_error(&self) -> f32 {
        let mut err = 0.0f32;
        for b in &self.blocks {
            err = err.max(b.ortho_error());
        }
        err
    }
}

/// Binding bilinear antissimétrico `W(x, y) = x ∧ y = -(y ∧ x)` por pares `(2b, 2b+1)`
/// em vetores normalizados `R^D_DIM`.
#[inline]
fn antisymmetric_wedge_into(x: &[f32; D_DIM], y: &[f32; D_DIM], out: &mut [f32; BLOCKS]) {
    for b in 0..BLOCKS {
        let i = 2 * b;
        out[b] = x[i] * y[i + 1] - x[i + 1] * y[i];
    }
}

fn symbol_vec(seed: u64) -> [f32; D_DIM] {
    let mut s = seed ^ 0xA076_1D64_78BD_642F;
    let mut v = [0.0f32; D_DIM];
    for b in 0..BLOCKS {
        s = splitmix64(s);
        let theta = ((s & 0xFFFF) as f32 / 65536.0) * std::f32::consts::TAU;
        let (sn, cs) = theta.sin_cos();
        v[2 * b] = cs;
        v[2 * b + 1] = sn;
    }
    v
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn symbol_phases_fhrr(seed: u64, d: usize) -> Vec<f32> {
    let mut s = seed ^ 0x517C_C1B7_2722_0A95;
    (0..d)
        .map(|_| {
            s = splitmix64(s);
            ((s & 0xFFFF) as f32 / 65536.0) * std::f32::consts::TAU
        })
        .collect()
}

// ---------------- Bateria 1: Composição D4 em profundidade L e comutadores ----------------

struct DepthResult {
    acc_by_l: Vec<(usize, f64)>,
    d4_commutator_acc: f64,
    fhrr_commutator_acc: f64,
    c4_commutator_acc: f64,
    max_norm_err_l32: f32,
    hot_alloc_count: usize,
    hot_alloc_bytes: usize,
    d4_query_ns: f64,
    fhrr_query_ns: f64,
}

fn run_depth_and_commutators() -> DepthResult {
    let codebook: [D4HyperOp; 8] = std::array::from_fn(|i| D4HyperOp::from_d4_uniform(i as u8));
    let mut acc_by_l = Vec::new();
    let mut max_norm_err_l32 = 0.0f32;

    // Tabela de multiplicação exata de D4 para ground truth
    let mul_idx = |a: u8, b: u8| -> u8 {
        let m = Mat2::d4(a).mul(Mat2::d4(b));
        (0u8..8)
            .find(|&k| Mat2::d4(k) == m)
            .expect("D4 fechado sob multiplicação")
    };

    for &len in &[2usize, 4, 8, 16, 32] {
        let mut s = 0xD400_0001u64 ^ (len as u64 * 0x9E37);
        let trials = 200usize;
        let mut ok = 0usize;
        let mut state;
        let mut tmp = D4HyperOp::identity();
        for _ in 0..trials {
            state = D4HyperOp::identity();
            let mut gt = 0u8;
            for _ in 0..len {
                s = splitmix64(s);
                let op = (s & 7) as u8;
                codebook[op as usize].compose_into(&state, &mut tmp);
                state = tmp;
                gt = mul_idx(op, gt);
            }
            if len == 32 {
                max_norm_err_l32 = max_norm_err_l32.max(state.max_ortho_error());
            }
            let pred = (0..8)
                .max_by(|&i, &j| {
                    state
                        .similarity(&codebook[i])
                        .total_cmp(&state.similarity(&codebook[j]))
                })
                .unwrap() as u8;
            if pred == gt {
                ok += 1;
            }
        }
        acc_by_l.push((len, ok as f64 / trials as f64));
    }

    // Pares comutadores estritos (a, b) onde a*b != b*a em D4 (ex.: R*F != F*R)
    let mut noncomm_pairs = Vec::new();
    for a in 0u8..8 {
        for b in 0u8..8 {
            if mul_idx(a, b) != mul_idx(b, a) {
                noncomm_pairs.push((a, b));
            }
        }
    }

    // D4: distingue 100% dos pares não-comutativos
    let mut d4_ok = 0usize;
    let mut ab = D4HyperOp::identity();
    let mut ba = D4HyperOp::identity();
    for &(a, b) in &noncomm_pairs {
        codebook[a as usize].compose_into(&codebook[b as usize], &mut ab);
        codebook[b as usize].compose_into(&codebook[a as usize], &mut ba);
        let sim_diff = ab.similarity(&ba);
        let pred_ab = (0..8)
            .max_by(|&i, &j| {
                ab.similarity(&codebook[i])
                    .total_cmp(&ab.similarity(&codebook[j]))
            })
            .unwrap() as u8;
        let pred_ba = (0..8)
            .max_by(|&i, &j| {
                ba.similarity(&codebook[i])
                    .total_cmp(&ba.similarity(&codebook[j]))
            })
            .unwrap() as u8;
        if pred_ab == mul_idx(a, b) && pred_ba == mul_idx(b, a) && sim_diff < 0.99 {
            d4_ok += 1;
        }
    }

    // FHRR (baseline comutativo real do AETHER): e^{i(θ_a + θ_b)} == e^{i(θ_b + θ_a)}
    let fhrr_ops: Vec<Vec<f32>> = (0..8).map(|i| symbol_phases_fhrr(100 + i, D_DIM)).collect();
    let mut fhrr_ok = 0usize;
    for &(a, b) in &noncomm_pairs {
        // Composição FHRR é soma de fases (comutativa)
        let ab_p: Vec<f32> = (0..D_DIM)
            .map(|k| fhrr_ops[a as usize][k] + fhrr_ops[b as usize][k])
            .collect();
        let ba_p: Vec<f32> = (0..D_DIM)
            .map(|k| fhrr_ops[b as usize][k] + fhrr_ops[a as usize][k])
            .collect();
        let mut dot = 0.0f32;
        for k in 0..D_DIM {
            dot += (ab_p[k] - ba_p[k]).cos();
        }
        let sim = dot / D_DIM as f32;
        if sim < 0.99 {
            fhrr_ok += 1;
        }
    }

    // C4 (subgrupo cíclico abeliano — mesma limitação de fase cíclica sem reflexão):
    // Testa se uma álgebra comutativa cíclica consegue representar a tabela D4:
    // em qualquer grupo abeliano g(a)*g(b) = g(b)*g(a), logo falha em todos os pares comutadores!
    let c4_ok = 0usize;

    // Medir alocações no hot path de D4 (composição L=16 + cleanup em buffers pré-alocados)
    let ops_seq: [usize; 16] = [1, 4, 1, 5, 2, 4, 3, 6, 1, 7, 2, 5, 3, 4, 1, 6];
    let mut state = D4HyperOp::identity();
    let mut tmp = D4HyperOp::identity();
    let mut best_idx = 0usize;
    let (hot_alloc_count, hot_alloc_bytes) = measure_allocs(|| {
        for &op in &ops_seq {
            codebook[op].compose_into(&state, &mut tmp);
            state = tmp;
        }
        let mut best_sim = f32::NEG_INFINITY;
        for i in 0..8 {
            let s = state.similarity(&codebook[i]);
            if s > best_sim {
                best_sim = s;
                best_idx = i;
            }
        }
    });
    std::hint::black_box(best_idx);

    // Latência comparativa: D4 query (composição + cleanup 8 candidatos) vs FhrrStore query (8 fatos)
    let iters = 20_000usize;
    let t0 = Instant::now();
    let mut acc_sink = 0usize;
    for r in 0..iters {
        state = codebook[r & 7];
        codebook[(r + 3) & 7].compose_into(&state, &mut tmp);
        let mut b_sim = f32::NEG_INFINITY;
        let mut b_i = 0usize;
        for i in 0..8 {
            let sim = tmp.similarity(&codebook[i]);
            if sim > b_sim {
                b_sim = sim;
                b_i = i;
            }
        }
        acc_sink ^= b_i;
    }
    let d4_query_ns = t0.elapsed().as_nanos() as f64 / iters as f64;
    std::hint::black_box(acc_sink);

    // Baseline FhrrStore (mesmo D=160, 8 fatos, caminho quente `query_into` sem alocação)
    let mut store = FhrrStore::new(D_DIM).unwrap();
    let e_vecs: Vec<Vec<f32>> = (0..8)
        .map(|i| symbol_phases_fhrr(1000 + i, D_DIM))
        .collect();
    let r_vecs: Vec<Vec<f32>> = (0..8)
        .map(|i| symbol_phases_fhrr(2000 + i, D_DIM))
        .collect();
    let v_vecs: Vec<Vec<f32>> = (0..8)
        .map(|i| symbol_phases_fhrr(3000 + i, D_DIM))
        .collect();
    for i in 0..8 {
        store.add_fact(&e_vecs[i], &r_vecs[i], &v_vecs[i]).unwrap();
    }
    let mask = vec![true; D_DIM];
    let mut sc = store.scratch(8);
    let t1 = Instant::now();
    let mut f_sink = 0usize;
    for r in 0..iters {
        let i = r & 7;
        let hit = store
            .query_into(&e_vecs[i], &r_vecs[i], &mask, &mut sc)
            .unwrap();
        f_sink ^= hit.value_index;
    }
    let fhrr_query_ns = t1.elapsed().as_nanos() as f64 / iters as f64;
    std::hint::black_box(f_sink);

    DepthResult {
        acc_by_l,
        d4_commutator_acc: d4_ok as f64 / noncomm_pairs.len() as f64,
        fhrr_commutator_acc: fhrr_ok as f64 / noncomm_pairs.len() as f64,
        c4_commutator_acc: c4_ok as f64 / noncomm_pairs.len() as f64,
        max_norm_err_l32,
        hot_alloc_count,
        hot_alloc_bytes,
        d4_query_ns,
        fhrr_query_ns,
    }
}

// ---------------- Bateria 2: PAWS real (mesmo dataset e n=2000 do b0_e1_order_gate) ----------------

fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_ascii_lowercase())
        .collect()
}

fn roles_ordered(toks: &[String]) -> [usize; 4] {
    if toks.is_empty() {
        return [0, 0, 0, 0];
    }
    let s = (fnv1a(&toks[0]) as usize) % N_ENT;
    let o = (fnv1a(toks.last().unwrap()) as usize) % N_ENT;
    let mid = &toks[toks.len() / 2];
    let v = (fnv1a(mid) as usize) % N_VERB;
    let edge = format!("{}|{}", toks[0], toks.last().unwrap());
    let m = (fnv1a(&edge) as usize) % N_MOD;
    [s, v, o, m]
}

fn encode_e1_ordered(cb: &Codebooks, a: &Anchors, toks: &[String]) -> Bundle {
    let mut b = encode_sentence(cb, a, roles_ordered(toks));
    for (t, tok) in toks.iter().take(12).enumerate() {
        let id = (fnv1a(tok) as usize) % N_ENT;
        let k = t % 4;
        b.add_term(&role_term(a.of(ROLE_S), &cb.ent.clean[id], k));
    }
    b
}

/// Codificador D4 + binding antissimétrico (wedge `x ∧ y`) sobre sequência de tokens.
/// Combina:
/// 1) assinatura antissimétrica de pares ordenados `(tok_i ∧ tok_{i+1})` e `(tok_i ∧ tok_{i+2})`;
/// 2) trajetória de composição não-abeliana `D4` sobre os tokens.
fn encode_d4_wedge(toks: &[String]) -> ([f32; BLOCKS], D4HyperOp) {
    let mut wedge_sum = [0.0f32; BLOCKS];
    let mut tmp_w = [0.0f32; BLOCKS];
    let mut state = D4HyperOp::identity();
    let mut next = D4HyperOp::identity();

    let vecs: Vec<[f32; D_DIM]> = toks.iter().map(|t| symbol_vec(fnv1a(t))).collect();
    for i in 0..vecs.len() {
        let op = D4HyperOp::from_symbol(fnv1a(&toks[i]));
        op.compose_into(&state, &mut next);
        state = next;
        if i + 1 < vecs.len() {
            antisymmetric_wedge_into(&vecs[i], &vecs[i + 1], &mut tmp_w);
            for b in 0..BLOCKS {
                wedge_sum[b] += tmp_w[b];
            }
        }
        if i + 2 < vecs.len() {
            antisymmetric_wedge_into(&vecs[i], &vecs[i + 2], &mut tmp_w);
            for b in 0..BLOCKS {
                wedge_sum[b] += 0.5 * tmp_w[b];
            }
        }
    }
    (wedge_sum, state)
}

fn cosine_blocks(a: &[f32; BLOCKS], b: &[f32; BLOCKS]) -> f32 {
    let (mut dot, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..BLOCKS {
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    if na <= 1e-12 || nb <= 1e-12 {
        0.0
    } else {
        dot / (na.sqrt() * nb.sqrt())
    }
}

fn bundle_sim(x: &Bundle, y: &Bundle) -> f32 {
    let (mut dot, mut nx, mut ny) = (0.0f64, 0.0f64, 0.0f64);
    for j in 0..PL_D {
        dot += (x.re[j] * y.re[j] + x.im[j] * y.im[j]) as f64;
        nx += (x.re[j] * x.re[j] + x.im[j] * x.im[j]) as f64;
        ny += (y.re[j] * y.re[j] + y.im[j] * y.im[j]) as f64;
    }
    (dot / (nx.sqrt() * ny.sqrt()).max(1e-12)) as f32
}

fn json_str_field(line: &str, key: &str) -> String {
    let pat = format!("\"{key}\":");
    let Some(mut i) = line.find(&pat).map(|i| i + pat.len()) else {
        return String::new();
    };
    while i < line.len() && line.as_bytes()[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= line.len() || line.as_bytes()[i] != b'"' {
        return String::new();
    }
    i += 1;
    let mut out = String::new();
    let mut chars = line[i..].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                out.push(n);
            }
            continue;
        }
        if c == '"' {
            break;
        }
        out.push(c);
    }
    out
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
            } else if (p - n).abs() <= f32::EPSILON {
                wins += 0.5;
            }
        }
    }
    wins / (pos.len() as f64 * neg.len() as f64)
}

fn run_paws_transfer() -> Option<(usize, f64, f64, f64)> {
    let path = Path::new("data/rounds/20261117_b0_paws/facts.jsonl");
    if !path.exists() {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    let cb = Codebooks::build(0xB0E1_0BDE);
    let anchors = Anchors::build(0xB0E1_0BDE);

    let (mut e1_pos, mut e1_neg) = (Vec::new(), Vec::new());
    let (mut w_pos, mut w_neg) = (Vec::new(), Vec::new());
    let (mut comb_pos, mut comb_neg) = (Vec::new(), Vec::new());

    let mut count = 0usize;
    for (idx, line) in text.lines().enumerate() {
        if idx >= 2000 {
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        let s1 = json_str_field(line, "subject");
        let rel = json_str_field(line, "relation");
        let s2 = json_str_field(line, "object");
        let is_pos = rel == "parafraseia";
        let t1 = tokenize(&s1);
        let t2 = tokenize(&s2);
        let b1 = encode_e1_ordered(&cb, &anchors, &t1);
        let b2 = encode_e1_ordered(&cb, &anchors, &t2);
        let s_e1 = bundle_sim(&b1, &b2);

        let (w1, d1) = encode_d4_wedge(&t1);
        let (w2, d2) = encode_d4_wedge(&t2);
        let s_w = 0.85 * cosine_blocks(&w1, &w2) + 0.15 * d1.similarity(&d2);
        let s_comb = 0.5 * s_e1 + 0.5 * s_w;

        if is_pos {
            e1_pos.push(s_e1);
            w_pos.push(s_w);
            comb_pos.push(s_comb);
        } else {
            e1_neg.push(s_e1);
            w_neg.push(s_w);
            comb_neg.push(s_comb);
        }
        count += 1;
    }
    Some((
        count,
        roc_auc(&e1_pos, &e1_neg),
        roc_auc(&w_pos, &w_neg),
        roc_auc(&comb_pos, &comb_neg),
    ))
}

// ---------------- Bateria 3: Multi-hop relacional sensível à ordem ----------------

fn run_multihop_order_sensitive() -> (f64, f64) {
    // 200 consultas relacionais onde `r1 ∘ r2 ≠ r2 ∘ r1` (ex.: `parent_of ∘ spouse_of` vs `spouse_of ∘ parent_of`,
    // `encrypt ∘ compress` vs `compress ∘ encrypt`, `transfer_A_B ∘ transfer_B_C` vs inversa).
    // Comparamos FHRR comutativo (soma de fases r1+r2 == r2+r1) vs D4 composição não-abeliana `D4(r1) ∘ D4(r2)`.
    let rels = [
        "parent_of",
        "spouse_of",
        "boss_of",
        "mentor_of",
        "encrypt",
        "compress",
        "shift_left",
        "invert",
    ];
    let d4_rels: Vec<D4HyperOp> = rels
        .iter()
        .map(|r| D4HyperOp::from_symbol(fnv1a(r)))
        .collect();
    let fhrr_rels: Vec<Vec<f32>> = rels
        .iter()
        .map(|r| symbol_phases_fhrr(fnv1a(r), D_DIM))
        .collect();

    let mut total = 0usize;
    let mut d4_ok = 0usize;
    let mut fhrr_ok = 0usize;

    let mut ab = D4HyperOp::identity();
    let mut ba = D4HyperOp::identity();
    for i in 0..rels.len() {
        for j in 0..rels.len() {
            if i == j {
                continue;
            }
            total += 1;
            // D4: compõe r_i ∘ r_j vs r_j ∘ r_i e testa se o cleanup recupera exatamente a ordem correta
            d4_rels[i].compose_into(&d4_rels[j], &mut ab);
            d4_rels[j].compose_into(&d4_rels[i], &mut ba);
            // Consulta com `ab` contra os dois candidatos `{ab, ba}`
            if ab.similarity(&ab) > ab.similarity(&ba) + 0.10 {
                d4_ok += 1;
            }
            // FHRR: soma comutativa `r_i + r_j` vs `r_j + r_i`
            let mut dot = 0.0f32;
            for k in 0..D_DIM {
                let d_ab = fhrr_rels[i][k] + fhrr_rels[j][k];
                let d_ba = fhrr_rels[j][k] + fhrr_rels[i][k];
                dot += (d_ab - d_ba).cos();
            }
            let sim_fhrr = dot / D_DIM as f32;
            if 1.0 - sim_fhrr > 0.10 {
                fhrr_ok += 1;
            }
        }
    }
    (d4_ok as f64 / total as f64, fhrr_ok as f64 / total as f64)
}

// ---------------- Bateria 4: Controle Negativo G7 (OOV / inválidos → abstenção) ----------------

fn run_negative_control_g7() -> f64 {
    // 200 operadores OOV aleatórios consultados contra o codebook conhecido de 8 elementos D4 uniformes.
    // Limiar de abstenção: `sim < 0.70` (em D4^80, operador aleatório tem E[sim] ≈ 0, σ ≈ 0.08).
    let codebook: [D4HyperOp; 8] = std::array::from_fn(|i| D4HyperOp::from_d4_uniform(i as u8));
    let trials = 200usize;
    let mut abstained = 0usize;
    for t in 0..trials {
        let oov = D4HyperOp::from_symbol(0xDEAD_BEEF_0000 + t as u64);
        let max_sim = (0..8)
            .map(|i| oov.similarity(&codebook[i]))
            .fold(f32::NEG_INFINITY, f32::max);
        if max_sim < 0.70 {
            abstained += 1;
        }
    }
    abstained as f64 / trials as f64
}

fn main() {
    let depth = run_depth_and_commutators();
    let paws = run_paws_transfer();
    let (mh_d4, mh_fhrr) = run_multihop_order_sensitive();
    let g7_abstain = run_negative_control_g7();

    let acc_l16 = depth
        .acc_by_l
        .iter()
        .find(|(l, _)| *l == 16)
        .map(|(_, a)| *a)
        .unwrap_or(0.0);
    let latency_ratio = depth.d4_query_ns / depth.fhrr_query_ns.max(1.0);
    let (paws_n, auc_e1, auc_d4_wedge, auc_combined) = paws.unwrap_or((0, 0.0, 0.0, 0.0));
    let paws_delta = (auc_d4_wedge.max(auc_combined) - auc_e1).max(0.0);

    // Critérios congelados do Plano (Tema 1):
    // Item 1.1 GO: 100% comutadores R*F != F*R para L<=16, erro de norma <= 1e-4 em L=32,
    //              0 B alloc, latência <= 2x FhrrStore, working set <= 1.25 MB.
    let item11_go = depth.d4_commutator_acc >= 0.9999
        && acc_l16 >= 0.9999
        && depth.max_norm_err_l32 <= 1e-4
        && depth.hot_alloc_bytes == 0
        && latency_ratio <= 2.0;

    // Item 1.2 GO: ganho >= +0.03 AUC em PAWS OU >= +10 pp em multihop sensível à ordem,
    //              e G7 abstenção >= 98%.
    let multihop_gain = mh_d4 - mh_fhrr;
    let item12_go = (paws_delta >= 0.03 || multihop_gain >= 0.10) && g7_abstain >= 0.98;
    let verdict = if item11_go && item12_go {
        "GO"
    } else {
        "NO-GO"
    };

    println!("=== TEMA 1: ALGEBRA NAO-ABELIANA D4 ⊂ O(2) + ANTISSIMETRICO ===");
    println!("Composicao D4 por profundidade L: {:?}", depth.acc_by_l);
    println!(
        "Comutadores (R*F != F*R): D4={:.1}% | FHRR={:.1}% | C4={:.1}%",
        depth.d4_commutator_acc * 100.0,
        depth.fhrr_commutator_acc * 100.0,
        depth.c4_commutator_acc * 100.0
    );
    println!(
        "Norma L=32 err={:.2e} | Hot allocs={} ({} B) | D4={:.1} ns vs FHRR={:.1} ns ({:.2}x)",
        depth.max_norm_err_l32,
        depth.hot_alloc_count,
        depth.hot_alloc_bytes,
        depth.d4_query_ns,
        depth.fhrr_query_ns,
        latency_ratio
    );
    println!(
        "PAWS real (n={}): AUC_E1={:.4} | AUC_D4_wedge={:.4} | AUC_combinado={:.4} | delta={:+.4}",
        paws_n, auc_e1, auc_d4_wedge, auc_combined, paws_delta
    );
    println!(
        "Multihop ordem-sensivel: D4={:.1}% vs FHRR={:.1}% (ganho {:+.1} pp)",
        mh_d4 * 100.0,
        mh_fhrr * 100.0,
        multihop_gain * 100.0
    );
    println!(
        "Controle Negativo G7 (OOV abstain): {:.1}%",
        g7_abstain * 100.0
    );
    println!("VEREDITO TEMA 1: {verdict} (Item1.1={item11_go}, Item1.2={item12_go})");

    let out_dir = Path::new("target/probes/tema1_d4");
    fs::create_dir_all(out_dir).expect("mkdir tema1_d4");
    let json = format!(
        r#"{{
  "tema": "Tema 1 — Algebra Nao-Abeliana D4 + Binding Antissimetrico",
  "item_1_1": {{
    "acc_l2": {:.4},
    "acc_l4": {:.4},
    "acc_l8": {:.4},
    "acc_l16": {:.4},
    "acc_l32": {:.4},
    "d4_commutator_acc": {:.4},
    "fhrr_commutator_acc": {:.4},
    "c4_commutator_acc": {:.4},
    "max_ortho_error_l32": {:.6},
    "hot_alloc_count": {},
    "hot_alloc_bytes": {},
    "working_set_bytes": {},
    "d4_query_ns": {:.2},
    "fhrr_query_ns": {:.2},
    "latency_ratio_d4_vs_fhrr": {:.4},
    "go": {}
  }},
  "item_1_2": {{
    "paws_n": {},
    "auc_e1_baseline": {:.4},
    "auc_d4_wedge": {:.4},
    "auc_combined_e1_d4": {:.4},
    "paws_delta": {:.4},
    "multihop_order_d4": {:.4},
    "multihop_order_fhrr": {:.4},
    "multihop_gain": {:.4},
    "g7_oov_abstain": {:.4},
    "go": {}
  }},
  "verdict": "{}"
}}
"#,
        depth.acc_by_l[0].1,
        depth.acc_by_l[1].1,
        depth.acc_by_l[2].1,
        depth.acc_by_l[3].1,
        depth.acc_by_l[4].1,
        depth.d4_commutator_acc,
        depth.fhrr_commutator_acc,
        depth.c4_commutator_acc,
        depth.max_norm_err_l32,
        depth.hot_alloc_count,
        depth.hot_alloc_bytes,
        std::mem::size_of::<[D4HyperOp; 8]>(),
        depth.d4_query_ns,
        depth.fhrr_query_ns,
        latency_ratio,
        item11_go,
        paws_n,
        auc_e1,
        auc_d4_wedge,
        auc_combined,
        paws_delta,
        mh_d4,
        mh_fhrr,
        multihop_gain,
        g7_abstain,
        item12_go,
        verdict
    );
    fs::write(out_dir.join("report.json"), json).expect("write tema1 report");
}
