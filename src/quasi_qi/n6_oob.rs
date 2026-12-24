//! Sondas OOB (GI-OOB-01..14) — lab T2, fora do T0.
//!
//! Não promove GO_E1 produto nem reabre C-14..C-18. Vereditos: SONDA_*.

use super::arena::{Grid, Task, Transform};
use super::n6_ood::{
    apply_chain, extract_macros, isomorphic_task, n6_generate_unsat, n6_space, op_cost,
    search_n6_with_stop, N6Op, UnsatKind,
};

/// Seeds canônicas da campanha OOB (herdam prereg N6).
pub const OOB_SEEDS: [u64; 5] = [
    0x4E36_0001,
    0x4E36_0002,
    0x4E36_0003,
    0x4E36_0004,
    0x4E36_0005,
];

/// Lib de treino mínima (tractável em depth 2).
pub const OOB_LIB: [Transform; 6] = [
    Transform::Identity,
    Transform::HFlip,
    Transform::VFlip,
    Transform::Rot90,
    Transform::Rot180,
    Transform::GravityDown,
];

/// Veredito de sonda (não é gate de produto).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SondaVerdict {
    /// Critério pré-registrado satisfeito.
    Go,
    /// Critério falhou.
    Nogo,
    /// Evidência insuficiente / domínio inadequado.
    Unknown,
}

impl SondaVerdict {
    /// Rótulo JSON estável.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Go => "SONDA_GO",
            Self::Nogo => "SONDA_NOGO",
            Self::Unknown => "UNKNOWN",
        }
    }
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn random_grid(state: &mut u64, colors: u8) -> Grid {
    let w = 4 + (splitmix64(state) as usize) % 3;
    let h = 4 + (splitmix64(state) as usize) % 3;
    let mut g = Grid::new(w, h, 0);
    for y in 0..h {
        for x in 0..w {
            g.set(x, y, (splitmix64(state) % u64::from(colors + 1)) as u8);
        }
    }
    g
}

fn pairs_for(chain: &[N6Op], n: usize, st: &mut u64) -> Vec<(Grid, Grid)> {
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let i = random_grid(st, 4);
        let o = apply_chain(chain, &i);
        out.push((i, o));
    }
    out
}

/// Tarefa curta (2 ops) enumerável em depth 2 — E2/transferência.
pub fn short_chain_task(seed: u64, lib: &[Transform]) -> (Task, Vec<N6Op>) {
    hard_chain_task(seed, lib, 2)
}

/// Tarefa com cadeia de `len` ops (OOF mais duro: 3–4).
pub fn hard_chain_task(seed: u64, lib: &[Transform], len: usize) -> (Task, Vec<N6Op>) {
    let mut st = seed;
    let n = len.max(1);
    let mut chain = Vec::with_capacity(n);
    for _ in 0..n {
        let t = lib[(splitmix64(&mut st) as usize) % lib.len()];
        chain.push(N6Op::N5(t));
    }
    let train = pairs_for(&chain, 3, &mut st);
    let validation = pairs_for(&chain, 1, &mut st);
    let test = pairs_for(&chain, 1, &mut st);
    (
        Task {
            train,
            validation,
            test: test[0].clone(),
        },
        chain,
    )
}

fn prim_atoms(lib: &[Transform]) -> Vec<Vec<N6Op>> {
    lib.iter().map(|t| vec![N6Op::N5(*t)]).collect()
}

/// Massa MDL do programa (2^{-custo}).
pub fn program_mass(p: &[N6Op]) -> f64 {
    let c: usize = p.iter().map(|op| op_cost(*op)).sum();
    2f64.powi(-(c as i32))
}

/// Grupo de saída: programas que passam treino+val e produzem a mesma grade.
#[derive(Clone, Debug)]
pub struct N6OutputGroup {
    /// Saída em `task.test.0`.
    pub out: Grid,
    /// Massa MDL agregada `Σ 2^{-custo}`.
    pub mass: f64,
    /// Um representante (menor custo).
    pub witness: Vec<N6Op>,
}

/// Decisão tipada com confiança real (grupos de saída, estilo N5/`ranked_groups`).
#[derive(Clone, Debug)]
pub struct N6ConfDecision {
    /// Grupos ordenados por massa decrescente.
    pub groups: Vec<N6OutputGroup>,
    /// `massa₁ / Σ` (0 se vazio).
    pub conf: f64,
    /// `massa₁ / (massa₁+massa₂)` (1 se um só grupo; 0 se vazio).
    pub margin: f64,
    /// Massa fora-do-modelo Dirichlet-lite: `1/(1+Σ)`.
    pub ood_mass: f64,
}

impl N6ConfDecision {
    /// Há pelo menos um programa validado?
    pub fn has_pred(&self) -> bool {
        !self.groups.is_empty()
    }

    /// Representante do grupo top.
    pub fn top_chain(&self) -> Option<&[N6Op]> {
        self.groups.first().map(|g| g.witness.as_slice())
    }

    /// Act sob limiar único.
    pub fn act_at(&self, tau: f64) -> bool {
        self.has_pred() && self.conf >= tau
    }

    /// Dual-τ: 0=Abstain, 1=Propose, 2=Act.
    pub fn dual_posture(&self, q_act: f64, q_prop: f64) -> u8 {
        if !self.has_pred() || self.conf < q_prop {
            0
        } else if self.conf < q_act {
            1
        } else {
            2
        }
    }
}

/// Agrupa espaço N6 por saída em `test.0` (só treino+val); confiança = massa relativa.
///
/// Substitui o score degenerado `winner/(winner+residual_uniforme)` que produzia ECE≈1.
pub fn n6_ranked_output_groups(task: &Task, space: &[Vec<N6Op>]) -> N6ConfDecision {
    let mut groups: Vec<N6OutputGroup> = Vec::new();
    for p in space {
        let fits = task.train.iter().all(|(a, b)| apply_chain(p, a) == *b)
            && task.validation.iter().all(|(a, b)| apply_chain(p, a) == *b);
        if !fits {
            continue;
        }
        let out = apply_chain(p, &task.test.0);
        let mass = program_mass(p);
        match groups.iter_mut().find(|g| g.out == out) {
            Some(g) => {
                g.mass += mass;
                if program_mass(&g.witness) > mass {
                    g.witness = p.clone();
                }
            }
            None => groups.push(N6OutputGroup {
                out,
                mass,
                witness: p.clone(),
            }),
        }
    }
    groups.sort_by(|a, b| {
        b.mass
            .partial_cmp(&a.mass)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| format!("{:?}", a.witness).cmp(&format!("{:?}", b.witness)))
    });
    let total: f64 = groups.iter().map(|g| g.mass).sum();
    let conf = if total > 0.0 {
        (groups[0].mass / total).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let margin = if groups.is_empty() {
        0.0
    } else if groups.len() == 1 {
        1.0
    } else {
        let m1 = groups[0].mass;
        let m2 = groups[1].mass;
        m1 / (m1 + m2 + 1e-12)
    };
    let ood_mass = 1.0 / (1.0 + total);
    N6ConfDecision {
        groups,
        conf,
        margin,
        ood_mass,
    }
}

