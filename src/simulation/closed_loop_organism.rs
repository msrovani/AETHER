//! Módulo 4 — Organismo cognitivo de loop fechado.
//!
//! Liga os três pilares num fluxo contínuo, sem tokens:
//!
//! 1. **Sensores**: 3 nós Kuramoto acoplados em `127.0.0.1` (`R > 0.95`).
//! 2. **Perturbação física**: transiente ondulatório (obstáculo + assinatura
//!    acústica) injetado no `Nó_Ambiente` como `ξ ≠ 0`.
//! 3. **Propagação → onda**: o deslizamento de fase visto no `Nó_Bancada` vira
//!    campo contínuo (projeção fasorial `cos θ`/`sin θ`) e alimenta o
//!    `WaveInterferenceBlock`, que filtra por interferência destrutiva.
//! 4. **Colapso termodinâmico**: o vetor de viés `h(t)` deforma oamiltoniano e
//!    o `ThermodynamicIsingSolver` relaxa até `s* ∈ {-1,+1}^N`.
//!
//! Nada aqui trafega texto: entre nós só existe fase; entre o sensor e o
//! solver só existe sinal contínuo.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};

#[cfg(not(feature = "arena"))]
use ndarray::Array1;
use ndarray::{Array2, Array3};
use num_complex::Complex32;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[cfg(feature = "arena")]
use crate::core::arena::{plan_arena, ArenaPlan, ArenaSlab, BufferDecl, DType};
use crate::core::kuramoto_field::{KuramotoConfig, KuramotoPhaseNode, NodeHandle};
use crate::core::thermodynamic_solver::{
    coupling_scale, IsingLandscape, RelaxOutcome, ThermodynamicIsingSolver,
};
use crate::core::wave_interference::WaveInterferenceBlock;
use crate::error::{AetherError, Result};
use crate::simulation::profile::{stage, StageProfile};

/// Nomes lógicos dos nós sensoriais (apenas rótulo de exibição; não trafega).
pub const NODE_NAMES: [&str; 3] = ["AMBIENTE", "MOVEL", "BANCADA"];

/// Configuração do organismo.
#[derive(Clone, Debug)]
pub struct OrganismConfig {
    /// Dimensão `N` do Ising (número de atuadores).
    pub decision_dim: usize,
    /// Canais de fase por nó (sempre 4 no protocolo de 40 bytes).
    pub sensor_channels: usize,
    /// Amostras no buffer circular do campo sensorial.
    pub window: usize,
    /// Passos de relaxamento por quadro.
    pub steps: usize,
    /// Taxa do loop principal (Hz).
    pub hz: f64,
    /// Momento da perturbação física.
    pub perturb_after: Duration,
    /// Semente do RNG (reprodutibilidade bit-a-bit).
    pub seed: u64,
    /// Coeficiente de acoplamento de Kuramoto.
    pub k_coupling: f64,
    /// Ganho do campo externo `h(t)` no hamiltoniano.
    pub field_gain: f64,
    /// Frequências naturais dos osciladores (rad/s).
    pub omega: [f64; 4],
    /// Ruído do sensor (desvio padrão em rad).
    ///
    /// É a **largura de banda** do sensor: o ruído branco de medição é o piso
    /// espectral que ocupa todos os bins. Com um fasor de fase quase-estático
    /// (`ω ≈ 6 rad/s`, 60 Hz, janela de 128 amostras) o campo é *narrowband* e
    /// um piso ínfimo (0.03) deixa a interferência **espalhar** energia dentro
    /// dos 32 modos retidos, elevando `H_wave` acima de `H_raw`. Com o piso
    /// físico de 0.35 (RMS ≈ 0.20 no fasor unitário, ≈ 0.2 rad ≈ 11° de erro
    /// de fase, SNR ≈ 11 dB — a fase segue como sinal principal) a energia em
    /// `k ≥ modes` passa a existir, o truncamento modal remove essa banda e a
    /// interferência **reduz** a entropia, como a ARCHITECTURE §8 exige.
    pub sensor_noise: f64,
    /// Frequência da assinatura acústica (Hz).
    pub acoustic_hz: f64,
    /// Amplitude da assinatura acústica (rad/s sobre `dθ/dt`).
    pub acoustic_amplitude: f32,
    /// Reinicia `x/y` do solver a cada quadro (*cold start*).
    ///
    /// Default `false`: o solver continua do quadro anterior (*warm start*
    /// implícito), aproveitando a paisagem que muda devagar. `true` existe para
    /// o A/B de ganho nos gates.
    pub reset_each_frame: bool,
    /// Constante de tempo da inércia do atuador (s). `0.0` desliga o filtro.
    ///
    /// O estado emergente `s*` continua discreto em `{-1, +1}`; a inércia age
    /// só no sinal contínuo derivado dele (`OrganismFrame::continuous_action`), que é o
    /// que um consumidor aciona. Com `τ = 0.1 s` e 60 Hz, `α = dt/(τ+dt) ≈
    /// 0.143`, o que derruba o chattering de troca de sinal em ~7×.
    pub actuator_tau: f64,
}

