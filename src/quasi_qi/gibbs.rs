//! Oráculo block-Gibbs para grafos de fatores (I4.1, lado B do caminho).
//!
//! Um grafo de fatores define `E(s) = Σ_f E_f(s_f)`. O amostrador escolhe um
//! bloco de variáveis, enumera as `2^k` atribuições do bloco (k ≤ 12), calcula a
//! energia local mantendo o resto fixo e amostra da condicional de Boltzmann
//! `P ∝ exp(−E/T)`. Com `T = 0` escolhe o argmin.
//!
//! É o oráculo de referência do futuro kernel WGSL: a partícula/bloco precisa
//! produzir o mesmo resultado para a mesma semente, independentemente do
//! tamanho do lote. Nada aqui é T0.

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Maior bloco enumerável (2^12 = 4096 atribuições).
pub const MAX_BLOCK_VARS: usize = 12;

/// Erro do oráculo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GibbsError {
    /// Tabela do fator com tamanho errado.
    BadTable {
        /// Número de variáveis do fator.
        vars: usize,
        /// Entradas fornecidas.
        len: usize,
    },
    /// Bloco maior que [`MAX_BLOCK_VARS`].
    BlockTooLarge {
        /// Tamanho pedido.
        size: usize,
        /// Teto.
        max: usize,
    },
    /// Variável fora de `0..n`.
    OutOfRange {
        /// Variável citada.
        var: usize,
        /// Número de variáveis do grafo.
        n: usize,
    },
}

/// Fator com tabela de energia indexada pelos bits das suas variáveis.
#[derive(Clone, Debug, PartialEq)]
pub struct Factor {
    /// Variáveis do escopo, sem repetição.
    pub vars: Vec<usize>,
    /// `2^vars.len()` energias; bit `p` = variável `p` verdadeira.
    pub table: Vec<f64>,
}

impl Factor {
    /// Fator validado.
    pub fn new(vars: Vec<usize>, table: Vec<f64>) -> Result<Self, GibbsError> {
        let want = 1usize << vars.len();
        if table.len() != want {
            return Err(GibbsError::BadTable {
                vars: vars.len(),
                len: table.len(),
            });
        }
        Ok(Self { vars, table })
    }

    fn intersects(&self, block: &[usize]) -> bool {
        self.vars.iter().any(|v| block.contains(v))
    }

    fn energy_with(&self, state: &[i8], block: &[usize], mask: usize) -> f64 {
        let mut idx = 0usize;
        for (pos, &v) in self.vars.iter().enumerate() {
            let val = match block.iter().position(|&b| b == v) {
                Some(bp) => {
                    if mask >> bp & 1 == 1 {
                        1
                    } else {
                        -1
                    }
                }
                None => state.get(v).copied().unwrap_or(1),
            };
            if val > 0 {
                idx |= 1 << pos;
            }
        }
        self.table[idx]
    }
}

/// Grafo de fatores sobre `n` variáveis binárias.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FactorGraph {
    /// Número de variáveis.
    pub n: usize,
    /// Fatores.
    pub factors: Vec<Factor>,
}

impl FactorGraph {
    /// Grafo vazio sobre `n` variáveis.
    pub fn new(n: usize) -> Self {
        Self {
            n,
            factors: Vec::new(),
        }
    }

    /// Acrescenta um fator.
    pub fn add(&mut self, f: Factor) {
        self.factors.push(f);
    }

    /// Energia total do estado.
    pub fn energy(&self, state: &[i8]) -> f64 {
        self.factors
            .iter()
            .map(|f| f.energy_with(state, &[], 0))
            .sum()
    }
}

/// Traço de uma corrida.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GibbsTrace {
    /// Energia após cada varredura.
    pub energies: Vec<f64>,
    /// Varreduras em que o estado mudou.
    pub changed_sweeps: usize,
}

/// Energia local de cada máscara do bloco.
fn local_energies(fg: &FactorGraph, block: &[usize], state: &[i8], out: &mut [f64]) {
    out.fill(0.0);
    for f in fg.factors.iter().filter(|f| f.intersects(block)) {
        // A13: (posição no fator, posição no bloco) é calculada uma vez por
        // fator; antes o `position` rodava por variável de fator por máscara.
        let mut in_block: Vec<(usize, usize)> = Vec::new();
        let mut fixed = 0usize;
        for (pos, &v) in f.vars.iter().enumerate() {
            match block.iter().position(|&b| b == v) {
                Some(bp) => in_block.push((pos, bp)),
                None => {
                    if state.get(v).copied().unwrap_or(1) > 0 {
                        fixed |= 1 << pos;
                    }
                }
            }
        }
        for (mask, slot) in out.iter_mut().enumerate() {
            let mut idx = fixed;
            for &(pos, bp) in &in_block {
                if mask >> bp & 1 == 1 {
                    idx |= 1 << pos;
                }
            }
            *slot += f.table[idx];
        }
    }
}

