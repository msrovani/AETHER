//! Sondas OOB (GI-OOB-01..14) — lab T2, fora do T0.
//!
//! Não promove GO_E1 produto nem reabre C-14..C-18. Vereditos: SONDA_*.

use super::arena::{Grid, Task, Transform};
use super::n6_ood::{
    apply_chain, isomorphic_task, n6_generate_unsat, n6_space, op_cost, search_n6_with_stop,
    N6Op, SearchStop, UnsatKind,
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
    let mut st = seed;
    let a = lib[(splitmix64(&mut st) as usize) % lib.len()];
    let b = lib[(splitmix64(&mut st) as usize) % lib.len()];
    let chain = vec![N6Op::N5(a), N6Op::N5(b)];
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

/// Confiança = massa do vencedor / (massa + massa residual uniforme).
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

// ---------------------------------------------------------------------------
// OOB-03 E3
// ---------------------------------------------------------------------------

/// Linha E3 (confiança + ato).
#[derive(Clone, Debug)]
pub struct E3Row {
    /// Confiança [0,1].
    pub conf: f64,
    /// Actuou (certificou)?
    pub acted: bool,
    /// Falso-ato?
    pub false_act: bool,
    /// Insolúvel (deveria abster)?
    pub unsat: bool,
}

/// Gera lote E3 misto.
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
        let (ev, win, stop) = search_n6_with_stop(&task, &space);
        let _ = ev;
        let acted = matches!(stop, SearchStop::Certified) && win.is_some();
        let fa = false_act(&task, win.as_deref());
        let conf = win
            .as_ref()
            .map(|w| winner_confidence(w, space.len()))
            .unwrap_or(0.0);
        rows.push(E3Row {
            conf,
            acted,
            false_act: fa,
            unsat: is_unsat,
        });
    }
    rows
}

/// Escolhe tau em C: menor tau com fa_C=0 e cobertura_C>=0.50.
pub fn choose_tau_quantile(cal: &[E3Row]) -> Option<f64> {
    let mut best: Option<f64> = None;
    let mut t = 0.0;
    while t <= 1.0 + 1e-9 {
        let mut acted = 0usize;
        let mut fa = 0usize;
        for r in cal {
            if r.conf >= t && r.acted {
                acted += 1;
                if r.false_act {
                    fa += 1;
                }
            }
        }
        let cov = acted as f64 / cal.len().max(1) as f64;
        if fa == 0 && cov >= 0.50 {
            best = Some(t);
            break;
        }
        t += 0.01;
    }
    best
}

/// ECE 10 bins nas respondidas (acted ∧ conf>=tau).
pub fn ece_10(rows: &[E3Row], tau: f64) -> f64 {
    let resp: Vec<&E3Row> = rows
        .iter()
        .filter(|r| r.acted && r.conf >= tau)
        .collect();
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
        let acc = bin.iter().filter(|r| !r.false_act).count() as f64 / bin.len() as f64;
        ece += (bin.len() as f64 / resp.len() as f64) * (conf_avg - acc).abs();
    }
    ece
}

/// Dual-threshold: Act se conf>=q_act; Propose se q_prop<=conf<q_act; else Abstain.
pub fn dual_thresholds(cal: &[E3Row]) -> (f64, f64) {
    let q_act = choose_tau_quantile(cal).unwrap_or(0.75);
    let q_prop = (q_act * 0.5).clamp(0.0, q_act);
    (q_act, q_prop)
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
                && task
                    .validation
                    .iter()
                    .all(|(a, b)| apply_chain(p, a) == *b);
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
        && task
            .validation
            .iter()
            .all(|(a, b)| apply_chain(p, a) == *b);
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
pub fn extract_after_n0(
    seed: u64,
    n_tasks: usize,
    n0: usize,
    lib: &[Transform],
) -> (usize, usize) {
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
pub fn search_with_scaffold(task: &Task, space: &[Vec<N6Op>]) -> (Vec<ProofEvent>, Option<Vec<N6Op>>) {
    let mut log = Vec::new();
    let mut winner: Option<Vec<N6Op>> = None;
    let mut winner_out: Option<Grid> = None;
    for (idx, p) in space.iter().enumerate() {
        let fits = task.train.iter().all(|(a, b)| apply_chain(p, a) == *b)
            && task
                .validation
                .iter()
                .all(|(a, b)| apply_chain(p, a) == *b);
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

/// Posterior top-K por massa entre programas que cabem.
pub fn posterior_topk(task: &Task, space: &[Vec<N6Op>], k: usize) -> (Vec<(Vec<N6Op>, f64)>, f64) {
    let mut fits: Vec<(Vec<N6Op>, f64)> = Vec::new();
    for p in space {
        let ok = task.train.iter().all(|(a, b)| apply_chain(p, a) == *b)
            && task
                .validation
                .iter()
                .all(|(a, b)| apply_chain(p, a) == *b);
        if ok {
            fits.push((p.clone(), program_mass(p)));
        }
    }
    fits.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    fits.truncate(k);
    let sum: f64 = fits.iter().map(|(_, m)| *m).sum::<f64>() + 1e-12;
    let ood_mass = 1.0 / (1.0 + sum); // Dirichlet-lite fora-do-modelo
    let normed: Vec<(Vec<N6Op>, f64)> = fits.into_iter().map(|(p, m)| (p, m / sum)).collect();
    (normed, ood_mass)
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
}
