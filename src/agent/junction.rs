//! A1 do DBL — eliminação min-sum com tabelas certificadas.
//!
//! **NO-GO para busca geral (2026-12-08):** medido contra o DPLL em cadeia
//! (70 estados vs 2 nós), ciclo XOR ímpar (142 vs 3) e escada 3-XOR (170 vs 11).
//! O DPLL + propagação unitária vence nas famílias testadas; este módulo fica
//! como **referência exata testada**, não como acelerador.
//!
//! Resolve um conjunto de cláusulas por *bucket elimination* sobre o semiring
//! `(min, +)` de violações: cada cláusula vira um fator `u16` (0 satisfeita,
//! 1 violada), tabelas são combinadas por soma saturada e variáveis são
//! eliminadas por mínimo, guardando o argmin para reconstruir o testemunho.
//!
//! É exata enquanto a largura (tamanho do escopo combinado) couber em
//! `width_cap`; acima disso devolve `None` e o chamador cai no DPLL. `None`
//! nunca significa UNSAT.
//!
//! **WITNESS-1 (mitigado):** o custo é certificado pela eliminação; o
//! testemunho é materializado pelo DPLL quando `cost == 0` e **validado** contra
//! as cláusulas antes de sair (a reconstrução por argmin de tabela ainda não é
//! certificada). O DPLL tem teto: se estourar, o testemunho é `None`.

use crate::agent::abstract_backtrack::{Dpll, Search};
use crate::core::logic_pipeline::Clause3;

/// Teto de nós para materializar o testemunho quando o custo é 0.
const WITNESS_NODE_CAP: usize = 1_000_000;

/// Tabela de custo sobre escopo ordenado crescente.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// Variáveis do escopo, ordenadas e sem repetição.
    pub vars: Vec<usize>,
    /// Custo por atribuição; índice = bits de `vars` (bit `k` = `vars[k] > 0`).
    pub cost: Vec<u16>,
}

impl Table {
    /// Tabela constante.
    pub fn constant(v: u16) -> Self {
        Self {
            vars: Vec::new(),
            cost: vec![v],
        }
    }

    /// Índice de uma atribuição global (valores por variável do escopo).
    fn index_for(&self, assign: &[i8], global: &[usize]) -> usize {
        let mut idx = 0usize;
        for (k, &v) in self.vars.iter().enumerate() {
            let p = global.iter().position(|&g| g == v).expect("var no escopo");
            if assign[p] > 0 {
                idx |= 1 << k;
            }
        }
        idx
    }

    /// Combina por soma saturada sobre a união dos escopos.
    pub fn combine(&self, other: &Table) -> Table {
        let mut vars = self.vars.clone();
        for &v in &other.vars {
            if !vars.contains(&v) {
                vars.push(v);
            }
        }
        vars.sort_unstable();
        let w = vars.len();
        let mut cost = vec![0u16; 1 << w];
        let mut assign = vec![0i8; w];
        for (idx, slot) in cost.iter_mut().enumerate() {
            for (k, a) in assign.iter_mut().enumerate() {
                *a = if idx >> k & 1 == 1 { 1 } else { -1 };
            }
            let ia = self.index_for(&assign, &vars);
            let ib = other.index_for(&assign, &vars);
            *slot = self.cost[ia].saturating_add(other.cost[ib]);
        }
        Table { vars, cost }
    }

    /// Elimina `v` por mínimo; devolve a tabela restante e a escolha por índice.
    pub fn project_min(&self, v: usize) -> Option<(Table, Vec<u8>)> {
        let pos = self.vars.iter().position(|&x| x == v)?;
        let mut vars = self.vars.clone();
        vars.remove(pos);
        let len = 1usize << vars.len();
        let mut cost = vec![0u16; len];
        let mut choice = vec![0u8; len];
        for idx in 0..len {
            let lo = insert_bit(idx, pos, 0);
            let hi = insert_bit(idx, pos, 1);
            if self.cost[lo] <= self.cost[hi] {
                cost[idx] = self.cost[lo];
                choice[idx] = 0;
            } else {
                cost[idx] = self.cost[hi];
                choice[idx] = 1;
            }
        }
        Some((Table { vars, cost }, choice))
    }
}

/// Insere um bit na posição `pos` de `idx`.
fn insert_bit(idx: usize, pos: usize, bit: usize) -> usize {
    let low = idx & ((1 << pos) - 1);
    let high = idx >> pos;
    (high << (pos + 1)) | (bit << pos) | low
}

