//! Arena ARC-like tipada (I5.4, caminho B).
//!
//! Tarefa de **restrição exata** sobre grade binária: completar um padrão que
//! obedece a uma simetria (espelho horizontal/vertical ou rotação 180°). O
//! caminho é o do núcleo:
//!
//! ```text
//! grade com pistas → cláusulas (pistas + equivalências de simetria)
//!   → DPLL com teto → testemunho → grade completa
//!   → validação em pistas reservadas → unicidade → Solved | Ambiguous | NoCandidate
//! ```
//!
//! Não é ARC livre: é o recorte que o certificado consegue cobrir hoje. Nada
//! aqui roda no T0; pixel nunca entra no núcleo.

use crate::agent::abstract_backtrack::{Dpll, Search};
use crate::core::logic_pipeline::Clause3;

/// Simetria exigida da grade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symmetry {
    /// Espelho horizontal (colunas).
    HFlip,
    /// Espelho vertical (linhas).
    VFlip,
    /// Rotação de 180°.
    Rot180,
}

impl Symmetry {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::HFlip => "hflip",
            Self::VFlip => "vflip",
            Self::Rot180 => "rot180",
        }
    }

    fn mirror(self, x: usize, y: usize, w: usize, h: usize) -> (usize, usize) {
        match self {
            Self::HFlip => (w - 1 - x, y),
            Self::VFlip => (x, h - 1 - y),
            Self::Rot180 => (w - 1 - x, h - 1 - y),
        }
    }
}

/// Grade binária parcial (`None` = célula desconhecida).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryGrid {
    /// Largura.
    pub w: usize,
    /// Altura.
    pub h: usize,
    /// Células em ordem de linha.
    pub cells: Vec<Option<bool>>,
}

impl BinaryGrid {
    /// Grade vazia `w × h`.
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            cells: vec![None; w * h],
        }
    }

    /// Grade a partir de linhas (`true`/`false`/desconhecido).
    pub fn from_rows(rows: &[&[Option<bool>]]) -> Self {
        let h = rows.len();
        let w = rows.first().map_or(0, |r| r.len());
        let mut cells = Vec::with_capacity(w * h);
        for row in rows {
            assert_eq!(row.len(), w, "linhas de tamanhos diferentes");
            cells.extend_from_slice(row);
        }
        Self { w, h, cells }
    }

    /// Leitura `(x, y)`; `None` fora dos limites ou desconhecida.
    pub fn get(&self, x: usize, y: usize) -> Option<bool> {
        if x < self.w && y < self.h {
            self.cells[y * self.w + x]
        } else {
            None
        }
    }

    /// Escrita `(x, y)`; ignorada fora dos limites.
    pub fn set(&mut self, x: usize, y: usize, v: Option<bool>) {
        if x < self.w && y < self.h {
            self.cells[y * self.w + x] = v;
        }
    }

    /// Células conhecidas.
    pub fn known(&self) -> usize {
        self.cells.iter().filter(|c| c.is_some()).count()
    }
}

/// Tarefa da arena.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArcTask {
    /// Largura.
    pub w: usize,
    /// Altura.
    pub h: usize,
    /// Simetria.
    pub symmetry: Symmetry,
    /// Pistas dadas ao resolvedor.
    pub clues: BinaryGrid,
    /// Pistas reservadas para validar a hipótese única: `(variável, valor)`.
    pub validation: Vec<(usize, bool)>,
    /// Solução completa (para o placar).
    pub truth: Vec<bool>,
}

/// Resultado da arena.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArcOutcome {
    /// Hipótese única e validada.
    Solved {
        /// Grade completa.
        grid: BinaryGrid,
        /// Nós de DPLL.
        nodes: usize,
    },
    /// Mais de uma solução: abstém.
    Ambiguous {
        /// Número de soluções encontradas (≥2).
        solutions: usize,
        /// Nós de DPLL.
        nodes: usize,
    },
    /// Nenhuma solução com as pistas.
    NoCandidate {
        /// Nós de DPLL.
        nodes: usize,
    },
    /// Única, mas contradiz a validação.
    ValidationFailed {
        /// Nós de DPLL.
        nodes: usize,
    },
    /// Teto de nós esgotado.
    Unknown {
        /// Nós de DPLL.
        nodes: usize,
    },
}

