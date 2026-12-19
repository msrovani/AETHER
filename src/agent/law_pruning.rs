//! Leis que podam a busca (v0) — restrição implicada, verificada por instância.
//!
//! Desenho escolhido entre quatro (ver `docs/ABSTRACAO_CERTIFICADA.md`):
//! uma **lei** é uma restrição que a instância implica. Ela só entra na busca
//! depois de provar `F ∧ ¬lei` UNSAT (poda sound) e só é durável se comprimir:
//! [`LawCandidate::accept`] exige `held_out_err < 0,04` e MDL duas partes.
//!
//! Descoberta: *failed literal probing* (o mesmo mecanismo do presolve) agrega
//! literais forçados entre instâncias de uma família. Nada de gradiente.

use crate::agent::abstract_backtrack::{satisfies, Dpll, LinearInvariant, Search};
// `Search` é usado na contagem de resolvidas do currículo.
use crate::core::law_acceptance::LawCandidate;
use crate::core::logic_pipeline::Clause3;

/// Suporte mínimo (fração das instâncias de treino) para uma lei sobreviver.
///
/// Decidido em `docs/ADR_E2_SUPPORT_FLOOR.md`: o piso é um botão de
/// compressão/precisão, não de soundness (a poda é verificada por instância).
/// O valor conservador de 0,9 continua em [`LAW_SUPPORT_MIN_CONSERVATIVE`].
pub const LAW_SUPPORT_MIN: f64 = 0.5;

/// Piso conservador: só leis com suporte quase unânime.
pub const LAW_SUPPORT_MIN_CONSERVATIVE: f64 = 0.9;

/// Teto de nós por checagem de lei.
pub const LAW_NODE_CAP: usize = 20_000;

fn unit(v: usize, s: i8) -> Clause3 {
    Clause3::new2(v, s, v, s)
}

/// Uma lei unitária: `v = sign`, sustentada por `support` instâncias.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LawStat {
    /// Variável.
    pub var: usize,
    /// Sinal.
    pub sign: i8,
    /// Instâncias de treino que a forçaram.
    pub support: u32,
}

impl LawStat {
    /// A cláusula unitária correspondente.
    pub fn unit(&self) -> Clause3 {
        unit(self.var, self.sign)
    }
}

/// Biblioteca de leis aprendidas.
#[derive(Clone, Debug, Default)]
pub struct LawLibrary {
    laws: Vec<LawStat>,
}

impl LawLibrary {
    /// Biblioteca vazia.
    pub fn new() -> Self {
        Self::default()
    }

    /// Leis correntes.
    pub fn laws(&self) -> &[LawStat] {
        &self.laws
    }

    /// Biblioteca a partir de estatísticas prontas (ex.: controle yoked).
    pub fn from_stats(laws: Vec<LawStat>) -> Self {
        Self { laws }
    }

    /// Número de leis.
    pub fn len(&self) -> usize {
        self.laws.len()
    }

    /// Vazia?
    pub fn is_empty(&self) -> bool {
        self.laws.is_empty()
    }

    fn add(&mut self, var: usize, sign: i8) {
        if let Some(l) = self
            .laws
            .iter_mut()
            .find(|l| l.var == var && l.sign == sign)
        {
            l.support += 1;
        } else {
            self.laws.push(LawStat {
                var,
                sign,
                support: 1,
            });
        }
    }
}

/// Custo da descoberta de leis numa instância (*failed literal probing*).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObserveCost {
    /// Sondas DPLL executadas (duas por variável).
    pub probes: usize,
    /// Nós de DPLL gastos nas sondas.
    pub nodes: usize,
    /// Literais forçados aceitos na biblioteca.
    pub discovered: usize,
}

/// Custo da verificação de uma biblioteca numa instância.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VerifyCost {
    /// Leis candidatas testadas.
    pub checks: usize,
    /// Nós de DPLL gastos nas checagens.
    pub nodes: usize,
    /// Leis confirmadas (`F ∧ ¬lei` UNSAT).
    pub verified: usize,
}

impl LawLibrary {
    /// Descobre literais forçados na instância (failed literal probing).
    ///
    /// Sound: se `F ∧ (v=s)` é UNSAT, então `F ⇒ v=¬s`.
    pub fn observe(&mut self, clauses: &[Clause3], n: usize, node_cap: usize) {
        self.observe_counted(clauses, n, node_cap);
    }

    /// Como [`LawLibrary::observe`], devolvendo o custo em sondas e nós.
    pub fn observe_counted(
        &mut self,
        clauses: &[Clause3],
        n: usize,
        node_cap: usize,
    ) -> ObserveCost {
        let mut cost = ObserveCost::default();
        for v in 0..n {
            let mut forced: Option<i8> = None;
            let mut both = false;
            for s in [1i8, -1i8] {
                let mut probe = clauses.to_vec();
                probe.push(unit(v, s));
                let (r, _, nodes) = Dpll::new(&probe, n, node_cap).solve();
                cost.probes += 1;
                cost.nodes += nodes;
                if r == Search::Unsat {
                    if forced.is_some() {
                        both = true;
                    } else {
                        forced = Some(-s);
                    }
                }
            }
            // `both` = a instância é UNSAT: não agrega evidência.
            if let Some(s) = forced {
                if !both {
                    self.add(v, s);
                    cost.discovered += 1;
                }
            }
        }
        cost
    }

    /// Mantém só leis com suporte ≥ `frac` das `instances` observadas.
    pub fn retain_supported(&mut self, instances: u32, frac: f64) {
        let min = (instances as f64 * frac).ceil() as u32;
        self.laws.retain(|l| l.support >= min);
    }

    /// Leis **verificadas nesta instância** (`F ∧ ¬lei` UNSAT), prontas para
    /// acrescentar à busca.
    pub fn verified_on(&self, clauses: &[Clause3], n: usize, node_cap: usize) -> Vec<Clause3> {
        self.verified_on_counted(clauses, n, node_cap).0
    }

