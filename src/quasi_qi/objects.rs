//! Arena de objetos (I5.4): percepção extrai objetos, o núcleo resolve.
//!
//! `mask` marca células pertencentes a objetos (fundo = 0). Componentes conexos
//! por 4-vizinhança viram **objetos**; cada objeto recebe uma cor de uma paleta
//! de 2 (1 ou 2) e a adjacência por 8-vizinhança impõe cores diferentes. O
//! problema resultante é 2-coloração de grafo com nós pré-coloridos, resolvido
//! pelo DPLL do núcleo com testemunho, unicidade e validação.
//!
//! É o transdutor híbrido decidido: a percepção faz a parte que não é booleana
//! (componentes/adjacência), o núcleo certifica a parte combinatória.

use crate::agent::abstract_backtrack::{Dpll, Search};
use crate::core::logic_pipeline::Clause3;

/// Tarefa de objetos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectTask {
    /// Largura.
    pub w: usize,
    /// Altura.
    pub h: usize,
    /// Máscara de células de objeto.
    pub mask: Vec<bool>,
    /// Células (índice linear) de cada objeto.
    pub objects: Vec<Vec<usize>>,
    /// Pares de objetos adjacentes.
    pub adjacency: Vec<(usize, usize)>,
    /// Objetos com cor fixada (1 ou 2).
    pub precolored: Vec<(usize, u8)>,
    /// Objetos escondidos (sem restrição direta).
    pub hidden: Vec<usize>,
    /// Quantos objetos devem ter cor 1 (restrição de cardinalidade).
    pub exactly_color1: Option<usize>,
    /// Pistas reservadas `(objeto, cor)` para validar.
    pub validation: Vec<(usize, u8)>,
    /// Coloracão verdadeira por objeto.
    pub truth: Vec<u8>,
}

/// Resultado da arena de objetos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectOutcome {
    /// Única e validada.
    Solved {
        /// Cor por objeto.
        colors: Vec<u8>,
        /// Nós de DPLL.
        nodes: usize,
    },
    /// Mais de uma.
    Ambiguous {
        /// Soluções (≥2).
        solutions: usize,
        /// Nós.
        nodes: usize,
    },
    /// Nenhuma.
    NoCandidate {
        /// Nós.
        nodes: usize,
    },
    /// Única, mas contradiz a validação.
    ValidationFailed {
        /// Nós.
        nodes: usize,
    },
    /// Teto.
    Unknown {
        /// Nós.
        nodes: usize,
    },
}

impl ObjectOutcome {
    /// Houve resposta?
    pub const fn answered(&self) -> bool {
        matches!(self, Self::Solved { .. })
    }
}

fn unit(v: usize, val: bool) -> Clause3 {
    let s = if val { 1 } else { -1 };
    Clause3::new2(v, s, v, s)
}

/// Componentes conexos por 4-vizinhança sobre a máscara.
pub fn extract_objects(mask: &[bool], w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    for start in 0..w * h {
        if !mask[start] || seen[start] {
            continue;
        }
        let mut stack = vec![start];
        seen[start] = true;
        let mut cells = Vec::new();
        while let Some(c) = stack.pop() {
            cells.push(c);
            let (x, y) = (c % w, c / w);
            let mut neigh = Vec::with_capacity(4);
            if x > 0 {
                neigh.push(c - 1);
            }
            if x + 1 < w {
                neigh.push(c + 1);
            }
            if y > 0 {
                neigh.push(c - w);
            }
            if y + 1 < h {
                neigh.push(c + w);
            }
            for m in neigh {
                if mask[m] && !seen[m] {
                    seen[m] = true;
                    stack.push(m);
                }
            }
        }
        cells.sort_unstable();
        out.push(cells);
    }
    out
}

/// Adjacência entre objetos por 8-vizinhança.
pub fn object_adjacency(objects: &[Vec<usize>], w: usize, h: usize) -> Vec<(usize, usize)> {
    let n = w * h;
    let mut owner = vec![usize::MAX; n];
    for (o, cells) in objects.iter().enumerate() {
        for &c in cells {
            owner[c] = o;
        }
    }
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let c = y * w + x;
            if owner[c] == usize::MAX {
                continue;
            }
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let d = ny as usize * w + nx as usize;
                    if owner[d] != usize::MAX && owner[d] != owner[c] {
                        let (a, b) = (owner[c].min(owner[d]), owner[c].max(owner[d]));
                        if !edges.contains(&(a, b)) {
                            edges.push((a, b));
                        }
                    }
                }
            }
        }
    }
    edges.sort_unstable();
    edges
}