impl Default for OrganismConfig {
    fn default() -> Self {
        Self {
            decision_dim: 64,
            sensor_channels: 4,
            window: 128,
            steps: 200,
            hz: 60.0,
            perturb_after: Duration::from_secs(3),
            seed: 0xA37E_0001,
            k_coupling: 8.0,
            field_gain: 0.25,
            omega: [6.0, 6.02, 5.98, 6.01],
            sensor_noise: 0.35,
            acoustic_hz: 10.0,
            acoustic_amplitude: 20.0,
            reset_each_frame: false,
            actuator_tau: 0.1,
        }
    }
}

/// Estado exibido/medido em um quadro.
#[derive(Clone, Debug)]
pub struct OrganismFrame {
    /// Tempo desde o start.
    pub elapsed: Duration,
    /// Coerência de fase global `R(t)` (média dos nós).
    pub order_parameter: f64,
    /// `R(t)` por nó.
    pub r_per_node: [f64; 3],
    /// Entropia espectral do campo cru (antes da interferência).
    pub entropy_raw: f64,
    /// Entropia espectral do campo transferido (após a interferência).
    pub entropy_wave: f64,
    /// Energia do estado emergente `s*`.
    pub energy: f64,
    /// Energia do estado inicial `s_0` do último relaxamento.
    pub energy_initial: f64,
    /// Curva `H(t)` do último relaxamento (`steps+1` amostras).
    pub energy_trace: Vec<f64>,
    /// Estado emergente `s*`.
    pub states: Vec<i8>,
    /// Atuação **contínua** `continuous_action` em `[-1, +1]`: campo médio
    /// local `tanh(f_i/rms)` (com `f_i = h_i + Σ_j J_ij s*_j`) passado por um
    /// filtro passa-baixa exponencial (`τ = OrganismConfig::actuator_tau`,
    /// `α = dt/(τ+dt)`). Buffer pré-alocado em `with_capacity`.
    ///
    /// Existe porque `states` troca de sinal a cada quadro (chattering), o que
    /// é ruído de acionamento: a inércia suaviza o comando sem tocar no estado
    /// discreto que a física decide.
    pub continuous_action: Vec<f32>,
    /// Custo de troca do comando neste quadro, `‖u_t − u_{t−1}‖₂` — o
    /// *chattering* que a inércia existe para reduzir.
    pub continuous_action_delta: f32,
    /// Fase atual do `Nó_Bancada`.
    pub phase_bancada: [f64; 4],
    /// A perturbação já foi injetada?
    pub perturbed: bool,
    /// Quadros descartados por estouro de orçamento.
    pub dropped_frames: u32,
    /// Custo do último quadro (µs).
    pub frame_cost_us: u64,
}

impl OrganismFrame {
    /// Quadro **pré-dimensionado** para o caminho quente.
    ///
    /// `energy_trace` já nasce com `steps + 1` amostras e `states` com `n`
    /// atuadores, exatamente as formas que [`ClosedLoopOrganism::step_into`]
    /// exige. Assim o loop de 60 Hz reutiliza o mesmo quadro e só preenche os
    /// campos (`copy_from_slice`), sem realocar `Vec`.
    pub fn with_capacity(steps: usize, n: usize) -> Self {
        Self {
            elapsed: Duration::ZERO,
            order_parameter: 0.0,
            r_per_node: [0.0; 3],
            entropy_raw: 0.0,
            entropy_wave: 0.0,
            energy: 0.0,
            energy_initial: 0.0,
            energy_trace: vec![0.0; steps + 1],
            states: vec![0; n],
            continuous_action: vec![0.0; n],
            continuous_action_delta: 0.0,
            phase_bancada: [0.0; 4],
            perturbed: false,
            dropped_frames: 0,
            frame_cost_us: 0,
        }
    }
}

