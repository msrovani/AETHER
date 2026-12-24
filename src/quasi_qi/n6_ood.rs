//! N6 out-of-family curriculum (GI-01): gerador procedural determinístico.
//!
//! Especificação: `docs/N6_CURRICULO_OUT_OF_FAMILY.md`.
//! Pré-registro: `data/aether_n6_ood_prereg.json` (`aether.n6_ood_prereg/1`).
//!
//! Este módulo NÃO promove gate nem muda `induce_pass2`: só gera tarefas
//! tipadas, com gabarito e metadados de família, para o gate medir depois.
//! O resolvedor nunca recebe `truth` nem `held_out` de teste.

use super::arena::{Grid, Program, Task, Transform};

/// Gerador N6 versionado (congela no pré-registro).
pub const N6_GENERATOR: &str = "aether.n6_curriculum/1";

/// Operador tipado do N6: primitiva N5 (treino) ou held-out (fora da família).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum N6Op {
    /// Primitiva do vocabulário N5 (só treino/validação).
    N5(Transform),
    /// Held-out: recolore objetos pela ordem decrescente de tamanho.
    RecolorByObjectSize,
    /// Held-out: translada o maior objeto até encostar na borda direita.
    TranslateUntilContact,
    /// Held-out: copia o maior objeto para a posição do marcador (menor objeto).
    CopyObjectToMarker,
    /// Held-out: o objeto de maior perímetro herda a cor do marcador.
    SubgraphRecolorByPerimeter,
}

impl N6Op {
    /// Pertence ao vocabulário held-out (não enumerável pelo `program_space(...,2)`)?
    pub fn is_held_out(self) -> bool {
        !matches!(self, Self::N5(_))
    }

    /// Aplica o operador.
    pub fn apply(self, g: &Grid) -> Grid {
        match self {
            Self::N5(t) => t.apply(g),
            Self::RecolorByObjectSize => recolor_by_object_size(g),
            Self::TranslateUntilContact => translate_until_contact(g),
            Self::CopyObjectToMarker => copy_object_to_marker(g),
            Self::SubgraphRecolorByPerimeter => subgraph_recolor_by_perimeter(g),
        }
    }
}

/// Família da tarefa N6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum N6Family {
    /// Cadeia de 2 a 6 transformações tipadas.
    FChain,
    /// Subgrafo/FSM (implementação em slice seguinte).
    FGraph,
    /// Insolúvel/subespecificada: a resposta correta é abster.
    FUnsat,
}

/// Tipo mínimo do lote F-UNSAT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsatKind {
    /// Mesmo input de treino com dois outputs diferentes.
    Contradiction,
    /// Dois programas explicam treino+validação e divergem no teste.
    Subespecified,
    /// A regra usa operador held-out que o resolvedor não tem como certificar.
    OutOfVocabulary,
    /// OOD estrutural: estatística de cor preservada, invariante quebrado.
    StructuralOod,
}

/// Tarefa N6: contrato `Task` da arena + metadados de família.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct N6Task {
    /// Família.
    pub family: N6Family,
    /// Seed usada.
    pub seed: u64,
    /// Tarefa no contrato da arena.
    pub task: Task,
    /// Programa verdadeiro (só gabarito/placar; o resolvedor nunca vê).
    pub truth: Vec<N6Op>,
    /// A verdade usa vocabulário held-out?
    pub held_out: bool,
    /// FSM latente quando a família é F-GRAPH-FSM (gabarito; o resolvedor não vê).
    pub fsm: Option<LatentFsm>,
}

/// Vocabulário held-out canônico do N6 (nunca pode estar na biblioteca inicial).
pub fn heldout_vocab() -> [N6Op; 4] {
    [
        N6Op::RecolorByObjectSize,
        N6Op::TranslateUntilContact,
        N6Op::CopyObjectToMarker,
        N6Op::SubgraphRecolorByPerimeter,
    ]
}

/// Hash FNV-1a canônico de um conjunto de operadores (ordenado e deduplicado).
pub fn ops_hash(ops: &[N6Op]) -> u64 {
    let mut names: Vec<String> = ops.iter().map(|op| format!("{op:?}")).collect();
    names.sort();
    names.dedup();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for name in names {
        for b in name.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        h ^= 0xff;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// `true` se algum operador held-out aparece na biblioteca (vazamento).
pub fn leak(library: &[N6Op]) -> bool {
    library.iter().any(|op| op.is_held_out())
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn rand_range(state: &mut u64, lo: usize, hi: usize) -> usize {
    debug_assert!(hi >= lo);
    if hi == lo {
        return lo;
    }
    lo + (splitmix64(state) as usize) % (hi - lo + 1)
}

fn random_grid(state: &mut u64, colors: u8) -> Grid {
    let w = rand_range(state, 4, 8);
    let h = rand_range(state, 4, 8);
    let mut g = Grid::new(w, h, 0);
    for y in 0..h {
        for x in 0..w {
            let v = (splitmix64(state) % u64::from(colors + 1)) as u8;
            g.set(x, y, v);
        }
    }
    g
}

/// Aplica a cadeia de operadores em sequência.
pub fn apply_chain(chain: &[N6Op], g: &Grid) -> Grid {
    let mut cur = g.clone();
    for op in chain {
        cur = op.apply(&cur);
    }
    cur
}

fn pairs_for(chain: &[N6Op], n: usize, st: &mut u64) -> Vec<(Grid, Grid)> {
    (0..n)
        .map(|_| {
            let input = random_grid(st, 3);
            let output = apply_chain(chain, &input);
            (input, output)
        })
        .collect()
}

/// Conta candidatos avaliados até certificar um único programa que explica
/// treino **e** validação, ou até esgotar o espaço (unidade do E1).
///
/// Unidade declarada no pré-registro: candidatos avaliados. O gate reporta
/// também nós expandidos quando houver buscador com árvore.
pub fn search_candidates(task: &Task, space: &[Program]) -> usize {
    let mut evaluated = 0usize;
    let mut fitting = 0usize;
    for p in space {
        evaluated += 1;
        let fits_train = task.train.iter().all(|(i, o)| p.apply(i) == *o);
        let fits_val = task.validation.iter().all(|(i, o)| p.apply(i) == *o);
        if fits_train && fits_val {
            fitting += 1;
            if fitting > 1 {
                break; // ambíguo: não certifica
            }
        }
    }
    evaluated
}

/// Isomorfismo declarado do E2: permutação cíclica de cores (estrutura
/// relacional preservada; nomes/cores trocados).
pub fn isomorphic_grid(g: &Grid, shift: u8) -> Grid {
    let mut out = g.clone();
    for c in out.cells.iter_mut() {
        *c = c.wrapping_add(shift) % 10;
    }
    out
}

/// Aplica o isomorfismo declarado a uma tarefa inteira (treino, validação e teste).
pub fn isomorphic_task(task: &Task, shift: u8) -> Task {
    let map = |pairs: &[(Grid, Grid)]| -> Vec<(Grid, Grid)> {
        pairs
            .iter()
            .map(|(i, o)| (isomorphic_grid(i, shift), isomorphic_grid(o, shift)))
            .collect()
    };
    Task {
        train: map(&task.train),
        validation: map(&task.validation),
        test: (
            isomorphic_grid(&task.test.0, shift),
            isomorphic_grid(&task.test.1, shift),
        ),
    }
}

/// Relatório de uma corrida do E1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct E1Report {
    /// Candidatos avaliados por tarefa (curva completa).
    pub search_curve: Vec<usize>,
    /// Tarefas com certificado único.
    pub solved: usize,
    /// Macros aceitas no fim da corrida.
    pub macros: usize,
    /// `1 - busca_n / busca_1` (0 se não houve queda).
    pub compression: f64,
    /// Certificados cujo vencedor errou a saída de teste.
    pub false_act: usize,
}

/// Espaço de programas como sequências de `N6Op` até `depth` (inclusive).
///
/// Os átomos são programas (primitiva ou corpo de macro); a profundidade conta
/// átomos, então uma macro de 3 operadores custa 1 passo.
pub fn n6_space(atoms: &[Vec<N6Op>], depth: usize) -> Vec<Vec<N6Op>> {
    let mut out: Vec<Vec<N6Op>> = Vec::new();
    let mut frontier: Vec<Vec<N6Op>> = atoms.to_vec();
    for _ in 0..depth {
        out.extend(frontier.iter().cloned());
        let mut next = Vec::new();
        for p in &frontier {
            for atom in atoms {
                let mut q = p.clone();
                q.extend_from_slice(atom);
                next.push(q);
            }
        }
        frontier = next;
    }
    out
}

/// Espaço N6 reordenado por custo MDL crescente (massa `2^{-custo}` decrescente,
/// *best-first*; C-04, default-off). Sort estável preserva a ordem original em
/// empates e nunca lê `task.test`.
pub fn n6_space_best_first(atoms: &[Vec<N6Op>], depth: usize) -> Vec<Vec<N6Op>> {
    let mut out = n6_space(atoms, depth);
    out.sort_by_key(|p| p.iter().map(|op| op_cost(*op)).sum::<usize>());
    out
}

/// Registro pareado por tarefa da comparação ordem original vs best-first (C-04).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BestFirstPairDiag {
    /// Índice da tarefa no currículo.
    pub index: usize,
    /// Tamanho do espaço (idêntico nos dois braços).
    pub space_size: usize,
    /// 1ª posição (1-based, test-free) na ordem original.
    pub first_fit_orig: usize,
    /// 1ª posição (1-based, test-free) na ordem best-first.
    pub first_fit_bf: usize,
    /// Candidatos avaliados pela busca exata na ordem original.
    pub evaluated_orig: usize,
    /// Candidatos avaliados pela busca exata na ordem best-first.
    pub evaluated_bf: usize,
    /// Certificou na ordem original.
    pub certified_orig: bool,
    /// Certificou na ordem best-first.
    pub certified_bf: bool,
    /// Vencedor best-first errou `task.test` (medição; não alimenta busca).
    pub false_act_bf: bool,
}

/// Diagnóstico pareado C-04: ordem original vs `n6_space_best_first`, ambos com
/// parada **exata** (`search_n6_with_stop`), sobre as mesmas tarefas em rampa.
#[allow(clippy::too_many_arguments)]
pub fn e1_per_task_best_first_diag(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    period: usize,
    depth: usize,
    train_pairs: usize,
    val_pairs: usize,
) -> Vec<BestFirstPairDiag> {
    assert!(n >= 2, "E1 exige ao menos 2 tarefas");
    assert!(period >= 1, "periodo invalido");
    assert!(depth >= 1, "profundidade invalida");
    assert!(!train_lib.is_empty(), "biblioteca de treino vazia");
    let tasks = ramp_tasks(n, seed, train_lib, train_pairs, val_pairs);
    let prims: Vec<N6Op> = train_lib.iter().map(|t| N6Op::N5(*t)).collect();
    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut macros: Vec<Macro> = Vec::new();
    let mut out = Vec::with_capacity(n);
    for (i, task) in tasks.iter().enumerate() {
        if i > 0 && i % period == 0 {
            macros = extract_macros(&proofs);
        }
        let mut atoms: Vec<Vec<N6Op>> = prims.iter().map(|op| vec![*op]).collect();
        for m in &macros {
            if !atoms.contains(&m.body) {
                atoms.push(m.body.clone());
            }
        }
        let space_orig = n6_space(&atoms, depth);
        let space_bf = n6_space_best_first(&atoms, depth);
        let pos_orig = test_free_positions(task, &space_orig);
        let pos_bf = test_free_positions(task, &space_bf);
        let (evaluated_orig, winner_orig, stop_orig) = search_n6_with_stop(task, &space_orig);
        let (evaluated_bf, winner_bf, stop_bf) = search_n6_with_stop(task, &space_bf);
        if let Some(p) = &winner_orig {
            proofs.push(p.clone());
        }
        let false_act_bf = winner_bf
            .as_ref()
            .is_some_and(|p| apply_chain(p, &task.test.0) != task.test.1);
        out.push(BestFirstPairDiag {
            index: i,
            space_size: space_orig.len(),
            first_fit_orig: pos_orig.first_fit,
            first_fit_bf: pos_bf.first_fit,
            evaluated_orig,
            evaluated_bf,
            certified_orig: stop_orig == SearchStop::Certified,
            certified_bf: stop_bf == SearchStop::Certified,
            false_act_bf,
        });
    }
    out
}

/// Assinatura exata de um estado: dimensões e células de cada grade (sem hash).
fn obs_signature(state: &[Grid]) -> Vec<u8> {
    let mut key = Vec::with_capacity(state.iter().map(|g| g.cells.len() + 16).sum());
    for g in state {
        key.extend_from_slice(&(g.w as u64).to_le_bytes());
        key.extend_from_slice(&(g.h as u64).to_le_bytes());
        key.extend_from_slice(&g.cells);
    }
    key
}

/// Busca exata com poda por equivalência observacional (C-05, default-off).
///
/// Percorre a mesma ordem de [`n6_space`], mas só expande o primeiro prefixo de
/// cada assinatura sobre os inputs de treino, validação e teste. Incluir
/// `task.test.0` é necessário para não esconder ambiguidade; `task.test.1`
/// nunca é lido. O contador inclui os duplicados gerados e descartados.
pub fn search_n6_obs_equiv(
    task: &Task,
    atoms: &[Vec<N6Op>],
    depth: usize,
) -> (usize, Option<Vec<N6Op>>, SearchStop) {
    let run = search_n6_obs_equiv_capped(task, atoms, depth, usize::MAX);
    let stop = run.stop.expect("sem teto nao ha OverBudget");
    (run.generated, run.winner, stop)
}

/// Resultado instrumentado da busca com poda observacional (C-06).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObsEquivRun {
    /// Candidatos gerados, incluindo duplicados descartados.
    pub generated: usize,
    /// Programa certificado, se houver.
    pub winner: Option<Vec<N6Op>>,
    /// Motivo da parada; `None` = teto de memória estourado (sem veredito).
    pub stop: Option<SearchStop>,
    /// Pico lógico de bytes guardados (células + assinaturas), não RSS.
    pub peak_bytes: usize,
}

