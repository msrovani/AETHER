//! P3: library learning sobre **e-graphs** (fatia mínima de E-Stitch), T2.
//!
//! O ponto que a linha sintática não vê: duas expressões equivalentes por
//! reescrita são **a mesma classe**. A biblioteca é escolhida por ganho MDL
//! `(tamanho − 1) · usos − tamanho` sobre as classes extraídas, e a comparação
//! contra o hashcons sem saturação é o gate.
//!
//! Fragmento: `Atom(u16)` (0 = zero, 1 = um, 2 = dois), `Add`, `Mul`, `Neg`.
//! Regras: identidades (`x+0`, `x·1`), comutatividade, `x+x → 2·x` e
//! `¬¬x → x`. A saturação é capada; extração por custo mínimo.

use std::collections::{HashMap, HashSet};

/// Operador do fragmento.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    /// Átomo: `0` = zero, `1` = um, `2` = dois; os demais são variáveis.
    Atom(u16),
    /// Soma.
    Add,
    /// Produto.
    Mul,
    /// Negação.
    Neg,
}

/// E-nó: operador + filhos (ids de classe).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ENode {
    /// Operador.
    pub op: Op,
    /// Ids dos filhos.
    pub kids: Vec<usize>,
}

/// Expressão extraída.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    /// Átomo (`0`/`1`/`2` são constantes).
    Atom(u16),
    /// Soma.
    Add(Box<Expr>, Box<Expr>),
    /// Produto.
    Mul(Box<Expr>, Box<Expr>),
    /// Negação.
    Neg(Box<Expr>),
}

impl Expr {
    /// Avalia; `var` resolve os átomos que não são as constantes 0/1/2.
    pub fn eval(&self, var: &dyn Fn(u16) -> i64) -> i64 {
        match self {
            Self::Atom(0) => 0,
            Self::Atom(1) => 1,
            Self::Atom(2) => 2,
            Self::Atom(v) => var(*v),
            Self::Add(a, b) => a.eval(var) + b.eval(var),
            Self::Mul(a, b) => a.eval(var) * b.eval(var),
            Self::Neg(a) => -a.eval(var),
        }
    }
}

fn root_of(parent: &[usize], mut id: usize) -> usize {
    while parent[id] != id {
        id = parent[id];
    }
    id
}

/// E-graph com union-find, hashcons e rebuild por reconstrução determinística.
#[derive(Clone, Debug, Default)]
pub struct EGraph {
    parent: Vec<usize>,
    rank: Vec<u8>,
    nodes: Vec<Vec<ENode>>,
    hashcons: HashMap<ENode, usize>,
}

impl EGraph {
    /// Grafo vazio.
    pub fn new() -> Self {
        Self::default()
    }

    /// Raiz da classe (com compressão de caminho).
    pub fn find(&mut self, id: usize) -> usize {
        let root = root_of(&self.parent, id);
        let mut cur = id;
        while self.parent[cur] != cur {
            let next = self.parent[cur];
            self.parent[cur] = root;
            cur = next;
        }
        root
    }

    /// Insere um e-nó (canonicaliza os filhos) e devolve a classe.
    pub fn add(&mut self, op: Op, kids: &[usize]) -> usize {
        let mut canon = Vec::with_capacity(kids.len());
        for k in kids {
            canon.push(self.find(*k));
        }
        let node = ENode { op, kids: canon };
        if let Some(&id) = self.hashcons.get(&node) {
            return id;
        }
        let id = self.parent.len();
        self.parent.push(id);
        self.rank.push(0);
        self.nodes.push(vec![node.clone()]);
        self.hashcons.insert(node, id);
        id
    }