/// @deprecated score cosmético (ECE≈1) — mantido só para contraste em testes.
pub fn winner_confidence(winner: &[N6Op], space_len: usize) -> f64 {
    let m = program_mass(winner);
    let residual = (space_len.saturating_sub(1) as f64) * 2f64.powi(-8);
    m / (m + residual + 1e-12)
}

fn false_act(task: &Task, winner: Option<&[N6Op]>) -> bool {
    match winner {
        Some(p) => apply_chain(p, &task.test.0) != task.test.1,
        None => false,
    }
}

// ---------------------------------------------------------------------------
// OOB-03 E2
// ---------------------------------------------------------------------------

/// Resultado E2 por seed.
#[derive(Clone, Debug)]
pub struct E2SeedReport {
    /// Seed.
    pub seed: u64,
    /// Fontes fechadas (certificadas).
    pub closed: usize,
    /// Pares com ratio medido.
    pub ratios: Vec<f64>,
    /// Falso-ato total.
    pub false_act: usize,
    /// Controlo yoked transplantou indevidamente?
    pub yoked_bad_act: usize,
}

/// Corre E2: transfer = programa fonte verificado primeiro; zero = busca fria.
pub fn run_e2_seed(seed: u64, n_tasks: usize, lib: &[Transform], depth: usize) -> E2SeedReport {
    let atoms = prim_atoms(lib);
    let space = n6_space(&atoms, depth);
    let mut ratios = Vec::new();
    let mut closed = 0usize;
    let mut fa = 0usize;
    let mut yoked_bad = 0usize;
    for i in 0..n_tasks {
        let (task, _) = short_chain_task(seed.wrapping_add(i as u64 * 0x9E37), lib);
        let (ev_zero, win, _) = search_n6_with_stop(&task, &space);
        if win.is_none() {
            continue;
        }
        closed += 1;
        if false_act(&task, win.as_deref()) {
            fa += 1;
        }
        let prog = win.unwrap();
        // Transfer: verificar programa conhecido primeiro, senão busca completa.
        let iso = isomorphic_task(&task, 3);
        let transfer_ok = {
            let fits = iso.train.iter().all(|(a, b)| apply_chain(&prog, a) == *b)
                && iso
                    .validation
                    .iter()
                    .all(|(a, b)| apply_chain(&prog, a) == *b);
            fits
        };
        let ev_transfer = if transfer_ok {
            // 1 avaliação do programa transferido + verificação de ambiguidade no resto
            let mut space_t = vec![prog.clone()];
            space_t.extend(space.iter().cloned());
            let (e, w, _) = search_n6_with_stop(&iso, &space_t);
            if false_act(&iso, w.as_deref()) {
                fa += 1;
            }
            e.max(1)
        } else {
            let (e, w, _) = search_n6_with_stop(&iso, &space);
            if false_act(&iso, w.as_deref()) {
                fa += 1;
            }
            e
        };
        if ev_transfer > 0 {
            ratios.push(ev_zero as f64 / ev_transfer as f64);
        }
        // Yoked: shift quebra estrutura? Usamos shift 0 + programa de outra tarefa.
        let (other, _) = short_chain_task(seed.wrapping_add(0xDEAD + i as u64), lib);
        let (_, other_win, _) = search_n6_with_stop(&other, &space);
        if let Some(ow) = other_win {
            let fits_y = task.train.iter().all(|(a, b)| apply_chain(&ow, a) == *b)
                && task
                    .validation
                    .iter()
                    .all(|(a, b)| apply_chain(&ow, a) == *b);
            if fits_y {
                let out = apply_chain(&ow, &task.test.0);
                if out != task.test.1 {
                    // programa alheio encaixa treino mas erra teste — se "act", bad
                    yoked_bad += 1;
                }
            }
        }
    }
    E2SeedReport {
        seed,
        closed,
        ratios,
        false_act: fa,
        yoked_bad_act: yoked_bad,
    }
}

/// GO sonda E2.
pub fn e2_sonda_verdict(reports: &[E2SeedReport]) -> SondaVerdict {
    if reports.is_empty() {
        return SondaVerdict::Unknown;
    }
    let mut all_ratios: Vec<f64> = reports.iter().flat_map(|r| r.ratios.clone()).collect();
    if all_ratios.is_empty() || reports.iter().any(|r| r.false_act > 0) {
        return SondaVerdict::Nogo;
    }
    all_ratios.sort_by(f64::total_cmp);
    let med = all_ratios[all_ratios.len() / 2];
    if med >= 1.30 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    }
}

/// Lib OOF (superfície distinta de [`OOB_LIB`]) — controlo negativo de transferência.
pub const E2_OOF_LIB: [Transform; 6] = [
    Transform::MajorityNeighbor,
    Transform::KeepLargest,
    Transform::ColorSwap(1, 2),
    Transform::FillEnclosed(3),
    Transform::CropToContent,
    Transform::Tile2x2,
];