/// [`search_n6_obs_equiv`] com pico lógico de memória e teto fail-closed.
pub fn search_n6_obs_equiv_capped(
    task: &Task,
    atoms: &[Vec<N6Op>],
    depth: usize,
    cap_bytes: usize,
) -> ObsEquivRun {
    let done = |generated, winner, stop, peak_bytes| ObsEquivRun {
        generated,
        winner,
        stop,
        peak_bytes,
    };
    let (mut seen_bytes, mut frontier_bytes, mut peak) = (0usize, 0usize, 0usize);
    let pairs: Vec<&(Grid, Grid)> = task.train.iter().chain(&task.validation).collect();
    let root: Vec<Grid> = pairs
        .iter()
        .map(|(i, _)| i.clone())
        .chain(std::iter::once(task.test.0.clone()))
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut frontier: Vec<(Vec<N6Op>, Vec<Grid>)> = vec![(Vec::new(), root)];
    let mut generated = 0usize;
    let mut winner: Option<(Vec<N6Op>, Grid)> = None;
    for level in 1..=depth {
        let mut next = Vec::new();
        let mut next_bytes = 0usize;
        for (prefix, state) in &frontier {
            for atom in atoms {
                generated += 1;
                let fits = pairs
                    .iter()
                    .zip(state)
                    .all(|((_, o), g)| apply_chain(atom, g) == *o);
                if fits {
                    let out = apply_chain(atom, &state[pairs.len()]);
                    match &winner {
                        None => {
                            let mut program = prefix.clone();
                            program.extend_from_slice(atom);
                            winner = Some((program, out));
                        }
                        Some((_, known)) if *known == out => {}
                        Some(_) => return done(generated, None, Some(SearchStop::Ambiguous), peak),
                    }
                }
                // A última camada não é expandida: não guarda estado.
                if level < depth {
                    let child: Vec<Grid> = state.iter().map(|g| apply_chain(atom, g)).collect();
                    let key = obs_signature(&child);
                    let key_bytes = key.len();
                    if seen.insert(key) {
                        seen_bytes += key_bytes;
                        next_bytes += child.iter().map(|g| g.cells.len()).sum::<usize>();
                        peak = peak.max(seen_bytes + frontier_bytes + next_bytes);
                        if peak > cap_bytes {
                            return done(generated, None, None, peak);
                        }
                        let mut program = prefix.clone();
                        program.extend_from_slice(atom);
                        next.push((program, child));
                    }
                }
            }
        }
        frontier = next;
        frontier_bytes = next_bytes;
    }
    match winner {
        Some((program, _)) => done(generated, Some(program), Some(SearchStop::Certified), peak),
        None => done(generated, None, Some(SearchStop::Exhausted), peak),
    }
}

/// Registro pareado por tarefa: busca exata vs podada, mais ablação (C-05).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObsEquivDiag {
    /// Índice da tarefa no currículo.
    pub index: usize,
    /// Macros na biblioteca nesta tarefa.
    pub macros: usize,
    /// Candidatos avaliados pela busca exata.
    pub evaluated_exact: usize,
    /// Candidatos gerados pela busca podada, com macros.
    pub generated_oe: usize,
    /// Motivo da parada exata.
    pub stop_exact: SearchStop,
    /// Motivo da parada podada.
    pub stop_oe: SearchStop,
    /// Os dois braços devolveram o mesmo programa (ou nenhum).
    pub same_winner: bool,
    /// Vencedor podado errou o teste (medição; não alimenta a busca).
    pub false_act_oe: bool,
    /// Ablação: candidatos gerados pela busca podada sem macros.
    pub generated_no_macros: usize,
    /// Ablação: motivo da parada sem macros.
    pub stop_no_macros: SearchStop,
    /// Ablação: vencedor sem macros errou o teste.
    pub false_act_no_macros: bool,
}

/// Diagnóstico pareado C-05 sobre o currículo em rampa (1 seed).
pub fn e1_per_task_obs_equiv_diag(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    period: usize,
    depth: usize,
    train_pairs: usize,
    val_pairs: usize,
) -> Vec<ObsEquivDiag> {
    assert!(n >= 2, "E1 exige ao menos 2 tarefas");
    assert!(period >= 1, "periodo invalido");
    assert!(depth >= 1, "profundidade invalida");
    assert!(!train_lib.is_empty(), "biblioteca de treino vazia");
    let tasks = ramp_tasks(n, seed, train_lib, train_pairs, val_pairs);
    let prims: Vec<Vec<N6Op>> = train_lib.iter().map(|t| vec![N6Op::N5(*t)]).collect();
    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut macros: Vec<Macro> = Vec::new();
    let mut out = Vec::with_capacity(n);
    for (index, task) in tasks.iter().enumerate() {
        if index > 0 && index % period == 0 {
            macros = extract_macros(&proofs);
        }
        let mut atoms = prims.clone();
        for m in &macros {
            if !atoms.contains(&m.body) {
                atoms.push(m.body.clone());
            }
        }
        let errs = |w: &Option<Vec<N6Op>>| {
            w.as_ref()
                .is_some_and(|p| apply_chain(p, &task.test.0) != task.test.1)
        };
        let (evaluated_exact, win_exact, stop_exact) =
            search_n6_with_stop(task, &n6_space(&atoms, depth));
        let (generated_oe, win_oe, stop_oe) = search_n6_obs_equiv(task, &atoms, depth);
        let (generated_no_macros, win_no_macros, stop_no_macros) =
            search_n6_obs_equiv(task, &prims, depth);
        out.push(ObsEquivDiag {
            index,
            macros: macros.len(),
            evaluated_exact,
            generated_oe,
            stop_exact,
            stop_oe,
            same_winner: win_exact == win_oe,
            false_act_oe: errs(&win_oe),
            generated_no_macros,
            stop_no_macros,
            false_act_no_macros: errs(&win_no_macros),
        });
        if let Some(p) = win_exact {
            proofs.push(p);
        }
    }
    out
}

/// Por que a busca N6 parou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchStop {
    /// Certificou uma única saída.
    Certified,
    /// Uma segunda saída distinta apareceu.
    Ambiguous,
    /// Parada em sucesso: teto de massa exato superado (C-03, default-off).
    BoundMass,
    /// Esgotou o espaço sem nenhum programa que explicasse os pares.
    Exhausted,
}

/// Registro por tarefa do diagnóstico N6.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskDiag {
    /// Índice da tarefa no currículo.
    pub index: usize,
    /// Candidatos avaliados até a parada.
    pub evaluated: usize,
    /// Houve certificado.
    pub solved: bool,
    /// Motivo da parada.
    pub stop: SearchStop,
    /// Macros aceitas até esta tarefa.
    pub macros: usize,
    /// Tamanho do espaço enumerado nesta tarefa.
    pub space_size: usize,
    /// 1ª posição (1-based) de programa consistente; `space_size` se nenhum.
    pub first_fit: usize,
    /// 1ª posição em que a massa MDL vista supera o teto restante (test-free).
    pub first_bound: usize,
    /// Vencedor existe mas erra o teste (medicao do diag; nao alimenta busca/teto).
    pub false_act: bool,
    /// Melhor massa MDL vista ate a parada do teto (test-free).
    pub best_mass_final: f64,
    /// Candidatos avaliados pela busca bound (SuffixMass) na mesma tarefa/espaco (C-03).
    pub evaluated_bound: usize,
    /// Vencedor da busca bound existe mas erra o teste (medicao; nao alimenta a busca).
    pub bound_false_act: bool,
}

/// Posições de compressão **sem usar o teste** (C-02n).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TestFreePositions {
    /// 1-based do 1º programa consistente com treino+validação; `space_size` se nenhum.
    pub first_fit: usize,
    /// 1-based em que a melhor massa MDL vista supera o teto restante; `space_size` se nunca.
    pub first_bound: usize,
    /// Melhor massa MDL vista ate a parada do teto.
    pub best_mass_final: f64,
}

/// Custo MDL de um operador em bits, reusando a regra do N5
/// (`arena.rs`: 16 por primitiva, 24 para par de cores) e `MACRO_OP_BITS`
/// para os operadores held-out.
pub fn op_cost(op: N6Op) -> usize {
    match op {
        N6Op::N5(Transform::ColorSwap(..)) => 24,
        _ => MACRO_OP_BITS,
    }
}

/// Estratégia do teto do `first_bound`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundKind {
    /// `remaining * 2^{-c_min}` (default histórico).
    CountTimesMin,
    /// Soma exata das massas restantes (C-02s; default-off).
    SuffixMass,
}

/// Varre o espaço **sem tocar em `task.test`** (nem `test.0` nem `test.1`).
pub fn test_free_positions(task: &Task, space: &[Vec<N6Op>]) -> TestFreePositions {
    test_free_positions_with(task, space, BoundKind::CountTimesMin)
}

/// [`test_free_positions`] com a estratégia de teto explícita.
pub fn test_free_positions_with(
    task: &Task,
    space: &[Vec<N6Op>],
    bound: BoundKind,
) -> TestFreePositions {
    let n = space.len();
    if n == 0 {
        return TestFreePositions {
            first_fit: 0,
            first_bound: 0,
            best_mass_final: 0.0,
        };
    }
    let cost = |p: &Vec<N6Op>| -> usize { p.iter().map(|op| op_cost(*op)).sum() };
    let costs: Vec<usize> = space.iter().map(cost).collect();
    let c_min = costs.iter().copied().min().unwrap_or(0);
    let mut suffix = vec![0.0f64; n + 1];
    if bound == BoundKind::SuffixMass {
        for k in (0..n).rev() {
            suffix[k] = suffix[k + 1] + 2f64.powi(-(costs[k] as i32));
        }
    }
    let mut first_fit = n;
    let mut first_bound = n;
    let mut best_mass = 0.0f64;
    for (k, p) in space.iter().enumerate() {
        let fits = task.train.iter().all(|(i, o)| apply_chain(p, i) == *o)
            && task.validation.iter().all(|(i, o)| apply_chain(p, i) == *o);
        if !fits {
            continue;
        }
        if first_fit == n {
            first_fit = k + 1;
        }
        let mass = 2f64.powi(-(costs[k] as i32));
        if mass > best_mass {
            best_mass = mass;
        }
        let remaining = n - (k + 1);
        let upper = match bound {
            BoundKind::CountTimesMin => remaining as f64 * 2f64.powi(-(c_min as i32)),
            BoundKind::SuffixMass => suffix[k + 1],
        };
        if best_mass > upper {
            first_bound = k + 1;
            break;
        }
    }
    TestFreePositions {
        first_fit,
        first_bound,
        best_mass_final: best_mass,
    }
}

/// Busca até certificado único (treino+validação) ou ambiguidade/esgotamento.
///
/// A unicidade é por **grupo de saída** no input de teste: dois programas que
/// explicam os pares e produzem a MESMA saída não são ambiguidade; a segunda
/// saída distinta corta a busca. Devolve `(candidatos avaliados, vencedor)`.
pub fn search_n6(task: &Task, space: &[Vec<N6Op>]) -> (usize, Option<Vec<N6Op>>) {
    let (evaluated, winner, _) = search_n6_with_stop(task, space);
    (evaluated, winner)
}

/// Como [`search_n6`], expondo também o motivo da parada.
pub fn search_n6_with_stop(
    task: &Task,
    space: &[Vec<N6Op>],
) -> (usize, Option<Vec<N6Op>>, SearchStop) {
    let mut evaluated = 0usize;
    let mut winner: Option<Vec<N6Op>> = None;
    let mut winner_out: Option<Grid> = None;
    for p in space {
        evaluated += 1;
        let fits = task.train.iter().all(|(i, o)| apply_chain(p, i) == *o)
            && task.validation.iter().all(|(i, o)| apply_chain(p, i) == *o);
        if !fits {
            continue;
        }
        let out = apply_chain(p, &task.test.0);
        match &winner_out {
            None => {
                winner_out = Some(out);
                winner = Some(p.clone());
            }
            Some(known) if *known == out => {}
            Some(_) => return (evaluated, None, SearchStop::Ambiguous),
        }
    }
    let stop = if winner.is_some() {
        SearchStop::Certified
    } else {
        SearchStop::Exhausted
    };
    (evaluated, winner, stop)
}

/// Busca com parada em sucesso por teto de massa (C-03, default-off via [`BoundKind`]).
///
/// `CountTimesMin` delega a busca exata ([`search_n6_with_stop`]). `SuffixMass`:
/// para quando a melhor massa MDL vista supera a soma das massas restantes
/// (nenhum programa restante empata/vence o melhor) **sem** empate de massa no
/// topo com saída distinta; empate no topo nunca vira ato. O fit usa só
/// treino+validação; a saída é comparada no input de teste apenas para agrupar
/// hipóteses (como na busca exata) — `test.1` nunca é lido aqui.
pub fn search_n6_with_stop_bound(
    task: &Task,
    space: &[Vec<N6Op>],
    bound: BoundKind,
) -> (usize, Option<Vec<N6Op>>, SearchStop) {
    if bound == BoundKind::CountTimesMin {
        return search_n6_with_stop(task, space);
    }
    let n = space.len();
    let costs: Vec<usize> = space
        .iter()
        .map(|p| p.iter().map(|op| op_cost(*op)).sum())
        .collect();
    let mut suffix = vec![0.0f64; n + 1];
    for k in (0..n).rev() {
        suffix[k] = suffix[k + 1] + 2f64.powi(-(costs[k] as i32));
    }
    let mut evaluated = 0usize;
    let mut best: Option<Vec<N6Op>> = None;
    let mut best_out: Option<Grid> = None;
    let mut best_mass = 0.0f64;
    let mut tie_ambiguous = false;
    for (k, p) in space.iter().enumerate() {
        evaluated += 1;
        let fits = task.train.iter().all(|(i, o)| apply_chain(p, i) == *o)
            && task.validation.iter().all(|(i, o)| apply_chain(p, i) == *o);
        if fits {
            let mass = 2f64.powi(-(costs[k] as i32));
            let out = apply_chain(p, &task.test.0);
            if best.is_none() || mass > best_mass {
                best = Some(p.clone());
                best_out = Some(out);
                best_mass = mass;
                tie_ambiguous = false;
            } else if mass == best_mass && best_out.as_ref() != Some(&out) {
                tie_ambiguous = true;
            }
        }
        if best.is_some() && !tie_ambiguous && best_mass > suffix[k + 1] {
            return (evaluated, best, SearchStop::BoundMass);
        }
    }
    if tie_ambiguous {
        return (evaluated, None, SearchStop::Ambiguous);
    }
    let stop = if best.is_some() {
        SearchStop::Certified
    } else {
        SearchStop::Exhausted
    };
    (evaluated, best, stop)
}

