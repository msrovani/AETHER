//! Tema 4 (v2 — Revisado com Guarda de Carga do Host, Taxonomia Vendor/UMA e Submissão Fundida)
//!
//! Avalia em `wgpu` cross-vendor (AMD / NVIDIA / Intel — sem CUDA):
//! 1) Taxonomia codificada (`gpu::caps()`): `GpuVendor`, `GpuTopology` (`DiscretePcie` vs
//!    `IntegratedUma`), `wgpu_backend`, `cuda_capable`;
//! 2) Guarda de pressão de memória/jitter do equipamento (`GlobalMemoryStatusEx` no Windows +
//!    `CV` do profiler): separa explicitamente `GO`, `NO-GO`, `HARDWARE_INCOMPATIBLE` e
//!    `HOST_OVERLOADED_RETRY` para nunca confundir máquina sobrecarregada ou incompatibilidade
//!    CUDA/AMD com falha algorítmica;
//! 3) Layout pré-transposto estilo FreeToken FTW (§4.2) + submissão fundida em 1 único
//!    `CommandEncoder` + `queue.submit` + `device.poll` por turno (`Q_BATCH = 16`, máximo
//!    do kernel `HV_Q_MAX`), eliminando o overhead artificial de transposição e 8 syncs/turno.
//!
//! Executar com: `cargo run --release --features gpu --example adaptive_gpu_cache_probe`
//! Artefato: `target/probes/tema4_gpu_qstar/report.json`.

use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::time::Instant;

use aether_engine::core::gpu::{self, GpuTopology, HardwareCaps};

const SHADER: &str = include_str!("../src/core/gpu/hv_scan.wgsl");
const WG_SIZE: u32 = 256;
const WORDS: usize = 32; // 2048 bits = 256 B por átomo
const BLOCK_ATOMS: usize = 4_096; // 1.0 MiB por bloco
const N_BLOCKS: usize = 64; // 262_144 átomos (~64 MiB total — escala >2.6x B2 100k, amigo de 8 GB RAM)
const Q_BATCH: usize = 16; // HV_Q_MAX: amortiza o dispatch GPU em lote completo
const ROUTE_K: usize = 8; // blocos roteados por turno

// ---------------- Telemetria de Pressão do Host (zero crate nova) ----------------

#[derive(Clone, Copy, Debug)]
struct HostPressure {
    mem_load_pct: u32,
    total_phys_mb: u64,
    avail_phys_mb: u64,
}

#[cfg(windows)]
fn sample_host_pressure() -> HostPressure {
    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }
    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut st = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut st) };
    if ok != 0 {
        HostPressure {
            mem_load_pct: st.dw_memory_load,
            total_phys_mb: st.ull_total_phys / (1024 * 1024),
            avail_phys_mb: st.ull_avail_phys / (1024 * 1024),
        }
    } else {
        HostPressure {
            mem_load_pct: 0,
            total_phys_mb: 0,
            avail_phys_mb: u64::MAX,
        }
    }
}

