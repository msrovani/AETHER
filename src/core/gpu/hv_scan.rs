//! Varredura Hamming exata na GPU (feature `gpu`) — **T2**, nunca o T0.
//!
//! Banco residente transposto para *word-major* (leitura coalescida: threads
//! vizinhas leem palavras vizinhas do mesmo `k`). Cada thread trata um átomo e
//! acumula até [`HV_Q_MAX`] consultas em registradores: a palavra do banco é
//! lida **uma vez** por passe, amortizando a banda entre as consultas.
//!
//! A seleção top-k fica na CPU (determinística, desempate por chave). Sem
//! adapter, devolve [`HvScanError::Off`] e o chamador usa o caminho CPU.
//!
//! Spec e gate: `docs/GPU_HV_GATE.md`; probe de correção:
//! `tools/gpu_hv_probe.py`.

use crate::core::gpu::{self, GpuOff};

const SHADER: &str = include_str!("hv_scan.wgsl");
const WG_SIZE: u32 = 256;
/// Lote máximo do kernel (tamanho do array de acumuladores no WGSL).
pub const HV_Q_MAX: usize = 16;

const STORAGE_IN: wgpu::BufferUsages =
    wgpu::BufferUsages::STORAGE.union(wgpu::BufferUsages::COPY_DST);
const STORAGE_RW: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE
    .union(wgpu::BufferUsages::COPY_DST)
    .union(wgpu::BufferUsages::COPY_SRC);
const STAGING: wgpu::BufferUsages =
    wgpu::BufferUsages::MAP_READ.union(wgpu::BufferUsages::COPY_DST);

/// Erro da varredura GPU.
#[derive(Debug)]
pub enum HvScanError {
    /// GPU indisponível (feature desligada, sem adapter ou sem device).
    Off(GpuOff),
    /// Formas inconsistentes ou banco não carregado.
    InvalidShape,
}