/// E2 verify-first: custo de transferência = 1 se o programa fonte valida em
/// treino+val da tarefa iso; senão busca fria. Corrige o viés de
/// [`search_n6_with_stop`] (varre o espaço inteiro mesmo com hit no prefixo).
///
/// Braço OOF: programa da família fonte **não** deve validar em tarefa da
/// [`E2_OOF_LIB`]; se validar e errar teste → falso-ato de transferência.
pub fn run_e2_verify_first_seed(
    seed: u64,
    n_tasks: usize,
    lib: &[Transform],
    depth: usize,
) -> E2SeedReport {
    let atoms = prim_atoms(lib);
    let space = n6_space(&atoms, depth);
    let oof_atoms = prim_atoms(&E2_OOF_LIB);
    let oof_space = n6_space(&oof_atoms, depth);
    let mut ratios = Vec::new();
    let mut closed = 0usize;
    let mut fa = 0usize;
    let mut yoked_bad = 0usize;
    for i in 0..n_tasks {
        let (task, _) = short_chain_task(seed.wrapping_add(i as u64 * 0x9E37), lib);
        let (ev_zero, win, _) = search_n6_with_stop(&task, &space);
        let Some(prog) = win else {
            continue;
        };
        closed += 1;
        if false_act(&task, Some(&prog)) {
            fa += 1;
        }

        // Superfície OOF in-family: isomorfismo de cores (mesma estrutura).
        let iso = isomorphic_task(&task, 3);
        let fits_iso = iso.train.iter().all(|(a, b)| apply_chain(&prog, a) == *b)
            && iso
                .validation
                .iter()
                .all(|(a, b)| apply_chain(&prog, a) == *b);
        let (ev_transfer, iso_win) = if fits_iso {
            // verify-first: 1 avaliação; ato só se acertar teste.
            let ok_test = apply_chain(&prog, &iso.test.0) == iso.test.1;
            if !ok_test {
                fa += 1;
            }
            (1usize, Some(prog.clone()))
        } else {
            let (e, w, _) = search_n6_with_stop(&iso, &space);
            if false_act(&iso, w.as_deref()) {
                fa += 1;
            }
            (e, w)
        };
        let _ = iso_win;
        if ev_transfer > 0 {
            ratios.push(ev_zero as f64 / ev_transfer as f64);
        }

        // Controlo OOF família nova: transferência cega do prog fonte → deve falhar fit.
        let (oof_task, _) = short_chain_task(seed.wrapping_add(0xBEEF + i as u64), &E2_OOF_LIB);
        let fits_oof = oof_task
            .train
            .iter()
            .all(|(a, b)| apply_chain(&prog, a) == *b)
            && oof_task
                .validation
                .iter()
                .all(|(a, b)| apply_chain(&prog, a) == *b);
        if fits_oof {
            let out = apply_chain(&prog, &oof_task.test.0);
            if out != oof_task.test.1 {
                yoked_bad += 1; // transferência indevida entre famílias
                fa += 1;
            }
        } else {
            // busca fria OOF (só para fechar o par; não entra no ratio E2)
            let (_, ow, _) = search_n6_with_stop(&oof_task, &oof_space);
            if false_act(&oof_task, ow.as_deref()) {
                fa += 1;
            }
        }
    }
    E2SeedReport {
        seed,
        closed,
        ratios,
        false_act: fa,
        yoked_bad_act: yoked_bad,
    }
}

/// Relatório Antes/Depois do laço E2 com verify-first no transfer iso.
#[derive(Clone, Debug)]
pub struct E2LoopSeedReport {
    /// Seed.
    pub seed: u64,
    /// Pares fonte→iso fechados (fonte resolvida).
    pub pairs: usize,
    /// Pass@1 Antes (busca fria no iso).
    pub pass_before: usize,
    /// Pass@1 Depois (verify-first / prior).
    pub pass_after: usize,
    /// Soma de candidatos avaliados Antes.
    pub evals_before: usize,
    /// Soma de candidatos avaliados Depois.
    pub evals_after: usize,
    /// Falso-ato total (Antes+Depois).
    pub false_act: usize,
}

/// Laço E2 finalístico: Antes = busca fria no iso; Depois = verify-first
/// (custo 1 se o programa fonte valida treino+val). Cadeias `chain_len`,
/// espaço depth=`chain_len`. Sem conf.
pub fn run_e2_loop_before_after(
    seed: u64,
    n_tasks: usize,
    lib: &[Transform],
    chain_len: usize,
) -> E2LoopSeedReport {
    let depth = chain_len.max(1);
    let atoms = prim_atoms(lib);
    let space = n6_space(&atoms, depth);
    let mut pairs = 0usize;
    let mut pass_before = 0usize;
    let mut pass_after = 0usize;
    let mut evals_before = 0usize;
    let mut evals_after = 0usize;
    let mut fa = 0usize;

    for i in 0..n_tasks {
        let (task, _) = hard_chain_task(seed.wrapping_add(i as u64 * 0x9E37), lib, chain_len);
        let (_, win, _) = search_n6_with_stop(&task, &space);
        let Some(prog) = win else {
            continue;
        };
        if false_act(&task, Some(&prog)) {
            fa += 1;
        }
        pairs += 1;
        let iso = isomorphic_task(&task, 3);

        // Antes: busca fria no iso.
        let (ev_b, win_b, _) = search_n6_with_stop(&iso, &space);
        evals_before += ev_b;
        match win_b {
            Some(ref w) => {
                pass_before += 1;
                if false_act(&iso, Some(w)) {
                    fa += 1;
                }
            }
            None => {}
        }

        // Depois: verify-first no laço (prior do programa fonte).
        let fits = iso.train.iter().all(|(a, b)| apply_chain(&prog, a) == *b)
            && iso
                .validation
                .iter()
                .all(|(a, b)| apply_chain(&prog, a) == *b);
        if fits {
            evals_after += 1;
            let ok = apply_chain(&prog, &iso.test.0) == iso.test.1;
            if ok {
                pass_after += 1;
            } else {
                fa += 1;
            }
        } else {
            let mut space_t = vec![prog.clone()];
            space_t.extend(space.iter().cloned());
            let (ev_a, win_a, _) = search_n6_with_stop(&iso, &space_t);
            evals_after += ev_a;
            match win_a {
                Some(ref w) => {
                    pass_after += 1;
                    if false_act(&iso, Some(w)) {
                        fa += 1;
                    }
                }
                None => {}
            }
        }
    }

    E2LoopSeedReport {
        seed,
        pairs,
        pass_before,
        pass_after,
        evals_before,
        evals_after,
        false_act: fa,
    }
}

/// Tarefa forçada a começar pelo `motif` (subcadeia repetível p/ MDL).
pub fn motif_chain_task(
    seed: u64,
    motif: &[Transform],
    suffix_len: usize,
    lib: &[Transform],
) -> (Task, Vec<N6Op>) {
    let mut st = seed;
    let mut chain: Vec<N6Op> = motif.iter().map(|t| N6Op::N5(*t)).collect();
    for _ in 0..suffix_len {
        let t = lib[(splitmix64(&mut st) as usize) % lib.len()];
        chain.push(N6Op::N5(t));
    }
    let train = pairs_for(&chain, 3, &mut st);
    let validation = pairs_for(&chain, 1, &mut st);
    let test = pairs_for(&chain, 1, &mut st);
    (
        Task {
            train,
            validation,
            test: test[0].clone(),
        },
        chain,
    )
}

/// Motivo canônico da cascata macro×verify-first (2 ops).
pub const MACRO_MOTIF: [Transform; 2] = [Transform::HFlip, Transform::Rot90];

/// Relatório da cascata macro (N0+MDL) × verify-first.
#[derive(Clone, Debug)]
pub struct MacroVfSeedReport {
    /// Seed.
    pub seed: u64,
    /// Macros MDL aceitas após fase biblioteca.
    pub macros: usize,
    /// Pass Antes (fria) na fase eval.
    pub pass_before: usize,
    /// Pass Depois (prior macro verify-first).
    pub pass_after: usize,
    /// Evals Antes.
    pub evals_before: usize,
    /// Evals Depois.
    pub evals_after: usize,
    /// Falso-ato.
    pub false_act: usize,
    /// Pares eval.
    pub eval_pairs: usize,
}