#[cfg(not(windows))]
fn sample_host_pressure() -> HostPressure {
    HostPressure {
        mem_load_pct: 0,
        total_phys_mb: 0,
        avail_phys_mb: u64::MAX,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProbeVerdict {
    /// Critérios atendidos NESTE host. Não é GO final: exige a matriz de hardware.
    GoLocal,
    NoGo,
    HardwareIncompatible,
    HostOverloadedRetry,
}

impl ProbeVerdict {
    const fn label(self) -> &'static str {
        match self {
            Self::GoLocal => "GO_LOCAL_HW_PENDENTE",
            Self::NoGo => "NO-GO",
            Self::HardwareIncompatible => "HARDWARE_INCOMPATIBLE",
            Self::HostOverloadedRetry => "HOST_OVERLOADED_RETRY",
        }
    }
}

// ---------------- Banco FTW pré-transposto (FreeToken §4.2) ----------------

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

struct FtwBlock {
    /// Layout row-major para varredura CPU (`[atom][word]`).
    cpu_row: Vec<u64>,
    /// Layout word-major pré-transposto pronto para DMA/upload GPU (estilo FTW §4.2).
    gpu_word_major: Vec<u32>,
}

fn gen_ftw_bank(n_blocks: usize) -> Vec<FtwBlock> {
    let mut s = 0xBEEF_4040_0001u64;
    let w2 = WORDS * 2;
    let mut blocks = Vec::with_capacity(n_blocks);
    for _ in 0..n_blocks {
        let mut cpu_row = vec![0u64; BLOCK_ATOMS * WORDS];
        for w in &mut cpu_row {
            s = splitmix64(s);
            *w = s;
        }
        let src: &[u32] = bytemuck::cast_slice(&cpu_row);
        let mut gpu_word_major = vec![0u32; BLOCK_ATOMS * w2];
        for atom in 0..BLOCK_ATOMS {
            for k in 0..w2 {
                gpu_word_major[k * BLOCK_ATOMS + atom] = src[atom * w2 + k];
            }
        }
        blocks.push(FtwBlock {
            cpu_row,
            gpu_word_major,
        });
    }
    blocks
}

fn gen_queries(seed: u64) -> Vec<u64> {
    let mut s = seed;
    let mut q = vec![0u64; Q_BATCH * WORDS];
    for w in &mut q {
        s = splitmix64(s);
        *w = s;
    }
    q
}

fn cpu_scan_block(block: &[u64], queries: &[u64], q_batch: usize) -> Vec<(u32, usize)> {
    let mut best = vec![(u32::MAX, usize::MAX); q_batch];
    for atom in 0..BLOCK_ATOMS {
        let a_base = atom * WORDS;
        let a_slice = &block[a_base..a_base + WORDS];
        for qi in 0..q_batch {
            let q_base = qi * WORDS;
            let q_slice = &queries[q_base..q_base + WORDS];
            let mut d = 0u32;
            for k in 0..WORDS {
                d += (a_slice[k] ^ q_slice[k]).count_ones();
            }
            if d < best[qi].0 || (d == best[qi].0 && atom < best[qi].1) {
                best[qi] = (d, atom);
            }
        }
    }
    best
}

fn reduce_block_dists(dists: &[u32], q_batch: usize) -> Vec<(u32, usize)> {
    let mut best = vec![(u32::MAX, usize::MAX); q_batch];
    for qi in 0..q_batch {
        let row = &dists[qi * BLOCK_ATOMS..(qi + 1) * BLOCK_ATOMS];
        let mut bd = u32::MAX;
        let mut bi = usize::MAX;
        for (atom, &d) in row.iter().enumerate() {
            if d < bd || (d == bd && atom < bi) {
                bd = d;
                bi = atom;
            }
        }
        best[qi] = (bd, bi);
    }
    best
}

fn merge_best(acc: &mut [(u32, usize)], block_id: usize, local: &[(u32, usize)]) {
    let offset = block_id * BLOCK_ATOMS;
    for (a, &(d, idx)) in acc.iter_mut().zip(local) {
        let gid = offset + idx;
        if d < a.0 || (d == a.0 && gid < a.1) {
            *a = (d, gid);
        }
    }
}

/// Cache LRU elástico sobre UM ÚNICO `wgpu::Device` + **submissão fundida em lote**
/// (1 único `CommandEncoder` + 1 `queue.submit` + 1 `device.poll(Wait)` por turno).
struct FusedElasticGpuLru {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    _layout: wgpu::BindGroupLayout,
    _params: wgpu::Buffer,
    queries: wgpu::Buffer,
    /// Buffers de distância por passo dentro de um turno (`ROUTE_K` saídas em paralelo no mesmo submit).
    dists_per_op: Vec<wgpu::Buffer>,
    /// Único staging buffer contíguo para ler até `ROUTE_K` blocos num único `map_async`.
    stage_all: wgpu::Buffer,
    cap: usize,
    order: VecDeque<usize>,
    slots: Vec<(usize, wgpu::Buffer, Vec<wgpu::BindGroup>)>, // bind_group[op_idx]
    free_pool: Vec<(wgpu::Buffer, Vec<wgpu::BindGroup>)>,
    dists_buf: Vec<u32>,
}

impl FusedElasticGpuLru {
    fn new(max_cap: usize, initial_cap: usize) -> Result<Self, gpu::GpuOff> {
        let (device, queue, _adapter) = gpu::device()?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fused-lru-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let entries: Vec<wgpu::BindGroupLayoutEntry> = (0..4u32)
            .map(|b| wgpu::BindGroupLayoutEntry {
                binding: b,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: if b == 0 {
                        wgpu::BufferBindingType::Uniform
                    } else {
                        wgpu::BufferBindingType::Storage { read_only: b != 3 }
                    },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fused-lru-layout"),
            entries: &entries,
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fused-lru-pl"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fused-lru-pipe"),
            layout: Some(&pl),
            module: &module,
            entry_point: "main",
            compilation_options: Default::default(),
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fused-params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let q_bytes = (Q_BATCH * WORDS * 8) as u64;
        let d_bytes = (Q_BATCH * BLOCK_ATOMS * 4) as u64;
        let b_bytes = (BLOCK_ATOMS * WORDS * 8) as u64;

        let queries = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fused-queries"),
            size: q_bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut dists_per_op = Vec::with_capacity(ROUTE_K);
        for op in 0..ROUTE_K {
            dists_per_op.push(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("fused-dists-{op}")),
                size: d_bytes,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }));
        }
        let stage_all = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fused-stage-all"),
            size: d_bytes * ROUTE_K as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(
            &params,
            0,
            bytemuck::cast_slice(&[BLOCK_ATOMS as u32, WORDS as u32, Q_BATCH as u32, 0u32]),
        );

        let mut free_pool = Vec::with_capacity(max_cap);
        for _ in 0..max_cap {
            let bank = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fused-slot"),
                size: b_bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut bgs = Vec::with_capacity(ROUTE_K);
            for op in 0..ROUTE_K {
                bgs.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("fused-bg"),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: params.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: bank.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: queries.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: dists_per_op[op].as_entire_binding(),
                        },
                    ],
                }));
            }
            free_pool.push((bank, bgs));
        }

        Ok(Self {
            device,
            queue,
            pipeline,
            _layout: layout,
            _params: params,
            queries,
            dists_per_op,
            stage_all,
            cap: initial_cap.min(max_cap),
            order: VecDeque::with_capacity(max_cap),
            slots: Vec::with_capacity(max_cap),
            free_pool,
            dists_buf: vec![0u32; Q_BATCH * BLOCK_ATOMS * ROUTE_K],
        })
    }

    fn contains(&self, block_id: usize) -> bool {
        self.slots.iter().any(|(id, _, _)| *id == block_id)
    }

    fn touch(&mut self, block_id: usize) {
        if let Some(pos) = self.order.iter().position(|&id| id == block_id) {
            self.order.remove(pos);
        }
        self.order.push_back(block_id);
    }

    fn resize_budget(&mut self, new_cap: usize) -> f64 {
        let t0 = Instant::now();
        self.cap = new_cap;
        while self.slots.len() > self.cap {
            if let Some(victim) = self.order.pop_front() {
                if let Some(idx) = self.slots.iter().position(|(id, _, _)| *id == victim) {
                    let (_, buf, bgs) = self.slots.swap_remove(idx);
                    self.free_pool.push((buf, bgs));
                }
            } else {
                break;
            }
        }
        t0.elapsed().as_secs_f64() * 1000.0
    }

    /// Executa TODOS os `hits` + `fills` de um turno em **1 único `CommandEncoder` + 1 `submit` + 1 `poll`**.
    fn run_fused_turn(
        &mut self,
        hits: &[usize],
        fills: &[usize],
        bank: &[FtwBlock],
        queries: &[u64],
    ) -> Vec<(usize, Vec<(u32, usize)>)> {
        let total_ops = hits.len() + fills.len();
        if total_ops == 0 {
            return Vec::new();
        }
        self.queue
            .write_buffer(&self.queries, 0, bytemuck::cast_slice(queries));

        let mut op_blocks: Vec<usize> = Vec::with_capacity(total_ops);
        for &blk in hits {
            self.touch(blk);
            op_blocks.push(blk);
        }
        for &blk in fills {
            let (buf, bgs) = if self.slots.len() < self.cap {
                self.free_pool.pop().expect("pool slot")
            } else {
                // Evita despejar blocos que estão sendo usados neste mesmo turno!
                let pos = self
                    .order
                    .iter()
                    .position(|id| !hits.contains(id) && !fills.contains(id))
                    .unwrap_or(0);
                let victim = self.order.remove(pos).expect("lru victim");
                let idx = self
                    .slots
                    .iter()
                    .position(|(id, _, _)| *id == victim)
                    .unwrap();
                let (_, b, g) = self.slots.swap_remove(idx);
                (b, g)
            };
            // Upload direto FTW pré-transposto (ZERO transposição CPU no hot path!)
            self.queue
                .write_buffer(&buf, 0, bytemuck::cast_slice(&bank[blk].gpu_word_major));
            self.slots.push((blk, buf, bgs));
            self.order.push_back(blk);
            op_blocks.push(blk);
        }

        // Resolve índices atuais em `self.slots` SOMENTE após concluir todas as evicções (`swap_remove`).
        let op_slots: Vec<(usize, usize)> = op_blocks
            .iter()
            .map(|&blk| {
                let idx = self
                    .slots
                    .iter()
                    .position(|(id, _, _)| *id == blk)
                    .expect("block resident for fused turn");
                (blk, idx)
            })
            .collect();

        let d_bytes = (Q_BATCH * BLOCK_ATOMS * 4) as u64;
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("fused-turn-enc"),
            });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("fused-turn-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            for (op_i, &(_, slot_idx)) in op_slots.iter().enumerate() {
                pass.set_bind_group(0, &self.slots[slot_idx].2[op_i], &[]);
                pass.dispatch_workgroups((BLOCK_ATOMS as u32).div_ceil(WG_SIZE), 1, 1);
            }
        }
        for op_i in 0..total_ops {
            enc.copy_buffer_to_buffer(
                &self.dists_per_op[op_i],
                0,
                &self.stage_all,
                op_i as u64 * d_bytes,
                d_bytes,
            );
        }
        self.queue.submit(Some(enc.finish()));

        let read_bytes = total_ops as u64 * d_bytes;
        let slice = self.stage_all.slice(..read_bytes);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv().unwrap().unwrap();
        let elems = total_ops * Q_BATCH * BLOCK_ATOMS;
        {
            let view = slice.get_mapped_range();
            let vals: &[u32] = bytemuck::cast_slice(&view);
            self.dists_buf[..elems].copy_from_slice(vals);
        }
        self.stage_all.unmap();

        let stride = Q_BATCH * BLOCK_ATOMS;
        op_slots
            .iter()
            .enumerate()
            .map(|(op_i, &(blk, _))| {
                let seg = &self.dists_buf[op_i * stride..(op_i + 1) * stride];
                (blk, reduce_block_dists(seg, Q_BATCH))
            })
            .collect()
    }
}

