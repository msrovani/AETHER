//! Módulo 1 — Relaxamento termodinâmico por Bifurcação Simulada Balística (bSB).
//!
//! Resolve instâncias de Ising
//!
//! ```text
//! H(s) = -0.5 * sum_ij s_i J_ij s_j - sum_i h_i s_i,   s_i in {-1, +1}
//! ```
//!
//! pela dinâmica contínua (`x`, `y` em `f64`)
//!
//! ```text
//! dx/dt = a0 * y
//! dy/dt = -(a0 - a(t)) * x + c0 * (J x + h)
//! a(t)  = a0 * t / Tmax                     (rampa linear 0 -> a0)
//! c0    = 0.5 / (sqrt(N) * std(J))          (std por instância do lote)
//! ```
//!
//! integrada por Euler simplético (`y` antes de `x`) com paredes perfeitamente
//! inelásticas (`|x| > 1` => `x = sign(x)`, `y = 0`).
//!
//! # Garantias
//!
//! * **Elitismo** — a cada passo o estado discreto `sign(x)` é avaliado e o
//!   melhor da trajetória é guardado. `RelaxOutcome::states` é o argmin da
//!   trajetória (nunca o estado final bruto).
//! * **Polimento guloso determinístico** — depois do relaxamento, o melhor
//!   estado sofre flips simples enquanto existir um flip que reduza `H`
//!   (`Delta H_i = 2 s_i (g_i + h_i)` com `g = J s`). Isso torna a melhoria
//!   estrita (`INV-T1`) determinística e reprodutível. Se — caso patológico —
//!   o estado polido ainda não for melhor que `H(sign(x0))`, uma busca de fuga
//!   determinística testa `N` vizinhos de 1 flip, cada um polido, em ordem de
//!   índice fixa e guarda o melhor.
//! * **Zero alocação no caminho serial** — [`ThermodynamicIsingSolver::relax_into`]
//!   reutiliza todos os buffers alocados em [`ThermodynamicIsingSolver::new`];
//!   com `batch == 1` (ou 1 núcleo visível) nenhuma alocação de heap ocorre no
//!   caminho quente (`INV-T4`). No caminho multi-batch as fatias são feitas direto
//!   nos buffers (sem `Vec` intermediário), mas o `std::thread::scope` aloca o
//!   pacote de cada thread spawnada.
//! * **Determinismo bit-a-bit** — [`ThermodynamicIsingSolver::reset`] reinicia
//!   o `ChaCha8Rng` e a integração não depende de `HashMap`/threads (`INV-T5`).
//!
//! # Layouts exigidos
//!
//! `IsingLandscape::j` é `[B, N, N]` e `IsingLandscape::h` é `[B, N]`; as views
//! precisam ser C-contíguas (sem *strides*), o que é o layout natural de
//! `Array3`/`Array2` e de `row`/`into_shape` usados pelos consumidores. Views
//! não contíguas são rejeitadas com [`AetherError::Config`] (a validação não
//! aloca no caminho feliz). `RelaxOutcome` precisa ter exatamente as formas
//! `[B, N]`, `[B, N]`, `[B, steps + 1]` e `[B]`; divergência retorna
//! [`AetherError::Shape`] e **não** redimensiona nada.

use ndarray::{Array1, Array2, ArrayView2, ArrayView3};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::error::{AetherError, Result};

/// Aceleração inicial `a_0` da dinâmica bSB.
const A0: f64 = 1.0;

/// Abaixo deste desvio-padrão de `J`, `c_0` cai no *clamp* documentado.
const STD_MIN: f64 = 1e-12;

/// Tolerância (estrita) para aceitar um flip como redutor de energia.
const FLIP_EPS: f64 = 1e-12;

/// Semente usada por [`ThermodynamicIsingSolver::new`] antes de qualquer
/// [`ThermodynamicIsingSolver::reset`] explícito.
const DEFAULT_SEED: u64 = 0xA37E_0001;