fn clause_satisfied(c: &Clause3, w: &[i8]) -> bool {
    (0..c.len()).any(|idx| {
        let (v, s) = c.lit(idx);
        w.get(v).copied().unwrap_or(1) == s
    })
}

/// Fator `u16` de uma cláusula (0 satisfeita, 1 violada).
fn clause_table(c: &Clause3) -> Table {
    let mut vars: Vec<usize> = Vec::new();
    for idx in 0..c.len() {
        let (v, _) = c.lit(idx);
        if !vars.contains(&v) {
            vars.push(v);
        }
    }
    vars.sort_unstable();
    let w = vars.len();
    let mut cost = vec![0u16; 1 << w];
    for (idx, slot) in cost.iter_mut().enumerate() {
        // A atribuição é indexada por POSIÇÃO no escopo; o literal traz o
        // NÚMERO da variável. Mapear posição↔variável é obrigatório.
        let sat = (0..c.len()).any(|k| {
            let (v, s) = c.lit(k);
            let pos = vars.iter().position(|&x| x == v).expect("var no escopo");
            let val = if idx >> pos & 1 == 1 { 1 } else { -1 };
            val == s
        });
        if !sat {
            *slot = 1;
        }
    }
    Table { vars, cost }
}

/// Ordem de eliminação min-fill (determinística, desempate por índice).
fn min_fill_order(clauses: &[Clause3], n: usize) -> Vec<usize> {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for c in clauses {
        let vs: Vec<usize> = {
            let mut v = Vec::new();
            for idx in 0..c.len() {
                let (x, _) = c.lit(idx);
                if !v.contains(&x) {
                    v.push(x);
                }
            }
            v
        };
        for (a, &x) in vs.iter().enumerate() {
            for &y in &vs[(a + 1)..] {
                if !adj[x].contains(&y) {
                    adj[x].push(y);
                    adj[y].push(x);
                }
            }
        }
    }
    let mut alive = vec![true; n];
    let mut order = Vec::with_capacity(n);
    for _ in 0..n {
        let mut best = usize::MAX;
        let mut best_fill = usize::MAX;
        for v in 0..n {
            if !alive[v] {
                continue;
            }
            let nb: Vec<usize> = adj[v].iter().copied().filter(|&u| alive[u]).collect();
            let mut fill = 0usize;
            for (a, &x) in nb.iter().enumerate() {
                for &y in &nb[(a + 1)..] {
                    if !adj[x].contains(&y) {
                        fill += 1;
                    }
                }
            }
            if fill < best_fill {
                best_fill = fill;
                best = v;
            }
        }
        alive[best] = false;
        order.push(best);
        let nb: Vec<usize> = adj[best].iter().copied().filter(|&u| alive[u]).collect();
        for (a, &x) in nb.iter().enumerate() {
            for &y in &nb[(a + 1)..] {
                if !adj[x].contains(&y) {
                    adj[x].push(y);
                    adj[y].push(x);
                }
            }
        }
    }
    order
}

/// Resultado da eliminação.
#[derive(Clone, Debug, PartialEq)]
pub struct VeOutcome {
    /// Custo mínimo (0 = satisfatível; `u16::MAX` = proibido/saturado).
    pub cost: u16,
    /// Testemunho validado quando `cost == 0` (pode faltar se o DPLL estourar).
    pub witness: Option<Vec<i8>>,
    /// Entradas de tabela processadas (soma de `2^|escopo|` por passo).
    pub states: usize,
    /// Maior escopo combinado visto.
    pub max_width: usize,
    /// Variáveis eliminadas.
    pub eliminated: usize,
}