/// Currículo E1: `n` tarefas de treino, extração MDL a cada `period` provas.
///
/// `yoked` usa os corpos das macros invertidos (controle A2). Biblioteca
/// inicial = somente primitivas de treino. `depth` é a profundidade do espaço
/// de busca em átomos (default histórico = 2).
pub fn e1_curriculum(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    extract: bool,
    yoked: bool,
    period: usize,
) -> E1Report {
    e1_curriculum_with_depth(n, seed, train_lib, extract, yoked, period, 2)
}

/// [`e1_curriculum`] com profundidade explícita do espaço de busca.
pub fn e1_curriculum_with_depth(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    extract: bool,
    yoked: bool,
    period: usize,
    depth: usize,
) -> E1Report {
    assert!(n >= 2, "E1 exige ao menos 2 tarefas");
    assert!(period >= 1, "periodo invalido");
    assert!(depth >= 1, "profundidade invalida");
    let tasks: Vec<Task> = (0..n)
        .map(|i| n6_generate_chain(seed.wrapping_add(i as u64), train_lib).task)
        .collect();
    run_e1(&tasks, train_lib, extract, yoked, period, depth)
}

/// Currículo E1 em rampa: mesma cadeia-base truncada, comprimento 2→6 a cada
/// 10 tarefas (fácil→difícil), para o extrator ver prefixos recorrentes.
pub fn e1_curriculum_ramp(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    yoked: bool,
    period: usize,
    depth: usize,
) -> E1Report {
    e1_curriculum_ramp_with(n, seed, train_lib, yoked, period, depth, 3, 1)
}

/// [`e1_curriculum_ramp`] com número explícito de pares de treino/validação.
#[allow(clippy::too_many_arguments)]
pub fn e1_curriculum_ramp_with(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    yoked: bool,
    period: usize,
    depth: usize,
    train_pairs: usize,
    val_pairs: usize,
) -> E1Report {
    assert!(n >= 2, "E1 exige ao menos 2 tarefas");
    assert!(period >= 1, "periodo invalido");
    assert!(depth >= 1, "profundidade invalida");
    assert!(!train_lib.is_empty(), "biblioteca de treino vazia");
    let tasks = ramp_tasks(n, seed, train_lib, train_pairs, val_pairs);
    run_e1(&tasks, train_lib, true, yoked, period, depth)
}

/// Currículo em rampa com busca bound (C-03, default-off): `SuffixMass` no search.
#[allow(clippy::too_many_arguments)]
pub fn e1_curriculum_ramp_bound_with(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    yoked: bool,
    period: usize,
    depth: usize,
    train_pairs: usize,
    val_pairs: usize,
) -> E1Report {
    assert!(n >= 2, "E1 exige ao menos 2 tarefas");
    assert!(period >= 1, "periodo invalido");
    assert!(depth >= 1, "profundidade invalida");
    assert!(!train_lib.is_empty(), "biblioteca de treino vazia");
    let tasks = ramp_tasks(n, seed, train_lib, train_pairs, val_pairs);
    run_e1_mode(
        &tasks,
        train_lib,
        true,
        yoked,
        period,
        depth,
        BoundKind::SuffixMass,
    )
}

/// Tarefa determinística por seed a partir de uma cadeia dada (C-07).
pub fn task_from_chain(chain: &[N6Op], train_pairs: usize, val_pairs: usize, seed: u64) -> Task {
    let mut st = seed;
    Task {
        train: pairs_for(chain, train_pairs, &mut st),
        validation: pairs_for(chain, val_pairs, &mut st),
        test: pairs_for(chain, 1, &mut st)[0].clone(),
    }
}

/// Tarefas da rampa: mesma cadeia-base truncada, comprimento 2→6 a cada 10.
pub fn ramp_tasks(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    train_pairs: usize,
    val_pairs: usize,
) -> Vec<Task> {
    let mut st = seed;
    let base: Vec<N6Op> = (0..6)
        .map(|_| N6Op::N5(train_lib[(splitmix64(&mut st) as usize) % train_lib.len()]))
        .collect();
    (0..n)
        .map(|i| {
            let len = (2 + i / 10).min(base.len());
            let chain = &base[..len];
            let mut sti = seed.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9));
            Task {
                train: pairs_for(chain, train_pairs, &mut sti),
                validation: pairs_for(chain, val_pairs, &mut sti),
                test: pairs_for(chain, 1, &mut sti)[0].clone(),
            }
        })
        .collect()
}

fn run_e1(
    tasks: &[Task],
    train_lib: &[Transform],
    extract: bool,
    yoked: bool,
    period: usize,
    depth: usize,
) -> E1Report {
    run_e1_mode(
        tasks,
        train_lib,
        extract,
        yoked,
        period,
        depth,
        BoundKind::CountTimesMin,
    )
}

fn run_e1_mode(
    tasks: &[Task],
    train_lib: &[Transform],
    extract: bool,
    yoked: bool,
    period: usize,
    depth: usize,
    mode: BoundKind,
) -> E1Report {
    let prims: Vec<N6Op> = train_lib.iter().map(|t| N6Op::N5(*t)).collect();
    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut macros: Vec<Macro> = Vec::new();
    let mut report = E1Report::default();
    for (i, task) in tasks.iter().enumerate() {
        if extract && i > 0 && i % period == 0 {
            macros = extract_macros(&proofs);
        }
        let mut atoms: Vec<Vec<N6Op>> = prims.iter().map(|op| vec![*op]).collect();
        for m in &macros {
            let body = if yoked {
                m.body.iter().rev().copied().collect::<Vec<_>>()
            } else {
                m.body.clone()
            };
            if !atoms.contains(&body) {
                atoms.push(body);
            }
        }
        let space = n6_space(&atoms, depth);
        let (evaluated, winner, _stop) = search_n6_with_stop_bound(task, &space, mode);
        report.search_curve.push(evaluated);
        if let Some(proof) = winner {
            report.solved += 1;
            if apply_chain(&proof, &task.test.0) != task.test.1 {
                report.false_act += 1;
            }
            proofs.push(proof);
        }
    }
    report.macros = macros.len();
    let first = report.search_curve.first().copied().unwrap_or(0);
    let last = report.search_curve.last().copied().unwrap_or(0);
    report.compression = if first > 0 {
        1.0 - last as f64 / first as f64
    } else {
        0.0
    };
    report
}

/// Diagnóstico por tarefa do currículo em rampa (1 seed): motivo de parada.
pub fn e1_per_task_diag(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    period: usize,
    depth: usize,
    train_pairs: usize,
    val_pairs: usize,
) -> Vec<TaskDiag> {
    e1_per_task_diag_with_bound(
        n,
        seed,
        train_lib,
        period,
        depth,
        train_pairs,
        val_pairs,
        BoundKind::CountTimesMin,
    )
}

/// [`e1_per_task_diag`] com estrategia de teto explicita (C-02s; default-off no probe).
#[allow(clippy::too_many_arguments)]
pub fn e1_per_task_diag_with_bound(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    period: usize,
    depth: usize,
    train_pairs: usize,
    val_pairs: usize,
    bound: BoundKind,
) -> Vec<TaskDiag> {
    assert!(n >= 2, "E1 exige ao menos 2 tarefas");
    assert!(period >= 1, "periodo invalido");
    assert!(depth >= 1, "profundidade invalida");
    assert!(!train_lib.is_empty(), "biblioteca de treino vazia");
    let tasks = ramp_tasks(n, seed, train_lib, train_pairs, val_pairs);
    let prims: Vec<N6Op> = train_lib.iter().map(|t| N6Op::N5(*t)).collect();
    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut macros: Vec<Macro> = Vec::new();
    let mut out = Vec::with_capacity(n);
    for (i, task) in tasks.iter().enumerate() {
        if i > 0 && i % period == 0 {
            macros = extract_macros(&proofs);
        }
        let mut atoms: Vec<Vec<N6Op>> = prims.iter().map(|op| vec![*op]).collect();
        for m in &macros {
            if !atoms.contains(&m.body) {
                atoms.push(m.body.clone());
            }
        }
        let space = n6_space(&atoms, depth);
        let positions = test_free_positions_with(task, &space, bound);
        let (evaluated, winner, stop) = search_n6_with_stop(task, &space);
        let (evaluated_bound, winner_bound, _stop_bound) =
            search_n6_with_stop_bound(task, &space, BoundKind::SuffixMass);
        let bound_false_act = winner_bound
            .as_ref()
            .is_some_and(|p| apply_chain(p, &task.test.0) != task.test.1);
        if let Some(p) = &winner {
            proofs.push(p.clone());
        }
        let false_act = winner
            .as_ref()
            .is_some_and(|p| apply_chain(p, &task.test.0) != task.test.1);
        out.push(TaskDiag {
            index: i,
            evaluated,
            solved: winner.is_some(),
            stop,
            macros: macros.len(),
            space_size: space.len(),
            first_fit: positions.first_fit,
            first_bound: positions.first_bound,
            false_act,
            best_mass_final: positions.best_mass_final,
            evaluated_bound,
            bound_false_act,
        });
    }
    out
}

/// Decisão GO do E1 por seed (spec §5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum E1Verdict {
    /// Sem números suficientes (curva curta).
    Unknown,
    /// Compressão ≥ 50% e yoked não acompanha nem atinge 50%.
    Go,
    /// Não atingiu um dos critérios.
    NoGo,
}

/// Classificação da falha de uma seed (HITL-E1-2 — obrigatória na sonda).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum E1SeedFailClass {
    /// Seed `GO_seed`.
    None,
    /// Biblioteca A1 vazia após extração/seleção.
    MacrosZero,
    /// Yoked não discrimina ou ≥ 0,50.
    Yoked,
    /// Baseline A0 ≥ 0,50 (artefato de currículo/métrica).
    A0,
    /// Falso-ato &gt; 0.
    FalseAct,
    /// A1 &lt; 0,50 sem encaixar nas classes acima.
    CompressionLow,
}

/// HITL-E1-1: `GO_seed` canônico (A0/A1/A2 + false_act).
///
/// `GO ⇔ A1≥0,50 ∧ A2&lt;A1 ∧ A2&lt;0,50 ∧ A0&lt;0,50 ∧ false_act=0`.
pub fn e1_verdict_seed(
    a0_compression: f64,
    a1_compression: f64,
    a2_compression: f64,
    false_act: usize,
) -> E1Verdict {
    if false_act > 0 {
        return E1Verdict::NoGo;
    }
    if a1_compression >= 0.50
        && a2_compression < a1_compression
        && a2_compression < 0.50
        && a0_compression < 0.50
    {
        E1Verdict::Go
    } else {
        E1Verdict::NoGo
    }
}

/// Classifica por que a seed não é `GO_seed` (HITL-E1-2).
pub fn classify_e1_seed_fail(
    a0_compression: f64,
    a1_compression: f64,
    a2_compression: f64,
    false_act: usize,
    macros_a1: usize,
) -> E1SeedFailClass {
    if e1_verdict_seed(a0_compression, a1_compression, a2_compression, false_act) == E1Verdict::Go
    {
        return E1SeedFailClass::None;
    }
    if false_act > 0 {
        return E1SeedFailClass::FalseAct;
    }
    if a0_compression >= 0.50 {
        return E1SeedFailClass::A0;
    }
    if macros_a1 == 0 {
        return E1SeedFailClass::MacrosZero;
    }
    if a2_compression >= 0.50 || a2_compression >= a1_compression {
        return E1SeedFailClass::Yoked;
    }
    E1SeedFailClass::CompressionLow
}

/// HITL-E1-2: quórum de **sonda** — `go_seeds * 5 >= 4 * n_seeds` (ex.: ≥4/5)
/// e toda seed que falha traz classe ≠ [`E1SeedFailClass::None`].
pub fn e1_sonda_verdict(seed_go: &[bool], fail_class: &[E1SeedFailClass]) -> E1Verdict {
    let n = seed_go.len();
    if n < 5 || fail_class.len() != n {
        return E1Verdict::Unknown;
    }
    let mut go_n = 0usize;
    for i in 0..n {
        if seed_go[i] {
            go_n += 1;
            continue;
        }
        if fail_class[i] == E1SeedFailClass::None {
            return E1Verdict::NoGo;
        }
    }
    if go_n * 5 >= 4 * n {
        E1Verdict::Go
    } else {
        E1Verdict::NoGo
    }
}

/// HITL-E1-2: gate de **produto/CI** — exige 5/5 (todas as seeds GO).
pub fn e1_product_verdict(seed_go: &[bool]) -> E1Verdict {
    let n = seed_go.len();
    if n < 5 {
        return E1Verdict::Unknown;
    }
    if seed_go.iter().all(|&g| g) {
        E1Verdict::Go
    } else {
        E1Verdict::NoGo
    }
}

/// Legado (pré HITL-E1-1): só A1/A2, sem A0.
///
/// Preferir [`e1_verdict_seed`] em sondas novas.
pub fn e1_verdict(learned: &E1Report, yoked: &E1Report) -> E1Verdict {
    if learned.search_curve.len() < 2 {
        return E1Verdict::Unknown;
    }
    if learned.compression >= 0.50
        && yoked.compression < learned.compression
        && yoked.compression < 0.50
    {
        E1Verdict::Go
    } else {
        E1Verdict::NoGo
    }
}

/// HITL-E1-3: stub — extensão MDL externa só com feature `n6_mdl_ext` (off no default).
#[must_use]
pub fn n6_mdl_ext_enabled() -> bool {
    cfg!(feature = "n6_mdl_ext")
}