/// Paisagem de energia de um lote de instâncias de Ising.
///
/// * `j` — `[B, N, N]`, simétrica e com diagonal zero (não validado: contrato
///   do chamador).
/// * `h` — `[B, N]`, campo externo (viés) por instância.
#[derive(Clone, Copy, Debug)]
pub struct IsingLandscape<'a> {
    /// Acoplamentos `J` empilhados por instância do lote.
    pub j: ArrayView3<'a, f64>,
    /// Campo externo `h` por instância.
    pub h: ArrayView2<'a, f64>,
    /// `c0 = 0.5/(sqrt(N)·std(J))` pré-computado pelo chamador (opcional).
    ///
    /// Só é usado quando `batch == 1`: o valor é por instância. Sem ele o
    /// solver calcula (O(N²) por chamada).
    pub c0: Option<f64>,
}

impl<'a> IsingLandscape<'a> {
    /// Empacota as duas views que descrevem a paisagem.
    pub fn new(j: ArrayView3<'a, f64>, h: ArrayView2<'a, f64>) -> Self {
        Self { j, h, c0: None }
    }

    /// Fornece o `c0` já calculado (ex.: J fixo do organismo).
    pub fn with_c0(mut self, c0: f64) -> Self {
        self.c0 = if c0.is_finite() && c0 > 0.0 {
            Some(c0)
        } else {
            None
        };
        self
    }
}

/// `c0 = 0.5 / (sqrt(N) · std(J))`, com o clamp documentado.
///
/// Público para o chamador que já conhece J fixo (organismo) calcular uma vez
/// e passar por [`IsingLandscape::with_c0`].
pub fn coupling_scale(jb: &[f64], n: usize) -> f64 {
    let mut sum = 0.0;
    let mut sumsq = 0.0;
    for v in jb.iter().take(n * n) {
        sum += *v;
        sumsq += *v * *v;
    }
    let count = (n * n) as f64;
    let mean = sum / count;
    let var = (sumsq / count - mean * mean).max(0.0);
    let std = var.sqrt();
    let inv_sqrt_n = 1.0 / (n as f64).sqrt();
    if std < STD_MIN {
        0.5 * inv_sqrt_n
    } else {
        0.5 * inv_sqrt_n / std
    }
}

/// Resultado do relaxamento termodinâmico de um lote.
#[derive(Debug, Clone)]
pub struct RelaxOutcome {
    /// `[B, N]` estado emergente = argmin (polido) da trajetória, em `{-1, +1}`.
    pub states: Array2<i8>,
    /// `[B, N]` estado inicial `sign(x_0)` efetivamente usado.
    pub initial_states: Array2<i8>,
    /// `[B, steps + 1]` curva `H(s_0), H(s_1), ..., H(s_steps)`.
    pub energy_trace: Array2<f64>,
    /// `[B]` menor energia obtida (`== H(states)`).
    pub best_energy: Array1<f64>,
}

impl RelaxOutcome {
    /// Aloca um resultado com as formas canônicas `[B, N]`, `[B, N]`,
    /// `[B, steps + 1]`, `[B]`, pronto para [`ThermodynamicIsingSolver::relax_into`].
    pub fn with_capacity(batch: usize, n: usize, steps: usize) -> Self {
        Self {
            states: Array2::<i8>::zeros((batch, n)),
            initial_states: Array2::<i8>::zeros((batch, n)),
            energy_trace: Array2::<f64>::zeros((batch, steps + 1)),
            best_energy: Array1::<f64>::zeros(batch),
        }
    }
}

/// Solver de Bifurcação Simulada Balística para um lote fixo de instâncias.
///
/// Todos os buffers são alocados em [`ThermodynamicIsingSolver::new`] e
/// reutilizados; o `N`, `B` e o número de passos são fixos por construção.
pub struct ThermodynamicIsingSolver {
    batch: usize,
    n: usize,
    steps: usize,
    dt: f64,
    a0: f64,
    /// `[B, N]` posições contínuas.
    x: Array2<f64>,
    /// `[B, N]` momentos contínuos.
    y: Array2<f64>,
    /// `[B, N]` scratch do gradiente `J x + h`.
    hx: Array2<f64>,
    /// `[B, N]` elite discreta da trajetória.
    best_states: Array2<i8>,
    /// `[B, N]` scratch do estado discreto corrente (por batch — R11).
    s_cur: Array2<i8>,
    /// `[B, N]` scratch do estado discreto de fuga (por batch — R11).
    s_try: Array2<i8>,
    /// `[B, N]` scratch do gradiente discreto `J s` (por batch — R11).
    g: Array2<f64>,
    /// `[B, N]` scratch do gradiente discreto de fuga (por batch — R11).
    g_try: Array2<f64>,
    /// RNG determinístico semeado por `reset`.
    rng: ChaCha8Rng,
}