/// Contador sequencial (Sinz) de "no máximo `k`" literais verdadeiros.
///
/// Auxiliares ficam em `next..`; devolve o novo topo. Cláusulas têm até 3
/// literais, então cabem no [`Clause3`].
fn at_most_k(lits: &[(usize, i8)], k: usize, next: &mut usize, q: &mut Vec<Clause3>) {
    let m = lits.len();
    if k >= m {
        return;
    }
    if k == 0 {
        for &(v, s) in lits {
            q.push(Clause3::new2(v, -s, v, -s));
        }
        return;
    }
    let mut s = vec![vec![usize::MAX; k + 1]; m];
    for row in s.iter_mut().take(m) {
        for slot in row.iter_mut().skip(1) {
            *slot = *next;
            *next += 1;
        }
    }
    for (i, &(v, sg)) in lits.iter().enumerate() {
        q.push(Clause3::new2(v, -sg, s[i][1], 1));
    }
    for i in 1..m {
        q.push(Clause3::new2(s[i - 1][1], -1, s[i][1], 1));
    }
    for i in 1..m {
        for j in 2..=k {
            let (v, sg) = lits[i];
            q.push(Clause3::new3(v, -sg, s[i - 1][j - 1], -1, s[i][j], 1));
            q.push(Clause3::new2(s[i - 1][j], -1, s[i][j], 1));
        }
    }
    for i in 1..m {
        let (v, sg) = lits[i];
        q.push(Clause3::new2(v, -sg, s[i - 1][k], -1));
    }
}

/// Codifica a tarefa e devolve também o número total de variáveis (com auxiliares).
pub fn encode_with_vars(task: &ObjectTask) -> (Vec<Clause3>, usize) {
    let mut q = Vec::new();
    for &(o, c) in &task.precolored {
        q.push(unit(o, c == 1));
    }
    for &(a, b) in &task.adjacency {
        q.push(Clause3::new2(a, 1, b, 1));
        q.push(Clause3::new2(a, -1, b, -1));
    }
    let n = task.objects.len();
    let mut next = n;
    if let Some(k) = task.exactly_color1 {
        let k = k.min(n);
        let pos: Vec<(usize, i8)> = (0..n).map(|o| (o, 1)).collect();
        at_most_k(&pos, k, &mut next, &mut q);
        let neg: Vec<(usize, i8)> = pos.iter().map(|&(v, s)| (v, -s)).collect();
        at_most_k(&neg, n - k, &mut next, &mut q);
    }
    (q, next)
}

/// Codifica pré-coloração, adjacência e cardinalidade.
pub fn encode(task: &ObjectTask) -> Vec<Clause3> {
    encode_with_vars(task).0
}

/// Renderiza a grade com fundo 0.
pub fn render(task: &ObjectTask, colors: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; task.w * task.h];
    for (o, cells) in task.objects.iter().enumerate() {
        let c = colors.get(o).copied().unwrap_or(1);
        for &cell in cells {
            out[cell] = c;
        }
    }
    out
}

/// Resolve com o DPLL do núcleo, checa unicidade e valida.
pub fn solve_task(task: &ObjectTask, node_cap: usize) -> ObjectOutcome {
    let n = task.objects.len();
    if n == 0 {
        return ObjectOutcome::NoCandidate { nodes: 0 };
    }
    let (base, total_vars) = encode_with_vars(task);
    let (r, wit, mut nodes) = Dpll::new(&base, total_vars, node_cap).solve();
    match r {
        Search::Unsat => return ObjectOutcome::NoCandidate { nodes },
        Search::Unknown => return ObjectOutcome::Unknown { nodes },
        Search::Sat => {}
    }
    for v in 0..n {
        let mut probe = base.clone();
        probe.push(unit(v, wit[v] <= 0));
        let (r2, _, used) = Dpll::new(&probe, total_vars, node_cap).solve();
        nodes += used;
        match r2 {
            Search::Sat => {
                return ObjectOutcome::Ambiguous {
                    solutions: 2,
                    nodes,
                }
            }
            Search::Unknown => return ObjectOutcome::Unknown { nodes },
            Search::Unsat => {}
        }
    }
    let colors: Vec<u8> = (0..n).map(|o| if wit[o] > 0 { 1 } else { 2 }).collect();
    for &(o, want) in &task.validation {
        if colors.get(o).copied() != Some(want) {
            return ObjectOutcome::ValidationFailed { nodes };
        }
    }
    if !verify_objects(task, &colors) {
        return ObjectOutcome::ValidationFailed { nodes };
    }
    ObjectOutcome::Solved { colors, nodes }
}