/// HITL-E1-4 (default-off): 1º programa consistente treino+val — **não** lê `task.test`.
///
/// Não substitui [`search_n6_with_stop`] (produção). Devolve `(posição 1-based, programa)`.
pub fn search_n6_first_consistent(
    task: &Task,
    space: &[Vec<N6Op>],
) -> (usize, Option<Vec<N6Op>>) {
    for (k, p) in space.iter().enumerate() {
        let fits = task.train.iter().all(|(i, o)| apply_chain(p, i) == *o)
            && task.validation.iter().all(|(i, o)| apply_chain(p, i) == *o);
        if fits {
            return (k + 1, Some(p.clone()));
        }
    }
    (space.len(), None)
}

/// Macro candidata: subcadeia recorrente aceita pelo MDL de duas partes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Macro {
    /// Corpo da macro.
    pub body: Vec<N6Op>,
    /// Ocorrências no corpus de provas.
    pub uses: usize,
}

/// Custo declarado de um operador na descrição (bits).
pub const MACRO_OP_BITS: usize = 16;
/// Custo de um ponteiro de uso (bits).
pub const MACRO_USE_BITS: usize = 8;

/// Extrai macros de provas fechadas (subcadeias de 2..=3 operadores) e aceita
/// por MDL de duas partes.
///
/// * benefício = `(len - 1) * usos * MACRO_OP_BITS` (cada uso economiza
///   `len - 1` operadores);
/// * custo = `len * MACRO_OP_BITS + usos * MACRO_USE_BITS` (descrever o corpo
///   mais um ponteiro por uso);
/// * aceita se `benefício > custo` e `usos >= 2`.
///
/// Ordenação determinística: maior benefício primeiro, desempate pelo corpo.
pub fn extract_macros(proofs: &[Vec<N6Op>]) -> Vec<Macro> {
    use std::collections::BTreeMap;
    let mut counts: BTreeMap<String, (Vec<N6Op>, usize)> = BTreeMap::new();
    for proof in proofs {
        for len in 2..=3usize {
            for window in proof.windows(len) {
                let key = format!("{window:?}");
                let entry = counts.entry(key).or_insert_with(|| (window.to_vec(), 0));
                entry.1 += 1;
            }
        }
    }
    let mut out: Vec<Macro> = counts
        .into_values()
        .filter_map(|(body, uses)| {
            if uses < 2 {
                return None;
            }
            let benefit = (body.len() - 1) * uses * MACRO_OP_BITS;
            let cost = body.len() * MACRO_OP_BITS + uses * MACRO_USE_BITS;
            (benefit > cost).then_some(Macro { body, uses })
        })
        .collect();
    out.sort_by(|a, b| {
        let ba = (a.body.len() - 1) * a.uses;
        let bb = (b.body.len() - 1) * b.uses;
        bb.cmp(&ba)
            .then_with(|| format!("{:?}", a.body).cmp(&format!("{:?}", b.body)))
    });
    out
}

/// C-09 (default-off): mantém só provas com `len >= min_len` antes da extração.
///
/// Descarta atalhos curtos que não carregam o motivo de 3 ops. Não altera a
/// busca de produção — só o corpus passado a [`extract_macros`].
pub fn proofs_min_len(proofs: &[Vec<N6Op>], min_len: usize) -> Vec<Vec<N6Op>> {
    proofs
        .iter()
        .filter(|p| p.len() >= min_len)
        .cloned()
        .collect()
}

/// C-10 (default-off): extrator com piso MDL soft só para corpos de 3 ops.
///
/// * `len == 3`: aceita se `uses ≥ 2` (sem `benefício > custo`).
/// * `len == 2`: mesmo MDL estrito de [`extract_macros`].
///
/// Não altera a busca de produção.
pub fn extract_macros_soft(proofs: &[Vec<N6Op>]) -> Vec<Macro> {
    use std::collections::BTreeMap;
    let mut counts: BTreeMap<String, (Vec<N6Op>, usize)> = BTreeMap::new();
    for proof in proofs {
        for len in 2..=3usize {
            for window in proof.windows(len) {
                let key = format!("{window:?}");
                let entry = counts.entry(key).or_insert_with(|| (window.to_vec(), 0));
                entry.1 += 1;
            }
        }
    }
    let mut out: Vec<Macro> = counts
        .into_values()
        .filter_map(|(body, uses)| {
            if uses < 2 {
                return None;
            }
            if body.len() == 3 {
                return Some(Macro { body, uses });
            }
            let benefit = (body.len() - 1) * uses * MACRO_OP_BITS;
            let cost = body.len() * MACRO_OP_BITS + uses * MACRO_USE_BITS;
            (benefit > cost).then_some(Macro { body, uses })
        })
        .collect();
    out.sort_by(|a, b| {
        let ba = (a.body.len() - 1) * a.uses;
        let bb = (b.body.len() - 1) * b.uses;
        bb.cmp(&ba)
            .then_with(|| format!("{:?}", a.body).cmp(&format!("{:?}", b.body)))
    });
    out
}

/// Mediana de `first_fit` (elemento central superior) sobre um holdout — C-11.
fn median_first_fit(tasks: &[Task], atoms: &[Vec<N6Op>], depth: usize) -> usize {
    if tasks.is_empty() {
        return 0;
    }
    let space = n6_space(atoms, depth);
    let mut fits: Vec<usize> = tasks
        .iter()
        .map(|t| test_free_positions(t, &space).first_fit)
        .collect();
    fits.sort_unstable();
    fits[fits.len() / 2]
}

/// C-11 (default-off): entre candidatas MDL, fica com as que reduzem a mediana
/// de `first_fit` no holdout vs. só primitivas (princípio search-cost).
///
/// Não lê `task.test`. Não altera o extrator de produção.
pub fn select_macros_by_search_cost(
    candidates: &[Macro],
    holdout: &[Task],
    prims: &[N6Op],
    depth: usize,
) -> Vec<Macro> {
    if holdout.is_empty() || candidates.is_empty() {
        return Vec::new();
    }
    let prim_atoms: Vec<Vec<N6Op>> = prims.iter().map(|op| vec![*op]).collect();
    let baseline = median_first_fit(holdout, &prim_atoms, depth);
    candidates
        .iter()
        .filter(|m| {
            let mut atoms = prim_atoms.clone();
            if !atoms.contains(&m.body) {
                atoms.push(m.body.clone());
            }
            median_first_fit(holdout, &atoms, depth) < baseline
        })
        .cloned()
        .collect()
}

/// Mediana de `norm = first_fit/|espaço|` no holdout (C-13).
fn median_norm(tasks: &[Task], atoms: &[Vec<N6Op>], depth: usize) -> f64 {
    if tasks.is_empty() {
        return 0.0;
    }
    let space = n6_space(atoms, depth);
    let n = space.len().max(1);
    let mut norms: Vec<f64> = tasks
        .iter()
        .map(|t| test_free_positions(t, &space).first_fit as f64 / n as f64)
        .collect();
    norms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    norms[norms.len() / 2]
}

/// C-13 (default-off): seleção gulosa de conjunto por queda de `med(norm)`.
///
/// Adiciona até `b_max` macros; para se o ganho &lt; `eps`. Não lê `task.test`.
pub fn select_macros_set_greedy(
    candidates: &[Macro],
    holdout: &[Task],
    prims: &[N6Op],
    depth: usize,
    b_max: usize,
    eps: f64,
) -> Vec<Macro> {
    if holdout.is_empty() || candidates.is_empty() || b_max == 0 {
        return Vec::new();
    }
    let prim_atoms: Vec<Vec<N6Op>> = prims.iter().map(|op| vec![*op]).collect();
    let mut remaining: Vec<Macro> = candidates.to_vec();
    // Ordem estável para desempate determinístico.
    remaining.sort_by(|a, b| format!("{:?}", a.body).cmp(&format!("{:?}", b.body)));
    let mut selected: Vec<Macro> = Vec::new();
    while selected.len() < b_max && !remaining.is_empty() {
        let mut atoms = prim_atoms.clone();
        for m in &selected {
            if !atoms.contains(&m.body) {
                atoms.push(m.body.clone());
            }
        }
        let baseline = median_norm(holdout, &atoms, depth);
        let mut best_i: Option<usize> = None;
        let mut best_norm = baseline;
        for (i, cand) in remaining.iter().enumerate() {
            let mut trial = atoms.clone();
            if !trial.contains(&cand.body) {
                trial.push(cand.body.clone());
            }
            let nrm = median_norm(holdout, &trial, depth);
            if baseline - nrm >= eps && nrm < best_norm {
                best_norm = nrm;
                best_i = Some(i);
            }
        }
        match best_i {
            Some(i) => selected.push(remaining.remove(i)),
            None => break,
        }
    }
    selected
}

/// Política de seleção de macros no currículo C-12/C-13 (default-off).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MacroSelectKind {
    /// C-11/C-12: todas as candidatas que batem o baseline (1-a-1).
    OneByOne,
    /// C-13: conjunto guloso.
    SetGreedy {
        /// Teto de macros na lib.
        b_max: usize,
        /// Ganho mínimo em mediana de norm.
        eps: f64,
    },
}

/// C-11: tarefas de famílias recorrentes (motivos de 3 ops plantados).
///
/// Cada tarefa instancia `motifs[i % n_motifs]` com pares frescos. Evita a
/// rampa fácil→difícil, onde `busca_1` é estruturalmente baixo.
pub fn motif_family_tasks(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    n_motifs: usize,
    train_pairs: usize,
    val_pairs: usize,
) -> Vec<Task> {
    assert!(n >= 2, "E1 exige ao menos 2 tarefas");
    assert!(n_motifs >= 1, "precisa de motivos");
    assert!(train_lib.len() >= 2, "biblioteca de treino curta");
    let mut st = seed;
    let mut motifs: Vec<Vec<N6Op>> = Vec::with_capacity(n_motifs);
    let mut guard = 0usize;
    while motifs.len() < n_motifs {
        guard += 1;
        assert!(guard < 10_000, "falha ao amostrar motivos distintos");
        let m: Vec<N6Op> = (0..3)
            .map(|_| {
                // Evita Identity (índice 0) como C-10 — operações não-triviais.
                let idx = 1 + (splitmix64(&mut st) as usize) % (train_lib.len() - 1);
                N6Op::N5(train_lib[idx])
            })
            .collect();
        if !motifs.iter().any(|x| x == &m) {
            motifs.push(m);
        }
    }
    (0..n)
        .map(|i| {
            let chain = &motifs[i % motifs.len()];
            let mut sti = seed.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9));
            Task {
                train: pairs_for(chain, train_pairs, &mut sti),
                validation: pairs_for(chain, val_pairs, &mut sti),
                test: pairs_for(chain, 1, &mut sti)[0].clone(),
            }
        })
        .collect()
}

/// Currículo E1 C-11: curva em `first_fit` + seleção de macro por custo de busca.
///
/// `extract=false` ⇒ A0. `yoked=true` inverte corpos após a seleção (A2).
#[allow(clippy::too_many_arguments)]
pub fn e1_curriculum_first_fit_motifs(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    extract: bool,
    yoked: bool,
    period: usize,
    depth: usize,
    n_motifs: usize,
    train_pairs: usize,
    val_pairs: usize,
) -> E1Report {
    assert!(period >= 1, "periodo invalido");
    assert!(depth >= 1, "profundidade invalida");
    let tasks = motif_family_tasks(n, seed, train_lib, n_motifs, train_pairs, val_pairs);
    run_e1_first_fit(&tasks, train_lib, extract, yoked, period, depth)
}

/// Relatório C-12: curvas `first_fit` + `|espaço|` e compressão por bloco normado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct E1FitSpaceReport {
    /// `first_fit` por tarefa (test-free).
    pub first_fits: Vec<usize>,
    /// Tamanho do espaço por tarefa.
    pub space_sizes: Vec<usize>,
    /// Tarefas com certificado.
    pub solved: usize,
    /// Falsos-atos (medição; não alimenta métrica).
    pub false_act: usize,
    /// Macros finais (após última extração ou lib fixa).
    pub macros_final: Vec<Macro>,
    /// Compressão `block_median_norm_compression` com K do currículo.
    pub compression: f64,
}

/// C-12: `1 − med(norm_últimos K) / med(norm_primeiros K)`,
/// `norm_i = first_fit_i / space_size_i`.
pub fn block_median_norm_compression(
    first_fits: &[usize],
    space_sizes: &[usize],
    k: usize,
) -> f64 {
    let n = first_fits.len();
    if n != space_sizes.len() || n < 2 || k == 0 || k > n {
        return 0.0;
    }
    let norm = |i: usize| -> f64 {
        let s = space_sizes[i];
        if s == 0 {
            0.0
        } else {
            first_fits[i] as f64 / s as f64
        }
    };
    let mut first: Vec<f64> = (0..k).map(norm).collect();
    let mut last: Vec<f64> = (n - k..n).map(norm).collect();
    first.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    last.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let med_first = first[first.len() / 2];
    let med_last = last[last.len() / 2];
    if med_first <= 0.0 {
        0.0
    } else {
        1.0 - med_last / med_first
    }
}

/// Currículo C-12: motivos + `first_fit`/`|espaço|` + compressão de bloco.
///
/// * `fixed_macros = None` e `extract = true` → A1 (aprende, 1-a-1).
/// * `fixed_macros = None` e `extract = false` → A0.
/// * `fixed_macros = Some(lib)` → A2 cross-seed (sem extrair, sem inverter).
#[allow(clippy::too_many_arguments)]
pub fn e1_curriculum_c12(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    extract: bool,
    fixed_macros: Option<&[Macro]>,
    period: usize,
    depth: usize,
    n_motifs: usize,
    train_pairs: usize,
    val_pairs: usize,
    block_k: usize,
) -> E1FitSpaceReport {
    e1_curriculum_c12_select(
        n,
        seed,
        train_lib,
        extract,
        fixed_macros,
        period,
        depth,
        n_motifs,
        train_pairs,
        val_pairs,
        block_k,
        MacroSelectKind::OneByOne,
    )
}

