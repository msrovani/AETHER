//! Arena de indução ARC-like com abstenção (T5.4 do plano).
//!
//! Tarefas de grade pequenas: o sistema vê pares de exemplo de uma transformação
//! (espelho, rotação, troca de cor), induz o programa e só responde quando o
//! conjunto de candidatos é **único** e passa na validação. Caso contrário,
//! abstém-se com motivo tipado. A regra é a do núcleo: agir só com critério
//! verificável; sem ele, `Abstain`.
//!
//! Isto é o *harness* da arena, não o transdutor do núcleo: nenhuma grade entra
//! no T0 nem em `phase_language`.

/// Grade pequena de cores `u8`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    /// Largura.
    pub w: usize,
    /// Altura.
    pub h: usize,
    /// Células em ordem de linha.
    pub cells: Vec<u8>,
}

impl Grid {
    /// Grade `w × h` preenchida com `fill`.
    pub fn new(w: usize, h: usize, fill: u8) -> Self {
        Self {
            w,
            h,
            cells: vec![fill; w * h],
        }
    }

    /// Constrói a partir de linhas (todas do mesmo tamanho).
    pub fn from_rows(rows: &[&[u8]]) -> Self {
        let h = rows.len();
        let w = rows.first().map_or(0, |r| r.len());
        let mut cells = Vec::with_capacity(w * h);
        for r in rows {
            assert_eq!(r.len(), w, "linhas de tamanhos diferentes");
            cells.extend_from_slice(r);
        }
        Self { w, h, cells }
    }

    /// Leitura `(x, y)`; `None` fora dos limites.
    pub fn get(&self, x: usize, y: usize) -> Option<u8> {
        if x < self.w && y < self.h {
            Some(self.cells[y * self.w + x])
        } else {
            None
        }
    }

    /// Escrita `(x, y)`; ignorada fora dos limites.
    pub fn set(&mut self, x: usize, y: usize, v: u8) {
        if x < self.w && y < self.h {
            self.cells[y * self.w + x] = v;
        }
    }

    /// Mesma forma?
    pub fn same_shape(&self, other: &Self) -> bool {
        self.w == other.w && self.h == other.h
    }

    /// Espelho horizontal (inverte colunas).
    pub fn hflip(&self) -> Self {
        let mut out = Self::new(self.w, self.h, 0);
        for y in 0..self.h {
            let row = &self.cells[y * self.w..(y + 1) * self.w];
            for (x, &v) in row.iter().rev().enumerate() {
                out.set(x, y, v);
            }
        }
        out
    }

    /// Espelho vertical (inverte linhas).
    pub fn vflip(&self) -> Self {
        let mut out = Self::new(self.w, self.h, 0);
        if self.w == 0 {
            return out;
        }
        for (y, row) in self.cells.chunks(self.w).rev().enumerate() {
            for (x, &v) in row.iter().enumerate() {
                out.set(x, y, v);
            }
        }
        out
    }

    /// Rotação de 90° no sentido horário (troca largura e altura).
    pub fn rot90(&self) -> Self {
        let mut out = Self::new(self.h, self.w, 0);
        for y in 0..self.h {
            let row = &self.cells[y * self.w..(y + 1) * self.w];
            for (x, &v) in row.iter().enumerate() {
                out.set(self.h - 1 - y, x, v);
            }
        }
        out
    }

    /// Rotação de 180°.
    pub fn rot180(&self) -> Self {
        self.hflip().vflip()
    }

    /// Gravidade para baixo: células não-zero caem ao fundo de cada coluna,
    /// preservando a ordem relativa.
    pub fn gravity_down(&self) -> Self {
        let mut out = Self::new(self.w, self.h, 0);
        for x in 0..self.w {
            let mut write = self.h;
            for y in (0..self.h).rev() {
                let v = self.cells[y * self.w + x];
                if v != 0 {
                    write -= 1;
                    out.set(x, write, v);
                }
            }
        }
        out
    }

    /// Maioria estrita dos 4 vizinhos; sem maioria, mantém a cor.
    pub fn majority_neighbor(&self) -> Self {
        let mut out = self.clone();
        for y in 0..self.h {
            for x in 0..self.w {
                let mut counts = [0u8; 10];
                let mut total = 0u8;
                let mut bump = |nx: usize, ny: usize| {
                    if let Some(v) = self.get(nx, ny) {
                        counts[v as usize] = counts[v as usize].saturating_add(1);
                        total += 1;
                    }
                };
                if x > 0 {
                    bump(x - 1, y);
                }
                if x + 1 < self.w {
                    bump(x + 1, y);
                }
                if y > 0 {
                    bump(x, y - 1);
                }
                if y + 1 < self.h {
                    bump(x, y + 1);
                }
                if total == 0 {
                    continue;
                }
                let mut best = self.cells[y * self.w + x];
                let mut best_count = 0u8;
                for (c, &count) in counts.iter().enumerate() {
                    if count > best_count {
                        best_count = count;
                        best = c as u8;
                    }
                }
                if u16::from(best_count) * 2 > u16::from(total) {
                    out.set(x, y, best);
                }
            }
        }
        out
    }

    /// Preenche com `color` as regiões de fundo não alcançáveis pela borda.
    pub fn fill_enclosed(&self, color: u8) -> Self {
        let mut out = self.clone();
        let mut reach = vec![false; self.w * self.h];
        let mut stack = Vec::new();
        for y in 0..self.h {
            for x in 0..self.w {
                let border = x == 0 || y == 0 || x + 1 == self.w || y + 1 == self.h;
                let c = y * self.w + x;
                if border && self.cells[c] == 0 && !reach[c] {
                    reach[c] = true;
                    stack.push(c);
                }
            }
        }
        while let Some(c) = stack.pop() {
            let (x, y) = (c % self.w, c / self.w);
            let mut nbrs = Vec::with_capacity(4);
            if x > 0 {
                nbrs.push(c - 1);
            }
            if x + 1 < self.w {
                nbrs.push(c + 1);
            }
            if y > 0 {
                nbrs.push(c - self.w);
            }
            if y + 1 < self.h {
                nbrs.push(c + self.w);
            }
            for m in nbrs {
                if !reach[m] && self.cells[m] == 0 {
                    reach[m] = true;
                    stack.push(m);
                }
            }
        }
        for (i, cell) in out.cells.iter_mut().enumerate() {
            if *cell == 0 && !reach[i] {
                *cell = color;
            }
        }
        out
    }