    /// Como [`LawLibrary::verified_on`], devolvendo o custo em checagens e nós.
    pub fn verified_on_counted(
        &self,
        clauses: &[Clause3],
        n: usize,
        node_cap: usize,
    ) -> (Vec<Clause3>, VerifyCost) {
        let mut out = Vec::new();
        let mut cost = VerifyCost::default();
        for l in &self.laws {
            let mut probe = clauses.to_vec();
            probe.push(unit(l.var, -l.sign));
            let (r, _, nodes) = Dpll::new(&probe, n, node_cap).solve();
            cost.checks += 1;
            cost.nodes += nodes;
            if r == Search::Unsat {
                out.push(l.unit());
                cost.verified += 1;
            }
        }
        (out, cost)
    }
}

/// Resolve `clauses` com o DPLL interno e devolve `(resultado, nós)`.
///
/// `None` = orçamento estourado (`nós == node_cap + 1`): o chamador distingue
/// por `nodes <= node_cap`, nunca tratando `None` como UNSAT.
pub fn search_nodes(clauses: &[Clause3], n: usize, node_cap: usize) -> (Option<bool>, usize) {
    let (r, _, nodes) = Dpll::new(clauses, n, node_cap).solve();
    let out = match r {
        Search::Sat => Some(true),
        Search::Unsat => Some(false),
        Search::Unknown => None,
    };
    (out, nodes)
}

/// Próxima combinação lexicográfica de `idx` (tamanho fixo) sobre `0..n`.
fn next_combo(idx: &mut [usize], n: usize) -> bool {
    let k = idx.len();
    for i in (0..k).rev() {
        if idx[i] + 1 < n - (k - 1 - i) {
            idx[i] += 1;
            for j in (i + 1)..k {
                idx[j] = idx[j - 1] + 1;
            }
            return true;
        }
    }
    false
}

/// Descobre invariantes de **soma** (`Σ x_i = rhs`, coeficientes +1) que valem
/// em todos os testemunhos. É evidência, não prova: [`invariant_verified_on`]
/// decide antes de podar.
pub fn discover_invariants(witnesses: &[Vec<i8>], max_terms: usize) -> Vec<LinearInvariant> {
    let mut out: Vec<LinearInvariant> = Vec::new();
    let Some(first) = witnesses.first() else {
        return out;
    };
    let n = witnesses.iter().map(|w| w.len()).max().unwrap_or(0);
    let bit = |w: &[i8], v: usize| i64::from(w.get(v).copied().unwrap_or(1) > 0);
    for k in 2..=max_terms.max(2) {
        if k > n {
            break;
        }
        let mut idx: Vec<usize> = (0..k).collect();
        loop {
            let rhs: i64 = idx.iter().map(|&v| bit(first, v)).sum();
            if witnesses
                .iter()
                .all(|w| idx.iter().map(|&v| bit(w, v)).sum::<i64>() == rhs)
            {
                let inv = LinearInvariant {
                    terms: idx.iter().map(|&v| (v, 1)).collect(),
                    rhs,
                };
                if !out.contains(&inv) {
                    out.push(inv);
                }
            }
            if !next_combo(&mut idx, n) {
                break;
            }
        }
    }
    out
}

/// Prova que `F ⇒ inv` enumerando as atribuições das variáveis do invariante
/// que o violam e exigindo `F ∧ atribuição` UNSAT para cada uma.
pub fn invariant_verified_on(
    inv: &LinearInvariant,
    clauses: &[Clause3],
    n: usize,
    node_cap: usize,
) -> bool {
    invariant_verified_on_counted(inv, clauses, n, node_cap).0
}

/// Como [`invariant_verified_on`], devolvendo também os nós de DPLL gastos.
pub fn invariant_verified_on_counted(
    inv: &LinearInvariant,
    clauses: &[Clause3],
    n: usize,
    node_cap: usize,
) -> (bool, usize) {
    let k = inv.terms.len();
    let mut nodes = 0usize;
    for bits in 0..(1u32 << k) {
        let mut val = 0i64;
        for (j, &(_, c)) in inv.terms.iter().enumerate() {
            if bits >> j & 1 == 1 {
                val += c;
            }
        }
        if val == inv.rhs {
            continue;
        }
        let mut probe = clauses.to_vec();
        for (j, &(v, _)) in inv.terms.iter().enumerate() {
            let s = if bits >> j & 1 == 1 { 1 } else { -1 };
            probe.push(unit(v, s));
        }
        let (r, _, used) = Dpll::new(&probe, n, node_cap).solve();
        nodes += used;
        if r != Search::Unsat {
            return (false, nodes);
        }
    }
    (true, nodes)
}

/// Ganho de poda por invariantes lineares.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InvariantReport {
    /// Resolvidas sem invariantes.
    pub solved_before: usize,
    /// Resolvidas com invariantes verificados.
    pub solved_after: usize,
    /// Nós sem invariantes.
    pub nodes_before: usize,
    /// Nós com invariantes.
    pub nodes_after: usize,
    /// Invariantes descobertos nos testemunhos.
    pub discovered: usize,
    /// Aplicações verificadas no total.
    pub verified: usize,
    /// Respostas inconsistentes (tem de ser 0).
    pub unsound: usize,
}

/// Aprende invariantes em `train` instâncias e mede nas demais.
pub fn measure_invariants(
    instances: &[Vec<Clause3>],
    n: usize,
    train: usize,
    node_cap: usize,
    max_terms: usize,
) -> InvariantReport {
    assert!(train < instances.len(), "precisa de treino e held-out");
    let mut witnesses = Vec::new();
    for q in &instances[..train] {
        let (r, w, _) = Dpll::new(q, n, node_cap).solve();
        if r == Search::Sat {
            witnesses.push(w);
        }
    }
    let discovered = discover_invariants(&witnesses, max_terms);
    let mut rep = InvariantReport {
        discovered: discovered.len(),
        ..Default::default()
    };
    for q in &instances[train..] {
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.nodes_before += n0;
        rep.solved_before += usize::from(r0 == Search::Sat);

        let verified: Vec<LinearInvariant> = discovered
            .iter()
            .filter(|inv| invariant_verified_on(inv, q, n, node_cap))
            .cloned()
            .collect();
        rep.verified += verified.len();
        let (r1, w1, n1) = Dpll::new(q, n, node_cap).with_invariants(&verified).solve();
        rep.nodes_after += n1;
        rep.solved_after += usize::from(r1 == Search::Sat);

        if r1 == Search::Sat && !satisfies(q, &w1) {
            rep.unsound += 1;
        }
        if (r0 == Search::Sat && r1 == Search::Unsat) || (r0 == Search::Unsat && r1 == Search::Sat)
        {
            rep.unsound += 1;
        }
    }
    rep
}