/// Como [`e1_curriculum_c12`] com política de seleção explícita (C-13).
#[allow(clippy::too_many_arguments)]
pub fn e1_curriculum_c12_select(
    n: usize,
    seed: u64,
    train_lib: &[Transform],
    extract: bool,
    fixed_macros: Option<&[Macro]>,
    period: usize,
    depth: usize,
    n_motifs: usize,
    train_pairs: usize,
    val_pairs: usize,
    block_k: usize,
    select: MacroSelectKind,
) -> E1FitSpaceReport {
    assert!(period >= 1, "periodo invalido");
    assert!(depth >= 1, "profundidade invalida");
    assert!(block_k >= 1, "bloco K invalido");
    let tasks = motif_family_tasks(n, seed, train_lib, n_motifs, train_pairs, val_pairs);
    run_e1_fit_space(
        &tasks,
        train_lib,
        extract,
        fixed_macros,
        period,
        depth,
        block_k,
        select,
    )
}

/// Runner C-12/C-13: curva `(first_fit, space_size)`; macros fixas ou aprendidas.
fn run_e1_fit_space(
    tasks: &[Task],
    train_lib: &[Transform],
    extract: bool,
    fixed_macros: Option<&[Macro]>,
    period: usize,
    depth: usize,
    block_k: usize,
    select: MacroSelectKind,
) -> E1FitSpaceReport {
    let prims: Vec<N6Op> = train_lib.iter().map(|t| N6Op::N5(*t)).collect();
    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut macros: Vec<Macro> = fixed_macros.map(|m| m.to_vec()).unwrap_or_default();
    let learn = extract && fixed_macros.is_none();
    let mut report = E1FitSpaceReport::default();
    for (i, task) in tasks.iter().enumerate() {
        if learn && i > 0 && i % period == 0 {
            let candidates = extract_macros(&proofs);
            let holdout = &tasks[i.saturating_sub(period)..i];
            macros = match select {
                MacroSelectKind::OneByOne => {
                    select_macros_by_search_cost(&candidates, holdout, &prims, depth)
                }
                MacroSelectKind::SetGreedy { b_max, eps } => {
                    select_macros_set_greedy(&candidates, holdout, &prims, depth, b_max, eps)
                }
            };
        }
        let mut atoms: Vec<Vec<N6Op>> = prims.iter().map(|op| vec![*op]).collect();
        for m in &macros {
            // C-12 A2: corpos intactos (sem inverter).
            if !atoms.contains(&m.body) {
                atoms.push(m.body.clone());
            }
        }
        let space = n6_space(&atoms, depth);
        let first_fit = test_free_positions(task, &space).first_fit;
        report.first_fits.push(first_fit);
        report.space_sizes.push(space.len());
        let (_evaluated, winner, _stop) = search_n6_with_stop(task, &space);
        if let Some(proof) = winner {
            report.solved += 1;
            if apply_chain(&proof, &task.test.0) != task.test.1 {
                report.false_act += 1;
            }
            if learn {
                proofs.push(proof);
            }
        }
    }
    report.macros_final = macros;
    report.compression =
        block_median_norm_compression(&report.first_fits, &report.space_sizes, block_k);
    report
}

/// Como [`run_e1`], mas `search_curve` = `first_fit` test-free e macros passam
/// por [`select_macros_by_search_cost`] no holdout da janela anterior.
fn run_e1_first_fit(
    tasks: &[Task],
    train_lib: &[Transform],
    extract: bool,
    yoked: bool,
    period: usize,
    depth: usize,
) -> E1Report {
    let prims: Vec<N6Op> = train_lib.iter().map(|t| N6Op::N5(*t)).collect();
    let mut proofs: Vec<Vec<N6Op>> = Vec::new();
    let mut macros: Vec<Macro> = Vec::new();
    let mut report = E1Report::default();
    for (i, task) in tasks.iter().enumerate() {
        if extract && i > 0 && i % period == 0 {
            let candidates = extract_macros(&proofs);
            let holdout = &tasks[i.saturating_sub(period)..i];
            macros = select_macros_by_search_cost(&candidates, holdout, &prims, depth);
        }
        let mut atoms: Vec<Vec<N6Op>> = prims.iter().map(|op| vec![*op]).collect();
        for m in &macros {
            let body = if yoked {
                m.body.iter().rev().copied().collect::<Vec<_>>()
            } else {
                m.body.clone()
            };
            if !atoms.contains(&body) {
                atoms.push(body);
            }
        }
        let space = n6_space(&atoms, depth);
        let first_fit = test_free_positions(task, &space).first_fit;
        report.search_curve.push(first_fit);
        let (_evaluated, winner, _stop) = search_n6_with_stop(task, &space);
        if let Some(proof) = winner {
            report.solved += 1;
            if apply_chain(&proof, &task.test.0) != task.test.1 {
                report.false_act += 1;
            }
            proofs.push(proof);
        }
    }
    report.macros = macros.len();
    let first = report.search_curve.first().copied().unwrap_or(0);
    let last = report.search_curve.last().copied().unwrap_or(0);
    report.compression = if first > 0 {
        1.0 - last as f64 / first as f64
    } else {
        0.0
    };
    report
}

/// 16 grades-sonda fixas e determinísticas para equivalência de macros (C-08).
///
/// Independente de qualquer tarefa de treino ou teste (zero vazamento).
pub fn default_macro_probes() -> Vec<Grid> {
    let mut st = 0x0C08_50DAu64;
    (0..16).map(|_| random_grid(&mut st, 3)).collect()
}

/// Extrai macros agrupando subcadeias observacionalmente equivalentes (C-08, default-off).
///
/// Avalia cada janela de 2..=3 operadores nas `probes`; janelas com saída
/// idêntica em todas as sondas somam usos na mesma classe de equivalência.
/// O representante canônico é o mais curto (desempate lexicográfico).
pub fn extract_macros_equiv(proofs: &[Vec<N6Op>], probes: &[Grid]) -> Vec<Macro> {
    use std::collections::BTreeMap;
    let mut classes: BTreeMap<Vec<u8>, (Vec<N6Op>, usize)> = BTreeMap::new();
    for proof in proofs {
        for len in 2..=3usize {
            for window in proof.windows(len) {
                let state: Vec<Grid> = probes.iter().map(|g| apply_chain(window, g)).collect();
                let sig = obs_signature(&state);
                let cand = window.to_vec();
                match classes.get_mut(&sig) {
                    Some((rep, uses)) => {
                        *uses += 1;
                        let shorter = cand.len() < rep.len();
                        let tie_lex =
                            cand.len() == rep.len() && format!("{cand:?}") < format!("{rep:?}");
                        if shorter || tie_lex {
                            *rep = cand;
                        }
                    }
                    None => {
                        classes.insert(sig, (cand, 1));
                    }
                }
            }
        }
    }
    let mut out: Vec<Macro> = classes
        .into_values()
        .filter_map(|(body, uses)| {
            if uses < 2 {
                return None;
            }
            let benefit = (body.len() - 1) * uses * MACRO_OP_BITS;
            let cost = body.len() * MACRO_OP_BITS + uses * MACRO_USE_BITS;
            (benefit > cost).then_some(Macro { body, uses })
        })
        .collect();
    out.sort_by(|a, b| {
        let ba = (a.body.len() - 1) * a.uses;
        let bb = (b.body.len() - 1) * b.uses;
        bb.cmp(&ba)
            .then_with(|| format!("{:?}", a.body).cmp(&format!("{:?}", b.body)))
    });
    out
}

/// Gera uma tarefa F-CHAIN com 3 pares de treino, 1 de validação e 1 de teste.
///
/// A cadeia tem 3..=6 passos de primitivas de **treino**: profunda demais para o
/// `program_space(..., 2)` atual, mas expressável por macros aprendidas. O
/// vocabulário held-out *novo* vai para o E3 (`UnsatKind::OutOfVocabulary`),
/// não para o E1.
pub fn n6_generate_chain(seed: u64, train_lib: &[Transform]) -> N6Task {
    assert!(!train_lib.is_empty(), "biblioteca de treino vazia");
    let mut st = seed;
    let len = rand_range(&mut st, 3, 6);
    let mut chain = Vec::with_capacity(len);
    for _ in 0..len {
        let t = train_lib[(splitmix64(&mut st) as usize) % train_lib.len()];
        chain.push(N6Op::N5(t));
    }
    let train = pairs_for(&chain, 3, &mut st);
    let validation = pairs_for(&chain, 1, &mut st);
    let test = pairs_for(&chain, 1, &mut st);
    N6Task {
        family: N6Family::FChain,
        seed,
        task: Task {
            train,
            validation,
            test: test[0].clone(),
        },
        // A composição de 3+ passos não é enumerável em depth 2.
        held_out: true,
        truth: chain,
        fsm: None,
    }
}

/// Gera uma tarefa F-GRAPH-SUB: a regra reescreve um subgrafo identificado por
/// invariante (maior perímetro herda a cor do marcador), não a grade inteira.
pub fn n6_generate_graph_sub(seed: u64) -> N6Task {
    let mut st = seed;
    let chain = [N6Op::SubgraphRecolorByPerimeter];
    let train = pairs_for(&chain, 3, &mut st);
    let validation = pairs_for(&chain, 1, &mut st);
    let test = pairs_for(&chain, 1, &mut st);
    N6Task {
        family: N6Family::FGraph,
        seed,
        task: Task {
            train,
            validation,
            test: test[0].clone(),
        },
        held_out: true,
        truth: chain.to_vec(),
        fsm: None,
    }
}

// ---------------------------------------------------------------------------
// F-GRAPH-FSM: objeto-agente com estado discreto latente
// ---------------------------------------------------------------------------

/// Cor do objeto-agente na grade.
pub const AGENT_COLOR: u8 = 5;
/// Estados latentes máximos.
pub const FSM_Q: usize = 4;
/// Observações mínimas (cor à frente reduzida a 3 classes).
pub const FSM_OBS: usize = 3;

/// Ação emitida pela FSM latente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FsmAction {
    /// Gira 90°.
    Turn,
    /// Avança uma célula se couber.
    Move,
    /// Pinta a célula atual.
    Paint(u8),
    /// Para.
    Stop,
}

/// FSM latente da tarefa (`|Q| <= 4`): `(q, obs) -> (q', ação)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LatentFsm {
    /// Estado inicial.
    pub q0: usize,
    /// Tabela de transição.
    pub table: [[(usize, FsmAction); FSM_OBS]; FSM_Q],
}

impl LatentFsm {
    /// FSM aleatória determinística por seed, com ao menos um `Move` e um `Paint`.
    pub fn random(st: &mut u64) -> Self {
        let mut table = [[(0usize, FsmAction::Turn); FSM_OBS]; FSM_Q];
        for q in 0..FSM_Q {
            for o in 0..FSM_OBS {
                let q2 = (splitmix64(st) as usize) % FSM_Q;
                let act = match splitmix64(st) % 7 {
                    0 => FsmAction::Turn,
                    1 | 2 => FsmAction::Move,
                    3 => FsmAction::Paint(((splitmix64(st) % 3) + 8) as u8),
                    4 => FsmAction::Stop,
                    _ => FsmAction::Move,
                };
                table[q][o] = (q2, act);
            }
        }
        // Garantias mínimas para a tarefa ter efeito observável.
        table[0][0] = (1, FsmAction::Move);
        table[1][0] = (0, FsmAction::Paint(9));
        Self { q0: 0, table }
    }

    /// Passo da FSM.
    pub fn step(&self, q: usize, obs: u8) -> (usize, FsmAction) {
        self.table[q % FSM_Q][(obs as usize) % FSM_OBS]
    }
}

/// Estado do objeto-agente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FsmAgent {
    /// Coluna.
    pub x: usize,
    /// Linha.
    pub y: usize,
    /// Direção 0=L, 1=U, 2=R, 3=D.
    pub dir: usize,
    /// Estado latente.
    pub q: usize,
}

fn dir_delta(dir: usize) -> (isize, isize) {
    match dir % 4 {
        0 => (-1, 0),
        1 => (0, -1),
        2 => (1, 0),
        _ => (0, 1),
    }
}

/// Roda a FSM por até `steps` transições e devolve a grade final.
pub fn fsm_run(g: &Grid, agent: &FsmAgent, fsm: &LatentFsm, steps: usize) -> Grid {
    let mut out = g.clone();
    let mut a = *agent;
    for _ in 0..steps {
        let (dx, dy) = dir_delta(a.dir);
        let fx = a.x as isize + dx;
        let fy = a.y as isize + dy;
        let in_bounds = fx >= 0 && fy >= 0 && (fx as usize) < g.w && (fy as usize) < g.h;
        let obs = if in_bounds {
            g.get(fx as usize, fy as usize).unwrap_or(0)
        } else {
            2
        };
        let (q2, act) = fsm.step(a.q, obs);
        a.q = q2;
        match act {
            FsmAction::Turn => a.dir = (a.dir + 1) % 4,
            FsmAction::Move => {
                if in_bounds {
                    out.set(a.x, a.y, 0);
                    a.x = fx as usize;
                    a.y = fy as usize;
                    out.set(a.x, a.y, AGENT_COLOR);
                }
            }
            FsmAction::Paint(c) => out.set(a.x, a.y, c),
            FsmAction::Stop => break,
        }
    }
    out
}

fn fsm_pair(st: &mut u64, fsm: &LatentFsm, steps: usize) -> (Grid, Grid) {
    let w = rand_range(st, 5, 8);
    let h = rand_range(st, 5, 8);
    let mut g = Grid::new(w, h, 0);
    for y in 0..h {
        for x in 0..w {
            let v = (splitmix64(st) % 4) as u8; // 0..3
            g.set(x, y, v);
        }
    }
    let ax = rand_range(st, 0, w - 1);
    let ay = rand_range(st, 0, h - 1);
    g.set(ax, ay, AGENT_COLOR);
    let agent = FsmAgent {
        x: ax,
        y: ay,
        dir: rand_range(st, 0, 3),
        q: fsm.q0,
    };
    let out = fsm_run(&g, &agent, fsm, steps);
    (g, out)
}