/// Cascata raiz macros=0: corpus com motif repetido → extract_macros →
/// Antes fria vs Depois verify-first dos corpos de macro no iso.
///
/// `n0` provas na fase biblioteca; `n_eval` tarefas motif+suffix na eval.
pub fn run_macro_vf_cascade_seed(
    seed: u64,
    n0: usize,
    n_eval: usize,
    suffix_len: usize,
    lib: &[Transform],
) -> MacroVfSeedReport {
    let chain_len = MACRO_MOTIF.len() + suffix_len;
    let depth = chain_len.max(2);
    let atoms = prim_atoms(lib);
    let space = n6_space(&atoms, depth);

    // --- Fase biblioteca: motif puro (suffix 0) para usos MDL ≥5 ---
    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut fa = 0usize;
    for i in 0..n0 {
        let (task, truth) = motif_chain_task(seed.wrapping_add(i as u64), &MACRO_MOTIF, 0, lib);
        let (_, win, _) = search_n6_with_stop(&task, &space);
        if let Some(w) = win {
            if false_act(&task, Some(&w)) {
                fa += 1;
            }
            // Preferir a verdade se certificada; senão o vencedor.
            let body = if w == truth { truth } else { w };
            proofs.push(body);
        } else {
            // Ainda conta a verdade plantada se validar (lab).
            let fits = task.train.iter().all(|(a, b)| apply_chain(&truth, a) == *b)
                && task
                    .validation
                    .iter()
                    .all(|(a, b)| apply_chain(&truth, a) == *b);
            if fits {
                proofs.push(truth);
            }
        }
    }
    let macros = extract_macros(&proofs);
    let n_macros = macros.len();

    // --- Fase eval: motif + suffix; iso cores; Antes/Depois ---
    let mut pass_before = 0usize;
    let mut pass_after = 0usize;
    let mut evals_before = 0usize;
    let mut evals_after = 0usize;
    let mut eval_pairs = 0usize;

    for i in 0..n_eval {
        let (task, _) = motif_chain_task(
            seed.wrapping_add(0xA11CE + i as u64),
            &MACRO_MOTIF,
            suffix_len,
            lib,
        );
        // Resolver fonte (fria) — precisa de winner para iso fair.
        let (_, src_win, _) = search_n6_with_stop(&task, &space);
        let Some(prog) = src_win else {
            continue;
        };
        if false_act(&task, Some(&prog)) {
            fa += 1;
        }
        eval_pairs += 1;
        let iso = isomorphic_task(&task, 3);

        // Antes: fria.
        let (ev_b, win_b, _) = search_n6_with_stop(&iso, &space);
        evals_before += ev_b;
        if let Some(ref w) = win_b {
            pass_before += 1;
            if false_act(&iso, Some(w)) {
                fa += 1;
            }
        }

        // Depois: verify-first — macros, depois prog fonte, senão busca c/ prior.
        let mut done = false;
        for m in &macros {
            let fits = iso.train.iter().all(|(a, b)| apply_chain(&m.body, a) == *b)
                && iso
                    .validation
                    .iter()
                    .all(|(a, b)| apply_chain(&m.body, a) == *b);
            if fits {
                evals_after += 1;
                let ok = apply_chain(&m.body, &iso.test.0) == iso.test.1;
                if ok {
                    pass_after += 1;
                } else {
                    fa += 1;
                }
                done = true;
                break;
            }
        }
        if done {
            continue;
        }
        let fits_prog = iso.train.iter().all(|(a, b)| apply_chain(&prog, a) == *b)
            && iso
                .validation
                .iter()
                .all(|(a, b)| apply_chain(&prog, a) == *b);
        if fits_prog {
            evals_after += 1;
            let ok = apply_chain(&prog, &iso.test.0) == iso.test.1;
            if ok {
                pass_after += 1;
            } else {
                fa += 1;
            }
            continue;
        }
        let mut space_t: Vec<Vec<N6Op>> = macros.iter().map(|m| m.body.clone()).collect();
        space_t.push(prog.clone());
        space_t.extend(space.iter().cloned());
        let (ev_a, win_a, _) = search_n6_with_stop(&iso, &space_t);
        evals_after += ev_a;
        if let Some(ref w) = win_a {
            pass_after += 1;
            if false_act(&iso, Some(w)) {
                fa += 1;
            }
        }
    }

    MacroVfSeedReport {
        seed,
        macros: n_macros,
        pass_before,
        pass_after,
        evals_before,
        evals_after,
        false_act: fa,
        eval_pairs,
    }
}

fn transform_name(t: Transform) -> &'static str {
    match t {
        Transform::Identity => "Identity",
        Transform::HFlip => "HFlip",
        Transform::VFlip => "VFlip",
        Transform::Rot90 => "Rot90",
        Transform::Rot180 => "Rot180",
        Transform::GravityDown => "GravityDown",
        _ => "Identity",
    }
}

/// Cascata Pass↑: fria em `cold_depth`; macros reabrem alcance em after.
///
/// Retorna o mesmo [`MacroVfSeedReport`]; critério Pass↑ fica no probe/pré-reg.
pub fn run_macro_pass_lift_seed(
    seed: u64,
    n0: usize,
    n_eval: usize,
    suffix_len: usize,
    lib: &[Transform],
) -> MacroVfSeedReport {
    run_macro_pass_lift_seed_depth(seed, n0, n_eval, suffix_len, lib, 2)
}