/// Braço de uma medição de invariantes lineares.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvariantArm {
    /// Nós de busca por instância held-out.
    pub search: Vec<usize>,
    /// Nós gastos verificando os invariantes, por instância.
    pub verify: Vec<usize>,
    /// Invariantes testados.
    pub checks: usize,
    /// Invariantes confirmados.
    pub verified: usize,
    /// Instâncias resolvidas (SAT).
    pub solved: usize,
    /// Respostas inconsistentes (tem de ser 0).
    pub unsound: usize,
}

impl InvariantArm {
    /// Soma dos nós de busca.
    pub fn search_total(&self) -> usize {
        self.search.iter().sum()
    }

    /// Soma dos nós de verificação.
    pub fn verify_total(&self) -> usize {
        self.verify.iter().sum()
    }

    /// Busca + verificação.
    pub fn total(&self) -> usize {
        self.search_total() + self.verify_total()
    }
}

/// Quatro braços sobre a mesma família held-out: plano, biblioteca durável,
/// yoked (mesmo tamanho, variáveis permutadas) e fresh (descoberta na hora).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvariantArms {
    /// DPLL direto.
    pub plain: InvariantArm,
    /// Invariantes aprendidos no treino.
    pub library: InvariantArm,
    /// Mesmo número de invariantes, variáveis permutadas.
    pub yoked: InvariantArm,
    /// Invariantes descobertos no testemunho da própria instância.
    pub fresh: InvariantArm,
    /// Invariantes descobertos no treino.
    pub library_size: usize,
}

impl InvariantArms {
    /// `(plano, biblioteca, yoked, fresh)` de nós de busca.
    pub fn search_totals(&self) -> (usize, usize, usize, usize) {
        (
            self.plain.search_total(),
            self.library.search_total(),
            self.yoked.search_total(),
            self.fresh.search_total(),
        )
    }

    /// `(plano, biblioteca, yoked, fresh)` de busca + verificação.
    pub fn totals(&self) -> (usize, usize, usize, usize) {
        (
            self.plain.total(),
            self.library.total(),
            self.yoked.total(),
            self.fresh.total(),
        )
    }

    /// A biblioteca é estritamente melhor que plano, yoked e fresh na busca.
    pub fn go(&self) -> bool {
        let (p, l, y, f) = self.search_totals();
        l < p && l < y && l < f
    }

    /// A biblioteca é estritamente mais barata (busca + verificação) que
    /// yoked e fresh.
    pub fn total_go(&self) -> bool {
        let (_, l, y, f) = self.totals();
        l < y && l < f
    }
}

fn measure_invariant_arm(
    arm: &mut InvariantArm,
    invs: &[LinearInvariant],
    q: &[Clause3],
    n: usize,
    node_cap: usize,
    plain: Search,
) {
    let mut verified = Vec::new();
    let mut verify_nodes = 0usize;
    for inv in invs {
        let (ok, nodes) = invariant_verified_on_counted(inv, q, n, node_cap);
        verify_nodes += nodes;
        arm.checks += 1;
        if ok {
            verified.push(inv.clone());
            arm.verified += 1;
        }
    }
    let (r1, w1, n1) = Dpll::new(q, n, node_cap).with_invariants(&verified).solve();
    arm.search.push(n1);
    arm.verify.push(verify_nodes);
    arm.solved += usize::from(r1 == Search::Sat);
    if r1 == Search::Sat && !satisfies(q, &w1) {
        arm.unsound += 1;
    }
    if (plain == Search::Sat && r1 == Search::Unsat)
        || (plain == Search::Unsat && r1 == Search::Sat)
    {
        arm.unsound += 1;
    }
}

/// Mede quatro braços de invariantes: biblioteca durável, yoked, fresh e plano.
pub fn measure_invariant_arms(
    instances: &[Vec<Clause3>],
    n: usize,
    train: usize,
    node_cap: usize,
    max_terms: usize,
) -> InvariantArms {
    assert!(train < instances.len(), "precisa de treino e held-out");
    let mut witnesses = Vec::new();
    for q in &instances[..train] {
        let (r, w, _) = Dpll::new(q, n, node_cap).solve();
        if r == Search::Sat {
            witnesses.push(w);
        }
    }
    let learned = discover_invariants(&witnesses, max_terms);
    let perm: Vec<usize> = (0..n).map(|v| (v * 7 + 3) % n).collect();
    let yoked: Vec<LinearInvariant> = learned
        .iter()
        .map(|inv| LinearInvariant {
            terms: inv.terms.iter().map(|&(v, c)| (perm[v], c)).collect(),
            rhs: inv.rhs,
        })
        .collect();
    let mut rep = InvariantArms {
        library_size: learned.len(),
        ..Default::default()
    };
    for q in &instances[train..] {
        let (r0, w0, n0) = Dpll::new(q, n, node_cap).solve();
        rep.plain.search.push(n0);
        rep.plain.solved += usize::from(r0 == Search::Sat);

        measure_invariant_arm(&mut rep.library, &learned, q, n, node_cap, r0);
        measure_invariant_arm(&mut rep.yoked, &yoked, q, n, node_cap, r0);

        let fresh = if r0 == Search::Sat {
            discover_invariants(std::slice::from_ref(&w0), max_terms)
        } else {
            Vec::new()
        };
        measure_invariant_arm(&mut rep.fresh, &fresh, q, n, node_cap, r0);
    }
    rep
}