impl ArcOutcome {
    /// Houve resposta?
    pub const fn answered(&self) -> bool {
        matches!(self, Self::Solved { .. })
    }
}

fn unit(v: usize, val: bool) -> Clause3 {
    let s = if val { 1 } else { -1 };
    Clause3::new2(v, s, v, s)
}

/// Codifica pistas e equivalências de simetria em CNF.
pub fn encode(task: &ArcTask) -> Vec<Clause3> {
    let (w, h) = (task.w, task.h);
    let mut q = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if let Some(v) = task.clues.get(x, y) {
                q.push(unit(y * w + x, v));
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let v = y * w + x;
            let (mx, my) = task.symmetry.mirror(x, y, w, h);
            let u = my * w + mx;
            if u > v {
                // v == u
                q.push(Clause3::new2(v, -1, u, 1));
                q.push(Clause3::new2(v, 1, u, -1));
            }
        }
    }
    q
}

fn grid_from_witness(wit: &[i8], w: usize, h: usize) -> BinaryGrid {
    let mut g = BinaryGrid::new(w, h);
    for y in 0..h {
        for x in 0..w {
            g.set(x, y, Some(wit[y * w + x] > 0));
        }
    }
    g
}

/// Resolve a tarefa com o DPLL do núcleo, valida e checa unicidade.
pub fn solve_task(task: &ArcTask, node_cap: usize) -> ArcOutcome {
    let n = task.w * task.h;
    let base = encode(task);
    let (r, wit, mut nodes) = Dpll::new(&base, n, node_cap).solve();
    match r {
        Search::Unsat => return ArcOutcome::NoCandidate { nodes },
        Search::Unknown => return ArcOutcome::Unknown { nodes },
        Search::Sat => {}
    }
    // Unicidade: forçar cada variável ao contrário; se alguma estende, há ≥2.
    for v in 0..n {
        let mut probe = base.clone();
        probe.push(unit(v, wit[v] <= 0));
        let (r2, _, used) = Dpll::new(&probe, n, node_cap).solve();
        nodes += used;
        match r2 {
            Search::Sat => {
                return ArcOutcome::Ambiguous {
                    solutions: 2,
                    nodes,
                }
            }
            Search::Unknown => return ArcOutcome::Unknown { nodes },
            Search::Unsat => {}
        }
    }
    for &(v, want) in &task.validation {
        if (wit[v] > 0) != want {
            return ArcOutcome::ValidationFailed { nodes };
        }
    }
    let grid = grid_from_witness(&wit, task.w, task.h);
    if !verify_binary(task, &grid) {
        return ArcOutcome::ValidationFailed { nodes };
    }
    ArcOutcome::Solved { grid, nodes }
}

/// Verificação **independente** do solver binário: pistas, simetria e validação.
///
/// Não usa DPLL nem o encoding: é a segunda semântica que confere a resposta.
pub fn verify_binary(task: &ArcTask, grid: &BinaryGrid) -> bool {
    if grid.w != task.w || grid.h != task.h || grid.cells.iter().any(|c| c.is_none()) {
        return false;
    }
    for y in 0..task.h {
        for x in 0..task.w {
            if let Some(v) = task.clues.get(x, y) {
                if grid.get(x, y) != Some(v) {
                    return false;
                }
            }
            let (mx, my) = task.symmetry.mirror(x, y, task.w, task.h);
            if grid.get(x, y) != grid.get(mx, my) {
                return false;
            }
        }
    }
    task.validation
        .iter()
        .all(|&(v, want)| grid.cells[v] == Some(want))
}

fn rng(seed: u64) -> impl FnMut() -> u64 {
    let mut x = seed | 1;
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    }
}