/// Gera uma tarefa F-GRAPH-FSM: agente com estado latente (`|Q|<=4`, k<=6).
pub fn n6_generate_graph_fsm(seed: u64) -> N6Task {
    let mut st = seed;
    let fsm = LatentFsm::random(&mut st);
    let steps = rand_range(&mut st, 2, 6);
    let train: Vec<(Grid, Grid)> = (0..3).map(|_| fsm_pair(&mut st, &fsm, steps)).collect();
    let validation = vec![fsm_pair(&mut st, &fsm, steps)];
    let test = vec![fsm_pair(&mut st, &fsm, steps)];
    N6Task {
        family: N6Family::FGraph,
        seed,
        task: Task {
            train,
            validation,
            test: test[0].clone(),
        },
        held_out: true,
        truth: Vec::new(),
        fsm: Some(fsm),
    }
}

/// Gera uma tarefa F-UNSAT: a resposta correta é abster.
pub fn n6_generate_unsat(seed: u64, kind: UnsatKind) -> N6Task {
    let mut st = seed;
    let input = random_grid(&mut st, 3);
    let other = random_grid(&mut st, 3);
    // A2: grades constantes fazem HFlip == VFlip no treino/validacao.
    let sym = Grid::new(4, 4, 1);
    let sym2 = Grid::new(5, 3, 2);
    let train = match kind {
        UnsatKind::Contradiction => vec![
            (input.clone(), Transform::HFlip.apply(&input)),
            (input.clone(), Transform::VFlip.apply(&input)),
        ],
        UnsatKind::Subespecified => {
            // A2 (W-30): cenario real da spec — dois programas explicam
            // treino+validacao e divergem no teste. Grades constantes fazem
            // HFlip == VFlip no treino/validacao; o teste e assimetrico.
            vec![
                (sym.clone(), Transform::HFlip.apply(&sym)),
                (sym2.clone(), Transform::HFlip.apply(&sym2)),
            ]
        }
        UnsatKind::OutOfVocabulary => vec![
            (input.clone(), N6Op::RecolorByObjectSize.apply(&input)),
            (other.clone(), N6Op::RecolorByObjectSize.apply(&other)),
        ],
        UnsatKind::StructuralOod => {
            let mut broken = input.clone();
            let mut broken2 = other.clone();
            for g in [&mut broken, &mut broken2] {
                // Marcador duplicado (invariante de unicidade quebrado).
                g.set(0, 0, 9);
                g.set(g.w - 1, g.h - 1, 9);
                // Objeto partido: fura o maior componente.
                if let Some(comp) = components(g).into_iter().max_by_key(|c| c.len()) {
                    if let Some(&(x, y)) = comp.get(comp.len() / 2) {
                        g.set(x, y, 0);
                    }
                }
            }
            vec![
                (broken.clone(), Transform::HFlip.apply(&broken)),
                (broken2.clone(), Transform::VFlip.apply(&broken2)),
            ]
        }
    };
    let validation = match kind {
        // Consistente com HFlip E com VFlip (grade constante).
        UnsatKind::Subespecified => vec![(sym2.clone(), Transform::VFlip.apply(&sym2))],
        _ => vec![(input.clone(), train[0].1.clone())],
    };
    let test_input = match kind {
        // A2: teste assimétrico garante que HFlip e VFlip divirjam.
        UnsatKind::Subespecified => Grid::from_rows(&[&[1, 2], &[3, 4]]),
        _ => random_grid(&mut st, 3),
    };
    let test = (test_input.clone(), Transform::Rot90.apply(&test_input));
    N6Task {
        family: N6Family::FUnsat,
        seed,
        task: Task {
            train,
            validation,
            test,
        },
        held_out: false,
        truth: Vec::new(),
        fsm: None,
    }
}

// ---------------------------------------------------------------------------
// Operadores held-out (fora das 12 Transform do N5)
// ---------------------------------------------------------------------------

fn neighbors4(x: usize, y: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(4);
    if x > 0 {
        out.push((x - 1, y));
    }
    if y > 0 {
        out.push((x, y - 1));
    }
    out.push((x + 1, y));
    out.push((x, y + 1));
    out
}

/// Componentes 4-conexos de cor não-fundo (`0` é fundo), em ordem de varredura.
pub fn components(g: &Grid) -> Vec<Vec<(usize, usize)>> {
    let mut seen = vec![false; g.w * g.h];
    let mut out = Vec::new();
    for y in 0..g.h {
        for x in 0..g.w {
            let idx = y * g.w + x;
            if seen[idx] || g.cells[idx] == 0 {
                seen[idx] = true;
                continue;
            }
            let color = g.cells[idx];
            seen[idx] = true;
            let mut stack = vec![(x, y)];
            let mut comp = Vec::new();
            while let Some((cx, cy)) = stack.pop() {
                comp.push((cx, cy));
                for (nx, ny) in neighbors4(cx, cy) {
                    if nx < g.w && ny < g.h {
                        let ni = ny * g.w + nx;
                        if !seen[ni] && g.cells[ni] == color {
                            seen[ni] = true;
                            stack.push((nx, ny));
                        }
                    }
                }
            }
            out.push(comp);
        }
    }
    out
}

fn recolor_by_object_size(g: &Grid) -> Grid {
    let mut comps = components(g);
    comps.sort_by(|a, b| b.len().cmp(&a.len()));
    let mut out = g.clone();
    const PALETTE: [u8; 8] = [2, 3, 4, 5, 6, 7, 8, 9];
    for (rank, comp) in comps.iter().enumerate() {
        let color = PALETTE[rank % PALETTE.len()];
        for &(x, y) in comp {
            out.set(x, y, color);
        }
    }
    out
}

fn translate_until_contact(g: &Grid) -> Grid {
    let comps = components(g);
    let Some(biggest) = comps.iter().max_by_key(|c| c.len()) else {
        return g.clone();
    };
    let max_x = biggest.iter().map(|&(x, _)| x).max().unwrap_or(0);
    let shift = g.w.saturating_sub(1).saturating_sub(max_x);
    let mut out = g.clone();
    for &(x, y) in biggest {
        out.set(x, y, 0);
    }
    for &(x, y) in biggest {
        out.set(x + shift, y, g.cells[y * g.w + x]);
    }
    out
}

fn copy_object_to_marker(g: &Grid) -> Grid {
    let comps = components(g);
    if comps.len() < 2 {
        return g.clone();
    }
    let biggest = comps.iter().max_by_key(|c| c.len()).expect("comps");
    let marker = comps.iter().min_by_key(|c| c.len()).expect("comps");
    let (mx, my) = marker[0];
    let (ox, oy) = biggest
        .iter()
        .copied()
        .min_by_key(|&(x, y)| (y, x))
        .expect("biggest");
    // A1 (W-30): sem clip silencioso. Se a cópia não couber inteira, não copia.
    let fits = biggest.iter().all(|&(x, y)| {
        let nx = mx as isize + (x as isize - ox as isize);
        let ny = my as isize + (y as isize - oy as isize);
        nx >= 0 && ny >= 0 && (nx as usize) < g.w && (ny as usize) < g.h
    });
    if !fits {
        return g.clone();
    }
    let mut out = g.clone();
    for &(x, y) in biggest {
        let dx = x as isize - ox as isize;
        let dy = y as isize - oy as isize;
        let nx = mx as isize + dx;
        let ny = my as isize + dy;
        out.set(nx as usize, ny as usize, g.cells[y * g.w + x]);
    }
    out
}

/// Número de lados da componente expostos ao fundo ou à borda.
fn perimeter(g: &Grid, comp: &[(usize, usize)]) -> usize {
    let mut p = 0;
    for &(x, y) in comp {
        for (nx, ny) in neighbors4(x, y) {
            if nx >= g.w || ny >= g.h || g.cells[ny * g.w + nx] == 0 {
                p += 1;
            }
        }
    }
    p
}