    /// Insere uma expressão recursivamente.
    pub fn add_expr(&mut self, expr: &Expr) -> usize {
        match expr {
            Expr::Atom(v) => self.add(Op::Atom(*v), &[]),
            Expr::Neg(a) => {
                let k = self.add_expr(a);
                self.add(Op::Neg, &[k])
            }
            Expr::Add(a, b) => {
                let (ka, kb) = (self.add_expr(a), self.add_expr(b));
                self.add(Op::Add, &[ka, kb])
            }
            Expr::Mul(a, b) => {
                let (ka, kb) = (self.add_expr(a), self.add_expr(b));
                self.add(Op::Mul, &[ka, kb])
            }
        }
    }

    /// Une duas classes; `true` se mudou algo. Determinístico: empate pelo
    /// menor id.
    pub fn union(&mut self, a: usize, b: usize) -> bool {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra == rb {
            return false;
        }
        let (win, lose) = if self.rank[ra] == self.rank[rb] {
            (ra.min(rb), ra.max(rb))
        } else if self.rank[ra] > self.rank[rb] {
            (ra, rb)
        } else {
            (rb, ra)
        };
        self.parent[lose] = win;
        if self.rank[win] == self.rank[lose] {
            self.rank[win] = self.rank[win].saturating_add(1);
        }
        let moved = std::mem::take(&mut self.nodes[lose]);
        self.nodes[win].extend(moved);
        true
    }

    /// Reconstrói o hashcons e funde duplicatas. Ids de raiz antigos são
    /// preservados quando possível (empate pelo menor id).
    pub fn rebuild(&mut self) {
        let n = self.parent.len();
        let old = std::mem::take(&mut self.nodes);
        let old_parent = self.parent.clone();
        self.parent = (0..n).collect();
        self.rank = vec![0; n];
        self.hashcons.clear();
        self.nodes = vec![Vec::new(); n];
        for c in 0..n {
            if root_of(&old_parent, c) != c {
                continue;
            }
            for node in &old[c] {
                let mut kids = Vec::with_capacity(node.kids.len());
                for k in &node.kids {
                    kids.push(root_of(&old_parent, *k));
                }
                let id = self.add(node.op, &kids);
                self.union(c, id);
            }
        }
        // Preserva as equivalências antigas: quem deixou de ser raiz aponta
        // para a raiz atual da sua classe.
        for c in 0..n {
            let r = root_of(&old_parent, c);
            if r != c {
                let root = self.find(r);
                self.parent[c] = root;
            }
        }
    }

    /// Classes não vazias.
    pub fn class_count(&self) -> usize {
        (0..self.parent.len())
            .filter(|c| self.parent[*c] == *c && !self.nodes[*c].is_empty())
            .count()
    }

    fn atom_class(&mut self, v: u16) -> Option<usize> {
        for c in 0..self.parent.len() {
            if self.find(c) == c && self.nodes[c].iter().any(|e| e.op == Op::Atom(v)) {
                return Some(c);
            }
        }
        None
    }

    /// Aplica uma regra a um e-nó e devolve a classe destino.
    fn rewrite(&mut self, node: &ENode) -> Option<usize> {
        match node.op {
            Op::Atom(_) => None,
            Op::Neg => {
                let k = self.find(node.kids[0]);
                let inner = self.nodes[k]
                    .iter()
                    .find(|e| e.op == Op::Neg)
                    .map(|e| e.kids[0])?;
                Some(inner)
            }
            Op::Add | Op::Mul => {
                let (a, b) = (node.kids[0], node.kids[1]);
                let zero = self.atom_class(0);
                let one = self.atom_class(1);
                match node.op {
                    Op::Add => {
                        if Some(a) == zero {
                            return Some(b);
                        }
                        if Some(b) == zero {
                            return Some(a);
                        }
                        if a == b {
                            let two = self.add(Op::Atom(2), &[]);
                            return Some(self.add(Op::Mul, &[two, a]));
                        }
                        if a > b {
                            return Some(self.add(Op::Add, &[b, a]));
                        }
                    }
                    Op::Mul => {
                        if Some(a) == one {
                            return Some(b);
                        }
                        if Some(b) == one {
                            return Some(a);
                        }
                        if a > b {
                            return Some(self.add(Op::Mul, &[b, a]));
                        }
                    }
                    _ => {}
                }
                None
            }
        }
    }

