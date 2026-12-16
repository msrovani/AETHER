//! Kernel WGSL de Langevin paralelo (I4.1, lado A) — **T2**, nunca o T0.
//!
//! Um workgroup por partícula, uma thread por spin. A dinâmica é a mesma do
//! oráculo CPU (`quasi_qi::batch`), mas com RNG contra-campos (`hash32`) para
//! ser reproduzível na GPU. A referência [`cpu_reference`] implementa
//! exatamente o mesmo algoritmo em Rust, e o teste compara os dois dentro da
//! tolerância declarada.
//!
//! Sem adaptador, [`LangevinGpu::new`] devolve [`LangevinError::Off`] e o
//! chamador usa o caminho CPU.

use crate::core::gpu::{self, GpuOff};

const SHADER: &str = include_str!("langevin.wgsl");
const MAX_N: usize = 64;
const MAX_PARTICLES: usize = 64;

const STORAGE_IN: wgpu::BufferUsages =
    wgpu::BufferUsages::STORAGE.union(wgpu::BufferUsages::COPY_DST);
const STORAGE_RW: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE
    .union(wgpu::BufferUsages::COPY_DST)
    .union(wgpu::BufferUsages::COPY_SRC);
const STAGING: wgpu::BufferUsages =
    wgpu::BufferUsages::MAP_READ.union(wgpu::BufferUsages::COPY_DST);

/// Erro do caminho GPU.
#[derive(Debug, PartialEq, Eq)]
pub enum LangevinError {
    /// GPU indisponível.
    Off(GpuOff),
    /// Formas fora do contrato.
    InvalidShape,
}

impl From<GpuOff> for LangevinError {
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
    let k = seed
        ^ p.wrapping_mul(0x9E37_79B9)
        ^ step.wrapping_mul(0x85EB_CA6B)
        ^ i.wrapping_mul(0xC2B2_AE35);
    hash32(k) as f32 / 4_294_967_296.0
}

/// Referência CPU do kernel: mesmas equações, mesmo RNG, `f32`.
pub fn cpu_reference(
    j: &[f32],
    h: &[f32],
    n: usize,
    particle: u32,
    steps: u32,
    seed: u32,
    dt: f32,
    temp: f32,
    a0: f32,
    gamma: f32,
) -> Vec<f32> {
    let mut x = vec![0.0f32; n];
    let mut y = vec![0.0f32; n];
    for i in 0..n {
        x[i] = (uniform(seed, particle, 0, i as u32) - 0.5) * 0.2;
        y[i] = (uniform(seed, particle, 1, i as u32) - 0.5) * 0.2;
    }
    let c0 = 0.5 / (n.max(1) as f32).sqrt();
    let mut grad = vec![0.0f32; n];
    for step in 0..steps {
        for (i, gi) in grad.iter_mut().enumerate() {
            let row = &j[i * n..(i + 1) * n];
            let mut acc = h[i];
            for (&jik, &xk) in row.iter().zip(x.iter()) {
                acc += jik * xk;
            }
            *gi = acc;
        }
        let a = a0 * step as f32 / steps.max(1) as f32;
        for i in 0..n {
            let u1 = uniform(seed, particle, step * 2 + 2, i as u32).max(1e-7);
            let u2 = uniform(seed, particle, step * 2 + 3, i as u32);
            let z = (-2.0 * u1.ln()).sqrt()
                * (std::f32::consts::TAU * u2).cos()
                * (2.0 * temp * dt).max(0.0).sqrt();
            y[i] += (-(a0 - a) * x[i] + c0 * grad[i] - gamma * y[i]) * dt + z;
            x[i] += a0 * y[i] * dt;
            if x[i].abs() > 1.0 {
                x[i] = x[i].signum();
                y[i] = 0.0;
            }
        }
    }
    x
}

