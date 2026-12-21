//! Kernel WGSL block-Gibbs de grafo de fatores (R2) — **T2**, nunca o T0.
//!
//! Uma thread por partícula: cada partícula roda a varredura block-Gibbs
//! sequencialmente (enumeração exata do bloco), de modo que o determinismo por
//! semente não depende do tamanho do lote. O RNG é contra-campos (`hash32`),
//! reproduzível na GPU; a referência [`cpu_reference`] implementa exatamente o
//! mesmo algoritmo e o teste compara os dois.
//!
//! O oráculo de referência da semântica é `quasi_qi::gibbs` (ChaCha8, exato);
//! este módulo é o port paralelo com o mesmo contrato de amostragem.
//!
//! Sem adaptador, [`BlockGibbsGpu::new`] devolve [`BlockGibbsError::Off`] e o
//! chamador usa o caminho CPU.

use crate::core::gpu::{self, GpuOff};

const SHADER: &str = include_str!("block_gibbs.wgsl");
const MAX_N: usize = 64;
const MAX_K: usize = 6;
const MAX_SCOPE: usize = 6;
const MAX_FACTORS: usize = 64;
const MAX_BLOCKS: usize = 16;
const MAX_PARTICLES: usize = 4096;
const MAX_TABLE: usize = MAX_FACTORS * (1 << MAX_SCOPE);

const STORAGE_IN: wgpu::BufferUsages =
    wgpu::BufferUsages::STORAGE.union(wgpu::BufferUsages::COPY_DST);
const STORAGE_RW: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE
    .union(wgpu::BufferUsages::COPY_DST)
    .union(wgpu::BufferUsages::COPY_SRC);
const STAGING: wgpu::BufferUsages =
    wgpu::BufferUsages::MAP_READ.union(wgpu::BufferUsages::COPY_DST);

/// Erro do caminho GPU.
#[derive(Debug, PartialEq, Eq)]
pub enum BlockGibbsError {
    /// GPU indisponível.
    Off(GpuOff),
    /// Formas fora do contrato.
    InvalidShape,
}

impl From<GpuOff> for BlockGibbsError {
    fn from(off: GpuOff) -> Self {
        Self::Off(off)
    }
}

fn storage(device: &wgpu::Device, label: &str, bytes: u64, rw: bool) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.max(4),
        usage: if rw { STORAGE_RW } else { STORAGE_IN },
        mapped_at_creation: false,
    })
}

/// Hash inteiro determinístico usado pela GPU e pela referência CPU.
pub fn hash32(x0: u32) -> u32 {
    let mut x = x0;
    x = (x ^ 61) ^ (x >> 16);
    x = x.wrapping_mul(9);
    x ^= x >> 4;
    x = x.wrapping_mul(0x27d4_eb2d);
    x ^= x >> 15;
    x
}

/// Uniforme em `[0,1)` para a chave `(seed, partícula, passo, índice)`.
pub fn uniform(seed: u32, p: u32, step: u32, i: u32) -> f32 {
    let key = seed
        ^ p.wrapping_mul(0x9E37_79B9)
        ^ step.wrapping_mul(0x85EB_CA6B)
        ^ i.wrapping_mul(0xC2B2_AE35);
    hash32(key) as f32 / 4_294_967_296.0
}

/// Fator do grafo: variáveis do escopo + tabela de energia `2^vars`.
#[derive(Clone, Debug, PartialEq)]
pub struct GibbsFactor {
    /// Variáveis do escopo, sem repetição.
    pub vars: Vec<usize>,
    /// `2^vars.len()` energias; bit `p` = variável `p` verdadeira.
    pub table: Vec<f32>,
}

impl GibbsFactor {
    /// Fator validado contra `n`.
    pub fn new(vars: Vec<usize>, table: Vec<f32>, n: usize) -> Result<Self, BlockGibbsError> {
        if vars.is_empty() || vars.len() > MAX_SCOPE || table.len() != 1 << vars.len() {
            return Err(BlockGibbsError::InvalidShape);
        }
        if vars.iter().any(|&v| v >= n) {
            return Err(BlockGibbsError::InvalidShape);
        }
        Ok(Self { vars, table })
    }
}