/// Nós por instância ao longo de um currículo (biblioteca acumulada × ablação).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CurriculumReport {
    /// Nós com a biblioteca acumulada dos episódios anteriores.
    pub with_library: Vec<usize>,
    /// Nós sem biblioteca (ablação), na mesma ordem.
    pub without_library: Vec<usize>,
    /// Leis na biblioteca ao final.
    pub laws_after: usize,
    /// Instâncias resolvidas (SAT) na ablação.
    pub solved_without: usize,
    /// Instâncias resolvidas (SAT) com a biblioteca.
    pub solved_with: usize,
}

impl CurriculumReport {
    /// Média de nós na segunda metade (regime).
    pub fn tail_means(&self) -> (f64, f64) {
        let half = self.with_library.len() / 2;
        let mean = |v: &[usize]| {
            let s = &v[half..];
            if s.is_empty() {
                0.0
            } else {
                s.iter().sum::<usize>() as f64 / s.len() as f64
            }
        };
        (mean(&self.with_library), mean(&self.without_library))
    }
}

/// Mede a compressão de busca ao longo de um currículo.
///
/// As primeiras `warmup` instâncias só alimentam a biblioteca; depois, cada
/// instância é resolvida com as leis verificadas dos episódios anteriores e a
/// biblioteca é atualizada com ela. A ablação é o DPLL direto na mesma
/// instância. GO: `tail_means().0 ≤ 0,7 × tail_means().1`.
pub fn measure_curriculum(
    instances: &[Vec<Clause3>],
    n: usize,
    warmup: usize,
    node_cap: usize,
) -> CurriculumReport {
    let mut lib = LawLibrary::new();
    let mut rep = CurriculumReport::default();
    for (i, q) in instances.iter().enumerate() {
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.without_library.push(n0);
        rep.solved_without += usize::from(r0 == Search::Sat);
        let (nodes, solved) = if i < warmup {
            (n0, r0 == Search::Sat)
        } else {
            let pruned = lib.verified_on(q, n, node_cap);
            let mut q2 = q.clone();
            q2.extend_from_slice(&pruned);
            let (r1, _, n1) = Dpll::new(&q2, n, node_cap).solve();
            (n1, r1 == Search::Sat)
        };
        rep.with_library.push(nodes);
        rep.solved_with += usize::from(solved);
        lib.observe(q, n, node_cap);
    }
    rep.laws_after = lib.len();
    rep
}

/// Curva por episódio com três braços e tamanho acumulado da biblioteca.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CurriculumCurve {
    /// Nós por episódio com a biblioteca real.
    pub with_library: Vec<usize>,
    /// Nós por episódio sem biblioteca (ablação).
    pub without_library: Vec<usize>,
    /// Nós por episódio com biblioteca **yoked** (mesmo tamanho, irrelevante).
    pub yoked: Vec<usize>,
    /// Tamanho da biblioteca após cada episódio.
    pub library_size: Vec<usize>,
    /// Resolvidas com a biblioteca.
    pub solved_with: usize,
    /// Resolvidas sem a biblioteca.
    pub solved_without: usize,
    /// Resolvidas com a yoked.
    pub solved_yoked: usize,
    /// Inversões de resposta entre ablação e biblioteca (tem de ser 0).
    pub answer_flips: usize,
}

impl CurriculumCurve {
    /// Médias da cauda `(com, sem, yoked)`.
    pub fn tail_means(&self) -> (f64, f64, f64) {
        let half = self.with_library.len() / 2;
        let mean = |v: &[usize]| {
            let s = &v[half..];
            if s.is_empty() {
                0.0
            } else {
                s.iter().sum::<usize>() as f64 / s.len() as f64
            }
        };
        (
            mean(&self.with_library),
            mean(&self.without_library),
            mean(&self.yoked),
        )
    }

    /// Critério do plano: cauda com lei ≤ 0,7× sem lei, **estritamente** melhor
    /// que yoked, sem inversões. Empate com o controle é NO-GO (plano I1.1).
    pub fn go(&self) -> bool {
        let (w, o, y) = self.tail_means();
        w <= 0.7 * o && w < y && self.answer_flips == 0
    }
}

/// Curva de currículo com quatro braços e custo de verificação separado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CurriculumArms {
    /// Nós por episódio, DPLL plano.
    pub plain: Vec<usize>,
    /// Nós por episódio com a biblioteca real.
    pub law: Vec<usize>,
    /// Nós por episódio com a biblioteca yoked (mesmo tamanho).
    pub yoked: Vec<usize>,
    /// Nós por episódio com sondagem fresca da própria instância.
    pub fresh: Vec<usize>,
    /// Tamanho da biblioteca após cada episódio.
    pub library_size: Vec<usize>,
    /// Nós gastos verificando as leis reais, por episódio.
    pub law_verify_nodes: Vec<usize>,
    /// Nós gastos verificando as leis yoked, por episódio.
    pub yoked_verify_nodes: Vec<usize>,
    /// Nós gastos sondando a instância no braço fresh, por episódio.
    pub fresh_probe_nodes: Vec<usize>,
    /// Nós gastos verificando as leis descobertas no braço fresh, por episódio.
    pub fresh_verify_nodes: Vec<usize>,
    /// Leis reais verificadas no total.
    pub law_verified: usize,
    /// Leis yoked verificadas no total.
    pub yoked_verified: usize,
    /// Leis frescas verificadas no total.
    pub fresh_verified: usize,
    /// Instâncias resolvidas (SAT) no braço plano.
    pub solved_plain: usize,
    /// Instâncias resolvidas (SAT) no braço com a biblioteca real.
    pub solved_law: usize,
    /// Instâncias resolvidas (SAT) no braço yoked.
    pub solved_yoked: usize,
    /// Instâncias resolvidas (SAT) no braço fresh.
    pub solved_fresh: usize,
    /// Inversões de resposta entre o braço plano e o braço com lei.
    pub answer_flips: usize,
    /// Inversões de resposta entre o braço plano e o yoked.
    pub yoked_flips: usize,
    /// Inversões de resposta entre o braço plano e o fresh.
    pub fresh_flips: usize,
}