/// Gera uma tarefa simétrica com `hide` células escondidas e `validate` reservadas.
pub fn generate_task(
    seed: u64,
    symmetry: Symmetry,
    w: usize,
    h: usize,
    hide: usize,
    validate: usize,
) -> ArcTask {
    let mut next = rng(seed);
    let mut truth = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let v = y * w + x;
            let (mx, my) = symmetry.mirror(x, y, w, h);
            let u = my * w + mx;
            if v <= u {
                let bit = next() & 1 == 1;
                truth[v] = bit;
                truth[u] = bit;
            }
        }
    }
    let mut clues = BinaryGrid::new(w, h);
    for y in 0..h {
        for x in 0..w {
            clues.set(x, y, Some(truth[y * w + x]));
        }
    }
    // Órbitas da simetria: esconder **uma** célula de uma órbita mantém a
    // outra como pista, então a órbita continua determinada (solução única).
    let mut orbits: Vec<(usize, usize)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let v = y * w + x;
            let (mx, my) = symmetry.mirror(x, y, w, h);
            let u = my * w + mx;
            if v < u {
                orbits.push((v, u));
            }
        }
    }
    for i in (1..orbits.len()).rev() {
        let j = (next() as usize) % (i + 1);
        orbits.swap(i, j);
    }
    let mut validation = Vec::new();
    let mut used = 0usize;
    for _ in 0..validate {
        if used >= orbits.len() {
            break;
        }
        let (v, _) = orbits[used];
        used += 1;
        validation.push((v, truth[v]));
        clues.cells[v] = None;
    }
    for _ in 0..hide {
        if used >= orbits.len() {
            break;
        }
        let (v, _) = orbits[used];
        used += 1;
        clues.cells[v] = None;
    }
    ArcTask {
        w,
        h,
        symmetry,
        clues,
        validation,
        truth,
    }
}

/// Número de cores da arena multicor.
pub const COLORS3: usize = 3;

/// Grade parcial de 3 cores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorGrid {
    /// Largura.
    pub w: usize,
    /// Altura.
    pub h: usize,
    /// Células em ordem de linha (`None` = desconhecida).
    pub cells: Vec<Option<u8>>,
}

impl ColorGrid {
    /// Grade vazia.
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            cells: vec![None; w * h],
        }
    }

    /// A partir de linhas.
    pub fn from_rows(rows: &[&[Option<u8>]]) -> Self {
        let h = rows.len();
        let w = rows.first().map_or(0, |r| r.len());
        let mut cells = Vec::with_capacity(w * h);
        for row in rows {
            assert_eq!(row.len(), w, "linhas de tamanhos diferentes");
            cells.extend_from_slice(row);
        }
        Self { w, h, cells }
    }

    /// Leitura `(x, y)`; `None` fora ou desconhecida.
    pub fn get(&self, x: usize, y: usize) -> Option<u8> {
        if x < self.w && y < self.h {
            self.cells[y * self.w + x]
        } else {
            None
        }
    }

    /// Escrita `(x, y)`; ignorada fora.
    pub fn set(&mut self, x: usize, y: usize, v: Option<u8>) {
        if x < self.w && y < self.h {
            self.cells[y * self.w + x] = v;
        }
    }

    /// Células conhecidas.
    pub fn known(&self) -> usize {
        self.cells.iter().filter(|c| c.is_some()).count()
    }
}

/// Tarefa multicor (3 cores).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorTask {
    /// Largura.
    pub w: usize,
    /// Altura.
    pub h: usize,
    /// Simetria.
    pub symmetry: Symmetry,
    /// Pistas.
    pub clues: ColorGrid,
    /// Pistas reservadas `(célula, cor)`.
    pub validation: Vec<(usize, u8)>,
    /// Solução completa por célula.
    pub truth: Vec<u8>,
}