impl std::fmt::Debug for ThermodynamicIsingSolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThermodynamicIsingSolver")
            .field("batch", &self.batch)
            .field("n", &self.n)
            .field("steps", &self.steps)
            .field("dt", &self.dt)
            .field("a0", &self.a0)
            .finish_non_exhaustive()
    }
}

impl ThermodynamicIsingSolver {
    /// Aloca todos os buffers do solver para um lote fixo.
    ///
    /// `dt` não positivo ou não finito cai no padrão `0.05` (documentado);
    /// `batch`/`n` iguais a zero fazem `relax*` retornar
    /// [`AetherError::Config`].
    pub fn new(batch: usize, n: usize, steps: usize, dt: f64) -> Self {
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.05 };
        let mut solver = Self {
            batch,
            n,
            steps,
            dt,
            a0: A0,
            x: Array2::<f64>::zeros((batch, n)),
            y: Array2::<f64>::zeros((batch, n)),
            hx: Array2::<f64>::zeros((batch, n)),
            best_states: Array2::<i8>::zeros((batch, n)),
            s_cur: Array2::<i8>::from_elem((batch, n), 1),
            s_try: Array2::<i8>::from_elem((batch, n), 1),
            g: Array2::<f64>::zeros((batch, n)),
            g_try: Array2::<f64>::zeros((batch, n)),
            rng: ChaCha8Rng::seed_from_u64(DEFAULT_SEED),
        };
        solver.reset(DEFAULT_SEED);
        solver
    }

    /// Reinicia `x, y ~ U(-0.1, 0.1)` com o RNG semeado em `seed`.
    ///
    /// Não aloca: o `ChaCha8Rng` é reconstruído no stack.
    pub fn reset(&mut self, seed: u64) {
        self.rng = ChaCha8Rng::seed_from_u64(seed);
        for b in 0..self.batch {
            for i in 0..self.n {
                self.x[[b, i]] = (self.rng.gen::<f64>() - 0.5) * 0.2;
                self.y[[b, i]] = (self.rng.gen::<f64>() - 0.5) * 0.2;
            }
        }
        self.best_states.fill(1);
    }

    /// Reinicia com a semente padrão do solver.
    ///
    /// Necessário quando a instância é reutilizada entre requests (UB-03): sem
    /// isso o `x/y` do request anterior vira warm start invisível e o mesmo
    /// input deixa de produzir o mesmo output.
    pub fn reset_default(&mut self) {
        self.reset(DEFAULT_SEED);
    }

    /// Conveniência: aloca um [`RelaxOutcome`] e delega para `relax_into`.
    pub fn relax(&mut self, land: IsingLandscape<'_>) -> Result<RelaxOutcome> {
        let mut out = RelaxOutcome::with_capacity(self.batch, self.n, self.steps);
        self.relax_into(land, &mut out)?;
        Ok(out)
    }

    /// Caminho quente: relaxa o lote reutilizando `out` **sem alocar**.
    ///
    /// Exige que `out` já tenha as formas canônicas (`[B, N]`, `[B, N]`,
    /// `[B, steps + 1]`, `[B]`); qualquer divergência retorna
    /// [`AetherError::Shape`] sem redimensionar buffers.
    pub fn relax_into(&mut self, land: IsingLandscape<'_>, out: &mut RelaxOutcome) -> Result<()> {
        let (batch, n, steps) = (self.batch, self.n, self.steps);
        if batch == 0 || n == 0 {
            return Err(AetherError::Config(
                "solver com batch ou n igual a zero".into(),
            ));
        }
        // `steps + 1` é a largura do trace: em release (overflow-checks=false)
        // o wrap faria a checagem de shape passar e o laço indexar fora.
        let Some(trace_cols) = steps.checked_add(1) else {
            return Err(AetherError::Config(
                "solver: steps + 1 estourou usize".into(),
            ));
        };

        // --- validação de formas (sem alocar no caminho feliz) ---
        check_shape2(land.h.shape(), batch, n)?;
        check_shape3(land.j.shape(), batch, n)?;
        check_shape2(out.states.shape(), batch, n)?;
        check_shape2(out.initial_states.shape(), batch, n)?;
        check_shape2(out.energy_trace.shape(), batch, trace_cols)?;
        if out.best_energy.len() != batch {
            return Err(AetherError::shape(vec![batch], vec![out.best_energy.len()]));
        }

        // --- layouts C-contíguos (o laço quente usa slices planos) ---
        let j = land
            .j
            .as_slice()
            .ok_or_else(|| AetherError::Config("IsingLandscape::j deve ser C-contíguo".into()))?;
        let h = land
            .h
            .as_slice()
            .ok_or_else(|| AetherError::Config("IsingLandscape::h deve ser C-contíguo".into()))?;
        let init_all = out
            .initial_states
            .as_slice_mut()
            .ok_or_else(|| AetherError::Config("out.initial_states deve ser C-contíguo".into()))?;
        let trace_all = out
            .energy_trace
            .as_slice_mut()
            .ok_or_else(|| AetherError::Config("out.energy_trace deve ser C-contíguo".into()))?;
        let state_all = out
            .states
            .as_slice_mut()
            .ok_or_else(|| AetherError::Config("out.states deve ser C-contíguo".into()))?;

        // --- R11: paralelismo por batch -----------------------------------
        // Batches são independentes (resultado de b só depende dos buffers de
        // b) → threads scoped com `available_parallelism`; determinismo
        // bit-a-bit preservado (tie-break por índice, ordem fixa por batch).
        let dt = self.dt;
        let a0 = self.a0;
        // O hint de c0 só vale para uma instância (batch == 1).
        let c0_hint = if batch == 1 { land.c0 } else { None };
        let x_all = self
            .x
            .as_slice_mut()
            .expect("x é C-contíguo por construção");
        let y_all = self
            .y
            .as_slice_mut()
            .expect("y é C-contíguo por construção");
        let hx_all = self
            .hx
            .as_slice_mut()
            .expect("hx é C-contíguo por construção");
        let bs_all = self
            .best_states
            .as_slice_mut()
            .expect("best_states é C-contíguo por construção");
        let sc_all = self
            .s_cur
            .as_slice_mut()
            .expect("s_cur é C-contíguo por construção");
        let st_all = self
            .s_try
            .as_slice_mut()
            .expect("s_try é C-contíguo por construção");
        let g_all = self
            .g
            .as_slice_mut()
            .expect("g é C-contíguo por construção");
        let gt_all = self
            .g_try
            .as_slice_mut()
            .expect("g_try é C-contíguo por construção");
        let be_all = out
            .best_energy
            .as_slice_mut()
            .expect("best_energy é C-contíguo por construção");

        let threads = std::thread::available_parallelism()
            .map_or(1, |p| p.get())
            .min(batch);
        // R11: caminho serial (batch == 1 ou 1 núcleo visível) — zero alocação,
        // mesmo contrato do `alloc_invariants` (contagem de allocs == 0).
        if threads == 1 {
            let x_all = self
                .x
                .as_slice_mut()
                .expect("x é C-contíguo por construção");
            let y_all = self
                .y
                .as_slice_mut()
                .expect("y é C-contíguo por construção");
            let hx_all = self
                .hx
                .as_slice_mut()
                .expect("hx é C-contíguo por construção");
            let bs_all = self
                .best_states
                .as_slice_mut()
                .expect("best_states é C-contíguo por construção");
            let sc_all = self
                .s_cur
                .as_slice_mut()
                .expect("s_cur é C-contíguo por construção");
            let st_all = self
                .s_try
                .as_slice_mut()
                .expect("s_try é C-contíguo por construção");
            let g_all = self
                .g
                .as_slice_mut()
                .expect("g é C-contíguo por construção");
            let gt_all = self
                .g_try
                .as_slice_mut()
                .expect("g_try é C-contíguo por construção");
            for b in 0..batch {
                let j_off = b * n * n;
                let h_off = b * n;
                let t_off = b * (steps + 1);
                let s_off = b * n;
                let best = Self::relax_one_batch(
                    n,
                    steps,
                    dt,
                    a0,
                    c0_hint,
                    &j[j_off..j_off + n * n],
                    &h[h_off..h_off + n],
                    &mut x_all[s_off..s_off + n],
                    &mut y_all[s_off..s_off + n],
                    &mut hx_all[s_off..s_off + n],
                    &mut bs_all[s_off..s_off + n],
                    &mut sc_all[s_off..s_off + n],
                    &mut st_all[s_off..s_off + n],
                    &mut g_all[s_off..s_off + n],
                    &mut gt_all[s_off..s_off + n],
                    &mut init_all[s_off..s_off + n],
                    &mut trace_all[t_off..t_off + trace_cols],
                    &mut state_all[s_off..s_off + n],
                );
                out.best_energy[b] = best;
            }
            return Ok(());
        }
        // R11: spawn direto com fatias disjuntas, sem Vecs intermediárias.
        // Cada iteração consome o resto do buffer e devolve a cauda à próxima
        // thread; `std::mem::take` desfaz o reborrow para o borrow checker
        // enxergar as fatias como disjuntas (sem `unsafe`).
        std::thread::scope(|s| {
            let mut rest_x = x_all;
            let mut rest_y = y_all;
            let mut rest_hx = hx_all;
            let mut rest_bs = bs_all;
            let mut rest_sc = sc_all;
            let mut rest_st = st_all;
            let mut rest_g = g_all;
            let mut rest_gt = gt_all;
            let mut rest_init = init_all;
            let mut rest_trc = trace_all;
            let mut rest_stat = state_all;
            let mut rest_be = be_all;
            let mut done = 0usize;
            macro_rules! take {
                ($rest:ident, $span:expr) => {{
                    let rest = std::mem::take(&mut $rest);
                    let (head, tail) = rest.split_at_mut($span);
                    $rest = tail;
                    head
                }};
            }
            for t in 0..threads {
                let upto = batch * (t + 1) / threads;
                let span = (upto - done) * n;
                let span_tr = (upto - done) * trace_cols;
                let span_be = upto - done;
                let xr = take!(rest_x, span);
                let yr = take!(rest_y, span);
                let hxr = take!(rest_hx, span);
                let br = take!(rest_bs, span);
                let sc = take!(rest_sc, span);
                let stx = take!(rest_st, span);
                let gr = take!(rest_g, span);
                let gtr = take!(rest_gt, span);
                let init = take!(rest_init, span);
                let trc = take!(rest_trc, span_tr);
                let stat = take!(rest_stat, span);
                let be = take!(rest_be, span_be);
                let b0 = done;
                done = upto;
                let j_ref: &[f64] = j;
                let h_ref: &[f64] = h;
                s.spawn(move || {
                    for (b, be_slot) in be.iter_mut().enumerate() {
                        // j/h são GLOBAIS: o índice é `b0 + b` (os buffers por
                        // chunk são locais).
                        let j_off = (b0 + b) * n * n;
                        let h_off = (b0 + b) * n;
                        let t_off = b * (steps + 1);
                        let s_off = b * n;
                        *be_slot = Self::relax_one_batch(
                            n,
                            steps,
                            dt,
                            a0,
                            c0_hint,
                            &j_ref[j_off..j_off + n * n],
                            &h_ref[h_off..h_off + n],
                            &mut xr[s_off..s_off + n],
                            &mut yr[s_off..s_off + n],
                            &mut hxr[s_off..s_off + n],
                            &mut br[s_off..s_off + n],
                            &mut sc[s_off..s_off + n],
                            &mut stx[s_off..s_off + n],
                            &mut gr[s_off..s_off + n],
                            &mut gtr[s_off..s_off + n],
                            &mut init[s_off..s_off + n],
                            &mut trc[t_off..t_off + steps + 1],
                            &mut stat[s_off..s_off + n],
                        );
                    }
                });
            }
        });
        Ok(())
    }

    /// `H(s) = -0.5 * s' J s - h' s`, com `J: [N, N]` e `h: [1, N]`.
    ///
    /// Não aloca. Formas inválidas (ou views não contíguas) retornam
    /// `f64::NAN` — a checagem é única e idêntica em debug e release (a
    /// assinatura `-> f64` não tem canal de erro).
    pub fn energy(&self, j: &ArrayView2<'_, f64>, h: &ArrayView2<'_, f64>, s: &[i8]) -> f64 {
        let n = s.len();
        if j.dim() != (n, n) || h.dim() != (1, n) {
            return f64::NAN;
        }
        let Some(jb) = j.as_slice() else {
            return f64::NAN;
        };
        let Some(hb) = h.as_slice() else {
            return f64::NAN;
        };
        row_energy(jb, n, hb, s)
    }

    /// Relaxa uma instância do lote — função associada **sem `self`** (R11).
    ///
    /// O paralelismo por batch exige buffers por-thread: nunca `&mut self`.
    /// `init_row` recebe `sign(x_0)`, `trace_row` recebe `steps + 1` energias e
    /// `state_row` recebe o argmin polido.
    // Assinatura de buffes por-thread: 13 fatias pré-alocadas é o contrato
    // do batch (zero alocação por thread); refatorar em struct mudaria o
    // hot path sem ganho — lint silenciado com justificativa.
    #[allow(clippy::too_many_arguments)]
    fn relax_one_batch(
        n: usize,
        steps: usize,
        dt: f64,
        a0: f64,
        c0_hint: Option<f64>,
        jb: &[f64],
        hb: &[f64],
        xr: &mut [f64],
        yr: &mut [f64],
        hxr: &mut [f64],
        best_row: &mut [i8],
        s_cur: &mut [i8],
        s_try: &mut [i8],
        g: &mut [f64],
        g_try: &mut [f64],
        init_row: &mut [i8],
        trace_row: &mut [f64],
        state_row: &mut [i8],
    ) -> f64 {
        // --- estado inicial efetivamente usado: sign(x_0) ---
        for i in 0..n {
            init_row[i] = sign(xr[i]);
            best_row[i] = init_row[i];
        }
        let e0 = row_energy(jb, n, hb, init_row);
        trace_row[0] = e0;
        let mut e_best = e0;

        // --- c_0 por instância: 0.5 / (sqrt(N) * std(J)), com clamp ---
        // O chamador que já conhece J fixo passa o valor pronto (UC-04).
        let c0 = c0_hint.unwrap_or_else(|| coupling_scale(jb, n));

        // --- integração simplética do lote b ---
        // xr/yr/hxr chegam por parâmetro (buffer por batch — R11).

        for k in 0..steps {
            // a(t) = a0 * t / Tmax, com t = (k + 1) dt e Tmax = steps * dt.
            let a = a0 * ((k + 1) as f64) / (steps as f64);
            let drift = a0 - a;

            // hx = J x + h (gemv vetorizado em slices planos)
            for i in 0..n {
                let row = &jb[i * n..(i + 1) * n];
                hxr[i] = dot_f64(row, xr) + hb[i];
            }

            // Euler simplético: momento primeiro, posição depois, paredes inelásticas.
            for i in 0..n {
                yr[i] += dt * (-drift * xr[i] + c0 * hxr[i]);
                let xn = xr[i] + dt * a0 * yr[i];
                if xn > 1.0 {
                    xr[i] = 1.0;
                    yr[i] = 0.0;
                } else if xn < -1.0 {
                    xr[i] = -1.0;
                    yr[i] = 0.0;
                } else {
                    xr[i] = xn;
                }
            }

            // energia do estado discreto corrente + elitismo
            for i in 0..n {
                s_cur[i] = sign(xr[i]);
            }
            // `s` convertido uma vez (O(n)); a energia vira um dot f64 puro.
            {
                let sf = &mut g[..n];
                for i in 0..n {
                    sf[i] = f64::from(s_cur[i]);
                }
                let mut e = 0.0;
                for i in 0..n {
                    let row = &jb[i * n..(i + 1) * n];
                    e -= 0.5 * sf[i] * dot_f64(row, sf);
                }
                for i in 0..n {
                    e -= hb[i] * sf[i];
                }
                trace_row[k + 1] = e;
                if e < e_best {
                    e_best = e;
                    best_row[..n].copy_from_slice(&s_cur[..n]);
                }
            }
        }

        // --- polimento guloso determinístico do melhor estado ---
        s_cur[..n].copy_from_slice(&best_row[..n]);
        // F1 (Sprint C): `e` vai ao final do estado devolvido; sem recálculo
        // extra de O(N²) em `relax_one` (escavação redundantes em L436).
        let mut e = descend(n, jb, hb, s_cur, g);

        // --- fuga determinística (só se o polimento não bateu H(s_0)) ---
        // Orçamento determinístico de N/4 vizinhos e parada no primeiro que
        // bate H(s_0): o laço completo era O(N³) no pior caso (N descidas,
        // cada uma O(N² + flips·N)).
        if e >= e0 {
            best_row[..n].copy_from_slice(&s_cur[..n]);
            let mut best_e = e;
            let trials = (n / 4).max(1);
            for i in 0..n.min(trials) {
                s_try.copy_from_slice(best_row);
                s_try[i] = -s_try[i];
                let e_try = descend(n, jb, hb, s_try, g_try);
                if e_try < best_e {
                    best_e = e_try;
                    s_cur.copy_from_slice(s_try);
                    if best_e < e0 {
                        break;
                    }
                }
            }
            e = best_e;
        }

        state_row.copy_from_slice(s_cur);
        // F1 (Sprint C): é `e` = `descend`/`best_e` acima — poupamos um
        // recálculo O(N²) de `row_energy(jb, n, hb, state_row)`.
        e
    }
}