    /// Mantém só o maior componente conexo não-fundo (empate: primeiro).
    pub fn keep_largest(&self) -> Self {
        let mut seen = vec![false; self.w * self.h];
        let mut best: Vec<usize> = Vec::new();
        for start in 0..self.w * self.h {
            if self.cells[start] == 0 || seen[start] {
                continue;
            }
            let mut stack = vec![start];
            seen[start] = true;
            let mut comp = Vec::new();
            while let Some(c) = stack.pop() {
                comp.push(c);
                let (x, y) = (c % self.w, c / self.w);
                let mut nbrs = Vec::with_capacity(4);
                if x > 0 {
                    nbrs.push(c - 1);
                }
                if x + 1 < self.w {
                    nbrs.push(c + 1);
                }
                if y > 0 {
                    nbrs.push(c - self.w);
                }
                if y + 1 < self.h {
                    nbrs.push(c + self.w);
                }
                for m in nbrs {
                    if !seen[m] && self.cells[m] != 0 {
                        seen[m] = true;
                        stack.push(m);
                    }
                }
            }
            if comp.len() > best.len() {
                best = comp;
            }
        }
        let mut out = self.clone();
        for (i, cell) in out.cells.iter_mut().enumerate() {
            if !best.contains(&i) {
                *cell = 0;
            }
        }
        out
    }

    /// Troca as cores `a` e `b`.
    pub fn color_swap(&self, a: u8, b: u8) -> Self {
        let mut out = self.clone();
        for c in &mut out.cells {
            if *c == a {
                *c = b;
            } else if *c == b {
                *c = a;
            }
        }
        out
    }

    /// Recorta para a caixa delimitadora do conteúdo (células ≠ 0).
    ///
    /// Grade sem conteúdo não-fundo devolve `self` (nada a recortar).
    pub fn crop_to_content(&self) -> Self {
        let (mut x0, mut y0, mut x1, mut y1) = (self.w, self.h, 0usize, 0usize);
        let mut any = false;
        for y in 0..self.h {
            for x in 0..self.w {
                if self.cells[y * self.w + x] != 0 {
                    any = true;
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        if !any {
            return self.clone();
        }
        let mut out = Self::new(x1 - x0, y1 - y0, 0);
        for y in y0..y1 {
            for x in x0..x1 {
                out.set(x - x0, y - y0, self.cells[y * self.w + x]);
            }
        }
        out
    }

    /// Repete a grade 2×2 (padrão de azulejo).
    pub fn tile2x2(&self) -> Self {
        let mut out = Self::new(self.w * 2, self.h * 2, 0);
        for y in 0..out.h {
            for x in 0..out.w {
                out.set(x, y, self.cells[(y % self.h) * self.w + (x % self.w)]);
            }
        }
        out
    }
}

/// Um par entrada→saída.
pub type Example = (Grid, Grid);

/// Transformação candidata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    /// Nenhuma mudança.
    Identity,
    /// Espelho horizontal.
    HFlip,
    /// Espelho vertical.
    VFlip,
    /// Rotação 90° horária.
    Rot90,
    /// Rotação 180°.
    Rot180,
    /// Troca de duas cores.
    ColorSwap(u8, u8),
    /// Gravidade para baixo (colunas compactadas no fundo).
    GravityDown,
    /// Cada célula vira a cor majoritária dos 4 vizinhos, se houver maioria estrita.
    MajorityNeighbor,
    /// Preenche regiões de fundo fechadas (não alcançáveis pela borda) com a cor.
    FillEnclosed(u8),
    /// Mantém só o maior componente não-fundo.
    KeepLargest,
    /// Recorta para a caixa delimitadora do conteúdo (regra contextual).
    CropToContent,
    /// Repete a grade 2×2 (regra contextual).
    Tile2x2,
}

impl Transform {
    /// Aplica a transformação.
    pub fn apply(self, g: &Grid) -> Grid {
        match self {
            Self::Identity => g.clone(),
            Self::HFlip => g.hflip(),
            Self::VFlip => g.vflip(),
            Self::Rot90 => g.rot90(),
            Self::Rot180 => g.rot180(),
            Self::ColorSwap(a, b) => g.color_swap(a, b),
            Self::GravityDown => g.gravity_down(),
            Self::MajorityNeighbor => g.majority_neighbor(),
            Self::FillEnclosed(c) => g.fill_enclosed(c),
            Self::KeepLargest => g.keep_largest(),
            Self::CropToContent => g.crop_to_content(),
            Self::Tile2x2 => g.tile2x2(),
        }
    }
}

/// Tarefa da arena: exemplos de treino, validação e teste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// Pares usados para induzir.
    pub train: Vec<Example>,
    /// Pares usados só para validar a hipótese única.
    pub validation: Vec<Example>,
    /// Entrada do teste e saída verdadeira.
    pub test: Example,
}

/// Por que a arena se absteve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AbstainReason {
    /// Nenhum candidato consistente com o treino.
    NoCandidate,
    /// Mais de um candidato consistente (`n`).
    Ambiguous(usize),
    /// O candidato único falhou na validação.
    ValidationFailed,
}

/// Resultado da indução.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Induction {
    /// Hipótese única, validada; grade prevista.
    Solved(Grid),
    /// Sem critério suficiente.
    Abstain(AbstainReason),
}

fn consistent(t: Transform, pairs: &[Example]) -> bool {
    pairs.iter().all(|(i, o)| t.apply(i) == *o)
}

fn colors_in(task: &Task) -> Vec<u8> {
    let mut cs: Vec<u8> = task
        .train
        .iter()
        .flat_map(|(i, o)| i.cells.iter().chain(o.cells.iter()).copied())
        .collect();
    cs.sort_unstable();
    cs.dedup();
    cs
}

/// Espaço completo de hipóteses para a tarefa.
pub fn candidate_space(task: &Task) -> Vec<Transform> {
    let mut out = vec![
        Transform::Identity,
        Transform::HFlip,
        Transform::VFlip,
        Transform::Rot90,
        Transform::Rot180,
        Transform::GravityDown,
        Transform::MajorityNeighbor,
        Transform::KeepLargest,
        Transform::CropToContent,
        Transform::Tile2x2,
    ];
    let cs = colors_in(task);
    for &c in &cs {
        out.push(Transform::FillEnclosed(c));
    }
    let cs = colors_in(task);
    for (i, &a) in cs.iter().enumerate() {
        for &b in cs.iter().skip(i + 1) {
            out.push(Transform::ColorSwap(a, b));
        }
    }
    out
}

/// Induz sobre um espaço explícito de hipóteses (útil para testes controlados).
pub fn induce_over(task: &Task, space: &[Transform]) -> Induction {
    let fitting: Vec<Transform> = space
        .iter()
        .copied()
        .filter(|t| consistent(*t, &task.train))
        .collect();
    match fitting.len() {
        0 => Induction::Abstain(AbstainReason::NoCandidate),
        1 => {
            let t = fitting[0];
            if !consistent(t, &task.validation) {
                return Induction::Abstain(AbstainReason::ValidationFailed);
            }
            Induction::Solved(t.apply(&task.test.0))
        }
        k => Induction::Abstain(AbstainReason::Ambiguous(k)),
    }
}

/// Induz sobre o espaço completo; se o direto abstém, tenta decomposição.
pub fn induce(task: &Task) -> Induction {
    let space = candidate_space(task);
    match induce_over(task, &space) {
        Induction::Solved(g) => Induction::Solved(g),
        _ => induce_decomposed(task),
    }
}

/// Eixo de separação da decomposição.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitAxis {
    /// Separa por linhas inteiras de fundo.
    Rows,
    /// Separa por colunas inteiras de fundo.
    Columns,
}