/// Configuração de uma corrida.
#[derive(Debug)]
pub struct BlockGibbsConfig<'a> {
    /// Variáveis binárias.
    pub n: usize,
    /// Partículas (uma thread cada).
    pub particles: usize,
    /// Varreduras.
    pub sweeps: u32,
    /// Semente dos contra-campos.
    pub seed: u32,
    /// Temperatura (`<= 0` vira o mínimo numérico).
    pub temp: f32,
    /// Blocos (todos do mesmo tamanho `k`).
    pub blocks: &'a [Vec<usize>],
    /// Fatores.
    pub factors: &'a [GibbsFactor],
}

impl BlockGibbsConfig<'_> {
    fn block_k(&self) -> Option<usize> {
        let k = self.blocks.first()?.len();
        if self.blocks.iter().all(|b| b.len() == k) {
            Some(k)
        } else {
            None
        }
    }

    fn validate(&self) -> Result<usize, BlockGibbsError> {
        if self.n == 0
            || self.n > MAX_N
            || self.particles == 0
            || self.particles > MAX_PARTICLES
            || self.sweeps == 0
            || self.factors.len() > MAX_FACTORS
            || self.blocks.is_empty()
            || self.blocks.len() > MAX_BLOCKS
        {
            return Err(BlockGibbsError::InvalidShape);
        }
        let k = self.block_k().ok_or(BlockGibbsError::InvalidShape)?;
        if k == 0 || k > MAX_K {
            return Err(BlockGibbsError::InvalidShape);
        }
        if self.blocks.iter().flatten().any(|&v| v >= self.n) {
            return Err(BlockGibbsError::InvalidShape);
        }
        let mut table_total = 0usize;
        for f in self.factors {
            if f.vars.is_empty()
                || f.vars.len() > MAX_SCOPE
                || f.table.len() != 1 << f.vars.len()
                || f.vars.iter().any(|&v| v >= self.n)
            {
                return Err(BlockGibbsError::InvalidShape);
            }
            table_total += f.table.len();
        }
        if table_total > MAX_TABLE {
            return Err(BlockGibbsError::InvalidShape);
        }
        Ok(k)
    }
}

/// Referência CPU do kernel: mesmas equações, mesmo RNG, `f32`.
pub fn cpu_reference(cfg: &BlockGibbsConfig<'_>, particle: u32) -> Vec<i8> {
    let k = cfg.block_k().unwrap_or(0);
    let mut state = vec![0i8; cfg.n];
    for (i, s) in state.iter_mut().enumerate() {
        let h = hash32(
            cfg.seed ^ particle.wrapping_mul(0x9E37_79B9) ^ (i as u32).wrapping_mul(0x85EB_CA6B),
        );
        *s = if h & 1 == 1 { 1 } else { -1 };
    }
    let t = cfg.temp.max(1e-6);
    let nm = 1usize << k;
    let energy = |state: &[i8], block: &[usize], mask: usize| -> f32 {
        let mut e = 0.0f32;
        for f in cfg.factors {
            let mut idx = 0usize;
            for (pos, &v) in f.vars.iter().enumerate() {
                let mut val = state[v];
                for (bp, &bv) in block.iter().enumerate() {
                    if bv == v {
                        val = if (mask >> bp) & 1 == 1 { 1 } else { -1 };
                    }
                }
                if val > 0 {
                    idx |= 1 << pos;
                }
            }
            e += f.table[idx];
        }
        e
    };
    for sweep in 0..cfg.sweeps {
        for (b, block) in cfg.blocks.iter().enumerate() {
            let mut emin = 1e30f32;
            for mask in 0..nm {
                emin = emin.min(energy(&state, block, mask));
            }
            let mut total = 0.0f32;
            for mask in 0..nm {
                total += (-(energy(&state, block, mask) - emin) / t).exp();
            }
            let mut draw = uniform(
                cfg.seed,
                particle,
                sweep * cfg.blocks.len() as u32 + b as u32,
                0,
            ) * total;
            let mut chosen = nm - 1;
            for mask in 0..nm {
                let w = (-(energy(&state, block, mask) - emin) / t).exp();
                if draw < w {
                    chosen = mask;
                    break;
                }
                draw -= w;
            }
            for (bp, &v) in block.iter().enumerate() {
                state[v] = if (chosen >> bp) & 1 == 1 { 1 } else { -1 };
            }
        }
    }
    state
}