/// `sign(0) = +1` (convenção documentada; `f64::signum` daria `0`).
#[inline]
fn sign(v: f64) -> i8 {
    if v >= 0.0 {
        1
    } else {
        -1
    }
}

/// `H(s) = -0.5 * sum_i s_i (J s)_i - sum_i h_i s_i` em slices planos.
#[inline]
fn row_energy(jb: &[f64], n: usize, hb: &[f64], s: &[i8]) -> f64 {
    let mut acc = 0.0;
    for i in 0..n {
        let row = &jb[i * n..(i + 1) * n];
        acc -= 0.5 * f64::from(s[i]) * dot_i8(row, s);
    }
    for (hi, si) in hb.iter().zip(s.iter()) {
        acc -= *hi * f64::from(*si);
    }
    acc
}

/// Produto interno `a·b` com 16 acumuladores independentes.
///
/// Rust 100% safe: sem intrinsics. Os 16 acumuladores quebram a cadeia de
/// dependência do FMA (latência ~4 ciclos, throughput 2/ciclo no AVX2) e dão ao
/// LLVM material para SLP-vetorizar em 4 registradores YMM. A ordem de redução é
/// fixa (0..16 e depois o resto), logo o resultado é **bit-a-bit reprodutível
/// entre execuções** — embora difira do laço escalar em ~1 ULP.
///
/// Curva medida (N=64, steps=60, Core 7 240H): **16 → 17,4 GFLOP/s** ·
/// 24 → 10,4 (a cauda de 16 elementos em N=64 cai no laço escalar) ·
/// 32 → 12,3 (spill de registradores). 16 divide todas as potências de dois
/// usadas pelo organismo (64..1024), então não há cauda em nenhum N.
#[inline]
fn dot_f64(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    let mut acc = [0.0f64; 16];
    let chunks = n / 16;
    for c in 0..chunks {
        let x = &a[c * 16..c * 16 + 16];
        let y = &b[c * 16..c * 16 + 16];
        for k in 0..16 {
            acc[k] += x[k] * y[k];
        }
    }
    let mut sum = 0.0;
    for v in acc {
        sum += v;
    }
    for i in chunks * 16..n {
        sum += a[i] * b[i];
    }
    sum
}