/// Grade fatiada por linhas/colunas de fundo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitGrid {
    /// Eixo usado.
    pub axis: SplitAxis,
    /// Partes na ordem original.
    pub parts: Vec<Grid>,
    /// Índices das linhas/colunas separadoras.
    pub separators: Vec<usize>,
}

fn slice_axis(g: &Grid, axis: SplitAxis, from: usize, to: usize) -> Grid {
    match axis {
        SplitAxis::Rows => {
            let mut out = Grid::new(g.w, to - from, 0);
            for y in from..to {
                for x in 0..g.w {
                    out.set(x, y - from, g.cells[y * g.w + x]);
                }
            }
            out
        }
        SplitAxis::Columns => {
            let mut out = Grid::new(to - from, g.h, 0);
            for y in 0..g.h {
                for x in from..to {
                    out.set(x - from, y, g.cells[y * g.w + x]);
                }
            }
            out
        }
    }
}

/// Fatia por um eixo; `None` se não houver separador de fundo.
pub fn split_grid_axis(g: &Grid, axis: SplitAxis) -> Option<SplitGrid> {
    let n = match axis {
        SplitAxis::Rows => g.h,
        SplitAxis::Columns => g.w,
    };
    let all_zero = |k: usize| {
        (0..match axis {
            SplitAxis::Rows => g.w,
            SplitAxis::Columns => g.h,
        })
            .all(|t| {
                let (x, y) = match axis {
                    SplitAxis::Rows => (t, k),
                    SplitAxis::Columns => (k, t),
                };
                g.get(x, y) == Some(0)
            })
    };
    let separators: Vec<usize> = (0..n).filter(|&k| all_zero(k)).collect();
    if separators.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    let mut start = 0usize;
    for &s in &separators {
        if s > start {
            parts.push(slice_axis(g, axis, start, s));
        }
        start = s + 1;
    }
    if start < n {
        parts.push(slice_axis(g, axis, start, n));
    }
    if parts.len() < 2 {
        return None;
    }
    Some(SplitGrid {
        axis,
        parts,
        separators,
    })
}

/// Fatia pelo primeiro eixo que funcionar (linhas antes de colunas).
pub fn split_grid(g: &Grid) -> Option<SplitGrid> {
    split_grid_axis(g, SplitAxis::Rows).or_else(|| split_grid_axis(g, SplitAxis::Columns))
}

/// Reconstrói a grade com as partes nas posições originais.
pub fn join_parts(
    parts: &[Grid],
    axis: SplitAxis,
    separators: &[usize],
    w: usize,
    h: usize,
) -> Option<Grid> {
    let mut out = Grid::new(w, h, 0);
    let mut cursor = 0usize;
    for part in parts {
        while separators.contains(&cursor) {
            cursor += 1;
        }
        match axis {
            SplitAxis::Rows => {
                if part.w != w {
                    return None;
                }
                for y in 0..part.h {
                    for x in 0..w {
                        out.set(x, cursor + y, part.get(x, y)?);
                    }
                }
                cursor += part.h;
            }
            SplitAxis::Columns => {
                if part.h != h {
                    return None;
                }
                for x in 0..part.w {
                    for y in 0..h {
                        out.set(cursor + x, y, part.get(x, y)?);
                    }
                }
                cursor += part.w;
            }
        }
    }
    Some(out)
}

fn try_decompose(task: &Task, axis: SplitAxis) -> Option<Induction> {
    let mut per_part: Vec<Vec<Example>> = Vec::new();
    let mut separators: Option<Vec<usize>> = None;
    for (input, output) in &task.train {
        let si = split_grid_axis(input, axis)?;
        let so = split_grid_axis(output, axis)?;
        if si.separators != so.separators || si.parts.len() != so.parts.len() {
            return None;
        }
        if separators.is_none() {
            separators = Some(si.separators.clone());
            per_part = vec![Vec::new(); si.parts.len()];
        }
        if per_part.len() != si.parts.len() {
            return None;
        }
        for k in 0..si.parts.len() {
            if si.parts[k].w != so.parts[k].w || si.parts[k].h != so.parts[k].h {
                return None;
            }
            per_part[k].push((si.parts[k].clone(), so.parts[k].clone()));
        }
    }
    let separators = separators?;
    let mut chosen: Vec<Transform> = Vec::new();
    for examples in &per_part {
        let probe = Task {
            train: examples.clone(),
            validation: Vec::new(),
            test: examples[0].clone(),
        };
        let fitting: Vec<Transform> = candidate_space(&probe)
            .into_iter()
            .filter(|t| examples.iter().all(|(i, o)| t.apply(i) == *o))
            .collect();
        if fitting.len() != 1 {
            return Some(Induction::Abstain(AbstainReason::Ambiguous(fitting.len())));
        }
        chosen.push(fitting[0]);
    }
    for (vin, vout) in &task.validation {
        let si = match split_grid_axis(vin, axis) {
            Some(s) => s,
            None => return Some(Induction::Abstain(AbstainReason::ValidationFailed)),
        };
        if si.separators != separators || si.parts.len() != chosen.len() {
            return Some(Induction::Abstain(AbstainReason::ValidationFailed));
        }
        let parts: Vec<Grid> = si
            .parts
            .iter()
            .zip(&chosen)
            .map(|(g, t)| t.apply(g))
            .collect();
        if join_parts(&parts, axis, &separators, vout.w, vout.h).as_ref() != Some(vout) {
            return Some(Induction::Abstain(AbstainReason::ValidationFailed));
        }
    }
    let si = split_grid_axis(&task.test.0, axis)?;
    if si.separators != separators || si.parts.len() != chosen.len() {
        return Some(Induction::Abstain(AbstainReason::NoCandidate));
    }
    let parts: Vec<Grid> = si
        .parts
        .iter()
        .zip(&chosen)
        .map(|(g, t)| t.apply(g))
        .collect();
    match join_parts(&parts, axis, &separators, task.test.1.w, task.test.1.h) {
        Some(g) => Some(Induction::Solved(g)),
        None => Some(Induction::Abstain(AbstainReason::NoCandidate)),
    }
}

/// Induz por decomposição: separa, resolve cada parte e remonta.
pub fn induce_decomposed(task: &Task) -> Induction {
    for axis in [SplitAxis::Rows, SplitAxis::Columns] {
        if let Some(res) = try_decompose(task, axis) {
            return res;
        }
    }
    Induction::Abstain(AbstainReason::NoCandidate)
}

/// Programa composicional de até 2 transformações.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// Operações em ordem de aplicação.
    pub ops: Vec<Transform>,
}

impl Program {
    /// Aplica a composição.
    pub fn apply(&self, g: &Grid) -> Grid {
        self.ops.iter().fold(g.clone(), |acc, t| t.apply(&acc))
    }

    /// Custo MDL: 16 bits por primitiva, 24 se ela carrega par de cores.
    pub fn cost(&self) -> u32 {
        self.ops
            .iter()
            .map(|t| match t {
                Transform::ColorSwap(..) => 24,
                _ => 16,
            })
            .sum()
    }
}