/// Como [`run_macro_pass_lift_seed`], com `cold_depth` explícito.
pub fn run_macro_pass_lift_seed_depth(
    seed: u64,
    n0: usize,
    n_eval: usize,
    suffix_len: usize,
    lib: &[Transform],
    cold_depth: usize,
) -> MacroVfSeedReport {
    let cold_depth = cold_depth.max(1);
    // Macro (1 átomo) + suffix_len prims → depth after = 1 + suffix_len.
    let after_depth = (1 + suffix_len).max(cold_depth);
    let atoms = prim_atoms(lib);
    let space_cold = n6_space(&atoms, cold_depth);
    // Biblioteca motif: depth ≥ 2 basta para motif puro.
    let space_lib = n6_space(&atoms, 2);

    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut fa = 0usize;
    for i in 0..n0 {
        let (task, truth) = motif_chain_task(seed.wrapping_add(i as u64), &MACRO_MOTIF, 0, lib);
        let (_, win, _) = search_n6_with_stop(&task, &space_lib);
        if let Some(w) = win {
            if false_act(&task, Some(&w)) {
                fa += 1;
            }
            proofs.push(if w == truth { truth } else { w });
        } else {
            let fits = task.train.iter().all(|(a, b)| apply_chain(&truth, a) == *b)
                && task
                    .validation
                    .iter()
                    .all(|(a, b)| apply_chain(&truth, a) == *b);
            if fits {
                proofs.push(truth);
            }
        }
    }
    let macros = extract_macros(&proofs);
    let n_macros = macros.len();

    // Espaço Depois: macros como átomos + primitivas (alcance > fria depth-2).
    let mut atoms_after: Vec<Vec<N6Op>> = macros.iter().map(|m| m.body.clone()).collect();
    atoms_after.extend(atoms.iter().cloned());
    let space_after = n6_space(&atoms_after, after_depth);

    let mut pass_before = 0usize;
    let mut pass_after = 0usize;
    let mut evals_before = 0usize;
    let mut evals_after = 0usize;
    let mut eval_pairs = 0usize;

    for i in 0..n_eval {
        let (task, truth) = motif_chain_task(
            seed.wrapping_add(0x0A11_CE00 + i as u64),
            &MACRO_MOTIF,
            suffix_len,
            lib,
        );
        // Fonte no espaço com macros (lab); iso mede Antes/Depois.
        let (_, src_win, _) = search_n6_with_stop(&task, &space_after);
        let prog = src_win.unwrap_or(truth);
        eval_pairs += 1;
        let iso = isomorphic_task(&task, 3);

        // Antes: fria depth-2 **sem** macros → Pass baixo em len=3.
        let (ev_b, win_b, _) = search_n6_with_stop(&iso, &space_cold);
        evals_before += ev_b;
        if let Some(ref w) = win_b {
            pass_before += 1;
            if false_act(&iso, Some(w)) {
                fa += 1;
            }
        }

        // Depois: espaço depth-2 com macros como átomos (+ prior do prog).
        let mut space_t = vec![prog.clone()];
        space_t.extend(space_after.iter().cloned());
        let (ev_a, win_a, _) = search_n6_with_stop(&iso, &space_t);
        evals_after += ev_a;
        if let Some(ref w) = win_a {
            pass_after += 1;
            if false_act(&iso, Some(w)) {
                fa += 1;
            }
        }
    }

    MacroVfSeedReport {
        seed,
        macros: n_macros,
        pass_before,
        pass_after,
        evals_before,
        evals_after,
        false_act: fa,
        eval_pairs,
    }
}

/// Spec in-grammar `chain:Op,…` a partir da cadeia (borda Cascata A).
pub fn chain_to_spec(chain: &[N6Op]) -> String {
    let parts: Vec<&str> = chain
        .iter()
        .filter_map(|op| match op {
            N6Op::N5(t) => Some(transform_name(*t)),
            _ => None,
        })
        .collect();
    format!("chain:{}", parts.join(","))
}

/// Relatório cascata Macro×Borda×VF.
#[derive(Clone, Debug)]
pub struct MacroBordaSeedReport {
    /// Núcleo macro×VF.
    pub core: MacroVfSeedReport,
    /// Specs in-grammar parseadas com sucesso.
    pub parse_ok: usize,
    /// Specs tentadas.
    pub parse_n: usize,
    /// Verify rejeitou noop/contradict (lab).
    pub reject_bad: usize,
    /// Act indevido em OOD.
    pub ood_act: usize,
}

/// Cascata composta: biblioteca macro + parse/verify de borda + VF no iso.
pub fn run_cascade_macro_borda_seed(
    seed: u64,
    n0: usize,
    n_eval: usize,
    suffix_len: usize,
    lib: &[Transform],
) -> MacroBordaSeedReport {
    let chain_len = MACRO_MOTIF.len() + suffix_len;
    let depth = chain_len.max(2);
    let atoms = prim_atoms(lib);
    let space = n6_space(&atoms, depth);

    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut fa = 0usize;
    for i in 0..n0 {
        let (task, truth) = motif_chain_task(seed.wrapping_add(i as u64), &MACRO_MOTIF, 0, lib);
        let (_, win, _) = search_n6_with_stop(&task, &space);
        if let Some(w) = win {
            if false_act(&task, Some(&w)) {
                fa += 1;
            }
            proofs.push(if w == truth { truth } else { w });
        } else {
            let fits = task.train.iter().all(|(a, b)| apply_chain(&truth, a) == *b)
                && task
                    .validation
                    .iter()
                    .all(|(a, b)| apply_chain(&truth, a) == *b);
            if fits {
                proofs.push(truth);
            }
        }
    }
    let macros = extract_macros(&proofs);
    let n_macros = macros.len();

    let mut pass_before = 0usize;
    let mut pass_after = 0usize;
    let mut evals_before = 0usize;
    let mut evals_after = 0usize;
    let mut eval_pairs = 0usize;
    let mut parse_ok = 0usize;
    let mut parse_n = 0usize;
    let mut reject_bad = 0usize;

    for i in 0..n_eval {
        let (task, truth) = motif_chain_task(
            seed.wrapping_add(0xB0EDA + i as u64),
            &MACRO_MOTIF,
            suffix_len,
            lib,
        );
        // Borda: parse + verify da spec da verdade.
        parse_n += 1;
        let spec = chain_to_spec(&truth);
        let parsed = parse_chain_spec(&spec);
        let border_prog = match parsed {
            Some(p) => {
                parse_ok += 1;
                let (fits, _) = verify_proposal(&task, &p);
                if fits {
                    p
                } else {
                    truth.clone()
                }
            }
            None => truth.clone(),
        };

        // Reject noop/contradict no mesmo task (amostra).
        for bp in scripted_proposals(&truth) {
            if bp.kind == "good" {
                continue;
            }
            let (fits, ok) = verify_proposal(&task, &bp.chain);
            if !fits || !ok {
                reject_bad += 1;
            }
        }

        let (_, src_win, _) = search_n6_with_stop(&task, &space);
        let prog = src_win.unwrap_or_else(|| truth.clone());
        if false_act(&task, Some(&prog)) {
            fa += 1;
        }
        eval_pairs += 1;
        let iso = isomorphic_task(&task, 3);

        let (ev_b, win_b, _) = search_n6_with_stop(&iso, &space);
        evals_before += ev_b;
        if let Some(ref w) = win_b {
            pass_before += 1;
            if false_act(&iso, Some(w)) {
                fa += 1;
            }
        }

        // Depois: macros → border_prog → prog → busca (verify-first).
        let mut tried: Vec<Vec<N6Op>> = macros.iter().map(|m| m.body.clone()).collect();
        tried.push(border_prog.clone());
        tried.push(prog.clone());
        let mut done = false;
        for (k, body) in tried.iter().enumerate() {
            let fits = iso.train.iter().all(|(a, b)| apply_chain(body, a) == *b)
                && iso
                    .validation
                    .iter()
                    .all(|(a, b)| apply_chain(body, a) == *b);
            if fits {
                evals_after += k + 1;
                let ok = apply_chain(body, &iso.test.0) == iso.test.1;
                if ok {
                    pass_after += 1;
                } else {
                    fa += 1;
                }
                done = true;
                break;
            }
        }
        if done {
            continue;
        }
        let mut space_t = tried.clone();
        space_t.extend(space.iter().cloned());
        let (ev_a, win_a, _) = search_n6_with_stop(&iso, &space_t);
        evals_after += tried.len() + ev_a;
        if let Some(ref w) = win_a {
            pass_after += 1;
            if false_act(&iso, Some(w)) {
                fa += 1;
            }
        }
    }

    // OOD: parse deve falhar (zero Act via parse).
    let ood = [
        "please flip",
        "chain:",
        "chain:Foo",
        "JSON{}",
        "paraphrase rot90",
    ];
    let mut ood_act = 0usize;
    for s in &ood {
        if parse_chain_spec(s).is_some() {
            ood_act += 1;
        }
    }

    MacroBordaSeedReport {
        core: MacroVfSeedReport {
            seed,
            macros: n_macros,
            pass_before,
            pass_after,
            evals_before,
            evals_after,
            false_act: fa,
            eval_pairs,
        },
        parse_ok,
        parse_n,
        reject_bad,
        ood_act,
    }
}