/// Sessão GPU reutilizável do kernel de Langevin.
pub struct LangevinGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter: String,
    pipeline: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    jmat: wgpu::Buffer,
    hvec: wgpu::Buffer,
    out: wgpu::Buffer,
    stage: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl LangevinGpu {
    /// Abre a sessão (compila o shader uma vez).
    pub fn new() -> Result<Self, LangevinError> {
        let (device, queue, adapter) = gpu::device()?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("langevin-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let entries = (0..4u32)
            .map(|b| wgpu::BindGroupLayoutEntry {
                binding: b,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: if b == 0 {
                        wgpu::BufferBindingType::Uniform
                    } else if b == 3 {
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
            label: Some("langevin-layout"),
            entries: &entries,
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("langevin-pl"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("langevin-pipe"),
            layout: Some(&pl),
            module: &module,
            entry_point: "main",
            compilation_options: Default::default(),
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("langevin-params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let jmat = storage(&device, "langevin-j", (MAX_N * MAX_N * 4) as u64, false);
        let hvec = storage(&device, "langevin-h", (MAX_N * 4) as u64, false);
        let out = storage(
            &device,
            "langevin-out",
            (MAX_PARTICLES * MAX_N * 4) as u64,
            true,
        );
        let stage = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("langevin-stage"),
            size: (MAX_PARTICLES * MAX_N * 4) as u64,
            usage: STAGING,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("langevin-bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: jmat.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: hvec.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: out.as_entire_binding(),
                },
            ],
        });
        Ok(Self {
            device,
            queue,
            adapter,
            pipeline,
            params,
            jmat,
            hvec,
            out,
            stage,
            bind,
        })
    }

    /// Nome do adaptador.
    pub fn adapter(&self) -> &str {
        &self.adapter
    }

    /// Roda `particles` partículas e devolve a fase final `x` em `out`.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        j: &[f32],
        h: &[f32],
        n: usize,
        particles: usize,
        steps: u32,
        seed: u32,
        dt: f32,
        temp: f32,
        a0: f32,
        gamma: f32,
        out: &mut [f32],
    ) -> Result<(), LangevinError> {
        if n == 0
            || n > MAX_N
            || particles == 0
            || particles > MAX_PARTICLES
            || steps == 0
            || j.len() < n * n
            || h.len() < n
            || out.len() < particles * n
        {
            return Err(LangevinError::InvalidShape);
        }
        self.queue
            .write_buffer(&self.jmat, 0, bytemuck::cast_slice(&j[..n * n]));
        self.queue
            .write_buffer(&self.hvec, 0, bytemuck::cast_slice(&h[..n]));
        let mut params = [0u8; 32];
        params[0..4].copy_from_slice(&(n as u32).to_le_bytes());
        params[4..8].copy_from_slice(&steps.to_le_bytes());
        params[8..12].copy_from_slice(&seed.to_le_bytes());
        params[12..16].copy_from_slice(&(particles as u32).to_le_bytes());
        params[16..20].copy_from_slice(&dt.to_le_bytes());
        params[20..24].copy_from_slice(&temp.to_le_bytes());
        params[24..28].copy_from_slice(&a0.to_le_bytes());
        params[28..32].copy_from_slice(&gamma.to_le_bytes());
        self.queue.write_buffer(&self.params, 0, &params);

        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("langevin-enc"),
            });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("langevin-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.dispatch_workgroups(particles as u32, 1, 1);
        }
        let bytes = (particles * n * 4) as u64;
        enc.copy_buffer_to_buffer(&self.out, 0, &self.stage, 0, bytes);
        self.queue.submit(Some(enc.finish()));

        let slice = self.stage.slice(..bytes);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|_| LangevinError::Off(GpuOff::NoDevice))?
            .map_err(|_| LangevinError::Off(GpuOff::NoDevice))?;
        {
            let view = slice.get_mapped_range();
            let vals: &[f32] = bytemuck::cast_slice(&view);
            out[..particles * n].copy_from_slice(&vals[..particles * n]);
        }
        self.stage.unmap();
        Ok(())
    }
}