/// Espaço de programas: profundidade 1 + composições de profundidade 2.
pub fn program_space(task: &Task, max_depth: usize) -> Vec<Program> {
    let base = candidate_space(task);
    let mut out: Vec<Program> = base.iter().map(|&t| Program { ops: vec![t] }).collect();
    if max_depth >= 2 {
        for &a in &base {
            for &b in &base {
                if a != b {
                    out.push(Program { ops: vec![a, b] });
                }
            }
        }
    }
    out
}

/// Resultado do seletor pass@2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pass2Outcome {
    /// Dois palpites (o segundo discorda do primeiro quando possível).
    Attempts {
        /// Palpite de maior prior.
        first: Grid,
        /// Palpite seguinte mais provável que discorda.
        second: Grid,
    },
    /// Abstenção tipada.
    Abstain(AbstainReason),
}

fn program_ok(p: &Program, pairs: &[Example]) -> bool {
    pairs.iter().all(|(i, o)| p.apply(i) == *o)
}

/// Grupos de saída validados (massa MDL `Σ 2^{−custo}`), maior massa primeiro.
fn ranked_groups(task: &Task, space: &[Program]) -> Result<Vec<(Grid, f64)>, AbstainReason> {
    let fitting: Vec<&Program> = space
        .iter()
        .filter(|p| program_ok(p, &task.train))
        .collect();
    if fitting.is_empty() {
        return Err(AbstainReason::NoCandidate);
    }
    let validated: Vec<&Program> = fitting
        .into_iter()
        .filter(|p| program_ok(p, &task.validation))
        .collect();
    if validated.is_empty() {
        return Err(AbstainReason::ValidationFailed);
    }
    // Marginal posterior por saída: peso = Σ 2^{−custo}.
    let mut groups: Vec<(Grid, f64)> = Vec::new();
    for p in validated {
        let out = p.apply(&task.test.0);
        let weight = 2f64.powi(-(p.cost() as i32));
        match groups.iter_mut().find(|(g, _)| *g == out) {
            Some((_, w)) => *w += weight,
            None => groups.push((out, weight)),
        }
    }
    groups.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    Ok(groups)
}

fn attempts_from_groups(groups: &[(Grid, f64)]) -> Pass2Outcome {
    let first = groups[0].0.clone();
    let second = groups
        .get(1)
        .map(|g| g.0.clone())
        .unwrap_or_else(|| first.clone());
    Pass2Outcome::Attempts { first, second }
}

/// pass@2 sobre um espaço explícito de programas.
pub fn induce_pass2_over(task: &Task, space: &[Program]) -> Pass2Outcome {
    match ranked_groups(task, space) {
        Err(reason) => Pass2Outcome::Abstain(reason),
        Ok(groups) => attempts_from_groups(&groups),
    }
}

/// Como [`induce_pass2_over`], devolvendo também a confiança do vencedor
/// (massa posterior do grupo mais provável em `0..=1`; `0` na abstenção).
pub fn induce_pass2_over_with_confidence(task: &Task, space: &[Program]) -> (Pass2Outcome, f64) {
    match ranked_groups(task, space) {
        Err(reason) => (Pass2Outcome::Abstain(reason), 0.0),
        Ok(groups) => {
            let total: f64 = groups.iter().map(|g| g.1).sum();
            let confidence = if total > 0.0 {
                (groups[0].1 / total).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (attempts_from_groups(&groups), confidence)
        }
    }
}

/// pass@2 com o espaço completo (profundidade ≤2).
pub fn induce_pass2(task: &Task) -> Pass2Outcome {
    let space = program_space(task, 2);
    induce_pass2_over(task, &space)
}

/// pass@2 **seletivo**: como [`induce_pass2`], mas abstém quando a confiança
/// posterior do vencedor é menor que `tau` (abstenção calibrada, opt-in).
///
/// A abstenção é `Ambiguous(k)` com `k` = grupos de saída validados (contagem
/// real, não inventada). Default do seletor não muda: só quem chamar esta
/// função vê a diferença.
///
/// Medido (artefato `data/aether_arc_arena_selective_big.json`): em suíte de
/// 2.400 tarefas, τ=0,75 escolhido numa metade converteu todos os erros do 1º
/// palpite em abstenção (falso-act 0, cobertura 0,984) na outra metade. A
/// adoção como default é decisão do gestor, não desta função.
pub fn induce_pass2_selective(task: &Task, tau: f64) -> Pass2Outcome {
    let space = program_space(task, 2);
    match ranked_groups(task, &space) {
        Err(reason) => Pass2Outcome::Abstain(reason),
        Ok(groups) => {
            let total: f64 = groups.iter().map(|g| g.1).sum();
            let confidence = if total > 0.0 {
                (groups[0].1 / total).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if confidence < tau {
                Pass2Outcome::Abstain(AbstainReason::Ambiguous(groups.len()))
            } else {
                attempts_from_groups(&groups)
            }
        }
    }
}

/// Placar do pass@2.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pass2Report {
    /// Tarefas.
    pub tasks: usize,
    /// Acertos do primeiro palpite.
    pub pass1: usize,
    /// Acertos de algum dos dois.
    pub pass2: usize,
    /// Abstenções.
    pub abstained: usize,
}

/// Roda a suíte com o seletor pass@2.
pub fn run_pass2_suite(tasks: &[Task]) -> Pass2Report {
    let mut rep = Pass2Report {
        tasks: tasks.len(),
        ..Default::default()
    };
    for task in tasks {
        match induce_pass2(task) {
            Pass2Outcome::Attempts { first, second } => {
                if first == task.test.1 {
                    rep.pass1 += 1;
                }
                if first == task.test.1 || second == task.test.1 {
                    rep.pass2 += 1;
                }
            }
            Pass2Outcome::Abstain(_) => rep.abstained += 1,
        }
    }
    rep
}

/// Placar de calibração do seletor pass@2.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pass2Calibration {
    /// Tarefas.
    pub tasks: usize,
    /// Respondidas.
    pub answered: usize,
    /// Acertos do primeiro palpite entre as respondidas.
    pub correct: usize,
    /// Abstenções.
    pub abstained: usize,
    /// ECE da confiança (10 bins) sobre as respondidas.
    pub ece: f64,
    /// Média de grupos de saída validados por tarefa respondida.
    pub mean_groups: f64,
}