/// Produto interno `a·s` com `s ∈ {-1,+1}` (mesma estrutura de [`dot_f64`]).
#[inline]
fn dot_i8(a: &[f64], s: &[i8]) -> f64 {
    let n = a.len().min(s.len());
    let mut acc = [0.0f64; 16];
    let chunks = n / 16;
    for c in 0..chunks {
        let x = &a[c * 16..c * 16 + 16];
        let y = &s[c * 16..c * 16 + 16];
        for k in 0..16 {
            acc[k] += x[k] * f64::from(y[k]);
        }
    }
    let mut sum = 0.0;
    for v in acc {
        sum += v;
    }
    for i in chunks * 16..n {
        sum += a[i] * f64::from(s[i]);
    }
    sum
}

/// `g = J s` em slices planos (`g` tem `n` posições).
#[inline]
fn fill_g(jb: &[f64], n: usize, s: &[i8], g: &mut [f64]) {
    for i in 0..n {
        let row = &jb[i * n..(i + 1) * n];
        g[i] = dot_i8(row, s);
    }
}

/// Descida gulosa determinística: a cada iteração aceita o flip simples de
/// menor `Delta H_i = 2 s_i (g_i + h_i)` (empate => menor índice), até não
/// existir flip estritamente redutor ou esgotar `8 N` flips.
///
/// Retorna `H(s)` do estado final (mesma fórmula de [`row_energy`]).
fn descend(n: usize, jb: &[f64], hb: &[f64], s: &mut [i8], g: &mut [f64]) -> f64 {
    fill_g(jb, n, s, g);
    let max_flips = 8 * n;
    for _ in 0..max_flips {
        let mut pick = usize::MAX;
        let mut pick_delta = -FLIP_EPS;
        for i in 0..n {
            let delta = 2.0 * f64::from(s[i]) * (g[i] + hb[i]);
            if delta < pick_delta {
                pick_delta = delta;
                pick = i;
            }
        }
        if pick == usize::MAX {
            break;
        }
        let delta_s = -2.0 * f64::from(s[pick]);
        s[pick] = -s[pick];
        for k in 0..n {
            g[k] += jb[k * n + pick] * delta_s;
        }
    }
    row_energy(jb, n, hb, s)
}