/// Resultado da arena multicor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorOutcome {
    /// Hipótese única e validada.
    Solved {
        /// Grade completa.
        grid: ColorGrid,
        /// Nós de DPLL.
        nodes: usize,
    },
    /// Mais de uma solução.
    Ambiguous {
        /// Soluções encontradas (≥2).
        solutions: usize,
        /// Nós.
        nodes: usize,
    },
    /// Nenhuma solução com as pistas.
    NoCandidate {
        /// Nós.
        nodes: usize,
    },
    /// Única, mas contradiz a validação.
    ValidationFailed {
        /// Nós.
        nodes: usize,
    },
    /// Teto de nós.
    Unknown {
        /// Nós.
        nodes: usize,
    },
}

impl ColorOutcome {
    /// Houve resposta?
    pub const fn answered(&self) -> bool {
        matches!(self, Self::Solved { .. })
    }
}

/// Codifica a tarefa multicor: exatamente-uma cor por célula + pistas + simetria.
///
/// Para 3 cores o exatamente-uma é 3-CNF puro: uma cláusula ternária
/// (`a∨b∨c`) e três binárias (`¬a∨¬b`, `¬a∨¬c`, `¬b∨¬c`).
pub fn encode_color(task: &ColorTask) -> Vec<Clause3> {
    let (w, h) = (task.w, task.h);
    let mut q = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let base = (y * w + x) * COLORS3;
            q.push(Clause3::new3(base, 1, base + 1, 1, base + 2, 1));
            q.push(Clause3::new2(base, -1, base + 1, -1));
            q.push(Clause3::new2(base, -1, base + 2, -1));
            q.push(Clause3::new2(base + 1, -1, base + 2, -1));
            if let Some(k) = task.clues.get(x, y) {
                for c in 0..COLORS3 {
                    q.push(unit(base + c, c == k as usize));
                }
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let v = y * w + x;
            let (mx, my) = task.symmetry.mirror(x, y, w, h);
            let u = my * w + mx;
            if u > v {
                for k in 0..COLORS3 {
                    let a = v * COLORS3 + k;
                    let b = u * COLORS3 + k;
                    q.push(Clause3::new2(a, -1, b, 1));
                    q.push(Clause3::new2(a, 1, b, -1));
                }
            }
        }
    }
    q
}

fn color_of(wit: &[i8], cell: usize) -> u8 {
    (0..COLORS3)
        .find(|&c| wit[cell * COLORS3 + c] > 0)
        .unwrap_or(0) as u8
}

/// Resolve a tarefa multicor com o DPLL do núcleo, valida e checa unicidade.
pub fn solve_color_task(task: &ColorTask, node_cap: usize) -> ColorOutcome {
    let n = task.w * task.h * COLORS3;
    let base = encode_color(task);
    let (r, wit, mut nodes) = Dpll::new(&base, n, node_cap).solve();
    match r {
        Search::Unsat => return ColorOutcome::NoCandidate { nodes },
        Search::Unknown => return ColorOutcome::Unknown { nodes },
        Search::Sat => {}
    }
    for v in 0..n {
        let mut probe = base.clone();
        probe.push(unit(v, wit[v] <= 0));
        let (r2, _, used) = Dpll::new(&probe, n, node_cap).solve();
        nodes += used;
        match r2 {
            Search::Sat => {
                return ColorOutcome::Ambiguous {
                    solutions: 2,
                    nodes,
                }
            }
            Search::Unknown => return ColorOutcome::Unknown { nodes },
            Search::Unsat => {}
        }
    }
    for &(cell, k) in &task.validation {
        if color_of(&wit, cell) != k {
            return ColorOutcome::ValidationFailed { nodes };
        }
    }
    let mut grid = ColorGrid::new(task.w, task.h);
    for cell in 0..task.w * task.h {
        grid.cells[cell] = Some(color_of(&wit, cell));
    }
    if !verify_color(task, &grid) {
        return ColorOutcome::ValidationFailed { nodes };
    }
    ColorOutcome::Solved { grid, nodes }
}