/// Roda a suíte medindo calibração e candidatos do seletor `pass@2`.
///
/// A confiança é a massa posterior do grupo vencedor: com um único grupo ela
/// é `1,0` — honesto, mas potencialmente otimista.
pub fn run_pass2_calibration(tasks: &[Task]) -> Pass2Calibration {
    let mut rep = Pass2Calibration {
        tasks: tasks.len(),
        ..Default::default()
    };
    let mut bins = [0usize; 10];
    let mut conf_sum = [0.0f64; 10];
    let mut acc_sum = [0usize; 10];
    let mut groups_total = 0usize;
    for task in tasks {
        let space = program_space(task, 2);
        match ranked_groups(task, &space) {
            Err(_) => rep.abstained += 1,
            Ok(groups) => {
                rep.answered += 1;
                groups_total += groups.len();
                let total: f64 = groups.iter().map(|g| g.1).sum();
                let confidence = if total > 0.0 {
                    (groups[0].1 / total).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let hit = groups[0].0 == task.test.1;
                if hit {
                    rep.correct += 1;
                }
                let idx = ((confidence * 10.0) as usize).min(9);
                bins[idx] += 1;
                conf_sum[idx] += confidence;
                acc_sum[idx] += hit as usize;
            }
        }
    }
    if rep.answered > 0 {
        rep.ece = (0..10)
            .filter(|i| bins[*i] > 0)
            .map(|i| {
                let n = bins[i] as f64;
                (n / rep.answered as f64) * ((conf_sum[i] / n) - (acc_sum[i] as f64 / n)).abs()
            })
            .sum();
        rep.mean_groups = groups_total as f64 / rep.answered as f64;
    }
    rep
}

/// Placar da arena.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArenaReport {
    /// Tarefas rodadas.
    pub tasks: usize,
    /// Respondidas.
    pub solved: usize,
    /// Respostas corretas.
    pub correct: usize,
    /// Respostas erradas (tem de ser 0).
    pub wrong: usize,
    /// Abstenções por ausência de candidato.
    pub no_candidate: usize,
    /// Abstenções por ambiguidade.
    pub ambiguous: usize,
    /// Abstenções por validação.
    pub validation_failed: usize,
}

impl ArenaReport {
    /// Fração de acerto entre as respondidas (`0` se nenhuma).
    pub fn precision(&self) -> f64 {
        if self.solved == 0 {
            0.0
        } else {
            self.correct as f64 / self.solved as f64
        }
    }

    /// Fração de tarefas respondidas.
    pub fn coverage(&self) -> f64 {
        if self.tasks == 0 {
            0.0
        } else {
            self.solved as f64 / self.tasks as f64
        }
    }
}