impl std::fmt::Debug for LangevinGpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LangevinGpu")
            .field("adapter", &self.adapter)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagonal_j(n: usize, v: f32) -> Vec<f32> {
        let mut j = vec![0.0f32; n * n];
        for i in 0..n {
            j[i * n + i] = v;
        }
        j
    }

    fn random_j(n: usize, seed: u64) -> Vec<f32> {
        let mut x = seed | 1;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 40) as f32 / (1u64 << 24) as f32 - 0.5
        };
        let mut j = vec![0.0f32; n * n];
        for i in 0..n {
            for k in (i + 1)..n {
                let v = next() * 2.0 / (n as f32).sqrt();
                j[i * n + k] = v;
                j[k * n + i] = v;
            }
        }
        j
    }

    #[test]
    fn referencia_cpu_e_deterministica() {
        let n = 16;
        let j = random_j(n, 0x1234);
        let h = vec![0.0f32; n];
        let a = cpu_reference(&j, &h, n, 3, 10, 7, 0.05, 0.2, 1.0, 0.35);
        let b = cpu_reference(&j, &h, n, 3, 10, 7, 0.05, 0.2, 1.0, 0.35);
        assert_eq!(a, b);
    }

    #[test]
    fn uniforme_e_limitada_e_sensivel_a_chave() {
        let a = uniform(1, 2, 3, 4);
        assert!((0.0..1.0).contains(&a));
        assert_eq!(a, uniform(1, 2, 3, 4));
        assert_ne!(a, uniform(1, 2, 3, 5));
    }

    #[test]
    fn hash_nao_e_identidade() {
        assert_ne!(super::hash32(0), 0);
        assert_ne!(super::hash32(1), 1);
    }

    #[test]
    fn gpu_bate_com_a_referencia_em_j_diagonal() {
        let Ok(mut gpu) = LangevinGpu::new() else {
            return;
        };
        let n = 32;
        let particles = 4;
        let steps = 12;
        let (seed, dt, temp) = (11u32, 0.05f32, 0.2f32);
        let j = diagonal_j(n, 0.5);
        let h = vec![0.1f32; n];
        let mut out = vec![0.0f32; particles * n];
        gpu.run(
            &j, &h, n, particles, steps, seed, dt, temp, 1.0, 0.35, &mut out,
        )
        .expect("run");
        for p in 0..particles as u32 {
            let cpu = cpu_reference(&j, &h, n, p, steps, seed, dt, temp, 1.0, 0.35);
            for i in 0..n {
                let d = (out[p as usize * n + i] - cpu[i]).abs();
                assert!(
                    d < 1e-5,
                    "p={p} i={i} gpu={} cpu={} d={d}",
                    out[p as usize * n + i],
                    cpu[i]
                );
            }
        }
    }

    #[test]
    fn gpu_bate_com_a_referencia_em_j_aleatorio() {
        let Ok(mut gpu) = LangevinGpu::new() else {
            return;
        };
        let n = 32;
        let particles = 4;
        let steps = 5;
        let (seed, dt, temp) = (99u32, 0.05f32, 0.3f32);
        let j = random_j(n, 0xABCD);
        let h = vec![0.0f32; n];
        let mut out = vec![0.0f32; particles * n];
        gpu.run(
            &j, &h, n, particles, steps, seed, dt, temp, 1.0, 0.35, &mut out,
        )
        .expect("run");
        for p in 0..particles as u32 {
            let cpu = cpu_reference(&j, &h, n, p, steps, seed, dt, temp, 1.0, 0.35);
            for i in 0..n {
                let d = (out[p as usize * n + i] - cpu[i]).abs();
                assert!(d < 1e-2, "p={p} i={i} d={d}");
            }
        }
    }

    #[test]
    fn gpu_e_deterministica() {
        let Ok(mut gpu) = LangevinGpu::new() else {
            return;
        };
        let n = 16;
        let j = random_j(n, 5);
        let h = vec![0.0f32; n];
        let mut a = vec![0.0f32; 2 * n];
        let mut b = vec![0.0f32; 2 * n];
        gpu.run(&j, &h, n, 2, 7, 1, 0.05, 0.2, 1.0, 0.35, &mut a)
            .expect("a");
        gpu.run(&j, &h, n, 2, 7, 1, 0.05, 0.2, 1.0, 0.35, &mut b)
            .expect("b");
        assert_eq!(a, b);
    }

    #[test]
    fn forma_invalida_recusa() {
        let Ok(mut gpu) = LangevinGpu::new() else {
            return;
        };
        let mut out = vec![0.0f32; 4];
        assert_eq!(
            gpu.run(&[0.0; 4], &[0.0], 3, 1, 1, 0, 0.1, 0.1, 1.0, 0.1, &mut out),
            Err(LangevinError::InvalidShape)
        );
        assert_eq!(
            gpu.run(&[0.0; 4], &[0.0; 2], 2, 0, 1, 0, 0.1, 0.1, 1.0, 0.1, &mut out),
            Err(LangevinError::InvalidShape)
        );
    }

    #[test]
    #[ignore = "bench: cargo test --release --features gpu --lib gpu::langevin -- --ignored --nocapture"]
    fn bench_gpu_vs_cpu() {
        let Ok(mut gpu) = LangevinGpu::new() else {
            println!("sem GPU: bench não roda");
            return;
        };
        let n = 64;
        let particles = 64;
        let steps = 200;
        let j = random_j(n, 0x7777);
        let h = vec![0.0f32; n];
        let mut out = vec![0.0f32; particles * n];
        // aquece
        gpu.run(
            &j, &h, n, particles, steps, 3, 0.05, 0.4, 1.0, 0.35, &mut out,
        )
        .expect("warm");
        let t = std::time::Instant::now();
        gpu.run(
            &j, &h, n, particles, steps, 3, 0.05, 0.4, 1.0, 0.35, &mut out,
        )
        .expect("gpu");
        let gpu_ms = t.elapsed().as_secs_f64() * 1000.0;

        let t = std::time::Instant::now();
        for p in 0..particles as u32 {
            let _ = cpu_reference(&j, &h, n, p, steps, 3, 0.05, 0.4, 1.0, 0.35);
        }
        let cpu_ms = t.elapsed().as_secs_f64() * 1000.0;
        println!(
            "Langevin {} partículas × {} passos × n={}: GPU {:.3} ms · CPU {:.3} ms · speedup {:.1}× (adapter {})",
            particles,
            steps,
            n,
            gpu_ms,
            cpu_ms,
            cpu_ms / gpu_ms.max(1e-9),
            gpu.adapter()
        );
        assert!(
            cpu_ms / gpu_ms >= 2.0,
            "speedup abaixo de 2×: {:.2}",
            cpu_ms / gpu_ms
        );
    }
}