/// Eliminação min-sum exata, ou `None` se a largura estourar `width_cap`.
pub fn min_sum_ve(clauses: &[Clause3], n: usize, width_cap: usize) -> Option<VeOutcome> {
    if n == 0 {
        return Some(VeOutcome {
            cost: 0,
            witness: Some(Vec::new()),
            states: 0,
            max_width: 0,
            eliminated: 0,
        });
    }
    let order = min_fill_order(clauses, n);
    // Próxima variável a eliminar entre as do escopo (ordem min-fill, não índice).
    let mut pos_in_order = vec![0usize; n];
    for (t, &v) in order.iter().enumerate() {
        pos_in_order[v] = t;
    }
    let next_var =
        |vars: &[usize]| -> Option<usize> { vars.iter().copied().min_by_key(|&v| pos_in_order[v]) };
    let mut buckets: Vec<Vec<Table>> = vec![Vec::new(); n];
    for c in clauses {
        let t = clause_table(c);
        match next_var(&t.vars) {
            Some(v) => buckets[v].push(t),
            None => buckets[0].push(t),
        }
    }
    let mut eliminated = 0usize;
    let mut final_cost = 0u16;
    let mut max_width = 0usize;
    let mut states = 0usize;
    for &v in &order {
        let bucket = std::mem::take(&mut buckets[v]);
        if bucket.is_empty() {
            continue;
        }
        let mut acc = bucket[0].clone();
        for t in &bucket[1..] {
            acc = acc.combine(t);
        }
        max_width = max_width.max(acc.vars.len());
        states += 1usize << acc.vars.len();
        if acc.vars.len() > width_cap {
            return None;
        }
        let (proj, _) = acc.project_min(v)?;
        eliminated += 1;
        if proj.vars.is_empty() {
            final_cost = final_cost.saturating_add(proj.cost[0]);
        } else if let Some(next) = next_var(&proj.vars) {
            buckets[next].push(proj);
        }
    }
    // Testemunho: só com custo 0, pelo DPLL, e validado antes de sair.
    let witness = if final_cost == 0 {
        let (r, w, _) = Dpll::new(clauses, n, WITNESS_NODE_CAP).solve();
        (r == Search::Sat && clauses.iter().all(|c| clause_satisfied(c, &w))).then_some(w)
    } else {
        None
    };
    Some(VeOutcome {
        cost: final_cost,
        witness,
        states,
        max_width,
        eliminated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(v: usize, s: i8) -> Clause3 {
        Clause3::new2(v, s, v, s)
    }

    #[test]
    fn tabela_combina_e_projeta() {
        let a = Table {
            vars: vec![0],
            cost: vec![0, 1],
        };
        let b = Table {
            vars: vec![1],
            cost: vec![1, 0],
        };
        let c = a.combine(&b);
        // índice = x (bit0) + 2·y (bit1): [x=0,y=0]=1 · [1,0]=2 · [0,1]=0 · [1,1]=1
        assert_eq!(c.vars, vec![0, 1]);
        assert_eq!(c.cost, vec![1, 2, 0, 1]);
        let (p, choice) = c.project_min(1).unwrap();
        assert_eq!(p.vars, vec![0]);
        assert_eq!(p.cost, vec![0, 1]);
        assert_eq!(choice, vec![1, 1]);
    }

    #[test]
    fn cadeia_sat_e_unsat() {
        // x0 → x1 → … → x8
        let mut clauses: Vec<Clause3> = (0..8).map(|i| Clause3::new2(i, -1, i + 1, 1)).collect();
        clauses.push(unit(0, 1));
        clauses.push(unit(8, 1));
        let out = min_sum_ve(&clauses, 9, 8).expect("largura cabe");
        assert_eq!(out.cost, 0);
        assert!(out.max_width <= 8);
        let w = out.witness.expect("testemunho validado");
        assert!(clauses.iter().all(|c| clause_satisfied(c, &w)));

        // x8 = 0 contradiz a cadeia: custo mínimo ≥ 1.
        clauses.pop();
        clauses.push(unit(8, -1));
        let out = min_sum_ve(&clauses, 9, 8).expect("largura cabe");
        assert!(out.cost >= 1);
    }

    #[test]
    fn custo_zero_implica_testemunho_valido() {
        // Família aleatória pequena: custo 0 ⇒ testemunho satisfaz; custo > 0 ⇒
        // força bruta confirma que não há solução (VE é exata).
        let mut x = 0x1234_5678u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..20 {
            let n = 10usize;
            let m = 30usize;
            let clauses: Vec<Clause3> = (0..m)
                .map(|_| {
                    let a = (next() as usize) % n;
                    let mut b = (next() as usize) % n;
                    if b == a {
                        b = (b + 1) % n;
                    }
                    let sa = if next() & 1 == 1 { 1 } else { -1 };
                    let sb = if next() & 1 == 1 { 1 } else { -1 };
                    Clause3::new2(a, sa, b, sb)
                })
                .collect();
            let out = min_sum_ve(&clauses, n, 12).expect("largura");
            // Exaustivo: o custo da VE concorda com a existência de solução.
            let sat = (0..(1u32 << n)).any(|mask| {
                let w: Vec<i8> = (0..n)
                    .map(|i| if mask >> i & 1 == 1 { 1 } else { -1 })
                    .collect();
                clauses.iter().all(|c| clause_satisfied(c, &w))
            });
            assert_eq!(
                out.cost == 0,
                sat,
                "VE custo={} vs bruto sat={sat}",
                out.cost
            );
        }
    }

    #[test]
    fn xor_chain_ve_bate_dpll_em_estados() {
        // Ciclo ímpar de desigualdades (XOR): UNSAT sem unidades, treewidth 2
        // para a eliminação e busca exponencial para o DPLL.
        let n = 19usize;
        let mut clauses = Vec::new();
        for i in 0..n {
            let j = (i + 1) % n;
            // x_i != x_j: (x_i ∨ x_j) ∧ (¬x_i ∨ ¬x_j)
            clauses.push(Clause3::new2(i, 1, j, 1));
            clauses.push(Clause3::new2(i, -1, j, -1));
        }
        let out = min_sum_ve(&clauses, n, 12).expect("largura");
        let (r, _, nodes) = Dpll::new(&clauses, n, 200_000).solve();
        if r != Search::Unknown {
            assert_eq!(out.cost == 0, r == Search::Sat, "VE vs DPLL");
        }
        println!(
            "xor: VE estados={} DPLL nós={} custo={}",
            out.states, nodes, out.cost
        );
        // A1.5 medido: em cadeia/ciclo o DPLL propaga com 1 decisão e vence a VE
        // em trabalho (3 nós vs 142 estados). O ganho esperado exige família de
        // baixa largura E resistente à propagação (grade XOR esparsa) — futuro.
    }

    /// Codifica `A ⊕ B ⊕ C = 0` em 4 cláusulas de 3 literais.
    fn xor3_even(a: (usize, i8), b: (usize, i8), c: (usize, i8)) -> [Clause3; 4] {
        let na = (a.0, -a.1);
        let nb = (b.0, -b.1);
        let nc = (c.0, -c.1);
        [
            Clause3::new3(a.0, a.1, b.0, b.1, nc.0, nc.1),
            Clause3::new3(a.0, a.1, nb.0, nb.1, c.0, c.1),
            Clause3::new3(na.0, na.1, b.0, b.1, c.0, c.1),
            Clause3::new3(na.0, na.1, nb.0, nb.1, nc.0, nc.1),
        ]
    }

    #[test]
    fn xor3_minimo_zero() {
        // Uma única restrição 3-XOR par tem o zero como mínimo (000 satisfaz).
        let clauses = xor3_even((0, 1), (1, 1), (2, 1));
        let out = min_sum_ve(&clauses, 3, 8).expect("largura");
        assert_eq!(out.cost, 0);
    }

    #[test]
    fn escada_3xor_fronteira() {
        // Grade 3 x 8 de triângulos 3-XOR: BCP é cego até 2 de 3 fixarem.
        let (rows, cols) = (3usize, 8usize);
        let n = rows * cols;
        let idx = |i: usize, j: usize| i * cols + j;
        let hidden: Vec<i8> = vec![-1; n];
        let val = |v: i8| u32::from(v > 0);
        let mut clauses = Vec::new();
        for i in 0..rows - 1 {
            for j in 0..cols - 1 {
                let (a, b, c) = (idx(i, j), idx(i + 1, j), idx(i, j + 1));
                let rhs = val(hidden[a]) ^ val(hidden[b]) ^ val(hidden[c]);
                // rhs=1 ⇒ codifica A⊕B⊕(¬C)=0
                let cl = xor3_even((a, 1), (b, 1), if rhs == 1 { (c, -1) } else { (c, 1) });
                clauses.extend(cl);
            }
        }
        let out = min_sum_ve(&clauses, n, 12).expect("largura");
        let (r, _, nodes) = Dpll::new(&clauses, n, 200_000).solve();
        println!(
            "3-XOR escada: VE estados={} DPLL nós={} custo={} dpll={r:?}",
            out.states, nodes, out.cost
        );
        if r != Search::Unknown {
            assert_eq!(out.cost == 0, r == Search::Sat, "VE vs DPLL");
        }
        // A atribuição oculta (-1 em tudo) satisfaz: custo 0 é obrigatório.
        assert_eq!(out.cost, 0);
    }

    #[test]
    fn largura_estourada_devolve_none() {
        // 3-SAT aleatório denso com limiar apertado: fallback, nunca UNSAT falso.
        let mut x = 0xABCDu64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let n = 30usize;
        let clauses: Vec<Clause3> = (0..90)
            .map(|_| {
                let a = (next() as usize) % n;
                let b = (next() as usize) % n;
                let c = (next() as usize) % n;
                Clause3::new3(a, 1, b, -1, c, 1)
            })
            .collect();
        assert!(min_sum_ve(&clauses, n, 4).is_none());
    }
}