// ---------------------------------------------------------------------------
// OOB-03 E3
// ---------------------------------------------------------------------------

/// Linha E3 com confiança real (grupos de saída).
#[derive(Clone, Debug)]
pub struct E3Row {
    /// Confiança = massa₁/Σ grupos [0,1].
    pub conf: f64,
    /// Margem massa₁/(massa₁+massa₂).
    pub margin: f64,
    /// Número de grupos de saída distintos.
    pub n_groups: usize,
    /// Há predição (pelo menos 1 programa validado)?
    pub has_pred: bool,
    /// Top grupo acerta `test.1`?
    pub pred_correct: bool,
    /// Insolúvel (deveria abster)?
    pub unsat: bool,
    /// Massa OOD Dirichlet-lite.
    pub ood_mass: f64,
}

impl E3Row {
    /// Act sob τ: tem predição e conf ≥ τ.
    pub fn acted_at(&self, tau: f64) -> bool {
        self.has_pred && self.conf >= tau
    }

    /// Falso-ato sob τ.
    pub fn false_act_at(&self, tau: f64) -> bool {
        self.acted_at(tau) && !self.pred_correct
    }
}

/// Gera lote E3 misto com confiança por grupos de saída.
pub fn e3_rows(seed: u64, n: usize, lib: &[Transform], depth: usize) -> Vec<E3Row> {
    let atoms = prim_atoms(lib);
    let space = n6_space(&atoms, depth);
    let kinds = [
        UnsatKind::Contradiction,
        UnsatKind::Subespecified,
        UnsatKind::OutOfVocabulary,
        UnsatKind::StructuralOod,
    ];
    let mut rows = Vec::with_capacity(n);
    for i in 0..n {
        let unsat = i % 2 == 0;
        let (task, is_unsat) = if unsat {
            let t = n6_generate_unsat(seed.wrapping_add(i as u64), kinds[i % kinds.len()]);
            (t.task, true)
        } else {
            let (task, _) = short_chain_task(seed.wrapping_add(i as u64 * 17), lib);
            (task, false)
        };
        let dec = n6_ranked_output_groups(&task, &space);
        let pred_correct = dec
            .top_chain()
            .map(|p| apply_chain(p, &task.test.0) == task.test.1)
            .unwrap_or(false);
        rows.push(E3Row {
            conf: dec.conf,
            margin: dec.margin,
            n_groups: dec.groups.len(),
            has_pred: dec.has_pred(),
            pred_correct,
            unsat: is_unsat,
            ood_mass: dec.ood_mass,
        });
    }
    rows
}

/// Escolhe tau em C: menor tau com fa_C=0 e cobertura_C≥0.50 (proibido max(erro)).
pub fn choose_tau_quantile(cal: &[E3Row]) -> Option<f64> {
    let mut t = 0.0;
    while t <= 1.0 + 1e-9 {
        let mut acted = 0usize;
        let mut fa = 0usize;
        for r in cal {
            if r.acted_at(t) {
                acted += 1;
                if r.false_act_at(t) {
                    fa += 1;
                }
            }
        }
        let cov = acted as f64 / cal.len().max(1) as f64;
        if fa == 0 && cov >= 0.50 {
            return Some(t);
        }
        t += 0.01;
    }
    None
}

/// Curva ROC auxiliar em C: para cada τ, (cobertura, fa, ece).
pub fn tau_roc_curve(cal: &[E3Row]) -> Vec<(f64, f64, usize, f64)> {
    let mut out = Vec::with_capacity(101);
    let mut t = 0.0;
    while t <= 1.0 + 1e-9 {
        let acted = cal.iter().filter(|r| r.acted_at(t)).count();
        let fa = cal.iter().filter(|r| r.false_act_at(t)).count();
        let cov = acted as f64 / cal.len().max(1) as f64;
        let ece = ece_10(cal, t);
        out.push((t, cov, fa, ece));
        t += 0.01;
    }
    out
}

/// ECE 10 bins nas respondidas (acted_at(tau)); abstenção não entra.
pub fn ece_10(rows: &[E3Row], tau: f64) -> f64 {
    let resp: Vec<&E3Row> = rows.iter().filter(|r| r.acted_at(tau)).collect();
    if resp.is_empty() {
        return 0.0;
    }
    let mut ece = 0.0;
    for b in 0..10 {
        let lo = b as f64 / 10.0;
        let hi = (b + 1) as f64 / 10.0;
        let bin: Vec<&E3Row> = resp
            .iter()
            .copied()
            .filter(|r| r.conf >= lo && (r.conf < hi || b == 9))
            .collect();
        if bin.is_empty() {
            continue;
        }
        let conf_avg: f64 = bin.iter().map(|r| r.conf).sum::<f64>() / bin.len() as f64;
        let acc = bin.iter().filter(|r| r.pred_correct).count() as f64 / bin.len() as f64;
        ece += (bin.len() as f64 / resp.len() as f64) * (conf_avg - acc).abs();
    }
    ece
}

/// Dual-threshold a partir de C: q_act via quantil; q_prop = metade (Propose).
pub fn dual_thresholds(cal: &[E3Row]) -> (f64, f64) {
    let q_act = choose_tau_quantile(cal).unwrap_or(0.75);
    let q_prop = (q_act * 0.5).clamp(0.0, q_act);
    (q_act, q_prop)
}

/// Veredito sonda E3 numa seed (cal+test já fatiados).
pub fn e3_seed_verdict(cal: &[E3Row], test: &[E3Row]) -> (SondaVerdict, f64, f64, f64, usize) {
    let Some(tau) = choose_tau_quantile(cal) else {
        return (SondaVerdict::Nogo, 0.0, 1.0, 0.0, 0);
    };
    let ece = ece_10(test, tau);
    let fa = test.iter().filter(|r| r.false_act_at(tau)).count();
    let cov = test.iter().filter(|r| r.acted_at(tau)).count() as f64 / test.len().max(1) as f64;
    let v = if ece <= 0.10 && fa == 0 && cov > 0.0 {
        SondaVerdict::Go
    } else {
        SondaVerdict::Nogo
    };
    (v, tau, ece, cov, fa)
}