/// Verificação independente da arena de objetos: pré-coloração, adjacência,
/// cardinalidade e validação, sem passar pelo encoding.
pub fn verify_objects(task: &ObjectTask, colors: &[u8]) -> bool {
    if colors.len() != task.objects.len() || colors.iter().any(|&c| c != 1 && c != 2) {
        return false;
    }
    if task.precolored.iter().any(|&(o, c)| colors[o] != c) {
        return false;
    }
    if task.adjacency.iter().any(|&(a, b)| colors[a] == colors[b]) {
        return false;
    }
    if let Some(k) = task.exactly_color1 {
        if colors.iter().filter(|&&c| c == 1).count() != k.min(colors.len()) {
            return false;
        }
    }
    task.validation.iter().all(|&(o, want)| colors[o] == want)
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

/// Gera máscara com `blobs` regiões conexas.
fn random_mask(next: &mut impl FnMut() -> u64, w: usize, h: usize, blobs: usize) -> Vec<bool> {
    let mut mask = vec![false; w * h];
    for _ in 0..blobs {
        let start = (next() as usize) % (w * h);
        let mut cell = start;
        let size = 3 + (next() as usize) % 4;
        for _ in 0..size {
            mask[cell] = true;
            let (x, y) = (cell % w, cell / w);
            let mut neigh = Vec::new();
            if x > 0 {
                neigh.push(cell - 1);
            }
            if x + 1 < w {
                neigh.push(cell + 1);
            }
            if y > 0 {
                neigh.push(cell - w);
            }
            if y + 1 < h {
                neigh.push(cell + w);
            }
            if neigh.is_empty() {
                break;
            }
            cell = neigh[(next() as usize) % neigh.len()];
        }
    }
    mask
}

/// 2-coloração por BFS; `None` se o grafo tem ciclo ímpar.
fn two_color(n: usize, edges: &[(usize, usize)]) -> Option<Vec<u8>> {
    let mut color = vec![0u8; n];
    let mut adj = vec![Vec::new(); n];
    for &(a, b) in edges {
        adj[a].push(b);
        adj[b].push(a);
    }
    for start in 0..n {
        if color[start] != 0 {
            continue;
        }
        color[start] = 1;
        let mut stack = vec![start];
        while let Some(v) = stack.pop() {
            for &u in &adj[v] {
                if color[u] == 0 {
                    color[u] = if color[v] == 1 { 2 } else { 1 };
                    stack.push(u);
                } else if color[u] == color[v] {
                    return None;
                }
            }
        }
    }
    Some(color)
}

/// Gera tarefa: máscara, objetos, adjacência, pré-coloração e validação.
pub fn generate_task(
    seed: u64,
    w: usize,
    h: usize,
    blobs: usize,
    precolor: usize,
    hide: usize,
    validate: usize,
) -> ObjectTask {
    let mut next = rng(seed);
    let mask = random_mask(&mut next, w, h, blobs);
    let objects = extract_objects(&mask, w, h);
    let adjacency = object_adjacency(&objects, w, h);
    let n = objects.len();
    let truth = two_color(n, &adjacency).unwrap_or_else(|| vec![1; n]);

    let mut order: Vec<usize> = (0..n).collect();
    for i in (1..order.len()).rev() {
        let j = (next() as usize) % (i + 1);
        order.swap(i, j);
    }
    let mut precolored = Vec::new();
    let mut hidden = Vec::new();
    let mut validation = Vec::new();
    let mut idx = 0usize;
    while precolored.len() < precolor && idx < order.len() {
        let o = order[idx];
        precolored.push((o, truth[o]));
        idx += 1;
    }
    while hidden.len() < hide + validate && idx < order.len() {
        let o = order[idx];
        hidden.push(o);
        if validation.len() < validate {
            validation.push((o, truth[o]));
        }
        idx += 1;
    }

    ObjectTask {
        w,
        h,
        mask,
        objects,
        adjacency,
        precolored,
        hidden,
        exactly_color1: None,
        validation,
        truth,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task_with(
        objects: Vec<Vec<usize>>,
        adjacency: Vec<(usize, usize)>,
        pre: Vec<(usize, u8)>,
        val: Vec<(usize, u8)>,
        truth: Vec<u8>,
    ) -> ObjectTask {
        ObjectTask {
            w: 4,
            h: 4,
            mask: vec![true; 16],
            objects,
            adjacency,
            precolored: pre,
            hidden: Vec::new(),
            exactly_color1: None,
            validation: val,
            truth,
        }
    }

    #[test]
    fn extrai_componentes_conexos() {
        // duas linhas separadas: (0,0)-(1,0) e (3,0)
        let mut mask = vec![false; 16];
        mask[0] = true;
        mask[1] = true;
        mask[3] = true;
        let objs = extract_objects(&mask, 4, 4);
        assert_eq!(objs.len(), 2);
        assert_eq!(objs[0], vec![0, 1]);
        assert_eq!(objs[1], vec![3]);
    }

    #[test]
    fn adjacencia_diagonal_conta() {
        let objects = vec![vec![0], vec![5]]; // (0,0) e (1,1): diagonal
        assert_eq!(object_adjacency(&objects, 4, 4), vec![(0, 1)]);
    }

    fn connected(n: usize, edges: &[(usize, usize)]) -> bool {
        if n == 0 {
            return false;
        }
        let mut adj = vec![Vec::new(); n];
        for &(a, b) in edges {
            adj[a].push(b);
            adj[b].push(a);
        }
        let mut seen = vec![false; n];
        let mut stack = vec![0usize];
        seen[0] = true;
        let mut count = 0;
        while let Some(v) = stack.pop() {
            count += 1;
            for &u in &adj[v] {
                if !seen[u] {
                    seen[u] = true;
                    stack.push(u);
                }
            }
        }
        count == n
    }

    #[test]
    fn resolve_tarefa_bipartida() {
        // Grafo de objetos conexo ⇒ 1 pré-colorido fixa a 2-coloração inteira.
        let t = (0..200u64)
            .map(|s| generate_task(0x100 + s, 6, 6, 4, 1, 2, 1))
            .find(|t| connected(t.objects.len(), &t.adjacency))
            .expect("grafo conexo");
        match solve_task(&t, 20_000) {
            ObjectOutcome::Solved { colors, .. } => {
                assert_eq!(colors, t.truth, "coloração única difere da verdade");
            }
            other => panic!("esperava solução, veio {other:?}"),
        }
    }

    #[test]
    fn triangulo_e_unsat() {
        let t = task_with(
            vec![vec![0], vec![1], vec![2]],
            vec![(0, 1), (1, 2), (0, 2)],
            vec![(0, 1)],
            Vec::new(),
            vec![1, 1, 1],
        );
        assert!(matches!(
            solve_task(&t, 20_000),
            ObjectOutcome::NoCandidate { .. }
        ));
    }

    #[test]
    fn validacao_rejeita() {
        let t = task_with(
            vec![vec![0], vec![1]],
            vec![(0, 1)],
            vec![(0, 1)],
            vec![(1, 1)], // única solução tem objeto 1 = 2
            vec![1, 2],
        );
        assert!(matches!(
            solve_task(&t, 20_000),
            ObjectOutcome::ValidationFailed { .. }
        ));
    }

    #[test]
    fn sem_restricao_ambiguam() {
        let t = task_with(
            vec![vec![0], vec![1]],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec![1, 2],
        );
        assert!(matches!(
            solve_task(&t, 20_000),
            ObjectOutcome::Ambiguous { .. }
        ));
    }

    #[test]
    fn render_usa_fundo_zero() {
        let t = task_with(
            vec![vec![0], vec![5]],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec![1, 2],
        );
        let g = render(&t, &[1, 2]);
        assert_eq!(g[0], 1);
        assert_eq!(g[5], 2);
        assert_eq!(g[1], 0);
    }

    #[test]
    fn deterministico() {
        let t = generate_task(11, 5, 5, 3, 1, 1, 1);
        assert_eq!(solve_task(&t, 20_000), solve_task(&t, 20_000));
    }

    #[test]
    fn contador_exatamente_k_e_sound() {
        // 4 objetos livres, exatamente 2 com cor 1 ⇒ C(4,2) = 6 atribuições.
        let mut t = task_with(
            vec![vec![0], vec![1], vec![2], vec![3]],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec![1, 1, 1, 1],
        );
        t.exactly_color1 = Some(2);
        let (q, n) = encode_with_vars(&t);
        let mut count = 0;
        for mask in 0..16u32 {
            let mut probe = q.clone();
            for b in 0..4 {
                probe.push(unit(b, mask >> b & 1 == 1));
            }
            if Dpll::new(&probe, n, 20_000).solve().0 == Search::Sat {
                count += 1;
            }
        }
        assert_eq!(count, 6);
    }

    #[test]
    fn contador_contradiz_precoloracao() {
        let mut t = task_with(
            vec![vec![0], vec![1]],
            Vec::new(),
            vec![(0, 1)],
            Vec::new(),
            vec![1, 2],
        );
        t.exactly_color1 = Some(0);
        assert!(matches!(
            solve_task(&t, 20_000),
            ObjectOutcome::NoCandidate { .. }
        ));
    }

    #[test]
    fn contador_fecha_unicidade() {
        // 2 objetos adjacentes + exatamente 1 cor 1 + objeto 0 fixo em 1 ⇒ único.
        let mut t = task_with(
            vec![vec![0], vec![1]],
            vec![(0, 1)],
            vec![(0, 1)],
            Vec::new(),
            vec![1, 2],
        );
        t.exactly_color1 = Some(1);
        assert!(matches!(
            solve_task(&t, 20_000),
            ObjectOutcome::Solved { .. }
        ));
    }

    #[test]
    fn contador_k_fora_da_faixa_nao_panica() {
        let mut t = task_with(
            vec![vec![0], vec![1], vec![2]],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec![1, 1, 1],
        );
        t.exactly_color1 = Some(99);
        assert!(solve_task(&t, 20_000).answered());
    }

    #[test]
    fn verificador_rejeita_adjacencia_com_mesma_cor() {
        let t = task_with(
            vec![vec![0], vec![1]],
            vec![(0, 1)],
            Vec::new(),
            Vec::new(),
            vec![1, 2],
        );
        assert!(verify_objects(&t, &[1, 2]));
        assert!(!verify_objects(&t, &[1, 1]));
    }

    #[test]
    fn verificador_rejeita_contagem_errada() {
        let mut t = task_with(
            vec![vec![0], vec![1], vec![2]],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec![1, 2, 1],
        );
        t.exactly_color1 = Some(2);
        assert!(verify_objects(&t, &[1, 2, 1]));
        assert!(!verify_objects(&t, &[1, 1, 1]));
    }

    #[test]
    fn verificador_concorda_com_todas_as_solucoes() {
        for i in 0..40u64 {
            let t = generate_task(0xD00 + i, 6, 6, 4, 1, 2, 1);
            if let ObjectOutcome::Solved { colors, .. } = solve_task(&t, 20_000) {
                assert!(verify_objects(&t, &colors), "divergiu em {i}");
            }
        }
    }

    #[test]
    fn suite_aleatoria_nunca_responde_errado() {
        let mut wrong = 0;
        let mut answered = 0;
        for i in 0..40u64 {
            let t = generate_task(0x900 + i, 6, 6, 4, 1, 2, 1);
            if let ObjectOutcome::Solved { colors, .. } = solve_task(&t, 20_000) {
                answered += 1;
                if colors != t.truth {
                    wrong += 1;
                }
            }
        }
        assert_eq!(wrong, 0);
        assert!(answered > 0);
    }
}