/// Sessão GPU reutilizável do kernel block-Gibbs.
pub struct BlockGibbsGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter: String,
    pipeline: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    out: wgpu::Buffer,
    blocks: wgpu::Buffer,
    factor_vars: wgpu::Buffer,
    factor_meta: wgpu::Buffer,
    tables: wgpu::Buffer,
    stage: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl BlockGibbsGpu {
    /// Abre a sessão (compila o shader uma vez).
    pub fn new() -> Result<Self, BlockGibbsError> {
        let (device, queue, adapter) = gpu::device()?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("block-gibbs-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let entries = (0..6u32)
            .map(|b| wgpu::BindGroupLayoutEntry {
                binding: b,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: if b == 0 {
                        wgpu::BufferBindingType::Uniform
                    } else if b == 1 {
                        wgpu::BufferBindingType::Storage { read_only: false }
                    } else {
                        wgpu::BufferBindingType::Storage { read_only: true }
                    },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect::<Vec<_>>();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("block-gibbs-layout"),
            entries: &entries,
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("block-gibbs-pl"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("block-gibbs-pipe"),
            layout: Some(&pl),
            module: &module,
            entry_point: "main",
            compilation_options: Default::default(),
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("block-gibbs-params"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let out = storage(
            &device,
            "block-gibbs-out",
            (MAX_PARTICLES * MAX_N * 4) as u64,
            true,
        );
        let blocks = storage(
            &device,
            "block-gibbs-blocks",
            (MAX_BLOCKS * MAX_K * 4) as u64,
            false,
        );
        let factor_vars = storage(
            &device,
            "block-gibbs-fvars",
            (MAX_FACTORS * MAX_SCOPE * 4) as u64,
            false,
        );
        let factor_meta = storage(
            &device,
            "block-gibbs-fmeta",
            (MAX_FACTORS * 8) as u64,
            false,
        );
        let tables = storage(&device, "block-gibbs-tables", (MAX_TABLE * 4) as u64, false);
        let stage = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("block-gibbs-stage"),
            size: (MAX_PARTICLES * MAX_N * 4) as u64,
            usage: STAGING,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("block-gibbs-bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: out.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: blocks.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: factor_vars.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: factor_meta.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: tables.as_entire_binding(),
                },
            ],
        });
        Ok(Self {
            device,
            queue,
            adapter,
            pipeline,
            params,
            out,
            blocks,
            factor_vars,
            factor_meta,
            tables,
            stage,
            bind,
        })
    }

    /// Nome do adaptador.
    pub fn adapter(&self) -> &str {
        &self.adapter
    }

    /// Roda `particles` partículas e devolve o estado final em `out`
    /// (`particles × n`, linha por partícula).
    pub fn run(
        &mut self,
        cfg: &BlockGibbsConfig<'_>,
        out: &mut [i8],
    ) -> Result<(), BlockGibbsError> {
        let k = cfg.validate()?;
        if out.len() < cfg.particles * cfg.n {
            return Err(BlockGibbsError::InvalidShape);
        }
        let mut flat_blocks = Vec::with_capacity(cfg.blocks.len() * k);
        for b in cfg.blocks {
            flat_blocks.extend(b.iter().map(|&v| v as u32));
        }
        self.queue
            .write_buffer(&self.blocks, 0, bytemuck::cast_slice(&flat_blocks));
        let mut fvars = vec![0u32; MAX_FACTORS * MAX_SCOPE];
        let mut fmeta = vec![0u32; MAX_FACTORS * 2];
        let mut tables = vec![0f32; MAX_TABLE];
        let mut off = 0usize;
        for (fi, f) in cfg.factors.iter().enumerate() {
            for (pos, &v) in f.vars.iter().enumerate() {
                fvars[fi * MAX_SCOPE + pos] = v as u32;
            }
            fmeta[fi * 2] = off as u32;
            fmeta[fi * 2 + 1] = f.vars.len() as u32;
            tables[off..off + f.table.len()].copy_from_slice(&f.table);
            off += f.table.len();
        }
        self.queue
            .write_buffer(&self.factor_vars, 0, bytemuck::cast_slice(&fvars));
        self.queue
            .write_buffer(&self.factor_meta, 0, bytemuck::cast_slice(&fmeta));
        self.queue
            .write_buffer(&self.tables, 0, bytemuck::cast_slice(&tables));
        let params: [u32; 12] = [
            cfg.n as u32,
            cfg.factors.len() as u32,
            cfg.blocks.len() as u32,
            cfg.sweeps,
            k as u32,
            cfg.seed,
            cfg.particles as u32,
            0,
            cfg.temp.to_bits(),
            0,
            0,
            0,
        ];
        self.queue
            .write_buffer(&self.params, 0, bytemuck::cast_slice(&params));

        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("block-gibbs-enc"),
            });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("block-gibbs-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.dispatch_workgroups(cfg.particles.div_ceil(64) as u32, 1, 1);
        }
        let bytes = (cfg.particles * cfg.n * 4) as u64;
        enc.copy_buffer_to_buffer(&self.out, 0, &self.stage, 0, bytes);
        self.queue.submit(Some(enc.finish()));

        let slice = self.stage.slice(..bytes);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|_| BlockGibbsError::Off(GpuOff::NoDevice))?
            .map_err(|_| BlockGibbsError::Off(GpuOff::NoDevice))?;
        {
            let view = slice.get_mapped_range();
            let vals: &[i32] = bytemuck::cast_slice(&view);
            for (dst, &v) in out[..cfg.particles * cfg.n].iter_mut().zip(vals) {
                *dst = v as i8;
            }
        }
        self.stage.unmap();
        Ok(())
    }
}