impl CurriculumArms {
    /// Médias da cauda `(plano, lei, yoked, fresh)`.
    pub fn tail_means(&self) -> (f64, f64, f64, f64) {
        let half = self.law.len() / 2;
        let mean = |v: &[usize]| {
            let s = &v[half..];
            if s.is_empty() {
                0.0
            } else {
                s.iter().sum::<usize>() as f64 / s.len() as f64
            }
        };
        (
            mean(&self.plain),
            mean(&self.law),
            mean(&self.yoked),
            mean(&self.fresh),
        )
    }

    /// Critério estrito: lei ≤ 0,7× plano e **estritamente** melhor que yoked
    /// e fresh, sem inversões de resposta.
    pub fn go(&self) -> bool {
        let (p, l, y, f) = self.tail_means();
        l <= 0.7 * p && l < y && l < f && self.answer_flips == 0
    }

    /// Somas da cauda de custo de aplicação `(plano, lei, yoked, fresh)`:
    /// busca + verificação (e sondagem, no fresh). O custo de treino da
    /// biblioteca fica de fora; é amortizado pelo chamador.
    pub fn tail_totals(&self) -> (usize, usize, usize, usize) {
        let half = self.law.len() / 2;
        let sum = |v: &[usize]| v[half..].iter().sum::<usize>();
        (
            sum(&self.plain),
            sum(&self.law) + sum(&self.law_verify_nodes),
            sum(&self.yoked) + sum(&self.yoked_verify_nodes),
            sum(&self.fresh) + sum(&self.fresh_probe_nodes) + sum(&self.fresh_verify_nodes),
        )
    }

    /// Custo de aplicação da lei estritamente menor que yoked e fresh.
    pub fn total_go(&self) -> bool {
        let (_, l, y, f) = self.tail_totals();
        l < y && l < f
    }
}

/// Mede quatro braços por episódio: plano, biblioteca real, yoked e fresh.
///
/// O braço `fresh` sonda a própria instância a cada episódio (sem biblioteca
/// durável): separa o ganho da **verificação por instância** do ganho do
/// **reuso durável**. O yoked usa as mesmas leis em número, com variáveis
/// permutadas e sinais sorteados.
pub fn measure_curriculum_arms(
    instances: &[Vec<Clause3>],
    n: usize,
    warmup: usize,
    node_cap: usize,
) -> CurriculumArms {
    assert!(n > 0, "n tem de ser > 0");
    let mut lib = LawLibrary::new();
    let mut rep = CurriculumArms::default();
    let perm: Vec<usize> = (0..n).map(|v| (v * 7 + 3) % n).collect();
    let mut ystate = 0x7017_EDD1u64;
    for (i, q) in instances.iter().enumerate() {
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.plain.push(n0);
        rep.solved_plain += usize::from(r0 == Search::Sat);

        let mut stats = Vec::with_capacity(lib.len());
        for l in lib.laws() {
            ystate ^= ystate << 13;
            ystate ^= ystate >> 7;
            ystate ^= ystate << 17;
            stats.push(LawStat {
                var: perm[l.var],
                sign: if ystate & 1 == 1 { 1 } else { -1 },
                support: l.support,
            });
        }
        let yoked = LawLibrary::from_stats(stats);

        if i < warmup {
            rep.law.push(n0);
            rep.law_verify_nodes.push(0);
            rep.solved_law += usize::from(r0 == Search::Sat);
        } else {
            let (laws, cost) = lib.verified_on_counted(q, n, node_cap);
            let mut q2 = q.clone();
            q2.extend_from_slice(&laws);
            let (r1, _, n1) = Dpll::new(&q2, n, node_cap).solve();
            rep.law.push(n1);
            rep.law_verify_nodes.push(cost.nodes);
            rep.law_verified += cost.verified;
            rep.solved_law += usize::from(r1 == Search::Sat);
            if (r0 == Search::Sat && r1 == Search::Unsat)
                || (r0 == Search::Unsat && r1 == Search::Sat)
            {
                rep.answer_flips += 1;
            }
        }

        let (ylaws, ycost) = yoked.verified_on_counted(q, n, node_cap);
        let mut q3 = q.clone();
        q3.extend_from_slice(&ylaws);
        let (r2, _, n2) = Dpll::new(&q3, n, node_cap).solve();
        rep.yoked.push(n2);
        rep.yoked_verify_nodes.push(ycost.nodes);
        rep.yoked_verified += ycost.verified;
        rep.solved_yoked += usize::from(r2 == Search::Sat);
        if (r0 == Search::Sat && r2 == Search::Unsat) || (r0 == Search::Unsat && r2 == Search::Sat)
        {
            rep.yoked_flips += 1;
        }

        let mut fl = LawLibrary::new();
        let ocost = fl.observe_counted(q, n, node_cap);
        let (flaws, fcost) = fl.verified_on_counted(q, n, node_cap);
        let mut q4 = q.clone();
        q4.extend_from_slice(&flaws);
        let (r3, _, n3) = Dpll::new(&q4, n, node_cap).solve();
        rep.fresh.push(n3);
        rep.fresh_probe_nodes.push(ocost.nodes);
        rep.fresh_verify_nodes.push(fcost.nodes);
        rep.fresh_verified += fcost.verified;
        rep.solved_fresh += usize::from(r3 == Search::Sat);
        if (r0 == Search::Sat && r3 == Search::Unsat) || (r0 == Search::Unsat && r3 == Search::Sat)
        {
            rep.fresh_flips += 1;
        }

        lib.observe(q, n, node_cap);
        rep.library_size.push(lib.len());
    }
    rep
}