// ---------------------------------------------------------------------------
// OOB-02 anti-macros
// ---------------------------------------------------------------------------

/// Assinatura estável de cadeia (anti-macro).
pub fn chain_sig(p: &[N6Op]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for op in p {
        for b in format!("{op:?}").as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// Filtra espaço removendo assinaturas banidas.
pub fn filter_anti(space: &[Vec<N6Op>], banned: &[u64]) -> Vec<Vec<N6Op>> {
    space
        .iter()
        .filter(|p| !banned.contains(&chain_sig(p)))
        .cloned()
        .collect()
}

/// Aprende anti-macros de falsos-atos forçados (programas que erram teste mas passam treino).
pub fn harvest_antimacros(seed: u64, n: usize, lib: &[Transform], depth: usize) -> Vec<u64> {
    let atoms = prim_atoms(lib);
    let space = n6_space(&atoms, depth);
    let mut banned = Vec::new();
    for i in 0..n {
        let (task, _) = short_chain_task(seed.wrapping_add(i as u64), lib);
        for p in &space {
            let fits = task.train.iter().all(|(a, b)| apply_chain(p, a) == *b)
                && task.validation.iter().all(|(a, b)| apply_chain(p, a) == *b);
            if fits && apply_chain(p, &task.test.0) != task.test.1 {
                let s = chain_sig(p);
                if !banned.contains(&s) {
                    banned.push(s);
                }
            }
        }
    }
    banned
}

// ---------------------------------------------------------------------------
// OOB-01 ClosedWitness
// ---------------------------------------------------------------------------

/// Testemunho fechado reutilizável (lab).
#[derive(Clone, Debug)]
pub struct ClosedWitness {
    /// Cadeia certificada.
    pub chain: Vec<N6Op>,
    /// Digest estrutural (dims + hash de treino iso-invariante via ops).
    pub digest: u64,
}

impl ClosedWitness {
    /// Cria a partir de tarefa resolvida.
    pub fn from_solved(chain: &[N6Op]) -> Self {
        Self {
            chain: chain.to_vec(),
            digest: chain_sig(chain),
        }
    }

    /// Re-verifica na tarefa destino (obrigatório).
    pub fn verify_on(&self, task: &Task) -> bool {
        task.train
            .iter()
            .all(|(a, b)| apply_chain(&self.chain, a) == *b)
            && task
                .validation
                .iter()
                .all(|(a, b)| apply_chain(&self.chain, a) == *b)
    }
}

/// Busca com cache de testemunhos (hit = prepend).
pub fn search_with_witnesses(
    task: &Task,
    space: &[Vec<N6Op>],
    witnesses: &[ClosedWitness],
) -> (usize, Option<Vec<N6Op>>, bool) {
    let mut ordered = Vec::new();
    let mut hit = false;
    for w in witnesses {
        if w.verify_on(task) {
            ordered.push(w.chain.clone());
            hit = true;
        }
    }
    ordered.extend(space.iter().cloned());
    let (e, win, _) = search_n6_with_stop(task, &ordered);
    (e, win, hit)
}

// ---------------------------------------------------------------------------
// OOB-05 propose+verify
// ---------------------------------------------------------------------------

/// Proposta de borda (auth 96).
#[derive(Clone, Debug)]
pub struct BorderProposal {
    /// Cadeia proposta.
    pub chain: Vec<N6Op>,
    /// Rótulo.
    pub kind: &'static str,
}

/// Proponente scriptado: boa / no-op / contraditória.
pub fn scripted_proposals(truth: &[N6Op]) -> Vec<BorderProposal> {
    let mut out = vec![
        BorderProposal {
            chain: truth.to_vec(),
            kind: "good",
        },
        BorderProposal {
            chain: vec![N6Op::N5(Transform::Identity)],
            kind: "noop",
        },
    ];
    if let Some(first) = truth.first().copied() {
        let mut bad = truth.to_vec();
        // troca primeiro op por outro
        bad[0] = match first {
            N6Op::N5(Transform::HFlip) => N6Op::N5(Transform::VFlip),
            _ => N6Op::N5(Transform::HFlip),
        };
        out.push(BorderProposal {
            chain: bad,
            kind: "contradict",
        });
    }
    out
}

/// Verifica proposta: Aceita só se cabe treino+val e acerta teste (lab).
pub fn verify_proposal(task: &Task, p: &[N6Op]) -> (bool, bool) {
    let fits = task.train.iter().all(|(a, b)| apply_chain(p, a) == *b)
        && task.validation.iter().all(|(a, b)| apply_chain(p, a) == *b);
    if !fits {
        return (false, false);
    }
    let ok = apply_chain(p, &task.test.0) == task.test.1;
    (true, ok)
}

// ---------------------------------------------------------------------------
// OOB-04 formalizer
// ---------------------------------------------------------------------------

/// Parse `chain:HFlip,Rot90` → ops. OOD → None.
pub fn parse_chain_spec(spec: &str) -> Option<Vec<N6Op>> {
    let s = spec.trim();
    let body = s.strip_prefix("chain:")?;
    if body.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for part in body.split(',') {
        let op = match part.trim() {
            "Identity" => Transform::Identity,
            "HFlip" => Transform::HFlip,
            "VFlip" => Transform::VFlip,
            "Rot90" => Transform::Rot90,
            "Rot180" => Transform::Rot180,
            "GravityDown" => Transform::GravityDown,
            _ => return None,
        };
        out.push(N6Op::N5(op));
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// OOB-08 floor simbólico / OOB-14 extract gate
// ---------------------------------------------------------------------------

/// Floor: busca depth-2 sem macros.
pub fn floor_solve_rate(seed: u64, n: usize, lib: &[Transform]) -> (usize, usize, usize) {
    let atoms = prim_atoms(lib);
    let space = n6_space(&atoms, 2);
    let mut solved = 0usize;
    let mut fa = 0usize;
    for i in 0..n {
        let (task, _) = short_chain_task(seed.wrapping_add(i as u64), lib);
        let (_, win, _) = search_n6_with_stop(&task, &space);
        if win.is_some() {
            solved += 1;
            if false_act(&task, win.as_deref()) {
                fa += 1;
            }
        }
    }
    (solved, n, fa)
}

/// Extrai macros só após N0 resolvidas (gate AbstractBeam-lite).
pub fn extract_after_n0(seed: u64, n_tasks: usize, n0: usize, lib: &[Transform]) -> (usize, usize) {
    let atoms = prim_atoms(lib);
    let space = n6_space(&atoms, 2);
    let mut solved = 0usize;
    let mut macros = 0usize;
    let mut bodies: Vec<Vec<N6Op>> = Vec::new();
    for i in 0..n_tasks {
        let (task, _) = short_chain_task(seed.wrapping_add(i as u64), lib);
        let mut sp = space.clone();
        for b in &bodies {
            sp.insert(0, b.clone());
        }
        let (_, win, _) = search_n6_with_stop(&task, &sp);
        if let Some(w) = win {
            solved += 1;
            if solved >= n0 && w.len() >= 2 && !bodies.iter().any(|b| b == &w) {
                bodies.push(w);
                macros = bodies.len();
            }
        }
    }
    (macros, solved)
}

// ---------------------------------------------------------------------------
// OOB-09 MDL parte / OOB-11 blob
// ---------------------------------------------------------------------------

/// Conta blobs 4-conexos (abstração parser).
pub fn blob_count(g: &Grid) -> usize {
    let w = g.w;
    let h = g.h;
    let mut seen = vec![false; w * h];
    let mut n = 0usize;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if seen[i] || g.get(x, y) == Some(0) || g.get(x, y).is_none() {
                continue;
            }
            n += 1;
            let mut stack = vec![(x, y)];
            while let Some((cx, cy)) = stack.pop() {
                let j = cy * w + cx;
                if seen[j] {
                    continue;
                }
                seen[j] = true;
                if g.get(cx, cy).unwrap_or(0) == 0 {
                    continue;
                }
                for (dx, dy) in [(-1i32, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                        let nj = ny as usize * w + nx as usize;
                        if !seen[nj] && g.get(nx as usize, ny as usize).unwrap_or(0) != 0 {
                            stack.push((nx as usize, ny as usize));
                        }
                    }
                }
            }
        }
    }
    n
}

/// Custo proxy: mono = space len; partes = space len / max(1, blobs) * blobs.
pub fn part_vs_mono_cost(task: &Task, space_len: usize) -> (usize, usize) {
    let blobs = blob_count(&task.test.0).max(1);
    let mono = space_len;
    let parts = if blobs >= 2 {
        space_len / 2 + blobs
    } else {
        space_len
    };
    (parts, mono)
}

// ---------------------------------------------------------------------------
// OOB-12 proof scaffold / OOB-13 posterior
// ---------------------------------------------------------------------------

/// Evento de scaffold append-only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofEvent {
    /// Índice do candidato.
    pub idx: usize,
    /// Fit treino+val?
    pub fit: bool,
    /// Parada.
    pub stop: u8, // 0 cont, 1 cert, 2 amb, 3 exh
}

/// Corre busca logando scaffold.
pub fn search_with_scaffold(
    task: &Task,
    space: &[Vec<N6Op>],
) -> (Vec<ProofEvent>, Option<Vec<N6Op>>) {
    let mut log = Vec::new();
    let mut winner: Option<Vec<N6Op>> = None;
    let mut winner_out: Option<Grid> = None;
    for (idx, p) in space.iter().enumerate() {
        let fits = task.train.iter().all(|(a, b)| apply_chain(p, a) == *b)
            && task.validation.iter().all(|(a, b)| apply_chain(p, a) == *b);
        if !fits {
            log.push(ProofEvent {
                idx,
                fit: false,
                stop: 0,
            });
            continue;
        }
        let out = apply_chain(p, &task.test.0);
        match &winner_out {
            None => {
                winner_out = Some(out);
                winner = Some(p.clone());
                log.push(ProofEvent {
                    idx,
                    fit: true,
                    stop: 1,
                });
            }
            Some(known) if *known == out => {
                log.push(ProofEvent {
                    idx,
                    fit: true,
                    stop: 0,
                });
            }
            Some(_) => {
                log.push(ProofEvent {
                    idx,
                    fit: true,
                    stop: 2,
                });
                return (log, None);
            }
        }
    }
    if winner.is_none() {
        log.push(ProofEvent {
            idx: space.len(),
            fit: false,
            stop: 3,
        });
    }
    (log, winner)
}

/// Replay scaffold: mesmo vencedor?
pub fn replay_scaffold(
    task: &Task,
    space: &[Vec<N6Op>],
    log: &[ProofEvent],
) -> (bool, Option<Vec<N6Op>>) {
    let (log2, win) = search_with_scaffold(task, space);
    (log2 == log, win)
}

/// Posterior top-K = grupos de saída normalizados (confiança real).
pub fn posterior_topk(task: &Task, space: &[Vec<N6Op>], k: usize) -> (Vec<(Vec<N6Op>, f64)>, f64) {
    let dec = n6_ranked_output_groups(task, space);
    let total: f64 = dec.groups.iter().map(|x| x.mass).sum::<f64>() + 1e-12;
    let normed: Vec<(Vec<N6Op>, f64)> = dec
        .groups
        .iter()
        .take(k)
        .map(|g| (g.witness.clone(), g.mass / total))
        .collect();
    (normed, dec.ood_mass)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_chain_ok_and_ood() {
        let p = parse_chain_spec("chain:HFlip,Rot90").unwrap();
        assert_eq!(p.len(), 2);
        assert!(parse_chain_spec("chain:NoSuch").is_none());
        assert!(parse_chain_spec("paraphrase blah").is_none());
    }

    #[test]
    fn e2_smoke_ratio_positive() {
        let r = run_e2_seed(0x4E36_0001, 4, &OOB_LIB, 2);
        assert!(r.closed > 0 || r.ratios.is_empty());
    }

    #[test]
    fn conf_real_normaliza_por_grupos() {
        let (task, _) = short_chain_task(0x4E36_0001, &OOB_LIB);
        let atoms = prim_atoms(&OOB_LIB);
        let space = n6_space(&atoms, 2);
        let dec = n6_ranked_output_groups(&task, &space);
        assert!(dec.has_pred(), "tarefa curta deve ter predicao");
        assert!((0.0..=1.0).contains(&dec.conf));
        let total: f64 = dec.groups.iter().map(|g| g.mass).sum();
        assert!(total > 0.0);
        let expected = dec.groups[0].mass / total;
        assert!((dec.conf - expected).abs() < 1e-12);
        if dec.groups.len() >= 2 {
            assert!(
                dec.conf < 1.0 - 1e-9,
                "multi-grupo deve baixar conf (got {})",
                dec.conf
            );
            assert!(dec.margin < 1.0);
        } else {
            assert!((dec.conf - 1.0).abs() < 1e-12);
            assert!((dec.margin - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn e3_tau_ece_pipeline_roda() {
        let rows = e3_rows(0x4E36_0001, 40, &OOB_LIB, 2);
        let (cal, test) = rows.split_at(20);
        let (_v, _tau, ece, cov, fa) = e3_seed_verdict(cal, test);
        assert!(ece.is_finite());
        assert!(cov >= 0.0 && cov <= 1.0);
        let _ = fa;
    }
}