    /// Satura com as regras do fragmento; devolve as uniões feitas.
    pub fn saturate(&mut self, max_steps: usize) -> usize {
        let mut steps = 0usize;
        loop {
            self.rebuild();
            let mut changed = false;
            let classes: Vec<usize> = (0..self.parent.len())
                .filter(|c| self.parent[*c] == *c && !self.nodes[*c].is_empty())
                .collect();
            for c in classes {
                let list = self.nodes[c].clone();
                for node in list {
                    if steps >= max_steps {
                        return steps;
                    }
                    if let Some(dst) = self.rewrite(&node) {
                        if self.union(c, dst) {
                            changed = true;
                            steps += 1;
                        }
                    }
                }
            }
            if !changed || steps >= max_steps {
                return steps;
            }
        }
    }

    /// Extrai a expressão de custo mínimo de uma classe.
    pub fn extract(&mut self, id: usize) -> (usize, Expr) {
        self.rebuild();
        let n = self.parent.len();
        let mut cost = vec![usize::MAX; n];
        for c in 0..n {
            if self.parent[c] == c && self.nodes[c].iter().any(|e| e.kids.is_empty()) {
                cost[c] = 1;
            }
        }
        loop {
            let mut changed = false;
            for c in 0..n {
                if self.parent[c] != c {
                    continue;
                }
                for node in &self.nodes[c] {
                    let kids: Option<usize> = node
                        .kids
                        .iter()
                        .try_fold(0usize, |acc, k| cost[*k].checked_add(acc));
                    let Some(kids) = kids else { continue };
                    let cand = kids + 1;
                    if cand < cost[c] {
                        cost[c] = cand;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let root = self.find(id);
        (cost[root], self.build(root, &cost, 0))
    }

    fn build(&self, c: usize, cost: &[usize], depth: usize) -> Expr {
        assert!(depth < 64, "extracao ciclica");
        let best = self.nodes[c]
            .iter()
            .filter_map(|node| {
                let kids: Option<usize> = node
                    .kids
                    .iter()
                    .try_fold(0usize, |acc, k| cost[*k].checked_add(acc));
                kids.map(|k| (k + 1, node))
            })
            .min_by_key(|(total, _)| *total)
            .map(|(_, node)| node)
            .expect("classe sem no extraivel");
        match best.op {
            Op::Atom(v) => Expr::Atom(v),
            Op::Neg => Expr::Neg(Box::new(self.build(best.kids[0], cost, depth + 1))),
            Op::Add => Expr::Add(
                Box::new(self.build(best.kids[0], cost, depth + 1)),
                Box::new(self.build(best.kids[1], cost, depth + 1)),
            ),
            Op::Mul => Expr::Mul(
                Box::new(self.build(best.kids[0], cost, depth + 1)),
                Box::new(self.build(best.kids[1], cost, depth + 1)),
            ),
        }
    }

    fn visit(&mut self, c: usize, seen: &mut HashSet<usize>, uses: &mut HashMap<usize, usize>) {
        let root = self.find(c);
        if !seen.insert(root) {
            return;
        }
        *uses.entry(root).or_insert(0) += 1;
        for node in self.nodes[root].clone() {
            for k in node.kids {
                self.visit(k, seen, uses);
            }
        }
    }

    /// Abstrações com ganho MDL positivo: `(classe, usos, ganho, tamanho)`.
    ///
    /// Ganho = `(tamanho − 1) · usos − tamanho`: a macro substitui `tamanho`
    /// nós por 1 a cada uso e ela própria custa `tamanho`.
    pub fn abstractions(&mut self, roots: &[usize]) -> Vec<(usize, usize, f64, usize)> {
        self.rebuild();
        let mut uses: HashMap<usize, usize> = HashMap::new();
        for &r in roots {
            let mut seen = HashSet::new();
            self.visit(r, &mut seen, &mut uses);
        }
        let mut out = Vec::new();
        for (&c, &u) in &uses {
            if u < 2 {
                continue;
            }
            let (size, _) = self.extract(c);
            let gain = (size as f64 - 1.0) * u as f64 - size as f64;
            if gain > 0.0 {
                out.push((c, u, gain, size));
            }
        }
        out.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn var(v: u16) -> Expr {
        Expr::Atom(v)
    }

    fn add(a: Expr, b: Expr) -> Expr {
        Expr::Add(Box::new(a), Box::new(b))
    }

    #[test]
    fn comutatividade_une_e_extrai() {
        let mut g = EGraph::new();
        let a = g.add_expr(&add(var(7), var(9)));
        let b = g.add_expr(&add(var(9), var(7)));
        assert_ne!(
            g.find(a),
            g.find(b),
            "antes da saturação são classes distintas"
        );
        let steps = g.saturate(100);
        assert!(steps >= 1);
        assert_eq!(g.find(a), g.find(b), "comutatividade uniu as classes");
        let (cost, expr) = g.extract(a);
        assert!(cost >= 3);
        let assign = |v: u16| i64::from(v);
        assert_eq!(expr.eval(&assign), add(var(7), var(9)).eval(&assign));
    }

    #[test]
    fn satura_identidade_e_dupla_negacao() {
        let mut g = EGraph::new();
        let zero = g.add(Op::Atom(0), &[]);
        let x = g.add_expr(&var(5));
        let e = g.add(Op::Add, &[x, zero]);
        let inner = g.add(Op::Neg, &[x]);
        let nn = g.add(Op::Neg, &[inner]);
        g.saturate(100);
        assert_eq!(g.find(e), g.find(x), "x + 0 = x");
        assert_eq!(g.find(nn), g.find(x), "¬¬x = x");
    }

    #[test]
    fn saturacao_respeita_o_teto() {
        let mut g = EGraph::new();
        for i in 0..20u16 {
            g.add_expr(&add(var(i), var(i + 1)));
            g.add_expr(&add(var(i + 1), var(i)));
        }
        assert!(g.saturate(3) <= 3);
    }

    #[test]
    fn biblioteca_mdl_so_no_egraph() {
        // Corpus com pares comutados: a linha sintática vê 2 padrões distintos
        // por par; o e-graph vê 1.
        let pairs: Vec<(u16, u16)> = (0..10).map(|i| (10 + i, 30 + i)).collect();
        let build = |g: &mut EGraph, saturate: bool| -> Vec<usize> {
            let roots: Vec<usize> = pairs
                .iter()
                .flat_map(|&(a, b)| {
                    [
                        g.add_expr(&add(var(a), var(b))),
                        g.add_expr(&add(var(b), var(a))),
                    ]
                })
                .collect();
            if saturate {
                g.saturate(10_000);
            }
            roots
        };
        let mut syn = EGraph::new();
        let syn_roots = build(&mut syn, false);
        let syn_best = syn
            .abstractions(&syn_roots)
            .first()
            .map(|r| r.2)
            .unwrap_or(0.0);
        let mut eg = EGraph::new();
        let eg_roots = build(&mut eg, true);
        let eg_best = eg
            .abstractions(&eg_roots)
            .first()
            .map(|r| r.2)
            .unwrap_or(0.0);
        assert_eq!(syn_best, 0.0, "sintático não comprime: {syn_best}");
        assert!(eg_best > 0.0, "e-graph comprime: {eg_best}");
        assert!(eg.class_count() < syn.class_count());
    }

    #[test]
    fn held_out_tambem_funde() {
        let mut g = EGraph::new();
        g.add_expr(&add(var(1), var(2)));
        g.add_expr(&add(var(2), var(1)));
        g.saturate(1_000);
        // Par novo, nunca visto no corpus.
        let a = g.add_expr(&add(var(8), var(9)));
        let b = g.add_expr(&add(var(9), var(8)));
        g.saturate(1_000);
        assert_eq!(g.find(a), g.find(b));
    }
}