/// Mede a curva completa: ablação, biblioteca real e yoked por episódio.
///
/// O yoked é reconstruído a cada episódio a partir da biblioteca real: mesmas
/// leis em número, variáveis permutadas e sinais sorteados (conhecimento
/// irrelevante, controle conservador).
pub fn measure_curriculum_yoked(
    instances: &[Vec<Clause3>],
    n: usize,
    warmup: usize,
    node_cap: usize,
) -> CurriculumCurve {
    assert!(n > 0, "n tem de ser > 0");
    let mut lib = LawLibrary::new();
    let mut rep = CurriculumCurve::default();
    let perm: Vec<usize> = (0..n).map(|v| (v * 7 + 3) % n).collect();
    let mut ystate = 0x7017_EDD1u64;
    for (i, q) in instances.iter().enumerate() {
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.without_library.push(n0);
        rep.solved_without += usize::from(r0 == Search::Sat);

        let mut stats = Vec::with_capacity(lib.len());
        for l in lib.laws() {
            ystate ^= ystate << 13;
            ystate ^= ystate >> 7;
            ystate ^= ystate << 17;
            stats.push(LawStat {
                var: perm[l.var],
                sign: if ystate & 1 == 1 { 1 } else { -1 },
                support: l.support,
            });
        }
        let yoked = LawLibrary::from_stats(stats);
        let mut qy = q.clone();
        qy.extend_from_slice(&yoked.verified_on(q, n, node_cap));
        let (ry, _, ny) = Dpll::new(&qy, n, node_cap).solve();
        rep.yoked.push(ny);
        rep.solved_yoked += usize::from(ry == Search::Sat);

        let (nodes, solved) = if i < warmup {
            (n0, r0 == Search::Sat)
        } else {
            let pruned = lib.verified_on(q, n, node_cap);
            let mut q2 = q.clone();
            q2.extend_from_slice(&pruned);
            let (r1, _, n1) = Dpll::new(&q2, n, node_cap).solve();
            if (r0 == Search::Sat && r1 == Search::Unsat)
                || (r0 == Search::Unsat && r1 == Search::Sat)
            {
                rep.answer_flips += 1;
            }
            (n1, r1 == Search::Sat)
        };
        rep.with_library.push(nodes);
        rep.solved_with += usize::from(solved);
        lib.observe(q, n, node_cap);
        rep.library_size.push(lib.len());
    }
    rep
}

fn mix(h: &mut u64, v: u64) {
    *h ^= v;
    *h = h.wrapping_mul(0x100_0000_01b3);
}

/// Assinatura estrutural por variável (WL-1 sobre ocorrências de cláusulas).
///
/// Invariante a permutação de variáveis: duas famílias isomórficas produzem
/// conjuntos de assinaturas iguais a menos da permutação.
pub fn variable_signatures(instances: &[Vec<Clause3>], n: usize) -> Vec<u64> {
    let mut deg = vec![0u64; n];
    for q in instances {
        for c in q {
            for k in 0..c.len() {
                let (v, _) = c.lit(k);
                deg[v] += 1;
            }
        }
    }
    let mut toks: Vec<Vec<u64>> = vec![Vec::new(); n];
    for q in instances {
        for c in q {
            let lits: Vec<(usize, i8)> = (0..c.len()).map(|k| c.lit(k)).collect();
            for &(v, s) in &lits {
                let mut others: Vec<(i8, u64)> = lits
                    .iter()
                    .filter(|&&(u, _)| u != v)
                    .map(|&(u, su)| (su, deg[u]))
                    .collect();
                others.sort_unstable();
                let mut h = 0xcbf2_9ce4_8422_2325u64;
                mix(&mut h, s as u8 as u64 + 1);
                for (su, du) in others {
                    mix(&mut h, su as u8 as u64 + 1);
                    mix(&mut h, du);
                }
                toks[v].push(h);
            }
        }
    }
    toks.iter_mut()
        .map(|t| {
            t.sort_unstable();
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            for x in t.iter() {
                mix(&mut h, *x);
            }
            h
        })
        .collect()
}

/// Mapa `A→B` se as assinaturas estruturais casam de forma única.
pub fn discover_permutation(
    a: &[Vec<Clause3>],
    b: &[Vec<Clause3>],
    n: usize,
) -> Option<Vec<usize>> {
    let sa = variable_signatures(a, n);
    let sb = variable_signatures(b, n);
    let mut map = vec![usize::MAX; n];
    for v in 0..n {
        let mut found = None;
        for u in 0..n {
            if sb[u] == sa[v] {
                if found.is_some() {
                    return None; // assinatura ambígua
                }
                found = Some(u);
            }
        }
        map[v] = found?;
    }
    let mut seen = vec![false; n];
    for &u in &map {
        if seen[u] {
            return None;
        }
        seen[u] = true;
    }
    Some(map)
}

/// Resultado da transferência de leis entre famílias isomórficas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransferReport {
    /// O mapa foi descoberto.
    pub permutation_found: bool,
    /// O mapa coincide com o verdadeiro (quando fornecido).
    pub permutation_exact: bool,
    /// Leis na biblioteca de A.
    pub laws: usize,
    /// Aplicações das leis projetadas verificadas em B.
    pub verified: usize,
    /// Nós em B sem as leis.
    pub nodes_before: usize,
    /// Nós em B com as leis projetadas.
    pub nodes_after: usize,
    /// Respostas inconsistentes com as leis (tem de ser 0).
    pub false_act: usize,
}

/// Aprende leis em A, projeta por isomorfismo e mede em B.
pub fn measure_transfer(
    a: &[Vec<Clause3>],
    b: &[Vec<Clause3>],
    n: usize,
    train: usize,
    node_cap: usize,
    truth: Option<&[usize]>,
) -> TransferReport {
    measure_transfer_with_support(a, b, n, train, node_cap, truth, LAW_SUPPORT_MIN)
}