/// Organismo cognitivo integrado.
pub struct ClosedLoopOrganism {
    cfg: OrganismConfig,
    /// Comando contínuo do quadro anterior (memória do filtro de inércia).
    action_ema: Vec<f32>,
    handles: Vec<NodeHandle>,
    wave: WaveInterferenceBlock,
    solver: ThermodynamicIsingSolver,
    j: Array2<f64>,
    /// Scratch `f64` do campo `h(t)`; com `arena`, vive na slab planejada.
    #[cfg(not(feature = "arena"))]
    h: Array1<f64>,
    readout: Array3<Complex32>,
    ring: Array2<f32>,
    ring_pos: usize,
    ring_filled: usize,
    /// Scratch `f32` do campo sensorial; com `arena`, vive na slab planejada.
    #[cfg(not(feature = "arena"))]
    u: Array2<f32>,
    v: Array2<f32>,
    out: RelaxOutcome,
    /// `c0 = 0.5/(sqrt(N)·std(J))` de J fixo (UC-04), calculado uma vez.
    c0: f64,
    /// Scratch da leitura espectral (`h(t)` antes da normalização);
    /// com `arena`, vive na slab planejada.
    #[cfg(not(feature = "arena"))]
    raw: Array1<f64>,
    /// Plano de arena dos scratches `u`/`raw`/`h` (feature `arena`).
    #[cfg(feature = "arena")]
    arena_plan: ArenaPlan,
    /// Slabs dos scratches `u`/`raw`/`h` (feature `arena`).
    #[cfg(feature = "arena")]
    arena_slab: ArenaSlab,
    started: Instant,
    perturbed: bool,
    dropped_frames: u32,
    rng: ChaCha8Rng,
}

impl std::fmt::Debug for ClosedLoopOrganism {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClosedLoopOrganism")
            .field("cfg", &self.cfg)
            .field("nodes", &self.handles.len())
            .field("j", &self.j.dim())
            .field("window", &self.ring.ncols())
            .field("perturbed", &self.perturbed)
            .field("dropped_frames", &self.dropped_frames)
            .finish()
    }
}