impl From<GpuOff> for HvScanError {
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

/// Sessão reutilizável: compila o shader uma vez e mantém o banco residente.
pub struct HvScan {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter: String,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    bank: wgpu::Buffer,
    queries: wgpu::Buffer,
    dists: wgpu::Buffer,
    stage: wgpu::Buffer,
    bind: Option<wgpu::BindGroup>,
    n_atoms: usize,
    words: usize,
    q_batch: usize,
    bank_ready: bool,
}

impl HvScan {
    /// Abre a sessão (paga a compilação do shader uma vez).
    pub fn new() -> Result<Self, HvScanError> {
        let (device, queue, adapter) = gpu::device()?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hv-scan-shader"),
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
            label: Some("hv-scan-layout"),
            entries: &entries,
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hv-scan-pl"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("hv-scan-pipe"),
            layout: Some(&pl),
            module: &module,
            entry_point: "main",
            compilation_options: Default::default(),
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hv-scan-params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bank = storage(&device, "hv-scan-bank", 4, false);
        let queries = storage(&device, "hv-scan-queries", 4, false);
        let dists = storage(&device, "hv-scan-dists", 4, true);
        let stage = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hv-scan-stage"),
            size: 4,
            usage: STAGING,
            mapped_at_creation: false,
        });
        let mut s = Self {
            device,
            queue,
            adapter,
            pipeline,
            layout,
            params,
            bank,
            queries,
            dists,
            stage,
            bind: None,
            n_atoms: 0,
            words: 0,
            q_batch: 0,
            bank_ready: false,
        };
        s.resize(1, 1, 1)?;
        Ok(s)
    }

    /// Nome do adapter em uso (telemetria).
    pub fn adapter(&self) -> &str {
        &self.adapter
    }

    /// Átomos do banco residente.
    pub fn atoms(&self) -> usize {
        self.n_atoms
    }

    /// (Re)dimensiona buffers; preserva o banco se as dimensões dele não mudaram.
    fn resize(&mut self, n_atoms: usize, words: usize, q_batch: usize) -> Result<(), HvScanError> {
        if n_atoms == 0 || words == 0 || q_batch == 0 || q_batch > HV_Q_MAX {
            return Err(HvScanError::InvalidShape);
        }
        let bank_changed = self.n_atoms != n_atoms || self.words != words;
        let q_changed = bank_changed || self.q_batch != q_batch;
        if bank_changed {
            let bytes = (n_atoms as u64) * (words as u64) * 2 * 4;
            self.bank = storage(&self.device, "hv-scan-bank", bytes, false);
            self.n_atoms = n_atoms;
            self.words = words;
            self.bank_ready = false;
        }
        if q_changed {
            let q_bytes = (q_batch as u64) * (words as u64) * 2 * 4;
            let d_bytes = (q_batch as u64) * (n_atoms as u64) * 4;
            self.queries = storage(&self.device, "hv-scan-queries", q_bytes, false);
            self.dists = storage(&self.device, "hv-scan-dists", d_bytes, true);
            self.stage = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("hv-scan-stage"),
                size: d_bytes.max(4),
                usage: STAGING,
                mapped_at_creation: false,
            });
            self.q_batch = q_batch;
        }
        if bank_changed || q_changed {
            self.bind = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hv-scan-bind"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.params.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.bank.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.queries.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self.dists.as_entire_binding(),
                    },
                ],
            }));
        }
        Ok(())
    }

    /// Sobe o banco (transposto para word-major). Idempotente por dimensão.
    pub fn upload_bank(
        &mut self,
        bank: &[u64],
        n_atoms: usize,
        words: usize,
    ) -> Result<(), HvScanError> {
        if n_atoms == 0 || words == 0 || bank.len() < n_atoms * words {
            return Err(HvScanError::InvalidShape);
        }
        self.resize(n_atoms, words, self.q_batch.max(1))?;
        let w2 = words * 2;
        let src: &[u32] = bytemuck::cast_slice(&bank[..n_atoms * words]);
        let mut dst = vec![0u32; n_atoms * w2];
        for atom in 0..n_atoms {
            for k in 0..w2 {
                dst[k * n_atoms + atom] = src[atom * w2 + k];
            }
        }
        self.queue
            .write_buffer(&self.bank, 0, bytemuck::cast_slice(&dst));
        self.bank_ready = true;
        Ok(())
    }

    /// Distâncias Hamming `[q_batch, n_atoms]` para `queries` `[q_batch, words]`.
    pub fn scan_into(
        &mut self,
        queries: &[u64],
        q_batch: usize,
        out: &mut [u32],
    ) -> Result<(), HvScanError> {
        if !self.bank_ready {
            return Err(HvScanError::InvalidShape);
        }
        let (n, words) = (self.n_atoms, self.words);
        if q_batch == 0 || q_batch > HV_Q_MAX || queries.len() < q_batch * words {
            return Err(HvScanError::InvalidShape);
        }
        if out.len() < q_batch * n {
            return Err(HvScanError::InvalidShape);
        }
        self.resize(n, words, q_batch)?;
        self.queue.write_buffer(
            &self.queries,
            0,
            bytemuck::cast_slice(&queries[..q_batch * words]),
        );
        self.queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[n as u32, words as u32, q_batch as u32, 0u32]),
        );

        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("hv-scan-enc"),
            });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("hv-scan-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, self.bind.as_ref().ok_or(HvScanError::InvalidShape)?, &[]);
            pass.dispatch_workgroups((n as u32).div_ceil(WG_SIZE), 1, 1);
        }
        let bytes = (q_batch * n * 4) as u64;
        enc.copy_buffer_to_buffer(&self.dists, 0, &self.stage, 0, bytes);
        self.queue.submit(Some(enc.finish()));

        let slice = self.stage.slice(..bytes);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|_| HvScanError::Off(GpuOff::NoDevice))?
            .map_err(|_| HvScanError::Off(GpuOff::NoDevice))?;
        {
            let view = slice.get_mapped_range();
            let vals: &[u32] = bytemuck::cast_slice(&view);
            out[..q_batch * n].copy_from_slice(&vals[..q_batch * n]);
        }
        self.stage.unmap();
        Ok(())
    }
}