/// Como [`measure_transfer`], com o piso de suporte explícito.
///
/// O suporte é heurística de durabilidade; a soundness da poda continua vindo
/// da verificação por instância (`F ∧ ¬lei` UNSAT) e de [`LawCandidate::accept`].
pub fn measure_transfer_with_support(
    a: &[Vec<Clause3>],
    b: &[Vec<Clause3>],
    n: usize,
    train: usize,
    node_cap: usize,
    truth: Option<&[usize]>,
    min_support: f64,
) -> TransferReport {
    let mut lib = LawLibrary::new();
    let train = train.min(a.len());
    for q in &a[..train] {
        lib.observe(q, n, node_cap);
    }
    lib.retain_supported(train as u32, min_support);
    let mut rep = TransferReport {
        laws: lib.len(),
        ..Default::default()
    };
    let Some(perm) = discover_permutation(a, b, n) else {
        return rep;
    };
    rep.permutation_found = true;
    rep.permutation_exact = truth.is_some_and(|t| t.iter().enumerate().all(|(i, &x)| perm[i] == x));

    let projected: Vec<LawStat> = lib
        .laws()
        .iter()
        .map(|l| LawStat {
            var: perm[l.var],
            sign: l.sign,
            support: l.support,
        })
        .collect();
    for q in b {
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.nodes_before += n0;
        let mut verified = Vec::new();
        for l in &projected {
            let mut probe = q.clone();
            probe.push(unit(l.var, -l.sign));
            let (r, _, _) = Dpll::new(&probe, n, node_cap).solve();
            if r == Search::Unsat {
                verified.push(l.unit());
            }
        }
        rep.verified += verified.len();
        let mut q2 = q.clone();
        q2.extend_from_slice(&verified);
        let (r1, w1, n1) = Dpll::new(&q2, n, node_cap).solve();
        rep.nodes_after += n1;
        if r1 == Search::Sat && !satisfies(q, &w1) {
            rep.false_act += 1;
        }
        if (r0 == Search::Sat && r1 == Search::Unsat) || (r0 == Search::Unsat && r1 == Search::Sat)
        {
            rep.false_act += 1;
        }
    }
    rep
}

/// Medida do ganho de poda numa família.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PruneReport {
    /// Instâncias held-out resolvidas (SAT) sem leis.
    pub solved_before: usize,
    /// Instâncias held-out resolvidas com leis verificadas.
    pub solved_after: usize,
    /// Nós de DPLL sem leis.
    pub nodes_before: usize,
    /// Nós de DPLL com leis.
    pub nodes_after: usize,
    /// Leis verificadas aplicadas no total.
    pub laws_verified: usize,
    /// Leis candidatas na biblioteca.
    pub laws_total: usize,
    /// Respostas inconsistentes (tem de ser 0).
    pub unsound: usize,
    /// O agregado passa [`LawCandidate::accept`]?
    pub law_accepted: bool,
    /// Comprimento MDL do agregado.
    pub law_mdl_bits: f64,
    /// Comprimento bruto substituído.
    pub law_raw_bits: f64,
}