impl ClosedLoopOrganism {
    /// Monta o organismo: 3 nós, bloco de onda, solver e paisagem `J`.
    pub fn new(cfg: OrganismConfig) -> Result<Self> {
        if cfg.sensor_channels != 4 {
            return Err(AetherError::Config(format!(
                "sensor_channels deve ser 4 (protocolo de 40 bytes), veio {}",
                cfg.sensor_channels
            )));
        }
        if cfg.decision_dim == 0 || cfg.window < 8 {
            return Err(AetherError::Config(
                "decision_dim > 0 e window >= 8 sao obrigatorios".into(),
            ));
        }

        let channels = cfg.sensor_channels;
        let c_in = channels * 2; // cos/sin de cada canal de fase
        let c_out = 8;
        let modes = 32;

        // --- 1. nós sensoriais (endereços efêmeros, peers resolvidos depois) ---
        let mut nodes: Vec<KuramotoPhaseNode> = Vec::with_capacity(NODE_NAMES.len());
        for id in 0..NODE_NAMES.len() as u32 {
            let node_cfg = KuramotoConfig {
                node_id: id,
                bind: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0),
                peers: Vec::new(),
                omega: cfg.omega,
                k_coupling: cfg.k_coupling,
                hz: cfg.hz,
                adjacency: None,
                perturb_duration: Duration::from_millis(250),
                multicast: None,
            };
            nodes.push(KuramotoPhaseNode::new(node_cfg)?);
        }
        let addrs: Vec<SocketAddrV4> = nodes.iter().map(|n| n.local_addr()).collect();
        for (i, node) in nodes.iter_mut().enumerate() {
            let peers: Vec<SocketAddrV4> = addrs
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, a)| *a)
                .collect();
            node.set_peers(peers);
        }
        let handles: Vec<NodeHandle> = nodes.into_iter().map(|n| n.spawn()).collect();

        // --- 2. paisagem de energia fixa (J simétrica, diagonal zero) ---
        let n = cfg.decision_dim;
        let mut rng = ChaCha8Rng::seed_from_u64(cfg.seed);
        let scale = 1.0 / (n as f64).sqrt();
        let mut j = Array2::<f64>::zeros((n, n));
        for i in 0..n {
            for k in (i + 1)..n {
                let v: f64 = rng.gen::<f64>() * 2.0 - 1.0;
                let v = v * scale;
                j[[i, k]] = v;
                j[[k, i]] = v;
            }
        }

        // --- 3. cabeça de leitura espectral (base complexa) ---
        // Cada atuador i é um ressonador: h_i = Re( Σ_{o,k} W[i,o,k] · Ŷ[o,k] ).
        let mut readout = Array3::<Complex32>::zeros((n, c_out, modes));
        let norm = 1.0f32 / (c_out * modes) as f32;
        for i in 0..n {
            for o in 0..c_out {
                for k in 0..modes {
                    let amp = norm * (0.5 + rng.gen::<f32>());
                    let ang = rng.gen::<f32>() * std::f32::consts::TAU;
                    readout[[i, o, k]] = Complex32::new(amp * ang.cos(), amp * ang.sin());
                }
            }
        }

        let wave = WaveInterferenceBlock::with_max_len(c_in, c_out, modes, cfg.window, cfg.seed);
        let solver = ThermodynamicIsingSolver::new(1, n, cfg.steps, 0.05);
        let out = RelaxOutcome::with_capacity(1, n, cfg.steps);
        // J não muda por quadro: a escala de acoplamento é calculada uma vez.
        let c0 = coupling_scale(j.as_slice().expect("j C-contíguo"), n);
        let window = cfg.window;

        // Feature `arena`: plano dos scratches por quadro (vidas em
        // `docs/ARENA_PLANNER_GATE.md`): `u` [2,4] `f32`; `raw`/`h` [5,8] `f64`.
        #[cfg(feature = "arena")]
        let arena_plan = plan_arena(&[
            BufferDecl {
                id: "u",
                elems: c_in * window,
                dtype: DType::F32,
                birth: 2,
                death: 4,
            },
            BufferDecl {
                id: "raw",
                elems: n,
                dtype: DType::F64,
                birth: 5,
                death: 8,
            },
            BufferDecl {
                id: "h",
                elems: n,
                dtype: DType::F64,
                birth: 5,
                death: 8,
            },
        ])
        .map_err(|e| AetherError::Config(format!("plano de arena: {e:?}")))?;
        #[cfg(feature = "arena")]
        let arena_slab = ArenaSlab::new(&arena_plan);

        Ok(Self {
            action_ema: vec![0.0; cfg.decision_dim],
            cfg,
            handles,
            wave,
            solver,
            j,
            #[cfg(not(feature = "arena"))]
            h: Array1::<f64>::zeros(n),
            #[cfg(feature = "arena")]
            arena_plan,
            #[cfg(feature = "arena")]
            arena_slab,
            readout,
            ring: Array2::<f32>::zeros((c_in, window)),
            ring_pos: 0,
            ring_filled: 0,
            #[cfg(not(feature = "arena"))]
            u: Array2::<f32>::zeros((c_in, window)),
            v: Array2::<f32>::zeros((c_out, window)),
            out,
            c0,
            #[cfg(not(feature = "arena"))]
            raw: Array1::<f64>::zeros(n),
            started: Instant::now(),
            perturbed: false,
            dropped_frames: 0,
            rng,
        })
    }

    /// Número de nós.
    pub fn node_count(&self) -> usize {
        self.handles.len()
    }

    /// Configuração corrente.
    pub fn config(&self) -> &OrganismConfig {
        &self.cfg
    }

    /// Estado emergente atual.
    pub fn states(&self) -> &[i8] {
        let n = self.out.states.ncols();
        match self.out.states.as_slice() {
            Some(s) if n > 0 => &s[..n],
            _ => &[],
        }
    }

    /// Um quadro completo do organismo.
    ///
    /// Aloca o quadro (`OrganismFrame::with_capacity`) e delega para
    /// [`Self::step_into`]; o caminho quente sem alocação é `step_into`.
    pub fn step(&mut self) -> Result<OrganismFrame> {
        let mut frame = OrganismFrame::with_capacity(self.cfg.steps, self.cfg.decision_dim);
        self.step_into(&mut frame)?;
        Ok(frame)
    }

    /// Computa um quadro **dentro de `out`**, sem alocar após o warmup.
    ///
    /// Exige que `out` já tenha as formas canônicas
    /// (`energy_trace.len() == steps + 1`, `states.len() == decision_dim`);
    /// qualquer divergência retorna [`AetherError::Shape`] **sem**
    /// redimensionar (o warmup deve usar [`OrganismFrame::with_capacity`]).
    ///
    /// Todos os buffers internos (`RelaxOutcome`, `raw`, plano/scratch da onda)
    /// são reutilizados; os dois `Vec` do quadro são preenchidos por
    /// `copy_from_slice`.
    pub fn step_into(&mut self, out: &mut OrganismFrame) -> Result<()> {
        self.step_impl::<false>(out, &mut StageProfile::default())
    }

    /// Igual a [`Self::step_into`], mas preenche `prof` com o tempo de cada estágio.
    ///
    /// Instrumentação para o experimento **E6** (`docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL2.md` §10).
    /// Custa ~10 leituras de [`Instant`] por quadro; [`Self::step_into`] compila sem
    /// nenhuma delas (`PROF = false`), então o caminho de produção não muda.
    ///
    /// O chamador controla o acumulador: chame [`StageProfile::reset`] antes de cada
    /// quadro para medir por quadro, ou deixe acumular para medir um lote.
    pub fn step_profiled_into(
        &mut self,
        out: &mut OrganismFrame,
        prof: &mut StageProfile,
    ) -> Result<()> {
        self.step_impl::<true>(out, prof)
    }

    fn step_impl<const PROF: bool>(
        &mut self,
        out: &mut OrganismFrame,
        prof: &mut StageProfile,
    ) -> Result<()> {
        let t0 = Instant::now();
        let mut last = t0;
        macro_rules! lap {
            ($i:expr) => {
                if PROF {
                    let now = Instant::now();
                    prof.ns[$i] = prof.ns[$i].wrapping_add((now - last).as_nanos() as u64);
                    last = now;
                }
            };
        }
        let steps = self.cfg.steps;
        let n = self.cfg.decision_dim;

        // --- validação de formas (sem alocar/redimensionar no caminho feliz) ---
        if out.energy_trace.len() != steps + 1
            || out.states.len() != n
            || out.continuous_action.len() != n
        {
            return Err(AetherError::shape(
                [steps + 1, n],
                [out.energy_trace.len(), out.states.len()],
            ));
        }

        let channels = self.cfg.sensor_channels;
        let window = self.cfg.window;

        // --- scratches do quadro: owned (default) ou slabs da arena ---
        // Views obtidas DEPOIS da validação de formas: o caminho de erro
        // retorna limpo, sem zerar nem tocar nos buffers.
        #[cfg(feature = "arena")]
        let (u_buf, raw_buf, h_buf): (&mut [f32], &mut [f64], &mut [f64]) = self
            .arena_slab
            .views_f32_e_par_f64_mut(&self.arena_plan, "u", "raw", "h");
        #[cfg(not(feature = "arena"))]
        let (u_buf, raw_buf, h_buf): (&mut [f32], &mut [f64], &mut [f64]) = (
            self.u.as_slice_mut().expect("u C-contíguo"),
            self.raw.as_slice_mut().expect("raw C-contíguo"),
            self.h.as_slice_mut().expect("h C-contíguo"),
        );

        // --- amostragem dos nós ---
        let mut r_per_node = [0.0f64; 3];
        let mut r_sum = 0.0f64;
        let mut r_count = 0.0f64;
        let mut bancada_phase = [0.0f64; 4];
        let mut have_bancada = false;
        for (i, handle) in self.handles.iter().enumerate() {
            if let Some(f) = handle.latest() {
                r_per_node[i] = f.order_parameter;
                r_sum += f.order_parameter;
                r_count += 1.0;
                if i == 2 {
                    bancada_phase = f.phase;
                    have_bancada = true;
                }
            }
        }
        let order_parameter = if r_count > 0.0 { r_sum / r_count } else { 0.0 };

        // --- injeção da perturbação física ---
        if !self.perturbed && self.started.elapsed() >= self.cfg.perturb_after {
            self.perturbed = true;
            let xi = [
                self.cfg.acoustic_amplitude,
                self.cfg.acoustic_amplitude,
                0.0,
            ];
            let _ = self.handles[0].perturb_oscillatory(xi, self.cfg.acoustic_hz as f32);
        }
        lap!(stage::SAMPLE);

        // --- campo sensorial: projeção fasorial do Nó_Bancada ---
        if have_bancada {
            let pos = self.ring_pos;
            for c in 0..channels {
                let th = bancada_phase[c];
                let (s, co) = th.sin_cos();
                let noise = self.rng.gen::<f32>() * 2.0 - 1.0;
                self.ring[[2 * c, pos]] = (co as f32) + noise * self.cfg.sensor_noise as f32;
                self.ring[[2 * c + 1, pos]] = (s as f32) + noise * self.cfg.sensor_noise as f32;
            }
            self.ring_pos = (pos + 1) % window;
            self.ring_filled = (self.ring_filled + 1).min(window);
        }
        lap!(stage::SENSOR);

        // copia o buffer circular na ordem temporal (mais antigo -> mais novo)
        let start = (self.ring_pos + window - self.ring_filled) % window;
        for c in 0..self.ring.nrows() {
            for k in 0..self.ring_filled {
                u_buf[c * window + k] = self.ring[[c, (start + k) % window]];
            }
            for k in self.ring_filled..window {
                u_buf[c * window + k] = 0.0;
            }
        }
        lap!(stage::RING_COPY);

        // --- interferência espectral ---
        let u_view = ndarray::ArrayView2::from_shape((self.ring.nrows(), window), &*u_buf)
            .map_err(|e| AetherError::Config(format!("view u (scratch): {e}")))?;
        self.wave.forward_into(u_view, &mut self.v)?;
        lap!(stage::WAVE);
        // F2 (Sprint C): `forward_into` gravou o espectro — entropia reusa.
        let entropy_raw = {
            let w = &mut self.wave;
            w.compute_spectral_entropy(u_view)?
        };
        let entropy_wave = self.wave.compute_wave_entropy();
        lap!(stage::ENTROPY);

        // --- leitura espectral -> vetor de viés h(t) ---
        {
            let spec = self.wave.wave_spectrum();
            let keep = self.wave.modes().min(spec.ncols());
            let c_out = spec.nrows();
            // R11: slices contíguos (spec e readout em flat) — a indexação
            // tripla `[[i,o,k]]` derrotava a auto-vetorização e o prefetch.
            let spec_flat = spec
                .as_slice()
                .ok_or_else(|| AetherError::Config("spec deve ser C-contíguo".into()))?;
            let ro_flat = self
                .readout
                .as_slice()
                .ok_or_else(|| AetherError::Config("readout deve ser C-contíguo".into()))?;
            // F16: 16 saídas desenroladas = 16 cadeias de acumulação independentes
            // (o laço original tinha uma cadeia serial de c_out·keep somas).
            // Cada `acc[t]` percorre (o,k) na MESMA ordem do original, então o
            // resultado é bit-a-bit idêntico.
            const UNROLL: usize = 16;
            let ro_stride = c_out * keep;
            let full = n - n % UNROLL;
            let mut i = 0usize;
            while i < full {
                let mut acc = [0.0f64; UNROLL];
                for o in 0..c_out {
                    let sp_off = o * spec.ncols();
                    let ro_off = o * keep;
                    for k in 0..keep {
                        let y = spec_flat[sp_off + k];
                        for (t, a) in acc.iter_mut().enumerate() {
                            let w = ro_flat[(i + t) * ro_stride + ro_off + k];
                            // Re(W * Y)
                            *a += (w.re * y.re - w.im * y.im) as f64;
                        }
                    }
                }
                for (t, a) in acc.iter().enumerate() {
                    raw_buf[i + t] = *a;
                }
                i += UNROLL;
            }
            while i < n {
                let mut acc = 0.0f64;
                let ro_base = i * ro_stride;
                for o in 0..c_out {
                    let ro_off = ro_base + o * keep;
                    let sp_off = o * spec.ncols();
                    for k in 0..keep {
                        let w = ro_flat[ro_off + k];
                        let y = spec_flat[sp_off + k];
                        acc += (w.re * y.re - w.im * y.im) as f64;
                    }
                }
                raw_buf[i] = acc;
                i += 1;
            }
            // normaliza (média zero, desvio unitário) e aplica o ganho
            let mean = raw_buf.iter().sum::<f64>() / n as f64;
            let var = raw_buf.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n as f64;
            let sd = var.sqrt().max(1e-12);
            for i in 0..n {
                h_buf[i] = (raw_buf[i] - mean) / sd * self.cfg.field_gain;
            }
        }
        lap!(stage::READOUT);

        // --- colapso termodinâmico ---
        let h_view = ndarray::ArrayView1::from_shape(n, &*h_buf)
            .map_err(|e| AetherError::Config(format!("view h (scratch): {e}")))?;
        let h2 = h_view
            .into_shape_with_order((1, n))
            .map_err(|e| AetherError::Config(format!("reshape h (1,n): {e}")))?;
        let j3 = self
            .j
            .view()
            .into_shape_with_order((1, n, n))
            .map_err(|e| AetherError::Config(format!("reshape j (1,n,n): {e}")))?;
        // Cold start opt-in; default mantém o warm start implícito (o estado do
        // solver continua do quadro anterior).
        if self.cfg.reset_each_frame {
            self.solver.reset(self.cfg.seed);
        }
        self.solver
            .relax_into(IsingLandscape::new(j3, h2).with_c0(self.c0), &mut self.out)?;
        lap!(stage::SOLVER);

        // --- preenche o quadro (sem realocar os Vec de `out`) ---
        let trace = self.out.energy_trace.row(0);
        let trace_slice = trace
            .as_slice()
            .ok_or_else(|| AetherError::Config("out.energy_trace deve ser C-contiguo".into()))?;
        out.energy_trace.copy_from_slice(trace_slice);

        let st = self.out.states.row(0);
        let st_slice = st
            .as_slice()
            .ok_or_else(|| AetherError::Config("out.states deve ser C-contiguo".into()))?;
        out.states.copy_from_slice(st_slice);
        lap!(stage::FRAME);

        // Inércia do atuador: EMA de primeira ordem sobre o estado emergente.
        // `states` continua exatamente o que a física decidiu; só o comando
        // contínuo é suavizado, e o custo de troca é reportado no quadro.
        let dt = 1.0 / self.cfg.hz.max(1e-6);
        let tau = self.cfg.actuator_tau.max(0.0);
        let alpha = if tau > 0.0 {
            (dt / (tau + dt)).clamp(0.0, 1.0) as f32
        } else {
            1.0f32
        };
        // Canal contínuo-alvo: campo médio local `f_i = h_i + Σ_j J_ij s_j`
        // normalizado pelo RMS e comprimido por `tanh` — mesmo sinal que o
        // spin emergente `s*_i`, porém com amplitude (confiança) em [-1, 1].
        // Zero alocação: reutiliza `raw` (já consumido neste quadro).
        let mut f2 = 0.0f64;
        for i in 0..n {
            let mut f = h_buf[i];
            for j in 0..n {
                f += self.j[[i, j]] * out.states[j] as f64;
            }
            raw_buf[i] = f;
            f2 += f * f;
        }
        let inv_rms = 1.0 / (f2 / n as f64).sqrt().max(1e-12);
        let mut delta2 = 0.0f32;
        for i in 0..n {
            let target = (raw_buf[i] * inv_rms).tanh() as f32;
            let prev = self.action_ema[i];
            let next = prev + alpha * (target - prev);
            self.action_ema[i] = next;
            out.continuous_action[i] = next;
            let d = next - prev;
            delta2 += d * d;
        }
        out.continuous_action_delta = delta2.sqrt();
        lap!(stage::ACTUATOR);

        out.elapsed = self.started.elapsed();
        out.order_parameter = order_parameter;
        out.r_per_node = r_per_node;
        out.entropy_raw = entropy_raw;
        out.entropy_wave = entropy_wave;
        out.energy = self.out.best_energy[0];
        out.energy_initial = self.out.energy_trace[[0, 0]];
        out.phase_bancada = bancada_phase;
        out.perturbed = self.perturbed;
        out.dropped_frames = self.dropped_frames;
        out.frame_cost_us = t0.elapsed().as_micros() as u64;
        lap!(stage::TAIL);
        if PROF {
            prof.total_ns = t0.elapsed().as_nanos() as u64;
        }
        let _ = last;
        Ok(())
    }

    /// Roda o organismo até `deadline` (ou para sempre se `None`), desenhando
    /// um quadro por período. Quadros que estouram o orçamento são **pulados**
    /// (sem acúmulo de atraso) e contabilizados em `dropped_frames`.
    pub fn run(
        &mut self,
        deadline: Option<Duration>,
        sink: &mut dyn crate::simulation::panel::PanelSink,
    ) -> Result<()> {
        self.run_with(deadline, sink, |_| {})
    }

    /// Como [`Self::run`], mas chama `on_frame` depois de desenhar cada quadro.
    ///
    /// O callback roda **fora** do `step_into`: não entra no `frame_cost_us`
    /// (que é a medida do T0) e o chamador deve medir o próprio custo. É o
    /// ponto de acoplamento do laço-sombra `T2` (RG), sem alterar o caminho
    /// quente.
    pub fn run_with<F: FnMut(&OrganismFrame)>(
        &mut self,
        deadline: Option<Duration>,
        sink: &mut dyn crate::simulation::panel::PanelSink,
        mut on_frame: F,
    ) -> Result<()> {
        let period = Duration::from_secs_f64(1.0 / self.cfg.hz);
        let mut next = Instant::now();
        // F3: um quadro reutilizado pelo loop inteiro (antes: 3 `Vec`/quadro).
        let mut frame = OrganismFrame::with_capacity(self.cfg.steps, self.cfg.decision_dim);
        loop {
            let now = Instant::now();
            if now < next {
                std::thread::sleep(next - now);
            }
            self.step_into(&mut frame)?;
            let cost = Duration::from_micros(frame.frame_cost_us);
            if cost > period {
                self.dropped_frames += 1;
                next = Instant::now() + period;
            } else {
                next += period;
                if next < Instant::now() {
                    next = Instant::now() + period;
                }
            }
            sink.draw(&frame)?;
            on_frame(&frame);
            if let Some(d) = deadline {
                if self.started.elapsed() >= d {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Encerra os nós (consome o handle).
    pub fn shutdown(&mut self) {
        for h in self.handles.drain(..) {
            let _ = h.stop();
        }
    }
}

/// Mantem o organismo vivo enquanto o handle existe.
impl Drop for ClosedLoopOrganism {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Impressao compacta de um quadro (usada pelo painel simples).
pub fn format_frame(f: &OrganismFrame) -> String {
    let bits: String = f
        .states
        .iter()
        .map(|s| if *s > 0 { '1' } else { '0' })
        .collect();
    format!(
        "t={:>6.2}s R={:.4} H={:+.4} (H0={:+.4}) S_raw={:.3} S_wave={:.3} s*={} cost={}us drops={}",
        f.elapsed.as_secs_f64(),
        f.order_parameter,
        f.energy,
        f.energy_initial,
        f.entropy_raw,
        f.entropy_wave,
        bits,
        f.frame_cost_us,
        f.dropped_frames
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Organismo deterministico: handles drenados (`shutdown`), perturbacao
    /// distante e `ring` semeado (o caminho sensorial roda sem os nos UDP).
    fn organismo_deterministico() -> ClosedLoopOrganism {
        let cfg = OrganismConfig {
            decision_dim: 16,
            steps: 40,
            perturb_after: Duration::from_secs(3600),
            ..Default::default()
        };
        let mut org = ClosedLoopOrganism::new(cfg).unwrap();
        org.shutdown();
        let mut pat = ChaCha8Rng::seed_from_u64(0xA7E5_0001);
        for c in 0..org.ring.nrows() {
            for k in 0..org.ring.ncols() {
                org.ring[[c, k]] = pat.gen::<f32>() * 2.0 - 1.0;
            }
        }
        org.ring_pos = 0;
        org.ring_filled = org.ring.ncols();
        org
    }

    fn mistura_frame(hash: &mut u64, frame: &OrganismFrame) {
        let mix = |t: u64, hash: &mut u64| {
            *hash ^= t;
            *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for v in &frame.energy_trace {
            mix(v.to_bits(), hash);
        }
        for v in &frame.states {
            mix(*v as i64 as u64, hash);
        }
        for v in &frame.continuous_action {
            mix(v.to_bits() as u64, hash);
        }
    }

    /// FNV-1a sobre `energy_trace`/`states`/`continuous_action` de 10 quadros.
    fn hash_quadros(org: &mut ClosedLoopOrganism) -> u64 {
        let mut frame = OrganismFrame::with_capacity(org.cfg.steps, org.cfg.decision_dim);
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for _ in 0..10 {
            org.step_into(&mut frame).unwrap();
            mistura_frame(&mut hash, &frame);
        }
        hash
    }

    #[test]
    fn golden_quadros_deterministico() {
        // Hash capturado no caminho owned (default) ANTES da integracao arena;
        // com a feature `arena` o mesmo hash prova o caminho bit-a-bit
        // identico (gate em docs/ARENA_PLANNER_GATE.md).
        let mut org = organismo_deterministico();
        assert_eq!(hash_quadros(&mut org), 0x6385_8947_03ce_0f36);
    }

    #[test]
    fn forma_errada_retorna_erro_limpo() {
        let mut org = organismo_deterministico();
        let mut frame = OrganismFrame::with_capacity(org.cfg.steps + 1, org.cfg.decision_dim);
        assert!(org.step_into(&mut frame).is_err());
    }

    #[test]
    fn erro_limpo_nao_perturba_sequencia() {
        // Criterio 4 do gate: shape invalido entre quadros nao pode tocar
        // os scratches — a sequencia de 10 quadros continua bit-identica.
        let mut org = organismo_deterministico();
        let mut frame = OrganismFrame::with_capacity(org.cfg.steps, org.cfg.decision_dim);
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for _ in 0..5 {
            org.step_into(&mut frame).unwrap();
            mistura_frame(&mut hash, &frame);
        }
        let mut bad = OrganismFrame::with_capacity(org.cfg.steps + 1, org.cfg.decision_dim);
        assert!(org.step_into(&mut bad).is_err());
        for _ in 0..5 {
            org.step_into(&mut frame).unwrap();
            mistura_frame(&mut hash, &frame);
        }
        assert_eq!(hash, 0x6385_8947_03ce_0f36);
    }
}