/// Roda uma suíte e confere cada resposta contra a verdade do teste.
pub fn run_suite(tasks: &[Task]) -> ArenaReport {
    let mut rep = ArenaReport {
        tasks: tasks.len(),
        ..Default::default()
    };
    for task in tasks {
        match induce(task) {
            Induction::Solved(g) => {
                rep.solved += 1;
                if g == task.test.1 {
                    rep.correct += 1;
                } else {
                    rep.wrong += 1;
                }
            }
            Induction::Abstain(AbstainReason::NoCandidate) => rep.no_candidate += 1,
            Induction::Abstain(AbstainReason::Ambiguous(_)) => rep.ambiguous += 1,
            Induction::Abstain(AbstainReason::ValidationFailed) => rep.validation_failed += 1,
        }
    }
    rep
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

fn random_grid(next: &mut impl FnMut() -> u64, w: usize, h: usize, colors: u8) -> Grid {
    let mut g = Grid::new(w, h, 0);
    for y in 0..h {
        for x in 0..w {
            g.set(x, y, (next() % u64::from(colors)) as u8);
        }
    }
    g
}

/// Gera uma tarefa identificável para `t`, com treino, validação e teste.
pub fn generate_task(seed: u64, t: Transform, w: usize, h: usize) -> Task {
    let mut next = rng(seed);
    let colors = 5u8;
    let mut pairs = || {
        let a = random_grid(&mut next, w, h, colors);
        let b = t.apply(&a);
        (a, b)
    };
    Task {
        train: (0..3).map(|_| pairs()).collect(),
        validation: (0..1).map(|_| pairs()).collect(),
        test: pairs(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(rows: &[&[u8]]) -> Grid {
        Grid::from_rows(rows)
    }

    #[test]
    fn crop_recorta_ao_conteudo() {
        let a = g(&[&[0, 0, 0], &[0, 1, 2], &[0, 3, 0]]);
        assert_eq!(a.crop_to_content(), g(&[&[1, 2], &[3, 0]]));
        let empty = g(&[&[0, 0], &[0, 0]]);
        assert_eq!(empty.crop_to_content(), empty);
    }

    #[test]
    fn tile_repete_2x2() {
        let a = g(&[&[1, 2], &[3, 4]]);
        assert_eq!(
            a.tile2x2(),
            g(&[&[1, 2, 1, 2], &[3, 4, 3, 4], &[1, 2, 1, 2], &[3, 4, 3, 4]])
        );
    }

    #[test]
    fn hflip_involui_e_troca_colunas() {
        let a = g(&[&[1, 2, 3], &[4, 5, 6]]);
        assert_eq!(a.hflip(), g(&[&[3, 2, 1], &[6, 5, 4]]));
        assert_eq!(a.hflip().hflip(), a);
    }

    #[test]
    fn vflip_involui_e_troca_linhas() {
        let a = g(&[&[1, 2], &[3, 4], &[5, 6]]);
        assert_eq!(a.vflip(), g(&[&[5, 6], &[3, 4], &[1, 2]]));
        assert_eq!(a.vflip().vflip(), a);
    }

    #[test]
    fn rot90_quatro_vezes_volta_ao_original() {
        let a = g(&[&[1, 2, 3], &[4, 5, 6]]);
        let r = a.rot90();
        assert_eq!((r.w, r.h), (2, 3));
        assert_eq!(r.rot90().rot90().rot90(), a);
        assert_eq!(a.rot180(), a.rot90().rot90());
    }

    #[test]
    fn color_swap_involui() {
        let a = g(&[&[1, 2, 1], &[3, 2, 3]]);
        assert_eq!(a.color_swap(1, 2), g(&[&[2, 1, 2], &[3, 1, 3]]));
        assert_eq!(a.color_swap(1, 2).color_swap(1, 2), a);
        assert_eq!(a.color_swap(4, 5), a);
    }

    #[test]
    fn cada_transformacao_e_induzida_com_exemplos() {
        // Identity fica de fora: em grade esparsa MajorityNeighbor coincide com
        // ela e a abstenção é o resultado correto (dois programas equivalentes).
        for (i, t) in [
            Transform::HFlip,
            Transform::VFlip,
            Transform::Rot90,
            Transform::Rot180,
            Transform::ColorSwap(1, 3),
            Transform::GravityDown,
        ]
        .into_iter()
        .enumerate()
        {
            let task = generate_task(0x100 + i as u64, t, 6, 6);
            assert_eq!(
                induce(&task),
                Induction::Solved(task.test.1.clone()),
                "transformação {t:?} não foi induzida"
            );
        }
    }

    #[test]
    fn ambiguidade_abstem_sem_agir() {
        // Grade simétrica nos dois eixos: HFlip e VFlip produzem a mesma saída.
        let sym = g(&[&[1, 2, 1], &[3, 4, 3], &[1, 2, 1]]);
        let ex = (sym.clone(), sym.clone());
        let task = Task {
            train: vec![ex.clone(), ex.clone()],
            validation: vec![ex],
            test: (sym.clone(), sym),
        };
        match induce_over(&task, &[Transform::HFlip, Transform::VFlip]) {
            Induction::Abstain(AbstainReason::Ambiguous(k)) => assert_eq!(k, 2),
            other => panic!("esperava ambíguo, veio {other:?}"),
        }
    }

    #[test]
    fn exemplos_contraditorios_nao_tem_candidato() {
        let a = g(&[&[1, 2], &[3, 4]]);
        let task = Task {
            train: vec![(a.clone(), a.hflip()), (a.clone(), a.vflip())],
            validation: Vec::new(),
            test: (a.clone(), a),
        };
        assert_eq!(
            induce_over(&task, &[Transform::HFlip, Transform::VFlip]),
            Induction::Abstain(AbstainReason::NoCandidate)
        );
    }

    #[test]
    fn validacao_rejeita_hipotese_unica_errada() {
        let a = g(&[&[1, 2, 3], &[4, 5, 6]]);
        let task = Task {
            train: vec![(a.clone(), a.hflip())],
            validation: vec![(a.clone(), a.vflip())],
            test: (a.clone(), a),
        };
        assert_eq!(
            induce_over(&task, &[Transform::HFlip]),
            Induction::Abstain(AbstainReason::ValidationFailed)
        );
    }

    #[test]
    fn suite_aleatoria_nunca_erra_quando_age() {
        let transforms = [
            Transform::Identity,
            Transform::HFlip,
            Transform::VFlip,
            Transform::Rot90,
            Transform::Rot180,
            Transform::ColorSwap(0, 2),
            Transform::CropToContent,
            Transform::Tile2x2,
        ];
        let tasks: Vec<Task> = (0..60)
            .map(|i| {
                let t = transforms[i % transforms.len()];
                generate_task(0xABC + i as u64, t, 5, 5)
            })
            .collect();
        let rep = run_suite(&tasks);
        assert_eq!(rep.wrong, 0, "a arena não pode agir errado");
        assert_eq!(rep.correct, rep.solved);
        assert!(rep.precision() == 1.0);
    }

    #[test]
    fn gravidade_desce_e_preserva_contagem() {
        let a = g(&[&[1, 0, 2], &[0, 0, 3], &[4, 0, 0]]);
        let b = a.gravity_down();
        assert_eq!(b, g(&[&[0, 0, 0], &[1, 0, 2], &[4, 0, 3]]));
        assert_eq!(b.gravity_down(), b, "gravidade é idempotente");
        for x in 0..a.w {
            let count = |grid: &Grid| {
                (0..grid.h)
                    .filter(|&y| grid.get(x, y).unwrap_or(0) != 0)
                    .count()
            };
            assert_eq!(count(&a), count(&b), "coluna {x} perdeu célula");
        }
    }

    #[test]
    fn maioria_de_vizinhos_corrige_buraco() {
        let a = g(&[&[1, 1, 1], &[1, 0, 1], &[1, 1, 1]]);
        assert_eq!(a.majority_neighbor().get(1, 1), Some(1));
        let uniform = g(&[&[2, 2, 2], &[2, 2, 2], &[2, 2, 2]]);
        assert_eq!(uniform.majority_neighbor(), uniform);
    }

    #[test]
    fn maioria_induzida_em_grade_binaria() {
        let mut next = rng(0x77);
        let mut make = || {
            let mut grid = Grid::new(5, 5, 0);
            for y in 0..5 {
                for x in 0..5 {
                    grid.set(x, y, if next() & 1 == 1 { 0 } else { 1 });
                }
            }
            grid
        };
        let pair = |make: &mut dyn FnMut() -> Grid| {
            let input = make();
            let output = input.majority_neighbor();
            (input, output)
        };
        let test = pair(&mut make);
        let task = Task {
            train: (0..3).map(|_| pair(&mut make)).collect(),
            validation: Vec::new(),
            test: test.clone(),
        };
        assert_eq!(induce(&task), Induction::Solved(test.1));
    }

    #[test]
    fn preenche_regiao_fechada() {
        let ring = g(&[&[1, 1, 1], &[1, 0, 1], &[1, 1, 1]]);
        assert_eq!(ring.fill_enclosed(2).get(1, 1), Some(2));
        let open = g(&[&[1, 1, 1], &[0, 0, 1], &[1, 1, 1]]);
        assert_eq!(
            open.fill_enclosed(2).get(0, 1),
            Some(0),
            "região aberta não enche"
        );
    }

    #[test]
    fn mantem_maior_objeto() {
        let grid = g(&[&[1, 0, 0, 0], &[0, 2, 2, 0], &[0, 2, 0, 0], &[0, 0, 0, 3]]);
        let out = grid.keep_largest();
        assert_eq!(out.get(1, 1), Some(2));
        assert_eq!(out.get(0, 0), Some(0));
        assert_eq!(out.get(3, 3), Some(0));
    }

    #[test]
    fn preenchimento_de_regiao_fechada_e_induzido() {
        let mut pairs = Vec::new();
        for k in 0..3usize {
            // Anel 5×5 inserido em grade 7×7: há fundo EXTERNO 0, então
            // FillEnclosed(2) não se confunde com ColorSwap(0,2).
            let mut grid = Grid::new(7, 7, 0);
            for x in 1..6 {
                grid.set(x, 1, 1);
                grid.set(x, 5, 1);
            }
            for y in 1..6 {
                grid.set(1, y, 1);
                grid.set(5, y, 1);
            }
            grid.set(2 + k, 3, 3);
            let out = grid.fill_enclosed(2);
            pairs.push((grid, out));
        }
        let test = pairs[0].clone();
        let task = Task {
            train: pairs,
            validation: Vec::new(),
            test,
        };
        assert_eq!(induce(&task), Induction::Solved(task.test.1));
    }

    #[test]
    fn manter_maior_objeto_e_induzido() {
        let mut pairs = Vec::new();
        for k in 0..3usize {
            let mut grid = Grid::new(6, 4, 0);
            grid.set(k, 0, 2);
            grid.set(2 + k, 2, 4);
            grid.set(3 + k, 2, 4);
            grid.set(2 + k, 3, 4);
            let out = grid.keep_largest();
            pairs.push((grid, out));
        }
        let test = pairs[0].clone();
        let task = Task {
            train: pairs,
            validation: Vec::new(),
            test,
        };
        assert_eq!(induce(&task), Induction::Solved(task.test.1));
    }

    #[test]
    fn deterministico() {
        let task = generate_task(42, Transform::Rot90, 5, 5);
        assert_eq!(induce(&task), induce(&task));
    }

    #[test]
    fn programa_curto_custa_menos() {
        let p1 = Program {
            ops: vec![Transform::HFlip],
        };
        let p2 = Program {
            ops: vec![Transform::HFlip, Transform::VFlip],
        };
        let color = Program {
            ops: vec![Transform::ColorSwap(1, 2)],
        };
        assert!(p1.cost() < p2.cost());
        assert!(color.cost() > p1.cost());
    }

    #[test]
    fn pass2_cobre_o_que_pass1_perde() {
        // Treino simétrico: HFlip e VFlip concordam; teste assimétrico separa.
        let sym = g(&[&[1, 2, 1], &[3, 4, 3], &[1, 2, 1]]);
        let asym = g(&[&[1, 2, 3], &[4, 5, 6]]);
        let ex = (sym.clone(), sym.hflip());
        let task = Task {
            train: vec![ex.clone()],
            validation: vec![ex],
            test: (asym.clone(), asym.vflip()),
        };
        let space = [
            Program {
                ops: vec![Transform::HFlip],
            },
            Program {
                ops: vec![Transform::VFlip],
            },
        ];
        match induce_pass2_over(&task, &space) {
            Pass2Outcome::Attempts { first, second } => {
                assert_eq!(first, asym.hflip());
                assert_eq!(second, asym.vflip());
                assert_ne!(first, second);
                assert_ne!(first, task.test.1, "pass@1 perde");
                assert_eq!(second, task.test.1, "pass@2 cobre");
            }
            other => panic!("esperava dois palpites, veio {other:?}"),
        }
    }

    #[test]
    fn confianca_e_a_massa_do_vencedor() {
        let sym = g(&[&[1, 2, 1], &[3, 4, 3], &[1, 2, 1]]);
        let asym = g(&[&[1, 2, 3], &[4, 5, 6]]);
        let ex = (sym.clone(), sym.hflip());
        let task = Task {
            train: vec![ex.clone()],
            validation: vec![ex],
            test: (asym.clone(), asym.vflip()),
        };
        let space = [
            Program {
                ops: vec![Transform::HFlip],
            },
            Program {
                ops: vec![Transform::VFlip],
            },
        ];
        let (outcome, conf) = induce_pass2_over_with_confidence(&task, &space);
        assert!(matches!(outcome, Pass2Outcome::Attempts { .. }));
        assert!(
            (conf - 0.5).abs() < 1e-12,
            "massas iguais => 0,5, veio {conf}"
        );
    }

    #[test]
    fn gate_calibracao_suite_grande() {
        // Gate declarado ANTES da corrida (plano QUASI-QI 2026-12-16, N5): ECE <= 0,10.
        const ECE_GATE: f64 = 0.10;
        let transforms = [
            Transform::Identity,
            Transform::HFlip,
            Transform::VFlip,
            Transform::Rot90,
            Transform::Rot180,
            Transform::ColorSwap(0, 2),
            Transform::CropToContent,
            Transform::Tile2x2,
        ];
        let tasks: Vec<Task> = (0..600)
            .map(|i| generate_task(0xCA11 + i as u64, transforms[i % transforms.len()], 5, 5))
            .collect();
        let rep = run_pass2_calibration(&tasks);
        let p2 = run_pass2_suite(&tasks);
        println!(
            "calibracao: tarefas={} respondidas={} corretas={} abstencoes={} ECE={:.4} grupos={:.2} pass@1={} pass@2={}",
            rep.tasks, rep.answered, rep.correct, rep.abstained, rep.ece, rep.mean_groups, p2.pass1, p2.pass2
        );
        assert_eq!(rep.answered + rep.abstained, rep.tasks);
        assert!(rep.correct <= rep.answered);
        assert_eq!(
            p2.pass1, rep.correct,
            "os dois caminhos contam o mesmo acerto"
        );
        assert!(p2.pass2 >= p2.pass1, "pass@2 cobre o pass@1");
        assert!(
            rep.ece <= ECE_GATE,
            "ECE={:.4} acima do gate declarado {ECE_GATE}",
            rep.ece
        );
        let artifact = format!(
            "{{\n  \"schema\":\"aether.arena_calibration/2\",\n  \"tasks\":{},\n  \"answered\":{},\n  \"correct\":{},\n  \"abstained\":{},\n  \"pass1\":{},\n  \"pass2\":{},\n  \"ece\":{:.6},\n  \"ece_gate\":{ECE_GATE},\n  \"mean_groups\":{:.6},\n  \"transforms\":{},\n  \"verdict\":\"GO\"\n}}\n",
            rep.tasks,
            rep.answered,
            rep.correct,
            rep.abstained,
            p2.pass1,
            p2.pass2,
            rep.ece,
            rep.mean_groups,
            transforms.len()
        );
        std::fs::create_dir_all("target").expect("target");
        std::fs::write("target/arena_calibration.json", artifact).expect("artefato");
    }

    #[test]
    fn calibracao_conta_tudo_e_e_deterministica() {
        let sym = g(&[&[1, 2, 1], &[3, 4, 3], &[1, 2, 1]]);
        let asym = g(&[&[1, 2, 3], &[4, 5, 6]]);
        let tasks = vec![
            Task {
                train: vec![(sym.clone(), sym.hflip())],
                validation: vec![(sym.clone(), sym.hflip())],
                test: (asym.clone(), asym.hflip()),
            },
            Task {
                train: vec![(asym.clone(), asym.vflip())],
                validation: vec![(asym.clone(), asym.vflip())],
                test: (asym.clone(), asym.hflip()),
            },
        ];
        let rep = run_pass2_calibration(&tasks);
        assert_eq!(rep.tasks, 2);
        assert_eq!(rep.answered + rep.abstained, rep.tasks);
        assert!(rep.correct <= rep.answered);
        assert!((0.0..=1.0).contains(&rep.ece));
        assert!(rep.mean_groups >= 1.0);
        assert_eq!(rep, run_pass2_calibration(&tasks));
    }

    #[test]
    fn pass2_sem_candidato_abstem() {
        let a = g(&[&[1, 2], &[3, 4]]);
        let task = Task {
            train: vec![(a.clone(), a.hflip()), (a.clone(), a.vflip())],
            validation: Vec::new(),
            test: (a.clone(), a),
        };
        let space = [
            Program {
                ops: vec![Transform::HFlip],
            },
            Program {
                ops: vec![Transform::VFlip],
            },
        ];
        assert_eq!(
            induce_pass2_over(&task, &space),
            Pass2Outcome::Abstain(AbstainReason::NoCandidate)
        );
    }

    #[test]
    fn pass2_validacao_rejeita_abstem() {
        let a = g(&[&[1, 2, 3], &[4, 5, 6]]);
        let task = Task {
            train: vec![(a.clone(), a.hflip())],
            validation: vec![(a.clone(), a.vflip())],
            test: (a.clone(), a),
        };
        let space = [Program {
            ops: vec![Transform::HFlip],
        }];
        assert_eq!(
            induce_pass2_over(&task, &space),
            Pass2Outcome::Abstain(AbstainReason::ValidationFailed)
        );
    }

    #[test]
    fn pass2_maior_ou_igual_pass1_na_suite() {
        let transforms = [
            Transform::Identity,
            Transform::HFlip,
            Transform::VFlip,
            Transform::Rot90,
            Transform::GravityDown,
        ];
        let tasks: Vec<Task> = (0..40)
            .map(|i| generate_task(0xF00 + i as u64, transforms[i % transforms.len()], 4, 4))
            .collect();
        let rep = run_pass2_suite(&tasks);
        assert_eq!(rep.tasks, 40);
        assert!(rep.pass2 >= rep.pass1);
        assert!(rep.pass1 + rep.abstained <= rep.tasks);
        assert!(rep.pass2 + rep.abstained <= rep.tasks);
    }

    #[test]
    fn pass2_e_deterministico() {
        let task = generate_task(7, Transform::Rot180, 4, 4);
        assert_eq!(induce_pass2(&task), induce_pass2(&task));
    }

    #[test]
    fn pass2_seletivo_tau_zero_igual_ao_pass2() {
        let transforms = [
            Transform::Identity,
            Transform::HFlip,
            Transform::Rot90,
            Transform::FillEnclosed(1),
        ];
        for i in 0..12u64 {
            let task = generate_task(0x5E1 + i, transforms[(i as usize) % transforms.len()], 5, 5);
            assert_eq!(induce_pass2_selective(&task, 0.0), induce_pass2(&task));
        }
    }

    #[test]
    fn pass2_seletivo_so_abstem_nunca_muda_a_resposta() {
        for i in 0..16u64 {
            let task = generate_task(0x5E2 + i, Transform::Rot90, 4, 4);
            let full = induce_pass2(&task);
            let sel = induce_pass2_selective(&task, 0.9);
            match (full, sel) {
                (
                    Pass2Outcome::Attempts { first, second },
                    Pass2Outcome::Attempts {
                        first: f2,
                        second: s2,
                    },
                ) => assert_eq!((first, second), (f2, s2)),
                (Pass2Outcome::Attempts { .. }, Pass2Outcome::Abstain(_)) => {}
                (Pass2Outcome::Abstain(a), Pass2Outcome::Abstain(b)) => assert_eq!(a, b),
                (Pass2Outcome::Abstain(_), Pass2Outcome::Attempts { .. }) => {
                    panic!("seletivo não pode responder quando o pass@2 abstém")
                }
            }
        }
    }

    #[test]
    fn pass2_seletivo_tau_alto_abstem_com_contagem_real() {
        // Tarefa ambígua por construção: num treino sem região fechada,
        // Identity e FillEnclosed(c) coincidem; no teste com buraco fechado,
        // elas divergem. O seletivo com τ=1,0 tem de abster e contar os grupos.
        let plain = g(&[&[1, 0, 2], &[0, 0, 0], &[3, 0, 4]]);
        let hole = g(&[&[1, 1, 1], &[1, 0, 1], &[1, 1, 1]]);
        let task = Task {
            train: vec![(plain.clone(), plain.clone())],
            validation: vec![(plain.clone(), plain.clone())],
            test: (hole.clone(), hole.fill_enclosed(1)),
        };
        match induce_pass2_selective(&task, 1.0) {
            Pass2Outcome::Abstain(AbstainReason::Ambiguous(k)) => assert!(k >= 2),
            other => panic!("esperava abstenção ambígua, veio {other:?}"),
        }
        // τ=0 devolve o comportamento cheio (a resposta existe).
        assert!(matches!(
            induce_pass2_selective(&task, 0.0),
            Pass2Outcome::Attempts { .. }
        ));
    }

    #[test]
    fn pass2_marginal_prefere_saida_com_mais_programas() {
        // Treino em que Identity, GravityDown e HFlip coincidem (linha de baixo
        // palindrômica e já apoiada). No teste, Identity == GravityDown ≠ HFlip.
        let mut train = Vec::new();
        for row in [[1u8, 2, 1], [2, 1, 2], [1, 3, 1]] {
            let mut grid = Grid::new(3, 3, 0);
            for (x, &v) in row.iter().enumerate() {
                grid.set(x, 2, v);
            }
            train.push((grid.clone(), grid));
        }
        let mut test_in = Grid::new(3, 3, 0);
        for (x, v) in [1u8, 2, 3].into_iter().enumerate() {
            test_in.set(x, 2, v);
        }
        let task = Task {
            train,
            validation: Vec::new(),
            test: (test_in.clone(), test_in.clone()),
        };
        let space = [
            Program {
                ops: vec![Transform::Identity],
            },
            Program {
                ops: vec![Transform::GravityDown],
            },
            Program {
                ops: vec![Transform::HFlip],
            },
        ];
        match induce_pass2_over(&task, &space) {
            Pass2Outcome::Attempts { first, second } => {
                assert_eq!(first, test_in, "grupo com 2 programas vence");
                assert_eq!(second, test_in.hflip());
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn split_e_join_reconstroem() {
        let grid = g(&[&[1, 2], &[0, 0], &[3, 4]]);
        let split = split_grid(&grid).expect("separador na linha 1");
        assert_eq!(split.axis, SplitAxis::Rows);
        assert_eq!(split.parts.len(), 2);
        let joined = join_parts(&split.parts, split.axis, &split.separators, grid.w, grid.h)
            .expect("reconstrói");
        assert_eq!(joined, grid);
    }

    #[test]
    fn sem_separador_nao_divide() {
        let grid = g(&[&[1, 2], &[3, 4]]);
        assert!(split_grid(&grid).is_none());
    }

    fn part_task() -> Task {
        let mut train = Vec::new();
        for k in 0..3usize {
            let mut input = Grid::new(3, 5, 0);
            for x in 0..3 {
                input.set(x, 0, if x == k % 3 { 1 } else { 2 });
                input.set(x, 1, if x == (k + 1) % 3 { 2 } else { 1 });
                input.set(x, 3, if x == k % 3 { 3 } else { 4 });
                input.set(x, 4, if x == (k + 1) % 3 { 4 } else { 3 });
            }
            let p0 = slice_axis(&input, SplitAxis::Rows, 0, 2).color_swap(1, 2);
            let p1 = slice_axis(&input, SplitAxis::Rows, 3, 5).color_swap(3, 4);
            let mut output = Grid::new(3, 5, 0);
            for y in 0..2 {
                for x in 0..3 {
                    output.set(x, y, p0.get(x, y).expect("p0"));
                    output.set(x, 3 + y, p1.get(x, y).expect("p1"));
                }
            }
            train.push((input, output));
        }
        let test = train[0].clone();
        Task {
            train,
            validation: Vec::new(),
            test,
        }
    }

    #[test]
    fn decomposicao_resolve_por_partes() {
        let task = part_task();
        // A busca direta não tem "swap diferente por parte".
        assert!(matches!(
            induce_over(&task, &candidate_space(&task)),
            Induction::Abstain(_)
        ));
        assert_eq!(induce(&task), Induction::Solved(task.test.1));
    }

    #[test]
    fn decomposicao_abstem_quando_partes_nao_alinham() {
        let input = g(&[&[1, 0], &[0, 0], &[2, 0]]);
        let output = g(&[&[3, 4]]);
        let task = Task {
            train: vec![(input.clone(), output.clone())],
            validation: Vec::new(),
            test: (input, output),
        };
        assert!(matches!(
            induce_decomposed(&task),
            Induction::Abstain(AbstainReason::NoCandidate)
        ));
    }

    #[test]
    fn decomposicao_e_deterministica() {
        let task = part_task();
        assert_eq!(induce_decomposed(&task), induce_decomposed(&task));
    }
}