fn argmin(energies: &[f64]) -> usize {
    let mut best = 0usize;
    for (i, e) in energies.iter().enumerate().skip(1) {
        if e < &energies[best] {
            best = i;
        }
    }
    best
}

fn sample(energies: &[f64], temp: f64, rng: &mut impl Rng) -> usize {
    if temp <= 0.0 {
        return argmin(energies);
    }
    let emin = energies.iter().copied().fold(f64::INFINITY, f64::min);
    let weights: Vec<f64> = energies
        .iter()
        .map(|e| (-(e - emin) / temp).exp())
        .collect();
    let total: f64 = weights.iter().sum();
    let mut draw = rng.gen::<f64>() * total;
    for (i, w) in weights.iter().enumerate() {
        if draw < *w {
            return i;
        }
        draw -= *w;
    }
    energies.len().saturating_sub(1)
}

/// Uma varredura block-Gibbs por todos os blocos.
///
/// Devolve o estado final e o traço. A mesma semente e o mesmo grafo produzem
/// bit-a-bit o mesmo resultado, independentemente de outras partículas.
pub fn block_gibbs(
    fg: &FactorGraph,
    blocks: &[Vec<usize>],
    sweeps: usize,
    temp: f64,
    seed: u64,
) -> (Vec<i8>, GibbsTrace) {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut state: Vec<i8> = (0..fg.n)
        .map(|_| if rng.gen::<bool>() { 1 } else { -1 })
        .collect();
    let mut trace = GibbsTrace::default();
    for _ in 0..sweeps {
        let before = state.clone();
        for block in blocks {
            let k = block.len();
            let n_masks = 1usize << k;
            let mut local = vec![0.0f64; n_masks];
            local_energies(fg, block, &state, &mut local);
            let chosen = sample(&local, temp, &mut rng);
            for (bp, &v) in block.iter().enumerate() {
                state[v] = if chosen >> bp & 1 == 1 { 1 } else { -1 };
            }
        }
        if state != before {
            trace.changed_sweeps += 1;
        }
        trace.energies.push(fg.energy(&state));
    }
    (state, trace)
}