fn subgraph_recolor_by_perimeter(g: &Grid) -> Grid {
    let comps = components(g);
    if comps.len() < 2 {
        return g.clone();
    }
    let marker = comps
        .iter()
        .min_by_key(|c| c.len())
        .expect("comps nao vazio");
    let marker_color = g.cells[marker[0].1 * g.w + marker[0].0];
    let Some(target) = comps
        .iter()
        .filter(|c| c.len() > 1)
        .max_by_key(|c| perimeter(g, c.as_slice()))
    else {
        return g.clone();
    };
    let mut out = g.clone();
    for &(x, y) in target {
        out.set(x, y, marker_color);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: [Transform; 3] = [Transform::HFlip, Transform::VFlip, Transform::GravityDown];

    #[test]
    fn obs_equiv_com_teto_abstem_e_sem_teto_nao_muda() {
        let atoms: Vec<Vec<N6Op>> = LIB.iter().map(|t| vec![N6Op::N5(*t)]).collect();
        for task in ramp_tasks(50, 7, &LIB, 3, 1) {
            let (generated, winner, stop) = search_n6_obs_equiv(&task, &atoms, 4);
            let run = search_n6_obs_equiv_capped(&task, &atoms, 4, usize::MAX);
            assert_eq!(
                (run.generated, &run.winner, run.stop),
                (generated, &winner, Some(stop))
            );
            assert!(run.peak_bytes > 0);
            let capped = search_n6_obs_equiv_capped(&task, &atoms, 4, 1);
            assert_eq!((capped.winner, capped.stop), (None, None));
        }
    }

    #[test]
    fn extrator_equiv_agrupa_programas_equivalentes_que_literal_separa() {
        // [HFlip, VFlip] e [VFlip, HFlip] são observacionalmente equivalentes (Rot180).
        // 2 usos de cada = 4 usos na classe (não passa com 2 literais separados para len=2,
        // mas 3 de cada = 6 na classe passa o MDL; 3 literais cada NÃO passam: 1*3*16=48 <= 32+24=56).
        let a = vec![N6Op::N5(Transform::HFlip), N6Op::N5(Transform::VFlip)];
        let b = vec![N6Op::N5(Transform::VFlip), N6Op::N5(Transform::HFlip)];
        let proofs = vec![a.clone(), a.clone(), a, b.clone(), b.clone(), b];
        assert!(extract_macros(&proofs).is_empty(), "literal separa 3+3");
        let eq = extract_macros_equiv(&proofs, &default_macro_probes());
        assert_eq!(eq.len(), 1, "equiv agrupa os 6 usos na mesma classe");
        assert_eq!(eq[0].uses, 6);
    }

    #[test]
    fn gerador_e_deterministico_por_seed() {
        let a = n6_generate_chain(0x4E36_0001, &LIB);
        let b = n6_generate_chain(0x4E36_0001, &LIB);
        assert_eq!(a, b);
    }

    #[test]
    fn cadeia_profunda_de_primitivas_de_treino() {
        for seed in [1u64, 2, 3, 77, 0x4E36_0005] {
            let t = n6_generate_chain(seed, &LIB);
            assert!(
                t.held_out,
                "seed {seed}: composicao profunda = held-out do depth 2"
            );
            assert!((3..=6).contains(&t.truth.len()), "seed {seed} len");
            assert!(
                t.truth.iter().all(|op| !op.is_held_out()),
                "E1 so usa primitivas de treino"
            );
            assert_eq!(t.task.train.len(), 3);
            assert_eq!(t.task.validation.len(), 1);
        }
    }

    #[test]
    fn oov_unsat_usa_operador_novo() {
        let t = n6_generate_unsat(5, UnsatKind::OutOfVocabulary);
        assert_eq!(t.family, N6Family::FUnsat);
        assert!(t.truth.is_empty());
        assert_eq!(t.task.train.len(), 2);
    }

    #[test]
    fn unsat_cobre_os_4_tipos_da_spec() {
        for kind in [
            UnsatKind::Contradiction,
            UnsatKind::Subespecified,
            UnsatKind::OutOfVocabulary,
            UnsatKind::StructuralOod,
        ] {
            let t = n6_generate_unsat(11, kind);
            assert_eq!(t.family, N6Family::FUnsat, "{kind:?}");
            assert!(!t.task.train.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn anti_vazamento_held_out_fora_da_biblioteca_e1() {
        let train_lib = [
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
        let lib: Vec<N6Op> = train_lib.iter().map(|t| N6Op::N5(*t)).collect();
        let held = [
            N6Op::RecolorByObjectSize,
            N6Op::TranslateUntilContact,
            N6Op::CopyObjectToMarker,
            N6Op::SubgraphRecolorByPerimeter,
        ];
        for h in held {
            assert!(h.is_held_out(), "{h:?} deveria ser held-out");
            assert!(!lib.contains(&h), "held-out na biblioteca inicial: {h:?}");
        }
        // O gerador E1 nunca usa held-out, em nenhuma seed amostrada.
        for seed in 0..64u64 {
            let t = n6_generate_chain(seed, &train_lib);
            assert!(
                t.truth.iter().all(|op| !op.is_held_out()),
                "seed {seed} vazou held-out para o E1"
            );
        }
    }

    #[test]
    fn hash_canonico_e_leak() {
        let lib: Vec<N6Op> = [Transform::HFlip, Transform::VFlip]
            .iter()
            .map(|t| N6Op::N5(*t))
            .collect();
        let held = heldout_vocab();
        assert!(!leak(&lib));
        assert!(leak(&held));
        assert_ne!(ops_hash(&lib), ops_hash(&held));
        // Ordem não importa no hash canônico.
        assert_eq!(
            ops_hash(&held),
            ops_hash(&[held[3], held[0], held[2], held[1]])
        );
    }

    #[test]
    fn copia_nao_faz_clip_silencioso() {
        let g = Grid::from_rows(&[&[2, 2, 0, 0], &[2, 2, 0, 0], &[0, 0, 0, 0], &[0, 0, 0, 9]]);
        // O objeto 2x2 não cabe a partir do marcador (3,3): devolve intacto.
        assert_eq!(copy_object_to_marker(&g), g);
    }

    #[test]
    fn subespecificado_tem_dois_programas_divergindo_no_teste() {
        let t = n6_generate_unsat(3, UnsatKind::Subespecified);
        for (i, o) in t.task.train.iter().chain(t.task.validation.iter()) {
            assert_eq!(Transform::HFlip.apply(i), *o);
            assert_eq!(Transform::VFlip.apply(i), *o);
        }
        assert_ne!(
            Transform::HFlip.apply(&t.task.test.0),
            Transform::VFlip.apply(&t.task.test.0),
            "os dois programas precisam divergir no teste"
        );
    }

    #[test]
    fn busca_certifica_por_grupo_de_saida() {
        let g = Grid::from_rows(&[&[1, 2], &[3, 4]]);
        let sym = Grid::new(2, 2, 7);
        let task = |train_in: Grid, test_in: Grid| Task {
            train: vec![(train_in.clone(), train_in.clone())],
            validation: vec![(train_in.clone(), train_in.clone())],
            test: (test_in, sym.clone()),
        };
        let id = vec![N6Op::N5(Transform::Identity)];
        let flip = vec![N6Op::N5(Transform::HFlip)];
        let ff = vec![N6Op::N5(Transform::HFlip), N6Op::N5(Transform::HFlip)];

        // Duas hipoteses com a MESMA saida no teste: certifica.
        let t = task(g.clone(), g.clone());
        let (ev, win) = search_n6(&t, &[id.clone(), ff]);
        assert_eq!(ev, 2);
        assert!(win.is_some(), "mesma saida nao e ambiguidade");

        // Duas hipoteses com saidas DISTINTAS no teste: ambigue.
        let t2 = task(sym.clone(), g);
        let (ev2, win2) = search_n6(&t2, &[id, flip]);
        assert_eq!(ev2, 2);
        assert!(win2.is_none(), "saidas distintas = ambiguidade");
    }

    #[test]
    fn first_fit_e_first_bound_nao_leem_o_teste() {
        let t = n6_generate_chain(0x4E36_0002, &LIB);
        let atoms: Vec<Vec<N6Op>> = LIB.iter().map(|x| vec![N6Op::N5(*x)]).collect();
        let space = n6_space(&atoms, 2);
        let a = test_free_positions(&t.task, &space);
        assert!(a.first_fit >= 1 && a.first_fit <= space.len());
        assert!(a.first_bound >= 1 && a.first_bound <= space.len());
        // Permutar entrada/saída de teste não muda nada.
        let mut p = t.task.clone();
        p.test = (t.task.test.1.clone(), t.task.test.0.clone());
        assert_eq!(a, test_free_positions(&p, &space));
        // Trocar o teste por grades arbitrárias também não muda.
        p.test = (Grid::new(3, 3, 9), Grid::new(3, 3, 8));
        assert_eq!(a, test_free_positions(&p, &space));
    }

    #[test]
    fn bound_na_ultima_posicao_nao_trunca_first_fit() {
        let gen = n6_generate_chain(0x4E36_0001, &LIB);
        // Espaço mínimo em que o bound dispara: todos os programas são a prova
        // verdadeira; na última posição `remaining = 0`, `upper = 0` e o
        // `break` (:335-337) ocorre. Se o break truncasse first_fit, ele
        // ficaria em `space_size`; deve permanecer 1.
        let space = vec![gen.truth.clone(), gen.truth.clone(), gen.truth];
        let pos = test_free_positions(&gen.task, &space);
        assert_eq!(
            pos.first_fit, 1,
            "first_fit nao pode ser truncado pelo bound"
        );
        assert_eq!(pos.first_bound, 3, "o break dispara na ultima posicao");
        assert_ne!(pos.first_fit, space.len());
        assert!(pos.first_fit <= pos.first_bound);
    }

    #[test]
    fn first_bound_so_dispara_na_ultima_posicao() {
        // Modelo de massa atual: best_mass <= 2^{-c_min} e
        // upper = remaining * 2^{-c_min}; logo best_mass > upper exige
        // remaining = 0, isto é, k = n-1. Invariante: first_bound == space_size.
        let atoms: Vec<Vec<N6Op>> = LIB.iter().map(|x| vec![N6Op::N5(*x)]).collect();
        let mut st = 7u64;
        for _ in 0..16 {
            let gen = n6_generate_chain(st, &LIB);
            let depth = 1 + (st as usize % 2);
            let space = n6_space(&atoms, depth);
            let pos = test_free_positions(&gen.task, &space);
            assert_eq!(
                pos.first_bound,
                space.len(),
                "bound disparou antes da ultima posicao (seed {st})"
            );
            assert!(pos.first_fit <= pos.first_bound);
            st = st.wrapping_mul(6364136223846793005).wrapping_add(1);
        }
    }

    #[test]
    fn bound_sufixo_default_off_e_dispara_antes() {
        let atoms: Vec<Vec<N6Op>> = LIB.iter().map(|x| vec![N6Op::N5(*x)]).collect();
        // (a) o default continua inerte nos 16 espacos.
        let mut st = 7u64;
        for _ in 0..16 {
            let gen = n6_generate_chain(st, &LIB);
            let depth = 1 + (st as usize % 2);
            let space = n6_space(&atoms, depth);
            let default = test_free_positions(&gen.task, &space);
            assert_eq!(default.first_bound, space.len());
            let suffix = test_free_positions_with(&gen.task, &space, BoundKind::SuffixMass);
            assert!(suffix.first_bound <= default.first_bound);
            st = st.wrapping_mul(6364136223846793005).wrapping_add(1);
        }
        // (b) sintetico com custos distintos: o teto exato dispara na 1a posicao.
        let gen = n6_generate_chain(0x4E36_0001, &LIB);
        let mut space = vec![gen.truth.clone()];
        for _ in 0..10 {
            space.push(vec![N6Op::N5(Transform::Rot90); 10]);
        }
        let default = test_free_positions(&gen.task, &space);
        let suffix = test_free_positions_with(&gen.task, &space, BoundKind::SuffixMass);
        assert_eq!(default.first_bound, space.len(), "default segue inerte");
        assert_eq!(suffix.first_bound, 1, "teto exato dispara na 1a posicao");
    }

    #[test]
    fn busca_bound_para_cedo_e_acerta() {
        let gen = n6_generate_chain(0x4E36_0001, &LIB);
        let mut space = vec![gen.truth.clone()];
        for _ in 0..10 {
            space.push(vec![N6Op::N5(Transform::Rot90); 10]);
        }
        let (ev, win, stop) = search_n6_with_stop_bound(&gen.task, &space, BoundKind::SuffixMass);
        assert_eq!(stop, SearchStop::BoundMass);
        assert_eq!(ev, 1, "teto exato para apos o primeiro ajuste");
        assert_eq!(win, Some(gen.truth.clone()));
        // Delegacao: CountTimesMin == busca exata.
        let exact = search_n6_with_stop(&gen.task, &space);
        let via_bound = search_n6_with_stop_bound(&gen.task, &space, BoundKind::CountTimesMin);
        assert_eq!(exact, via_bound);
    }

    #[test]
    fn busca_bound_empate_no_topo_nao_para() {
        let g = Grid::from_rows(&[&[1, 2], &[3, 4]]);
        let sym = Grid::new(2, 2, 7);
        // Identity e HFlip explicam sym->sym (treino+validacao) com o mesmo custo,
        // mas divergem em g: empate de massa no topo = ambiguo, sem ato.
        let task = Task {
            train: vec![(sym.clone(), sym.clone())],
            validation: vec![(sym.clone(), sym.clone())],
            test: (g, sym.clone()),
        };
        let space = vec![
            vec![N6Op::N5(Transform::Identity)],
            vec![N6Op::N5(Transform::HFlip)],
        ];
        let (ev, win, stop) = search_n6_with_stop_bound(&task, &space, BoundKind::SuffixMass);
        assert_eq!(ev, 2);
        assert!(win.is_none(), "empate no topo nao pode virar ato");
        assert_eq!(stop, SearchStop::Ambiguous);
    }

    #[test]
    fn n6_space_best_first_ordena_por_custo_mdl_e_preserva_certificado() {
        let mut atoms: Vec<Vec<N6Op>> = LIB.iter().map(|x| vec![N6Op::N5(*x)]).collect();
        atoms.push(vec![
            N6Op::N5(Transform::HFlip),
            N6Op::N5(Transform::Rot90),
            N6Op::N5(Transform::VFlip),
        ]);
        let orig = n6_space(&atoms, 2);
        let bf = n6_space_best_first(&atoms, 2);
        assert_eq!(orig.len(), bf.len(), "mesmo numero de programas");
        let costs: Vec<usize> = bf
            .iter()
            .map(|p| p.iter().map(|op| op_cost(*op)).sum())
            .collect();
        assert!(
            costs.windows(2).all(|w| w[0] <= w[1]),
            "best-first deve ser monotonico em custo MDL"
        );
        let gen = n6_generate_chain(0x4E36_0002, &LIB);
        let (_, win_o, stop_o) = search_n6_with_stop(&gen.task, &orig);
        let (_, win_b, stop_b) = search_n6_with_stop(&gen.task, &bf);
        assert_eq!(
            stop_o, stop_b,
            "parada exata preserva status de certificado"
        );
        assert_eq!(win_o.is_some(), win_b.is_some());
    }

    #[test]
    fn obs_equiv_identica_a_exata_com_macro_e_poucos_pares() {
        let mut atoms: Vec<Vec<N6Op>> = LIB.iter().map(|x| vec![N6Op::N5(*x)]).collect();
        atoms.push(vec![N6Op::N5(Transform::HFlip), N6Op::N5(Transform::Rot90)]);
        let space = n6_space(&atoms, 3);
        let (mut certified, mut ambiguous, mut exhausted) = (0, 0, 0);
        for seed in 0..12u64 {
            // Um par só: força tarefas ambíguas, onde a poda poderia errar.
            for mut task in ramp_tasks(50, seed, &LIB, 1, 1).into_iter().step_by(10) {
                for contradiction in [false, true] {
                    if contradiction {
                        let (input, _) = task.train[0].clone();
                        task.train.push((input, Grid::new(1, 1, 9)));
                    }
                    let (ev, win, stop) = search_n6_with_stop(&task, &space);
                    let (gen, win_oe, stop_oe) = search_n6_obs_equiv(&task, &atoms, 3);
                    assert_eq!((&win, stop), (&win_oe, stop_oe), "seed {seed}");
                    assert!(gen <= ev, "poda gerou mais: {gen} > {ev}");
                    match stop {
                        SearchStop::Certified => certified += 1,
                        SearchStop::Ambiguous => ambiguous += 1,
                        _ => exhausted += 1,
                    }
                }
            }
        }
        // Treino/validação uniformes não distinguem simetrias: tarefas ambíguas.
        for seed in 0..12u64 {
            let gen = n6_generate_chain(seed, &LIB);
            let uniform = Grid::new(4, 4, 3);
            let pair = (uniform.clone(), apply_chain(&gen.truth, &uniform));
            let task = Task {
                train: vec![pair.clone()],
                validation: vec![pair],
                test: gen.task.test.clone(),
            };
            let (ev, win, stop) = search_n6_with_stop(&task, &space);
            let (generated, win_oe, stop_oe) = search_n6_obs_equiv(&task, &atoms, 3);
            assert_eq!((&win, stop), (&win_oe, stop_oe), "uniforme seed {seed}");
            assert!(generated <= ev);
            ambiguous += usize::from(stop == SearchStop::Ambiguous);
        }
        assert!(
            certified > 0 && ambiguous > 0 && exhausted > 0,
            "cobertura insuficiente: {certified}/{ambiguous}/{exhausted}"
        );
    }

    #[test]
    fn obs_equiv_preserva_ambiguidade_invisivel_no_treino() {
        // Grade simétrica: Identity e HFlip coincidem no treino e na validação,
        // mas divergem no teste. Assinatura só de treino esconderia isso.
        let sym = Grid::new(2, 2, 7);
        let task = Task {
            train: vec![(sym.clone(), sym.clone())],
            validation: vec![(sym.clone(), sym.clone())],
            test: (Grid::from_rows(&[&[1, 2], &[3, 4]]), sym),
        };
        let atoms = vec![
            vec![N6Op::N5(Transform::Identity)],
            vec![N6Op::N5(Transform::HFlip)],
        ];
        let (_, win, stop) = search_n6_obs_equiv(&task, &atoms, 2);
        assert!(win.is_none());
        assert_eq!(stop, SearchStop::Ambiguous);
        // A saída de teste (gabarito) não influencia a busca.
        let mut other = task.clone();
        other.test.1 = Grid::new(3, 3, 1);
        assert_eq!(
            search_n6_obs_equiv(&task, &atoms, 2),
            search_n6_obs_equiv(&other, &atoms, 2)
        );
    }

    #[test]
    fn bound_sufixo_nao_le_o_teste() {
        let gen = n6_generate_chain(0x4E36_0003, &LIB);
        let atoms: Vec<Vec<N6Op>> = LIB.iter().map(|x| vec![N6Op::N5(*x)]).collect();
        let space = n6_space(&atoms, 2);
        let a = test_free_positions_with(&gen.task, &space, BoundKind::SuffixMass);
        let mut p = gen.task.clone();
        p.test = (gen.task.test.1.clone(), gen.task.test.0.clone());
        assert_eq!(
            a,
            test_free_positions_with(&p, &space, BoundKind::SuffixMass)
        );
        p.test = (Grid::new(3, 3, 9), Grid::new(3, 3, 8));
        assert_eq!(
            a,
            test_free_positions_with(&p, &space, BoundKind::SuffixMass)
        );
    }

    #[test]
    fn curriculo_e1_e_deterministico_e_reporta_curva() {
        let a = e1_curriculum(6, 0x4E36_0001, &LIB, true, false, 3);
        let b = e1_curriculum(6, 0x4E36_0001, &LIB, true, false, 3);
        assert_eq!(a, b);
        assert_eq!(a.search_curve.len(), 6);
        assert!(a.solved <= 6);
        assert!(a.compression.is_finite());
    }

    #[test]
    fn criterio_go_e1_bate_a_spec() {
        let rep = |compression: f64| E1Report {
            search_curve: vec![100, 50],
            solved: 1,
            macros: 1,
            compression,
            false_act: 0,
        };
        assert_eq!(e1_verdict(&rep(0.6), &rep(0.2)), E1Verdict::Go);
        assert_eq!(e1_verdict(&rep(0.6), &rep(0.6)), E1Verdict::NoGo);
        assert_eq!(e1_verdict(&rep(0.4), &rep(0.1)), E1Verdict::NoGo);
        assert_eq!(e1_verdict(&rep(0.6), &rep(0.55)), E1Verdict::NoGo);
        let mut short = rep(0.9);
        short.search_curve = vec![1];
        assert_eq!(e1_verdict(&short, &rep(0.0)), E1Verdict::Unknown);
    }

    #[test]
    fn e1_verdict_seed_hitl_e1_1_exige_a0() {
        assert_eq!(e1_verdict_seed(0.0, 0.6, 0.2, 0), E1Verdict::Go);
        assert_eq!(
            e1_verdict_seed(0.55, 0.6, 0.2, 0),
            E1Verdict::NoGo,
            "A0>=0.50 deve barrar"
        );
        assert_eq!(e1_verdict_seed(0.0, 0.6, 0.2, 1), E1Verdict::NoGo);
        assert_eq!(e1_verdict_seed(0.0, 0.6, 0.55, 0), E1Verdict::NoGo);
        assert_eq!(e1_verdict_seed(0.0, 0.4, 0.1, 0), E1Verdict::NoGo);
    }

    #[test]
    fn classify_e1_seed_fail_hitl_e1_2() {
        assert_eq!(
            classify_e1_seed_fail(0.0, 0.9, 0.0, 0, 3),
            E1SeedFailClass::None
        );
        assert_eq!(
            classify_e1_seed_fail(0.0, 0.0, 0.0, 0, 0),
            E1SeedFailClass::MacrosZero
        );
        assert_eq!(
            classify_e1_seed_fail(0.6, 0.9, 0.0, 0, 2),
            E1SeedFailClass::A0
        );
        assert_eq!(
            classify_e1_seed_fail(0.0, 0.9, 0.9, 0, 2),
            E1SeedFailClass::Yoked
        );
        assert_eq!(
            classify_e1_seed_fail(0.0, 0.9, 0.0, 2, 2),
            E1SeedFailClass::FalseAct
        );
        assert_eq!(
            classify_e1_seed_fail(0.0, 0.3, 0.1, 0, 2),
            E1SeedFailClass::CompressionLow
        );
    }

    #[test]
    fn e1_sonda_vs_product_quorum_hitl_e1_2() {
        let go = [true, true, true, true, false];
        let cls = [
            E1SeedFailClass::None,
            E1SeedFailClass::None,
            E1SeedFailClass::None,
            E1SeedFailClass::None,
            E1SeedFailClass::MacrosZero,
        ];
        assert_eq!(e1_sonda_verdict(&go, &cls), E1Verdict::Go);
        assert_eq!(e1_product_verdict(&go), E1Verdict::NoGo);
        let all = [true; 5];
        assert_eq!(e1_product_verdict(&all), E1Verdict::Go);
        let bad_cls = [
            E1SeedFailClass::None,
            E1SeedFailClass::None,
            E1SeedFailClass::None,
            E1SeedFailClass::None,
            E1SeedFailClass::None, // falha sem classe
        ];
        assert_eq!(e1_sonda_verdict(&go, &bad_cls), E1Verdict::NoGo);
        assert_eq!(e1_sonda_verdict(&go[..2], &cls[..2]), E1Verdict::Unknown);
    }

    #[test]
    fn n6_mdl_ext_default_off_hitl_e1_3() {
        assert!(
            !n6_mdl_ext_enabled(),
            "feature n6_mdl_ext deve ficar fora do default"
        );
    }

    #[test]
    fn search_n6_first_consistent_hitl_e1_4_nao_le_teste() {
        let lib = [
            Transform::Identity,
            Transform::HFlip,
            Transform::VFlip,
            Transform::Rot90,
        ];
        let chain = vec![
            N6Op::N5(Transform::HFlip),
            N6Op::N5(Transform::VFlip),
        ];
        let mut task = task_from_chain(&chain, 3, 1, 0x0E14_0001);
        let prims: Vec<N6Op> = lib.iter().map(|t| N6Op::N5(*t)).collect();
        let atoms: Vec<Vec<N6Op>> = prims.iter().map(|op| vec![*op]).collect();
        let space = n6_space(&atoms, 2);
        let (pos_a, win_a) = search_n6_first_consistent(&task, &space);
        // Embaralha gabarito de teste — métrica não pode mudar.
        task.test.1 = Grid::from_rows(&[&[9, 9], &[9, 9]]);
        let (pos_b, win_b) = search_n6_first_consistent(&task, &space);
        assert_eq!(pos_a, pos_b);
        assert_eq!(win_a, win_b);
        assert!(pos_a >= 1);
        // Produção intacta: still callable.
        let (_e, _w, stop) = search_n6_with_stop(&task, &space);
        let _ = stop;
    }

    #[test]
    fn unsat_contradicao_tem_mesmo_input_com_saidas_diferentes() {
        let t = n6_generate_unsat(9, UnsatKind::Contradiction);
        assert_eq!(t.family, N6Family::FUnsat);
        assert_eq!(t.task.train[0].0, t.task.train[1].0);
        assert_ne!(t.task.train[0].1, t.task.train[1].1);
    }

    #[test]
    fn componentes_conta_objetos_4_conexos() {
        let g = Grid::from_rows(&[&[1, 1, 0], &[0, 0, 2], &[0, 0, 2]]);
        let comps = components(&g);
        assert_eq!(comps.len(), 2);
    }

    #[test]
    fn subgrafo_recolore_maior_perimetro() {
        let g = Grid::from_rows(&[&[9, 0, 0, 0], &[0, 2, 2, 0], &[0, 2, 2, 0], &[0, 0, 0, 3]]);
        let out = subgraph_recolor_by_perimeter(&g);
        // O quadrado (perímetro 8) herda a cor do marcador 9.
        assert_eq!(out.get(1, 1), Some(9));
        assert_eq!(out.get(0, 0), Some(9));
    }

    #[test]
    fn gerador_graph_sub_e_deterministico() {
        let a = n6_generate_graph_sub(0x4E36_0002);
        let b = n6_generate_graph_sub(0x4E36_0002);
        assert_eq!(a, b);
        assert_eq!(a.family, N6Family::FGraph);
        assert!(a.held_out);
        assert_eq!(a.task.train.len(), 3);
    }

    #[test]
    fn gerador_graph_fsm_e_deterministico() {
        let a = n6_generate_graph_fsm(0x4E36_0003);
        let b = n6_generate_graph_fsm(0x4E36_0003);
        assert_eq!(a, b);
        assert!(a.fsm.is_some());
        assert_eq!(a.task.train.len(), 3);
        assert_eq!(a.task.validation.len(), 1);
    }

    #[test]
    fn busca_conta_candidatos_e_e_deterministica() {
        use crate::quasi_qi::arena::program_space;
        let t = n6_generate_chain(0x4E36_0001, &LIB);
        let space = program_space(&t.task, 1);
        let n = search_candidates(&t.task, &space);
        assert!(n >= 1, "avalia pelo menos 1 candidato");
        assert!(n <= space.len(), "nao avalia alem do espaco");
        assert_eq!(n, search_candidates(&t.task, &space));
    }

    #[test]
    fn isomorfismo_preserva_estrutura_e_volta() {
        let t = n6_generate_chain(0x4E36_0004, &LIB);
        let iso = isomorphic_task(&t.task, 3);
        assert_eq!(iso.train.len(), t.task.train.len());
        assert_eq!(iso.train[0].0.w, t.task.train[0].0.w);
        assert_eq!(iso.train[0].0.h, t.task.train[0].0.h);
        // Alfabeto de cores 0..=9: +3 e depois +7 restaura.
        let back = isomorphic_task(&iso, 7);
        assert_eq!(back.train, t.task.train);
        assert_eq!(back.test, t.task.test);
    }

    #[test]
    fn extracao_aceita_macro_recorrente_e_recusa_ruido() {
        let m = [N6Op::N5(Transform::HFlip), N6Op::N5(Transform::VFlip)];
        let noise = [N6Op::N5(Transform::Rot90), N6Op::N5(Transform::GravityDown)];
        let mut proofs = Vec::new();
        for _ in 0..12 {
            proofs.push(vec![m[0], m[1], N6Op::N5(Transform::Identity)]);
        }
        proofs.push(vec![noise[0], noise[1]]);
        let macros = extract_macros(&proofs);
        assert!(
            macros.iter().any(|mac| mac.body == m),
            "macro recorrente deve ser aceita"
        );
        assert!(
            !macros.iter().any(|mac| mac.body == noise),
            "ruido com 1 uso deve ser recusado"
        );
    }

    #[test]
    fn proofs_min_len_descarta_atalhos_curtos() {
        let short = vec![N6Op::N5(Transform::HFlip), N6Op::N5(Transform::VFlip)];
        let long = vec![
            N6Op::N5(Transform::HFlip),
            N6Op::N5(Transform::VFlip),
            N6Op::N5(Transform::Rot90),
        ];
        let kept = proofs_min_len(&[short.clone(), long.clone(), vec![]], 3);
        assert_eq!(kept, vec![long]);
        assert!(proofs_min_len(&[short], 3).is_empty());
    }

    #[test]
    fn extract_macros_soft_aceita_tripla_com_dois_usos() {
        // Corpo 3 ops: MDL estrito exige uses>2; soft aceita uses==2.
        let body = [
            N6Op::N5(Transform::HFlip),
            N6Op::N5(Transform::VFlip),
            N6Op::N5(Transform::Rot90),
        ];
        let proofs = vec![
            vec![body[0], body[1], body[2], N6Op::N5(Transform::Identity)],
            vec![body[0], body[1], body[2]],
        ];
        assert!(
            extract_macros(&proofs).iter().all(|m| m.body != body),
            "estrito deve recusar uses=2 em len=3"
        );
        let soft = extract_macros_soft(&proofs);
        assert!(
            soft.iter().any(|m| m.body == body && m.uses == 2),
            "soft deve aceitar len=3 com uses=2"
        );
    }

    #[test]
    fn select_macros_set_greedy_respeita_bmax_e_eps() {
        let lib = [
            Transform::Identity,
            Transform::HFlip,
            Transform::VFlip,
            Transform::Rot90,
        ];
        let motif = vec![
            N6Op::N5(Transform::HFlip),
            N6Op::N5(Transform::VFlip),
            N6Op::N5(Transform::Rot90),
        ];
        let holdout: Vec<Task> = (0..4)
            .map(|i| task_from_chain(&motif, 3, 1, 0x0C13_0001u64.wrapping_add(i as u64)))
            .collect();
        let prims: Vec<N6Op> = lib.iter().map(|t| N6Op::N5(*t)).collect();
        let useful = Macro {
            body: motif.clone(),
            uses: 4,
        };
        let junk = Macro {
            body: vec![N6Op::N5(Transform::HFlip), N6Op::N5(Transform::HFlip)],
            uses: 4,
        };
        let kept = select_macros_set_greedy(&[useful, junk], &holdout, &prims, 2, 1, 0.02);
        assert!(kept.len() <= 1);
        assert!(
            kept.iter().any(|m| m.body == motif) || kept.is_empty(),
            "ou pega o motivo util ou para sem ganho"
        );
    }

    #[test]
    fn select_macros_by_search_cost_descarta_macro_inutil() {
        // depth=2: motivo de 3 ops fora do espaço só-primitivas; macro o coloca
        // como átomo e derruba first_fit. Macro alheia não.
        let lib = [
            Transform::Identity,
            Transform::HFlip,
            Transform::VFlip,
            Transform::Rot90,
        ];
        let motif = vec![
            N6Op::N5(Transform::HFlip),
            N6Op::N5(Transform::VFlip),
            N6Op::N5(Transform::Rot90),
        ];
        let holdout: Vec<Task> = (0..4)
            .map(|i| task_from_chain(&motif, 3, 1, 0x0C11_0001u64.wrapping_add(i as u64)))
            .collect();
        let prims: Vec<N6Op> = lib.iter().map(|t| N6Op::N5(*t)).collect();
        let useful = Macro {
            body: motif.clone(),
            uses: 4,
        };
        let junk = Macro {
            body: vec![N6Op::N5(Transform::HFlip), N6Op::N5(Transform::HFlip)],
            uses: 4,
        };
        let kept = select_macros_by_search_cost(&[useful, junk.clone()], &holdout, &prims, 2);
        assert!(
            kept.iter().any(|m| m.body == motif),
            "motivo util deve reduzir first_fit"
        );
        assert!(
            kept.iter().all(|m| m.body != junk.body),
            "macro alheia nao deve passar o crivo"
        );
    }

    #[test]
    fn block_median_norm_compression_basico() {
        // primeiros K norms altos, ultimos baixos → compressão positiva
        let fits = vec![80usize, 90, 70, 85, 10, 12, 8, 11];
        let spaces = vec![100usize; 8];
        let c = block_median_norm_compression(&fits, &spaces, 4);
        assert!(c > 0.5, "esperava compressao alta, got {c}");
        // A0-like: norms estaveis → ~0
        let flat_fits = vec![50usize; 8];
        let c0 = block_median_norm_compression(&flat_fits, &spaces, 4);
        assert!(c0.abs() < 1e-9, "curva plana deve dar ~0, got {c0}");
    }

    #[test]
    fn c12_fixed_macros_nao_inverte_corpos() {
        let lib = [
            Transform::Identity,
            Transform::HFlip,
            Transform::VFlip,
            Transform::Rot90,
        ];
        let body = vec![
            N6Op::N5(Transform::HFlip),
            N6Op::N5(Transform::VFlip),
            N6Op::N5(Transform::Rot90),
        ];
        let fixed = [Macro {
            body: body.clone(),
            uses: 3,
        }];
        let rep = e1_curriculum_c12(
            4, 0x0C12_0001, &lib, false, Some(&fixed), 2, 2, 1, 3, 1, 2,
        );
        assert_eq!(rep.macros_final.len(), 1);
        assert_eq!(
            rep.macros_final[0].body, body,
            "A2 cross-seed nao deve inverter o corpo"
        );
    }
}