impl std::fmt::Debug for HvScan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HvScan")
            .field("adapter", &self.adapter)
            .field("n_atoms", &self.n_atoms)
            .field("words", &self.words)
            .field("q_batch", &self.q_batch)
            .field("bank_ready", &self.bank_ready)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn popcount_words(a: &[u64], b: &[u64]) -> u32 {
        a.iter().zip(b).map(|(x, y)| (x ^ y).count_ones()).sum()
    }

    #[test]
    fn hamming_gpu_igual_ao_cpu() {
        let mut scan = match HvScan::new() {
            Ok(s) => s,
            Err(_) => return, // sem GPU: o gate de CPU cobre o resto
        };
        let n = 257usize;
        let words = 160usize;
        let mut x = 0x1234_5678_9ABC_DEF0u64;
        let mut bank = Vec::with_capacity(n * words);
        for _ in 0..n * words {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            bank.push(x);
        }
        scan.upload_bank(&bank, n, words).expect("upload");
        let q = 4usize;
        let mut queries = Vec::with_capacity(q * words);
        for qi in 0..q {
            for k in 0..words {
                queries.push(bank[qi * words + k] ^ ((qi as u64) << (k % 64)));
            }
        }
        let mut out = vec![0u32; q * n];
        scan.scan_into(&queries, q, &mut out).expect("scan");
        let mut out2 = vec![0u32; q * n];
        scan.scan_into(&queries, q, &mut out2).expect("scan 2");
        assert_eq!(out, out2, "varredura não determinística");
        for qi in 0..q {
            let qw = &queries[qi * words..(qi + 1) * words];
            for atom in 0..n {
                let aw = &bank[atom * words..(atom + 1) * words];
                assert_eq!(
                    out[qi * n + atom],
                    popcount_words(qw, aw),
                    "qi={qi} atom={atom}"
                );
            }
        }
    }

    /// Bench do banco real de 100k (roda só com `--ignored`).
    #[test]
    #[ignore = "bench: --features gpu --lib gpu::hv_scan -- --ignored --nocapture"]
    fn bench_100k_se_o_banco_existir() {
        let bank_path = std::path::Path::new("target/b2_100k/hv/bank.bin");
        let idx_path = std::path::Path::new("target/b2_100k/hv/bank.idx");
        if !bank_path.exists() {
            return;
        }
        let bank = crate::core::hv::HvBank::load(bank_path, idx_path).expect("bank");
        let mut scan = match HvScan::new() {
            Ok(s) => s,
            Err(_) => return,
        };
        scan.upload_bank(&bank.bits, bank.count(), bank.words)
            .expect("upload");
        let q = 16usize;
        let queries: Vec<u64> = bank.bits[..q * bank.words].to_vec();
        let mut out = vec![0u32; q * bank.count()];
        scan.scan_into(&queries, q, &mut out).expect("warm");
        let reps = 10;
        let t = std::time::Instant::now();
        for _ in 0..reps {
            scan.scan_into(&queries, q, &mut out).expect("scan");
        }
        let us = t.elapsed().as_secs_f64() * 1e6 / reps as f64;
        println!(
            "100k q={q}: {us:.1} us/lote = {:.3} us/consulta (adapter {})",
            us / q as f64,
            scan.adapter()
        );
    }

    /// Bench de 1M átomos sintéticos (latência não depende do conteúdo).
    #[test]
    #[ignore = "bench: --features gpu --lib gpu::hv_scan -- --ignored --nocapture"]
    fn bench_1m_sintetico() {
        let n = 1_000_000usize;
        let words = 160usize;
        let mut scan = match HvScan::new() {
            Ok(s) => s,
            Err(_) => return,
        };
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut bank = Vec::with_capacity(n * words);
        for _ in 0..n * words {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            bank.push(x);
        }
        scan.upload_bank(&bank, n, words).expect("upload 1M");
        let q = 16usize;
        let queries: Vec<u64> = bank[..q * words].to_vec();
        let mut out = vec![0u32; q * n];
        scan.scan_into(&queries, q, &mut out).expect("warm");
        let reps = 3;
        let t = std::time::Instant::now();
        for _ in 0..reps {
            scan.scan_into(&queries, q, &mut out).expect("scan");
        }
        let us = t.elapsed().as_secs_f64() * 1e6 / reps as f64;
        let per_query = us / q as f64;
        println!("1M q={q}: {us:.1} us/lote = {per_query:.3} us/consulta");

        // HV-4: CPU exata (1 thread, 1 consulta) no mesmo banco.
        let q0 = &queries[..words];
        let t_cpu = std::time::Instant::now();
        let mut best = u32::MAX;
        for atom in 0..n {
            let d: u32 = q0
                .iter()
                .zip(&bank[atom * words..(atom + 1) * words])
                .map(|(a, b)| (a ^ b).count_ones())
                .sum();
            best = best.min(d);
        }
        let cpu_us = t_cpu.elapsed().as_secs_f64() * 1e6;
        println!(
            "CPU 1 consulta em 1M: {cpu_us:.0} us (min={best}) -> speedup {:.1}x",
            cpu_us / per_query
        );
    }
}