/// Valida blocos e variáveis antes de rodar.
pub fn validate(fg: &FactorGraph, blocks: &[Vec<usize>]) -> Result<(), GibbsError> {
    for block in blocks {
        if block.len() > MAX_BLOCK_VARS {
            return Err(GibbsError::BlockTooLarge {
                size: block.len(),
                max: MAX_BLOCK_VARS,
            });
        }
        for &v in block {
            if v >= fg.n {
                return Err(GibbsError::OutOfRange { var: v, n: fg.n });
            }
        }
    }
    for f in &fg.factors {
        for &v in &f.vars {
            if v >= fg.n {
                return Err(GibbsError::OutOfRange { var: v, n: fg.n });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair_graph(n: usize, coupling: f64) -> FactorGraph {
        let mut fg = FactorGraph::new(n);
        for i in 0..n {
            let j = (i + 1) % n;
            let f = Factor::new(
                vec![i, j],
                vec![coupling, -coupling, -coupling, coupling],
            )
            .expect("tabela 2×2");
            fg.add(f);
        }
        fg
    }

    #[test]
    fn tabela_errada_e_recusada() {
        assert_eq!(
            Factor::new(vec![0, 1], vec![0.0]),
            Err(GibbsError::BadTable { vars: 2, len: 1 })
        );
    }

    #[test]
    fn energia_do_fator_segue_o_mask() {
        let f = Factor::new(vec![0, 1], vec![10.0, 11.0, 12.0, 13.0]).expect("ok");
        assert_eq!(f.energy_with(&[-1, -1], &[], 0), 10.0);
        assert_eq!(f.energy_with(&[1, -1], &[], 0), 11.0);
        assert_eq!(f.energy_with(&[-1, 1], &[], 0), 12.0);
        assert_eq!(f.energy_with(&[1, 1], &[], 0), 13.0);
    }

    #[test]
    fn energia_do_grafo_soma_fatores() {
        let mut fg = FactorGraph::new(2);
        fg.add(Factor::new(vec![0], vec![1.0, 2.0]).expect("ok"));
        fg.add(Factor::new(vec![1], vec![10.0, 20.0]).expect("ok"));
        assert_eq!(fg.energy(&[-1, -1]), 11.0);
        assert_eq!(fg.energy(&[1, 1]), 22.0);
    }

    /// A13/A14: a energia local com posições pré-computadas é bit-a-bit igual
    /// à do cálculo direto por `energy_with` (mesma ordem de soma).
    #[test]
    fn energia_local_igual_ao_calculo_direto() {
        let mut rng = ChaCha8Rng::seed_from_u64(0xA13);
        for _ in 0..100 {
            let n = 1 + rng.gen_range(0..6);
            let mut fg = FactorGraph::new(n);
            for _ in 0..rng.gen_range(0..5) {
                let scope = 1 + rng.gen_range(0..4.min(n));
                let mut vars: Vec<usize> = Vec::new();
                while vars.len() < scope {
                    let v = rng.gen_range(0..n);
                    if !vars.contains(&v) {
                        vars.push(v);
                    }
                }
                let table: Vec<f64> = (0..1usize << scope)
                    .map(|_| rng.gen::<f64>() * 4.0 - 2.0)
                    .collect();
                fg.add(Factor::new(vars, table).expect("tabela"));
            }
            let state: Vec<i8> = (0..n).map(|_| if rng.gen() { 1 } else { -1 }).collect();
            let k = 1 + rng.gen_range(0..3.min(n));
            let mut block: Vec<usize> = Vec::new();
            while block.len() < k {
                let v = rng.gen_range(0..n);
                if !block.contains(&v) {
                    block.push(v);
                }
            }
            let mut got = vec![0.0f64; 1 << block.len()];
            local_energies(&fg, &block, &state, &mut got);
            for (mask, g) in got.iter().enumerate() {
                let want: f64 = fg
                    .factors
                    .iter()
                    .filter(|f| f.intersects(&block))
                    .map(|f| f.energy_with(&state, &block, mask))
                    .sum();
                assert_eq!(*g, want, "mask {mask}");
            }
        }
    }

    #[test]
    fn gibbs_e_deterministico() {
        let fg = pair_graph(5, 1.0);
        let blocks: Vec<Vec<usize>> = (0..5).map(|i| vec![i]).collect();
        assert_eq!(
            block_gibbs(&fg, &blocks, 20, 0.7, 0x51ED),
            block_gibbs(&fg, &blocks, 20, 0.7, 0x51ED)
        );
    }

    #[test]
    fn bloco_completo_amostra_a_boltzmann_exata() {
        let table = vec![0.0, 1.0, 0.5, 2.0];
        let mut fg = FactorGraph::new(2);
        fg.add(Factor::new(vec![0, 1], table.clone()).expect("ok"));
        let z: f64 = table.iter().map(|e| (-e).exp()).sum();
        let exact: Vec<f64> = table.iter().map(|e| (-e).exp() / z).collect();
        let mut counts = [0usize; 4];
        for seed in 0..4000u64 {
            let (state, _) = block_gibbs(&fg, &[vec![0, 1]], 1, 1.0, seed);
            let mut mask = 0usize;
            if state[0] > 0 {
                mask |= 1;
            }
            if state[1] > 0 {
                mask |= 2;
            }
            counts[mask] += 1;
        }
        for (i, p) in exact.iter().enumerate() {
            let emp = counts[i] as f64 / 4000.0;
            assert!(
                (emp - p).abs() < 0.03,
                "estado {i}: empírico {emp:.4} vs exato {p:.4}"
            );
        }
    }

    #[test]
    fn temperatura_zero_escolhe_o_minimo_global_com_bloco_completo() {
        let table = vec![2.0, -1.0, 0.5, 3.0];
        let mut fg = FactorGraph::new(2);
        fg.add(Factor::new(vec![0, 1], table.clone()).expect("ok"));
        let (_, trace) = block_gibbs(&fg, &[vec![0, 1]], 3, 0.0, 7);
        let min = table.iter().copied().fold(f64::INFINITY, f64::min);
        assert_eq!(trace.energies, vec![min, min, min]);
    }

    #[test]
    fn baixa_temperatura_nao_piora_a_energia_ferromagnetica() {
        let fg = pair_graph(4, -1.0);
        let blocks: Vec<Vec<usize>> = (0..4).map(|i| vec![i]).collect();
        let initial: Vec<i8> = vec![1, -1, 1, -1];
        let e0 = fg.energy(&initial);
        let (state, _) = block_gibbs(&fg, &blocks, 50, 0.5, 0xBEEF);
        assert!(fg.energy(&state) <= e0 + 1e-9);
    }

    #[test]
    fn traco_tem_uma_energia_por_varredura() {
        let fg = pair_graph(3, 1.0);
        let (_, trace) = block_gibbs(&fg, &[vec![0], vec![1], vec![2]], 7, 1.0, 42);
        assert_eq!(trace.energies.len(), 7);
        assert!(trace.changed_sweeps <= 7);
    }

    #[test]
    fn bloco_grande_demais_e_recusado() {
        let fg = FactorGraph::new(13);
        let block: Vec<usize> = (0..13).collect();
        assert_eq!(
            validate(&fg, &[block]),
            Err(GibbsError::BlockTooLarge {
                size: 13,
                max: MAX_BLOCK_VARS
            })
        );
    }

    #[test]
    fn variavel_fora_do_grafo_e_recusada() {
        let fg = FactorGraph::new(2);
        assert_eq!(
            validate(&fg, &[vec![5]]),
            Err(GibbsError::OutOfRange { var: 5, n: 2 })
        );
    }
}