/// Verificação independente da arena multicor.
pub fn verify_color(task: &ColorTask, grid: &ColorGrid) -> bool {
    if grid.w != task.w || grid.h != task.h || grid.cells.iter().any(|c| c.is_none()) {
        return false;
    }
    for y in 0..task.h {
        for x in 0..task.w {
            if let Some(v) = task.clues.get(x, y) {
                if grid.get(x, y) != Some(v) {
                    return false;
                }
            }
            let (mx, my) = task.symmetry.mirror(x, y, task.w, task.h);
            if grid.get(x, y) != grid.get(mx, my) {
                return false;
            }
        }
    }
    task.validation
        .iter()
        .all(|&(cell, want)| grid.cells[cell] == Some(want))
}

/// Gera tarefa multicor simétrica com `hide` células escondidas e `validate` reservadas.
pub fn generate_color_task(
    seed: u64,
    symmetry: Symmetry,
    w: usize,
    h: usize,
    hide: usize,
    validate: usize,
) -> ColorTask {
    let mut next = rng(seed);
    let mut truth = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let v = y * w + x;
            let (mx, my) = symmetry.mirror(x, y, w, h);
            let u = my * w + mx;
            if v <= u {
                let k = (next() % COLORS3 as u64) as u8;
                truth[v] = k;
                truth[u] = k;
            }
        }
    }
    let mut clues = ColorGrid::new(w, h);
    for (cell, v) in truth.iter().enumerate() {
        clues.cells[cell] = Some(*v);
    }
    let mut orbits: Vec<(usize, usize)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let v = y * w + x;
            let (mx, my) = symmetry.mirror(x, y, w, h);
            let u = my * w + mx;
            if v < u {
                orbits.push((v, u));
            }
        }
    }
    for i in (1..orbits.len()).rev() {
        let j = (next() as usize) % (i + 1);
        orbits.swap(i, j);
    }
    let mut validation = Vec::new();
    let mut used = 0usize;
    for _ in 0..validate {
        if used >= orbits.len() {
            break;
        }
        let (v, _) = orbits[used];
        used += 1;
        validation.push((v, truth[v]));
        clues.cells[v] = None;
    }
    for _ in 0..hide {
        if used >= orbits.len() {
            break;
        }
        let (v, _) = orbits[used];
        used += 1;
        clues.cells[v] = None;
    }
    ColorTask {
        w,
        h,
        symmetry,
        clues,
        validation,
        truth,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_truth(task: &ArcTask) -> BinaryGrid {
        let mut g = BinaryGrid::new(task.w, task.h);
        for y in 0..task.h {
            for x in 0..task.w {
                g.set(x, y, Some(task.truth[y * task.w + x]));
            }
        }
        g
    }

    #[test]
    fn completa_hflip() {
        let t = generate_task(1, Symmetry::HFlip, 4, 4, 4, 1);
        match solve_task(&t, 20_000) {
            ArcOutcome::Solved { grid, .. } => assert_eq!(grid, full_truth(&t)),
            other => panic!("esperava solução única, veio {other:?}"),
        }
    }

    #[test]
    fn completa_vflip() {
        let t = generate_task(2, Symmetry::VFlip, 4, 4, 4, 1);
        assert!(solve_task(&t, 20_000).answered());
    }

    #[test]
    fn completa_rot180() {
        let t = generate_task(3, Symmetry::Rot180, 4, 4, 4, 1);
        assert!(solve_task(&t, 20_000).answered());
    }

    #[test]
    fn poucas_pistas_ambiguam() {
        let mut t = generate_task(4, Symmetry::HFlip, 4, 4, 0, 0);
        // Libera uma órbita inteira: exatamente um grau de liberdade a mais.
        'outer: for y in 0..t.h {
            for x in 0..t.w {
                let v = y * t.w + x;
                let (mx, my) = t.symmetry.mirror(x, y, t.w, t.h);
                let u = my * t.w + mx;
                if v < u {
                    t.clues.cells[v] = None;
                    t.clues.cells[u] = None;
                    break 'outer;
                }
            }
        }
        assert!(matches!(
            solve_task(&t, 20_000),
            ArcOutcome::Ambiguous { .. }
        ));
    }

    #[test]
    fn pistas_contraditorias_nao_tem_candidato() {
        let clues = BinaryGrid::from_rows(&[
            &[Some(true), None],
            &[None, None],
        ]);
        let task = ArcTask {
            w: 2,
            h: 2,
            symmetry: Symmetry::HFlip,
            clues,
            validation: Vec::new(),
            truth: vec![true, true, true, true],
        };
        // HFlip exige (1,0) == (0,0) = true; contradição abaixo.
        let mut task = task;
        task.clues.set(1, 0, Some(false));
        assert!(matches!(
            solve_task(&task, 20_000),
            ArcOutcome::NoCandidate { .. }
        ));
    }

    #[test]
    fn validacao_rejeita_hipotese_unica_errada() {
        // HFlip 2×1: (0,0)=true, (1,0) escondido ⇒ única solução (1,0)=true.
        let mut clues = BinaryGrid::new(2, 1);
        clues.set(0, 0, Some(true));
        let task = ArcTask {
            w: 2,
            h: 1,
            symmetry: Symmetry::HFlip,
            clues,
            validation: vec![(1, false)], // validação diz o contrário
            truth: vec![true, true],
        };
        assert!(matches!(
            solve_task(&task, 20_000),
            ArcOutcome::ValidationFailed { .. }
        ));
    }

    #[test]
    fn suite_aleatoria_nunca_responde_errado() {
        let mut wrong = 0usize;
        let mut answered = 0usize;
        for i in 0..60u64 {
            let sym = [Symmetry::HFlip, Symmetry::VFlip, Symmetry::Rot180][i as usize % 3];
            let t = generate_task(0x100 + i, sym, 4, 4, 6, 1);
            if let ArcOutcome::Solved { grid, .. } = solve_task(&t, 20_000) {
                answered += 1;
                if grid != full_truth(&t) {
                    wrong += 1;
                }
            }
        }
        assert_eq!(wrong, 0, "a arena respondeu errado");
        assert!(answered > 0, "a arena não respondeu nada");
    }

    #[test]
    fn teto_de_nos_vira_unknown() {
        let t = generate_task(5, Symmetry::HFlip, 6, 6, 30, 0);
        assert!(matches!(solve_task(&t, 1), ArcOutcome::Unknown { .. }));
    }

    #[test]
    fn deterministico() {
        let t = generate_task(6, Symmetry::Rot180, 5, 5, 8, 1);
        assert_eq!(solve_task(&t, 20_000), solve_task(&t, 20_000));
    }

    #[test]
    fn fora_dos_limites_e_none() {
        let g = BinaryGrid::new(2, 2);
        assert_eq!(g.get(2, 0), None);
        assert_eq!(g.get(0, 2), None);
    }

    #[test]
    fn codificacao_tem_pistas_e_equivalencias() {
        let t = generate_task(7, Symmetry::HFlip, 4, 4, 4, 1);
        let q = encode(&t);
        assert!(q.len() >= t.clues.known());
    }

    fn full_color_truth(task: &ColorTask) -> ColorGrid {
        let mut g = ColorGrid::new(task.w, task.h);
        for (cell, &k) in task.truth.iter().enumerate() {
            g.cells[cell] = Some(k);
        }
        g
    }

    #[test]
    fn completa_simetria_multicor() {
        for (i, sym) in [Symmetry::HFlip, Symmetry::VFlip, Symmetry::Rot180]
            .into_iter()
            .enumerate()
        {
            let t = generate_color_task(0x300 + i as u64, sym, 4, 4, 4, 1);
            match solve_color_task(&t, 50_000) {
                ColorOutcome::Solved { grid, .. } => assert_eq!(grid, full_color_truth(&t)),
                other => panic!("{sym:?}: esperava solução, veio {other:?}"),
            }
        }
    }

    #[test]
    fn multicor_ambiguidade_abstem() {
        let mut t = generate_color_task(9, Symmetry::HFlip, 4, 4, 0, 0);
        'outer: for y in 0..t.h {
            for x in 0..t.w {
                let v = y * t.w + x;
                let (mx, my) = t.symmetry.mirror(x, y, t.w, t.h);
                let u = my * t.w + mx;
                if v < u {
                    t.clues.cells[v] = None;
                    t.clues.cells[u] = None;
                    break 'outer;
                }
            }
        }
        assert!(matches!(
            solve_color_task(&t, 50_000),
            ColorOutcome::Ambiguous { .. }
        ));
    }

    #[test]
    fn multicor_pistas_contraditorias_sem_candidato() {
        let mut clues = ColorGrid::new(2, 1);
        clues.set(0, 0, Some(0));
        clues.set(1, 0, Some(1)); // HFlip exige a mesma cor
        let task = ColorTask {
            w: 2,
            h: 1,
            symmetry: Symmetry::HFlip,
            clues,
            validation: Vec::new(),
            truth: vec![0, 0],
        };
        assert!(matches!(
            solve_color_task(&task, 50_000),
            ColorOutcome::NoCandidate { .. }
        ));
    }

    #[test]
    fn multicor_validacao_rejeita() {
        let mut clues = ColorGrid::new(2, 1);
        clues.set(0, 0, Some(0));
        let task = ColorTask {
            w: 2,
            h: 1,
            symmetry: Symmetry::HFlip,
            clues,
            validation: vec![(1, 1)],
            truth: vec![0, 0],
        };
        assert!(matches!(
            solve_color_task(&task, 50_000),
            ColorOutcome::ValidationFailed { .. }
        ));
    }

    #[test]
    fn multicor_suite_aleatoria_nunca_erra() {
        let mut wrong = 0usize;
        let mut answered = 0usize;
        for i in 0..40u64 {
            let sym = [Symmetry::HFlip, Symmetry::VFlip, Symmetry::Rot180][i as usize % 3];
            let t = generate_color_task(0x500 + i, sym, 3, 3, 3, 1);
            if let ColorOutcome::Solved { grid, .. } = solve_color_task(&t, 50_000) {
                answered += 1;
                if grid != full_color_truth(&t) {
                    wrong += 1;
                }
            }
        }
        assert_eq!(wrong, 0);
        assert!(answered > 0);
    }

    #[test]
    fn multicor_deterministico() {
        let t = generate_color_task(11, Symmetry::Rot180, 4, 4, 3, 1);
        assert_eq!(solve_color_task(&t, 50_000), solve_color_task(&t, 50_000));
    }

    #[test]
    fn exatamente_uma_cor_por_celula_na_codificacao() {
        let t = generate_color_task(12, Symmetry::HFlip, 2, 2, 0, 0);
        let q = encode_color(&t);
        assert!(q.len() >= 4 * 4);
        assert!(q.iter().any(|c| c.len() == 3));
    }

    #[test]
    fn multicor_fora_dos_limites_e_none() {
        let g = ColorGrid::new(2, 2);
        assert_eq!(g.get(2, 0), None);
        assert_eq!(g.get(0, 2), None);
    }

    #[test]
    fn multicor_teto_de_nos_vira_unknown() {
        let t = generate_color_task(13, Symmetry::HFlip, 5, 5, 20, 0);
        assert!(matches!(
            solve_color_task(&t, 1),
            ColorOutcome::Unknown { .. }
        ));
    }

    #[test]
    fn verificador_binario_rejeita_grade_errada() {
        let t = generate_task(21, Symmetry::HFlip, 4, 4, 4, 1);
        let mut grid = full_truth(&t);
        assert!(verify_binary(&t, &grid));
        grid.cells[0] = grid.cells[0].map(|v| !v);
        assert!(!verify_binary(&t, &grid), "quebrar a simetria tem de falhar");
    }

    #[test]
    fn verificador_multicor_rejeita_cor_errada() {
        let t = generate_color_task(22, Symmetry::HFlip, 4, 4, 4, 1);
        let mut grid = full_color_truth(&t);
        assert!(verify_color(&t, &grid));
        grid.cells[0] = grid.cells[0].map(|v| (v + 1) % 3);
        assert!(!verify_color(&t, &grid));
    }
}