impl std::fmt::Debug for BlockGibbsGpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockGibbsGpu")
            .field("adapter", &self.adapter)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(n: usize, coupling: f32) -> Vec<GibbsFactor> {
        (0..n)
            .map(|i| {
                GibbsFactor::new(
                    vec![i, (i + 1) % n],
                    vec![coupling, -coupling, -coupling, coupling],
                    n,
                )
                .expect("fator")
            })
            .collect()
    }

    fn config<'a>(factors: &'a [GibbsFactor], blocks: &'a [Vec<usize>]) -> BlockGibbsConfig<'a> {
        BlockGibbsConfig {
            n: 32,
            particles: 8,
            sweeps: 4,
            seed: 7,
            temp: 0.5,
            blocks,
            factors,
        }
    }

    fn blocks(n: usize, k: usize) -> Vec<Vec<usize>> {
        (0..n / k).map(|b| (b * k..b * k + k).collect()).collect()
    }

    #[test]
    fn referencia_cpu_e_deterministica() {
        let f = ring(32, 0.4);
        let b = blocks(32, 4);
        let cfg = config(&f, &b);
        assert_eq!(cpu_reference(&cfg, 3), cpu_reference(&cfg, 3));
        assert_ne!(cpu_reference(&cfg, 3), cpu_reference(&cfg, 4));
    }

    /// `None` com aviso explícito quando não há adaptador: teste de GPU nunca
    /// some em silêncio numa máquina sem GPU.
    fn gpu_or_skip(name: &str) -> Option<BlockGibbsGpu> {
        match BlockGibbsGpu::new() {
            Ok(g) => Some(g),
            Err(e) => {
                eprintln!("sem adaptador GPU: {name} não medido ({e:?})");
                None
            }
        }
    }

    #[test]
    fn gpu_bate_com_a_referencia() {
        let Some(mut gpu) = gpu_or_skip("gpu_bate_com_a_referencia") else {
            return;
        };
        let f = ring(32, 0.4);
        let b = blocks(32, 4);
        let cfg = config(&f, &b);
        let mut out = vec![0i8; cfg.particles * cfg.n];
        gpu.run(&cfg, &mut out).expect("run");
        let mut equal = 0usize;
        let mut total = 0usize;
        for p in 0..cfg.particles as u32 {
            let cpu = cpu_reference(&cfg, p);
            for i in 0..cfg.n {
                total += 1;
                if out[p as usize * cfg.n + i] == cpu[i] {
                    equal += 1;
                }
            }
        }
        let agree = equal as f64 / total as f64;
        assert!(agree >= 0.99, "acordo {agree:.4} abaixo de 0,99");
    }

    #[test]
    fn gpu_e_deterministica() {
        let Some(mut gpu) = gpu_or_skip("gpu_e_deterministica") else {
            return;
        };
        let f = ring(32, 0.3);
        let b = blocks(32, 4);
        let cfg = BlockGibbsConfig {
            particles: 4,
            ..config(&f, &b)
        };
        let mut a = vec![0i8; cfg.particles * cfg.n];
        let mut c = vec![0i8; cfg.particles * cfg.n];
        gpu.run(&cfg, &mut a).expect("a");
        gpu.run(&cfg, &mut c).expect("c");
        assert_eq!(a, c);
    }

    #[test]
    fn forma_invalida_recusa() {
        let Some(mut gpu) = gpu_or_skip("forma_invalida_recusa") else {
            return;
        };
        let f = ring(32, 0.3);
        let b = blocks(32, 4);
        let mut out = vec![0i8; 8 * 32];
        // blocos de tamanhos diferentes
        let mixed = vec![vec![0, 1], vec![2, 3, 4]];
        let cfg = BlockGibbsConfig {
            blocks: &mixed,
            ..config(&f, &b)
        };
        assert_eq!(gpu.run(&cfg, &mut out), Err(BlockGibbsError::InvalidShape));
        // saída pequena
        let cfg = config(&f, &b);
        let mut small = vec![0i8; 3];
        assert_eq!(
            gpu.run(&cfg, &mut small),
            Err(BlockGibbsError::InvalidShape)
        );
    }

    #[test]
    #[ignore = "bench: cargo test --release --features gpu --lib gpu::block_gibbs -- --ignored --nocapture"]
    fn bench_gpu_vs_cpu() {
        let Some(mut gpu) = gpu_or_skip("bench_gpu_vs_cpu") else {
            return;
        };
        let n = 64;
        let f = ring(n, 0.4);
        let b = blocks(n, 6);
        let cfg = BlockGibbsConfig {
            n,
            particles: 1024,
            sweeps: 10,
            seed: 3,
            temp: 0.6,
            blocks: &b,
            factors: &f,
        };
        let mut out = vec![0i8; cfg.particles * cfg.n];
        gpu.run(&cfg, &mut out).expect("warm");
        let t = std::time::Instant::now();
        gpu.run(&cfg, &mut out).expect("gpu");
        let gpu_ms = t.elapsed().as_secs_f64() * 1000.0;
        let t = std::time::Instant::now();
        for p in 0..cfg.particles as u32 {
            let _ = cpu_reference(&cfg, p);
        }
        let cpu_ms = t.elapsed().as_secs_f64() * 1000.0;
        println!(
            "Block-Gibbs {} partículas × {} varreduras × n={}: GPU {:.3} ms · CPU {:.3} ms · speedup {:.1}× (adapter {})",
            cfg.particles, cfg.sweeps, n, gpu_ms, cpu_ms, cpu_ms / gpu_ms.max(1e-9), gpu.adapter()
        );
        assert!(
            cpu_ms / gpu_ms >= 2.0,
            "speedup abaixo de 2×: {:.2}",
            cpu_ms / gpu_ms
        );
    }
}