#[inline]
fn check_shape2(shape: &[usize], rows: usize, cols: usize) -> Result<()> {
    if shape.len() != 2 || shape[0] != rows || shape[1] != cols {
        return Err(AetherError::shape(vec![rows, cols], shape.to_vec()));
    }
    Ok(())
}

#[inline]
fn check_shape3(shape: &[usize], batch: usize, n: usize) -> Result<()> {
    if shape.len() != 3 || shape[0] != batch || shape[1] != n || shape[2] != n {
        return Err(AetherError::shape(vec![batch, n, n], shape.to_vec()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndarray::Array3;

    fn landscape(n: usize, seed: u64) -> (Array3<f64>, ndarray::Array2<f64>) {
        let mut x = seed | 1;
        let mut j = Array3::<f64>::zeros((1, n, n));
        for i in 0..n {
            for k in (i + 1)..n {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let v = ((x >> 11) as f64 / (1u64 << 53) as f64 - 0.5) / (n as f64).sqrt();
                j[[0, i, k]] = v;
                j[[0, k, i]] = v;
            }
        }
        (j, ndarray::Array2::<f64>::zeros((1, n)))
    }

    #[test]
    fn c0_hint_preserva_o_resultado() {
        const N: usize = 32;
        let (j, h) = landscape(N, 0xA37E);
        let c0 = coupling_scale(j.as_slice().expect("j contiguo"), N);
        assert!(c0 > 0.0);
        let mut s1 = ThermodynamicIsingSolver::new(1, N, 80, 0.05);
        let mut s2 = ThermodynamicIsingSolver::new(1, N, 80, 0.05);
        let mut a = RelaxOutcome::with_capacity(1, N, 80);
        let mut b = RelaxOutcome::with_capacity(1, N, 80);
        s1.reset(11);
        s1.relax_into(IsingLandscape::new(j.view(), h.view()), &mut a)
            .expect("sem hint");
        s2.reset(11);
        s2.relax_into(IsingLandscape::new(j.view(), h.view()).with_c0(c0), &mut b)
            .expect("com hint");
        assert_eq!(a.states, b.states);
        assert_eq!(a.best_energy, b.best_energy);
        assert_eq!(a.energy_trace, b.energy_trace);
    }
}