fn gen_temporal_trace(steps: usize) -> Vec<Vec<usize>> {
    let mut s = 0x7ACE_2002u64;
    let mut trace = Vec::with_capacity(steps);
    let mut hot_center = 0usize;
    for step in 0..steps {
        if step > 0 && step % 12 == 0 {
            hot_center = (hot_center + 3) % N_BLOCKS;
        }
        let mut routed = Vec::with_capacity(ROUTE_K);
        while routed.len() < ROUTE_K {
            s = splitmix64(s);
            let blk = if (s % 100) < 88 {
                (hot_center + ((s >> 8) as usize % 12)) % N_BLOCKS
            } else {
                (s >> 8) as usize % N_BLOCKS
            };
            if !routed.contains(&blk) {
                routed.push(blk);
            }
        }
        trace.push(routed);
    }
    trace
}

fn gen_uniform_trace(steps: usize) -> Vec<Vec<usize>> {
    let mut s = 0xDEAD_9999u64;
    let mut trace = Vec::with_capacity(steps);
    for _ in 0..steps {
        let mut routed = Vec::with_capacity(ROUTE_K);
        while routed.len() < ROUTE_K {
            s = splitmix64(s);
            let blk = (s as usize) % N_BLOCKS;
            if !routed.contains(&blk) {
                routed.push(blk);
            }
        }
        trace.push(routed);
    }
    trace
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Mediana de uma amostra qualquer (0 se vazia).
fn median_n(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[s.len() / 2]
}

fn main() {
    let pressure_before = sample_host_pressure();
    let caps: HardwareCaps = gpu::caps();
    let off_status = gpu::status_with(true);
    let fallback_ok = !off_status.available && off_status.off == Some(gpu::GpuOff::Disabled);

    println!("=== TEMA 4 (v2): TAXONOMIA HARDWARE + GUARDA DE CARGA + LRU FUNDIDO + q* ===");
    println!(
        "HardwareCaps: adapter={:?} | vendor={} | topology={} | wgpu={} | cuda_capable={} | fallback_off={}",
        caps.adapter,
        caps.vendor.label(),
        caps.topology.label(),
        caps.wgpu_backend,
        caps.cuda_capable,
        fallback_ok
    );
    println!(
        "Host antes: RAM load={}% | livre={} MB / {} MB",
        pressure_before.mem_load_pct, pressure_before.avail_phys_mb, pressure_before.total_phys_mb
    );

    if caps.topology == GpuTopology::CpuOnly {
        let v = ProbeVerdict::HardwareIncompatible;
        println!("VEREDITO: {} (sem GPU ativa)", v.label());
        write_cpu_only_report(&caps, fallback_ok, v);
        return;
    }

    let bank = gen_ftw_bank(N_BLOCKS);
    let queries = gen_queries(0x5555_1234);
    let block_bytes = (BLOCK_ATOMS * WORDS * 8) as f64;

    // ---------------- Item 4.1: Micro-profiler FTW (sem transposição, com hit vs miss separados) ----------------
    let mut prof = FusedElasticGpuLru::new(ROUTE_K, ROUTE_K).expect("prof gpu");
    // Warmup
    let _ = prof.run_fused_turn(&[], &[0], &bank, &queries);
    let _ = prof.run_fused_turn(&[0], &[], &bank, &queries);

    const PROF_SAMPLES: usize = 15;
    const MEAS4_REPS: usize = 7;
    let mut bp_miss_samples = Vec::with_capacity(PROF_SAMPLES);
    let mut bgpu_hit_samples = Vec::with_capacity(PROF_SAMPLES);
    let mut bh_cpu_samples = Vec::with_capacity(PROF_SAMPLES);

    let t_prof = Instant::now();
    for r in 0..PROF_SAMPLES {
        let t0 = Instant::now();
        let _ = prof.run_fused_turn(&[], &[r + 1], &bank, &queries);
        let dt_miss = t0.elapsed().as_secs_f64();
        bp_miss_samples.push((block_bytes / dt_miss) / 1e9);

        let t_hit = Instant::now();
        let _ = prof.run_fused_turn(&[r + 1], &[], &bank, &queries);
        let dt_hit = t_hit.elapsed().as_secs_f64();
        bgpu_hit_samples.push((block_bytes / dt_hit) / 1e9);

        let t1 = Instant::now();
        let _ = std::hint::black_box(cpu_scan_block(&bank[r + 1].cpu_row, &queries, Q_BATCH));
        let dt_cpu = t1.elapsed().as_secs_f64();
        bh_cpu_samples.push((block_bytes / dt_cpu) / 1e9);
    }
    let profiler_ms = t_prof.elapsed().as_secs_f64() * 1000.0;

    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let median = |v: &[f64]| {
        let mut s = v.to_vec();
        s.sort_by(f64::total_cmp);
        s[s.len() / 2]
    };
    let cv = |v: &[f64]| {
        let m = mean(v);
        let var = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64;
        var.sqrt() / m.max(1e-9)
    };
    let b_p = mean(&bp_miss_samples);
    let b_p_med = median(&bp_miss_samples);
    let b_hit = mean(&bgpu_hit_samples);
    let b_h = mean(&bh_cpu_samples);
    let cv_p = cv(&bp_miss_samples);
    let cv_h = cv(&bh_cpu_samples);

    // PREVISÃO DE 4 BLOCOS.
    //
    // Legado (mantido para comparação com o histórico): 1 medição, sem warmup
    // do caminho de 4 blocos, e média de só as 5 primeiras amostras de B_P.
    // É a fonte da instabilidade registrada em docs/PROBES_TEMAS_0_6.md.
    let t_v = Instant::now();
    let _ = prof.run_fused_turn(&[], &[10, 11, 12, 13], &bank, &queries);
    let meas_4_ms_raw = t_v.elapsed().as_secs_f64() * 1000.0;
    let pred_4_ms_raw = (4.0 * block_bytes / (mean(&bp_miss_samples[..5]) * 1e9)) * 1000.0;
    let pred_err_raw = ((pred_4_ms_raw - meas_4_ms_raw).abs() / meas_4_ms_raw.max(1e-9)).min(1.0);

    // Estabilizado, MESMO limite de 15%: warmup do caminho de 4 blocos,
    // mediana de MEAS4_REPS medições e mediana de PROF_SAMPLES amostras de B_P.
    let _ = prof.run_fused_turn(&[], &[10, 11, 12, 13], &bank, &queries);
    let mut meas4_samples = Vec::with_capacity(MEAS4_REPS);
    for _ in 0..MEAS4_REPS {
        let t = Instant::now();
        let _ = prof.run_fused_turn(&[], &[10, 11, 12, 13], &bank, &queries);
        meas4_samples.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let meas_4_ms = median(&meas4_samples);
    let pred_4_ms = (4.0 * block_bytes / (b_p_med * 1e9)) * 1000.0;
    let pred_err = ((pred_4_ms - meas_4_ms).abs() / meas_4_ms.max(1e-9)).min(1.0);

    // Curva de custo por número de blocos: mede a amortização do submit.
    // Se t(k) ≈ a + b·k com a > 0, prever t(4) = 4·t(1) superestima por
    // construção — o "erro de previsão" do item 4.1 mede esse viés.
    let mut cost_curve: Vec<(usize, f64)> = Vec::new();
    for k in [1usize, 2, 4, 8] {
        let ids: Vec<usize> = (10..10 + k).collect();
        let _ = prof.run_fused_turn(&[], &ids, &bank, &queries);
        let mut samples = Vec::with_capacity(5);
        for _ in 0..5 {
            let t = Instant::now();
            let _ = prof.run_fused_turn(&[], &ids, &bank, &queries);
            samples.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        cost_curve.push((k, median(&samples)));
    }
    // Ajuste afim por mínimos quadrados em k.
    let n = cost_curve.len() as f64;
    let sx: f64 = cost_curve.iter().map(|(k, _)| *k as f64).sum();
    let sy: f64 = cost_curve.iter().map(|(_, t)| *t).sum();
    let sxx: f64 = cost_curve
        .iter()
        .map(|(k, _)| (*k as f64) * (*k as f64))
        .sum();
    let sxy: f64 = cost_curve.iter().map(|(k, t)| (*k as f64) * t).sum();
    let slope = (n * sxy - sx * sy) / (n * sxx - sx * sx).max(1e-12);
    let intercept = (sy - slope * sx) / n;
    println!(
        "Custo por blocos: {} | ajuste t(k)={:.4}+{:.4}k ms | t(1)={:.4} 4*t(1)={:.4} t(4)={:.4}",
        cost_curve
            .iter()
            .map(|(k, t)| format!("k={k}:{t:.4}"))
            .collect::<Vec<_>>()
            .join(" "),
        intercept,
        slope,
        cost_curve[0].1,
        4.0 * cost_curve[0].1,
        cost_curve[2].1
    );
    // Estimador corrigido: ajusta o afim SEM o k=4 e prevê o k=4 (held-out).
    let fp: Vec<(f64, f64)> = cost_curve
        .iter()
        .filter(|(k, _)| *k != 4)
        .map(|(k, t)| (*k as f64, *t))
        .collect();
    let (fp_n, fp_sx, fp_sy, fp_sxx, fp_sxy) = fp.iter().fold(
        (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64),
        |(n, sx, sy, sxx, sxy), (k, t)| (n + 1.0, sx + k, sy + t, sxx + k * k, sxy + k * t),
    );
    let fp_slope = (fp_n * fp_sxy - fp_sx * fp_sy) / (fp_n * fp_sxx - fp_sx * fp_sx).max(1e-12);
    let fp_intercept = (fp_sy - fp_slope * fp_sx) / fp_n;
    let t4 = cost_curve[2].1;
    let pred4_affine = fp_intercept + fp_slope * 4.0;
    let pred_err_affine = ((pred4_affine - t4).abs() / t4.max(1e-9)).min(1.0);
    println!(
        "Previsao afim held-out: pred(4)={pred4_affine:.4} ms vs t(4)={t4:.4} ms => erro {:.1}%",
        pred_err_affine * 100.0
    );

    let q_ratio_balanced = b_p / (b_p + b_h).max(1e-9);
    println!(
        "Profiler FTW ({:.1} ms): B_gpu_hit={:.2} GB/s | B_P(miss)={:.2} GB/s (CV={:.1}%) | B_H(cpu)={:.2} GB/s (CV={:.1}%) | pred_4_err={:.1}% (legado {:.1}%) | q_ratio={:.3}",
        profiler_ms, b_hit, b_p, cv_p * 100.0, b_h, cv_h * 100.0, pred_err * 100.0, pred_err_raw * 100.0, q_ratio_balanced
    );
    drop(prof);

    // ---------------- Item 4.2: RUNS repetições (mediana) de 4 políticas sobre 40 turnos (Q_BATCH=16) ----------------
    const RUNS: usize = 5;
    let trace = gen_temporal_trace(40);
    let cap_25 = (N_BLOCKS as f64 * 0.25).round() as usize; // 16 slots = 16 MiB

    let mut cpu_runs = [0.0; RUNS];
    let mut str_runs = [0.0; RUNS];
    let mut lru_runs = [0.0; RUNS];
    let mut hyb_runs = [0.0; RUNS];
    let mut cpu_p99 = [0.0; RUNS];
    let mut str_p99 = [0.0; RUNS];
    let mut lru_p99 = [0.0; RUNS];
    let mut hyb_p99 = [0.0; RUNS];
    let mut determinism_ok = true;
    let mut resize_ms = 0.0;
    let mut unif_slowdown_vs_cpu = 0.0;
    let mut last_lru_miss_rate = 0.0;
    let mut last_hyb_miss_rate = 0.0;

    for run_i in 0..RUNS {
        // 1) CPU-only
        let mut cpu_times = Vec::with_capacity(trace.len());
        let mut cpu_truth = Vec::with_capacity(trace.len());
        for routed in &trace {
            let t0 = Instant::now();
            let mut best = vec![(u32::MAX, usize::MAX); Q_BATCH];
            for &blk in routed {
                let loc = cpu_scan_block(&bank[blk].cpu_row, &queries, Q_BATCH);
                merge_best(&mut best, blk, &loc);
            }
            cpu_times.push(t0.elapsed().as_secs_f64() * 1000.0);
            cpu_truth.push(best);
        }
        cpu_runs[run_i] = cpu_times.iter().sum();
        cpu_times.sort_by(|a, b| a.total_cmp(b));
        cpu_p99[run_i] = percentile(&cpu_times, 0.99);

        // 2) GPU streaming fundido (sem reuso entre turnos — 1 submit por turno)
        let mut stream = FusedElasticGpuLru::new(ROUTE_K, ROUTE_K).unwrap();
        let mut str_times = Vec::with_capacity(trace.len());
        for routed in &trace {
            let t0 = Instant::now();
            let partials = stream.run_fused_turn(&[], routed, &bank, &queries);
            let mut best = vec![(u32::MAX, usize::MAX); Q_BATCH];
            for (blk, loc) in &partials {
                merge_best(&mut best, *blk, loc);
            }
            str_times.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        str_runs[run_i] = str_times.iter().sum();
        str_times.sort_by(|a, b| a.total_cmp(b));
        str_p99[run_i] = percentile(&str_times, 0.99);
        drop(stream);

        // 3) GPU LRU-only fundido (todos os misses sobem na GPU no mesmo submit)
        let mut lru = FusedElasticGpuLru::new(cap_25, cap_25).unwrap();
        let mut lru_times = Vec::with_capacity(trace.len());
        let mut lru_misses = 0usize;
        let mut total_reads = 0usize;
        for routed in &trace {
            let t0 = Instant::now();
            let mut hits = Vec::new();
            let mut misses = Vec::new();
            for &blk in routed {
                total_reads += 1;
                if lru.contains(blk) {
                    hits.push(blk);
                } else {
                    misses.push(blk);
                }
            }
            lru_misses += misses.len();
            let partials = lru.run_fused_turn(&hits, &misses, &bank, &queries);
            let mut best = vec![(u32::MAX, usize::MAX); Q_BATCH];
            for (blk, loc) in &partials {
                merge_best(&mut best, *blk, loc);
            }
            lru_times.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        lru_runs[run_i] = lru_times.iter().sum();
        lru_times.sort_by(|a, b| a.total_cmp(b));
        lru_p99[run_i] = percentile(&lru_times, 0.99);
        last_lru_miss_rate = lru_misses as f64 / total_reads as f64;
        drop(lru);

        // 4) Hybrid LRU fundido + split concorrente q*
        let mut hybrid = FusedElasticGpuLru::new(cap_25, cap_25).unwrap();
        let mut hyb_times = Vec::with_capacity(trace.len());
        let mut hyb_misses = 0usize;
        for (step_idx, routed) in trace.iter().enumerate() {
            let t0 = Instant::now();
            let mut hits = Vec::new();
            let mut misses = Vec::new();
            for &blk in routed {
                if hybrid.contains(blk) {
                    hits.push(blk);
                } else {
                    misses.push(blk);
                }
            }
            hyb_misses += misses.len();
            let m = misses.len();
            let q = if m == 0 {
                0
            } else {
                ((m as f64 * q_ratio_balanced).round() as usize).clamp(1, m)
            };
            let gpu_fills = &misses[..q];
            let cpu_misses = &misses[q..];

            let (cpu_partials, gpu_partials) = std::thread::scope(|s| {
                let h = s.spawn(|| {
                    cpu_misses
                        .iter()
                        .map(|&blk| (blk, cpu_scan_block(&bank[blk].cpu_row, &queries, Q_BATCH)))
                        .collect::<Vec<_>>()
                });
                let g = hybrid.run_fused_turn(&hits, gpu_fills, &bank, &queries);
                (h.join().unwrap(), g)
            });

            let mut best = vec![(u32::MAX, usize::MAX); Q_BATCH];
            for (blk, loc) in &gpu_partials {
                merge_best(&mut best, *blk, loc);
            }
            for (blk, loc) in &cpu_partials {
                merge_best(&mut best, *blk, loc);
            }
            hyb_times.push(t0.elapsed().as_secs_f64() * 1000.0);
            if best != cpu_truth[step_idx] {
                determinism_ok = false;
            }
        }
        hyb_runs[run_i] = hyb_times.iter().sum();
        hyb_times.sort_by(|a, b| a.total_cmp(b));
        hyb_p99[run_i] = percentile(&hyb_times, 0.99);
        last_hyb_miss_rate = hyb_misses as f64 / total_reads as f64;

        if run_i == RUNS - 1 {
            // Reconfiguração elástica + G7 uniforme na última rodada
            let cap_10 = (N_BLOCKS as f64 * 0.10).round().max(2.0) as usize;
            resize_ms = hybrid.resize_budget(cap_10);

            let unif_trace = gen_uniform_trace(20);
            let t_uc = Instant::now();
            for routed in &unif_trace {
                let mut best = vec![(u32::MAX, usize::MAX); Q_BATCH];
                for &blk in routed {
                    let loc = cpu_scan_block(&bank[blk].cpu_row, &queries, Q_BATCH);
                    merge_best(&mut best, blk, &loc);
                }
                std::hint::black_box(best);
            }
            let unif_cpu_ms = t_uc.elapsed().as_secs_f64() * 1000.0;

            let t_uh = Instant::now();
            for routed in &unif_trace {
                let mut hits = Vec::new();
                let mut misses = Vec::new();
                for &blk in routed {
                    if hybrid.contains(blk) {
                        hits.push(blk);
                    } else {
                        misses.push(blk);
                    }
                }
                let m = misses.len();
                let q = if m == 0 {
                    0
                } else {
                    ((m as f64 * q_ratio_balanced).round() as usize).clamp(1, m)
                };
                let (gf, cm) = (&misses[..q], &misses[q..]);
                let (cp, gp) = std::thread::scope(|s| {
                    let h = s.spawn(|| {
                        cm.iter()
                            .map(|&b| (b, cpu_scan_block(&bank[b].cpu_row, &queries, Q_BATCH)))
                            .collect::<Vec<_>>()
                    });
                    let g = hybrid.run_fused_turn(&hits, gf, &bank, &queries);
                    (h.join().unwrap(), g)
                });
                let mut best = vec![(u32::MAX, usize::MAX); Q_BATCH];
                for (b, loc) in &gp {
                    merge_best(&mut best, *b, loc);
                }
                for (b, loc) in &cp {
                    merge_best(&mut best, *b, loc);
                }
                std::hint::black_box(best);
            }
            let unif_hyb_ms = t_uh.elapsed().as_secs_f64() * 1000.0;
            unif_slowdown_vs_cpu = (unif_hyb_ms / unif_cpu_ms.max(1e-9)) - 1.0;
        }
    }

    let pressure_after = sample_host_pressure();
    let cpu_med = median_n(&cpu_runs);
    let str_med = median_n(&str_runs);
    let lru_med = median_n(&lru_runs);
    let hyb_med = median_n(&hyb_runs);
    // p99 por mediana das rodadas (antes era só a última rodada).
    let cpu_p99_last = median_n(&cpu_p99);
    let str_p99_last = median_n(&str_p99);
    let lru_p99_last = median_n(&lru_p99);
    let hyb_p99_last = median_n(&hyb_p99);
    println!(
        "p99 por rodada ({RUNS}x): stream={:?} hybrid={:?}",
        str_p99
            .iter()
            .map(|v| format!("{v:.2}"))
            .collect::<Vec<_>>(),
        hyb_p99
            .iter()
            .map(|v| format!("{v:.2}"))
            .collect::<Vec<_>>()
    );
    let best_baseline = cpu_med.min(str_med);
    let speedup_vs_best_baseline = best_baseline / hyb_med.max(1e-9);
    let speedup_vs_gpu_stream = str_med / hyb_med.max(1e-9);

    // Guarda explícito de pressão do equipamento:
    // Se RAM estiver >= 85% ocupada OU < 1024 MB livre OU CV > 25%, sinaliza contaminação de carga.
    let host_overloaded = pressure_before.mem_load_pct >= 85
        || pressure_after.mem_load_pct >= 85
        || pressure_before.avail_phys_mb < 1024
        || pressure_after.avail_phys_mb < 1024
        || cv_p > 0.25
        || cv_h > 0.25;

    // Decisão 2026-12-18 (dono): o critério do 4.1 usa o estimador AFIM
    // held-out com o MESMO limite de 15%. O legado e a mediana ficam no
    // relatório como diagnóstico, não como veredito.
    let item41_go = profiler_ms <= 200.0 && pred_err_affine <= 0.15 && fallback_ok;
    let item42_go = speedup_vs_best_baseline >= 1.35
        && hyb_p99_last < str_p99_last
        && resize_ms < 50.0
        && unif_slowdown_vs_cpu <= 0.05
        && determinism_ok;

    let verdict = if item41_go && item42_go {
        ProbeVerdict::GoLocal
    } else if host_overloaded {
        ProbeVerdict::HostOverloadedRetry
    } else {
        ProbeVerdict::NoGo
    };

    println!("--- Resultados (mediana de {RUNS}x40 turnos, Q_BATCH=16, FTW pre-transposto, submit fundido) ---");
    println!(
        "1) CPU-only:          mediana={:.1} ms | p99={:.2} ms",
        cpu_med, cpu_p99_last
    );
    println!(
        "2) GPU streaming:     mediana={:.1} ms | p99={:.2} ms",
        str_med, str_p99_last
    );
    println!(
        "3) GPU LRU fundido:   mediana={:.1} ms | p99={:.2} ms | miss={:.1}%",
        lru_med,
        lru_p99_last,
        last_lru_miss_rate * 100.0
    );
    println!(
        "4) Hybrid LRU+q*:     mediana={:.1} ms | p99={:.2} ms | miss={:.1}%",
        hyb_med,
        hyb_p99_last,
        last_hyb_miss_rate * 100.0
    );
    println!(
        "Speedup vs melhor baseline: {:.2}x | vs GPU stream: {:.2}x | Resize: {:.3} ms | G7 unif vs CPU: {:+.1}% | Determ={}",
        speedup_vs_best_baseline, speedup_vs_gpu_stream, resize_ms, unif_slowdown_vs_cpu * 100.0, determinism_ok
    );
    println!(
        "Host depois: RAM load={}% | livre={} MB | host_overloaded={}",
        pressure_after.mem_load_pct, pressure_after.avail_phys_mb, host_overloaded
    );
    println!(
        "VEREDITO TEMA 4 (v2): {} (Item4.1={}, Item4.2={}) | hw_class={} | escopo=host local; GO final = matriz (tools/gpu_hw_matrix.py)",
        verdict.label(), item41_go, item42_go, caps.hw_class()
    );

    let out_dir = Path::new("target/probes/tema4_gpu_qstar");
    fs::create_dir_all(out_dir).expect("mkdir tema4");
    let json = format!(
        r#"{{
  "tema": "Tema 4 (v2) — Taxonomia Hardware + Guarda de Carga + LRU Fundido + Split q*",
  "hw_class": "{}",
  "scope": "single_host",
  "final_go": false,
  "hardware_caps": {{
    "adapter": "{}",
    "vendor": "{}",
    "topology": "{}",
    "wgpu_backend": "{}",
    "cuda_capable": {},
    "is_uma_shared_bus": {}
  }},
  "host_pressure": {{
    "before_mem_load_pct": {},
    "before_avail_phys_mb": {},
    "after_mem_load_pct": {},
    "after_avail_phys_mb": {},
    "total_phys_mb": {},
    "host_overloaded": {}
  }},
  "item_4_1": {{
    "profiler_ms": {:.2},
    "b_gpu_hit_gbps": {:.4},
    "b_p_miss_gbps": {:.4},
    "b_h_cpu_gbps": {:.4},
    "cv_p": {:.4},
    "cv_h": {:.4},
    "pred_err_4blocks": {:.4},
    "pred_err_4blocks_legacy": {:.4},
    "pred_err_4blocks_affine": {:.4},
    "q_ratio_balanced": {:.4},
    "fallback_force_off_ok": {},
    "go": {}
  }},
  "item_4_2": {{
    "q_batch": {},
    "n_atoms": {},
    "n_blocks": {},
    "cpu_only_median_ms": {:.2},
    "gpu_streaming_median_ms": {:.2},
    "gpu_lru_fused_median_ms": {:.2},
    "hybrid_qstar_fused_median_ms": {:.2},
    "cpu_p99_ms": {:.2},
    "gpu_streaming_p99_ms": {:.2},
    "gpu_lru_p99_ms": {:.2},
    "hybrid_qstar_p99_ms": {:.2},
    "speedup_vs_best_baseline": {:.4},
    "speedup_vs_gpu_stream": {:.4},
    "lru_miss_rate": {:.4},
    "hybrid_miss_rate": {:.4},
    "elastic_resize_ms": {:.4},
    "g7_uniform_slowdown_vs_cpu": {:.4},
    "determinism_exact_topk": {},
    "go": {}
  }},
  "verdict": "{}"
}}
"#,
        caps.hw_class(),
        caps.adapter.as_deref().unwrap_or(""),
        caps.vendor.label(),
        caps.topology.label(),
        caps.wgpu_backend,
        caps.cuda_capable,
        caps.is_uma_shared_bus(),
        pressure_before.mem_load_pct,
        pressure_before.avail_phys_mb,
        pressure_after.mem_load_pct,
        pressure_after.avail_phys_mb,
        pressure_before.total_phys_mb,
        host_overloaded,
        profiler_ms,
        b_hit,
        b_p,
        b_h,
        cv_p,
        cv_h,
        pred_err,
        pred_err_raw,
        pred_err_affine,
        q_ratio_balanced,
        fallback_ok,
        item41_go,
        Q_BATCH,
        N_BLOCKS * BLOCK_ATOMS,
        N_BLOCKS,
        cpu_med,
        str_med,
        lru_med,
        hyb_med,
        cpu_p99_last,
        str_p99_last,
        lru_p99_last,
        hyb_p99_last,
        speedup_vs_best_baseline,
        speedup_vs_gpu_stream,
        last_lru_miss_rate,
        last_hyb_miss_rate,
        resize_ms,
        unif_slowdown_vs_cpu,
        determinism_ok,
        item42_go,
        verdict.label()
    );
    fs::write(out_dir.join(report_file_name(&caps)), json).expect("write tema4 v2 report");
}

/// Nome do relatório por classe de hardware (`report_<hw_class>.json`), consumido pela matriz.
fn report_file_name(caps: &HardwareCaps) -> String {
    format!("report_{}.json", caps.hw_class())
}

/// Relatório do caminho CPU-only: sem GPU ativa, o veredito correto é `HARDWARE_INCOMPATIBLE`
/// (não é NO-GO algorítmico). Gravado para que a matriz registre a classe `cpu_only`.
fn write_cpu_only_report(caps: &HardwareCaps, fallback_ok: bool, verdict: ProbeVerdict) {
    let out_dir = Path::new("target/probes/tema4_gpu_qstar");
    fs::create_dir_all(out_dir).expect("mkdir tema4");
    let json = format!(
        r#"{{
  "tema": "Tema 4 (v2) — Taxonomia Hardware + Guarda de Carga + LRU Fundido + Split q*",
  "hw_class": "{}",
  "scope": "single_host",
  "final_go": false,
  "hardware_caps": {{
    "adapter": "{}",
    "vendor": "{}",
    "topology": "{}",
    "wgpu_backend": "{}",
    "cuda_capable": {}
  }},
  "fallback_force_off_ok": {},
  "verdict": "{}"
}}
"#,
        caps.hw_class(),
        caps.adapter.as_deref().unwrap_or(""),
        caps.vendor.label(),
        caps.topology.label(),
        caps.wgpu_backend,
        caps.cuda_capable,
        fallback_ok,
        verdict.label()
    );
    fs::write(out_dir.join(report_file_name(caps)), json).expect("write tema4 cpu-only report");
}