/// Treina na primeira metade e mede na segunda.
///
/// `residual` do `LawCandidate` = fração de nós que sobrou após a poda
/// (proxy de compressão da busca).
pub fn measure_family(
    instances: &[Vec<Clause3>],
    n: usize,
    train: usize,
    node_cap: usize,
) -> PruneReport {
    assert!(train < instances.len(), "precisa de treino e held-out");
    let mut lib = LawLibrary::new();
    for q in &instances[..train] {
        lib.observe(q, n, node_cap);
    }
    lib.retain_supported(train as u32, LAW_SUPPORT_MIN);

    let mut rep = PruneReport {
        laws_total: lib.len(),
        ..Default::default()
    };
    let held = (instances.len() - train) as u32;
    for q in &instances[train..] {
        let (r0, _, n0) = Dpll::new(q, n, node_cap).solve();
        rep.nodes_before += n0;
        rep.solved_before += usize::from(r0 == Search::Sat);

        let pruned = lib.verified_on(q, n, node_cap);
        rep.laws_verified += pruned.len();
        let mut q2 = q.clone();
        q2.extend_from_slice(&pruned);
        let (r1, w1, n1) = Dpll::new(&q2, n, node_cap).solve();
        rep.nodes_after += n1;
        rep.solved_after += usize::from(r1 == Search::Sat);

        if r1 == Search::Sat && !satisfies(q, &w1) {
            rep.unsound += 1;
        }
        if (r0 == Search::Sat && r1 == Search::Unsat) || (r0 == Search::Unsat && r1 == Search::Sat)
        {
            rep.unsound += 1;
        }
    }

    let checks = rep.laws_total.saturating_mul(held as usize).max(1);
    let bad = checks.saturating_sub(rep.laws_verified);
    let residual = if rep.nodes_before == 0 {
        1.0
    } else {
        (rep.nodes_after as f64 / rep.nodes_before as f64).clamp(0.0, 1.0)
    };
    let cand = LawCandidate {
        held_out_err: bad as f64 / checks as f64,
        active_terms: 1,
        samples: train as u32,
        residual,
    };
    rep.law_accepted = cand.accept().is_ok();
    rep.law_mdl_bits = cand.mdl_bits();
    rep.law_raw_bits = cand.raw_bits();
    rep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planted_family(n: usize, m: usize, count: usize, seed: u64) -> Vec<Vec<Clause3>> {
        let star: Vec<i8> = vec![-1; n];
        let mut x = seed | 1;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        (0..count)
            .map(|_| {
                let mut q = Vec::with_capacity(m);
                while q.len() < m {
                    let a = (next() as usize) % n;
                    let b = (next() as usize) % n;
                    let c = (next() as usize) % n;
                    let sa = if next() & 1 == 1 { 1 } else { -1 };
                    let sb = if next() & 1 == 1 { 1 } else { -1 };
                    let sc = if next() & 1 == 1 { 1 } else { -1 };
                    let clause = Clause3::new3(a, sa, b, sb, c, sc);
                    if clause.satisfied(&star) {
                        q.push(clause);
                    }
                }
                q
            })
            .collect()
    }

    /// Grupos "exatamente um de três" (codificação explícita) + ruído.
    fn exactly_one_family(groups: usize, extra: usize, count: usize) -> Vec<Vec<Clause3>> {
        let n = groups * 3;
        let mut x = 0x1234_5678_9ABCu64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let mut q = Vec::new();
            let mut star = vec![-1i8; n];
            for g in 0..groups {
                let (a, b, c) = (3 * g, 3 * g + 1, 3 * g + 2);
                let pick = (next() as usize) % 3;
                star[a + pick] = 1;
                q.push(Clause3::new3(a, 1, b, 1, c, 1));
                q.push(Clause3::new2(a, -1, b, -1));
                q.push(Clause3::new2(a, -1, c, -1));
                q.push(Clause3::new2(b, -1, c, -1));
            }
            let target = q.len() + extra;
            while q.len() < target {
                let a = (next() as usize) % n;
                let mut b = (next() as usize) % n;
                let mut c = (next() as usize) % n;
                if a == b {
                    b = (b + 1) % n;
                }
                if c == a || c == b {
                    c = (c + 1) % n;
                    if c == a || c == b {
                        c = (c + 1) % n;
                    }
                }
                let sa = if next() & 1 == 1 { 1 } else { -1 };
                let sb = if next() & 1 == 1 { 1 } else { -1 };
                let sc = if next() & 1 == 1 { 1 } else { -1 };
                let clause = Clause3::new3(a, sa, b, sb, c, sc);
                if clause.satisfied(&star) {
                    q.push(clause);
                }
            }
            out.push(q);
        }
        out
    }

    #[test]
    fn curva_tem_series_do_mesmo_tamanho() {
        let fam = planted_family(12, 60, 6, 0xC0DE);
        let c = measure_curriculum_yoked(&fam, 12, 2, LAW_NODE_CAP);
        assert_eq!(c.with_library.len(), fam.len());
        assert_eq!(c.without_library.len(), fam.len());
        assert_eq!(c.yoked.len(), fam.len());
        assert_eq!(c.library_size.len(), fam.len());
    }

    #[test]
    fn biblioteca_cresce_monotonicamente() {
        let fam = planted_family(12, 60, 6, 0xC0DE);
        let c = measure_curriculum_yoked(&fam, 12, 2, LAW_NODE_CAP);
        assert!(c.library_size.windows(2).all(|w| w[0] <= w[1]));
        assert!(c.library_size.last().copied().unwrap_or(0) > 0);
    }

    #[test]
    fn curva_e_deterministica() {
        let fam = planted_family(12, 60, 6, 0xC0DE);
        assert_eq!(
            measure_curriculum_yoked(&fam, 12, 2, LAW_NODE_CAP),
            measure_curriculum_yoked(&fam, 12, 2, LAW_NODE_CAP)
        );
    }

    #[test]
    fn curva_go_na_familia_plantada() {
        let fam = planted_family(20, 200, 20, 0x5EED_1234);
        let c = measure_curriculum_yoked(&fam, 20, 5, LAW_NODE_CAP);
        let (w, o, y) = c.tail_means();
        assert_eq!(c.answer_flips, 0, "poda não pode inverter resposta");
        assert!(w <= 0.7 * o, "sem compressão: com={w:.1} sem={o:.1}");
        assert!(w <= y, "yoked superou o real: com={w:.1} yoked={y:.1}");
        assert!(c.go());
    }

    #[test]
    fn warmup_total_nao_panica() {
        let fam = planted_family(8, 20, 4, 0x1);
        let c = measure_curriculum_yoked(&fam, 8, 99, LAW_NODE_CAP);
        assert_eq!(c.with_library.len(), 4);
        assert!(c.tail_means().1.is_finite());
    }

    #[test]
    fn custo_contado_concorda_com_o_nao_contado() {
        let fam = planted_family(12, 60, 6, 0xC0DE);
        let mut plain = LawLibrary::new();
        let mut counted = LawLibrary::new();
        for q in &fam[..3] {
            plain.observe(q, 12, LAW_NODE_CAP);
            let c = counted.observe_counted(q, 12, LAW_NODE_CAP);
            assert_eq!(c.probes, 24, "duas sondas por variável");
        }
        assert_eq!(plain.laws(), counted.laws());

        let q = &fam[3];
        let (laws, cost) = counted.verified_on_counted(q, 12, LAW_NODE_CAP);
        assert_eq!(laws, counted.verified_on(q, 12, LAW_NODE_CAP));
        assert_eq!(cost.checks, counted.len());
        assert_eq!(cost.verified, laws.len());
    }

    #[test]
    fn empate_com_controle_e_no_go() {
        let arm = CurriculumArms {
            plain: vec![20; 4],
            law: vec![10; 4],
            yoked: vec![10; 4],
            fresh: vec![12; 4],
            ..Default::default()
        };
        assert!(!arm.go(), "empate com yoked tem de ser NO-GO");
        let arm = CurriculumArms {
            plain: vec![20; 4],
            law: vec![10; 4],
            yoked: vec![12; 4],
            fresh: vec![12; 4],
            ..Default::default()
        };
        assert!(arm.go(), "lei estritamente melhor que os dois controles");
    }

    #[test]
    fn invariantes_tem_controles_e_zero_unsound() {
        let groups = 4;
        let n = groups * 3;
        let fam = exactly_one_family(groups, 8, 10);
        let rep = measure_invariant_arms(&fam, n, 5, LAW_NODE_CAP, 3);
        assert!(
            rep.library_size >= groups,
            "não descobriu os grupos: {}",
            rep.library_size
        );
        assert_eq!(rep.library.unsound, 0);
        assert_eq!(rep.yoked.unsound, 0);
        assert_eq!(rep.fresh.unsound, 0);
        assert_eq!(rep.library.search.len(), 5);
        assert_eq!(rep.fresh.search.len(), 5);
        assert_eq!(rep, measure_invariant_arms(&fam, n, 5, LAW_NODE_CAP, 3));
    }
}
