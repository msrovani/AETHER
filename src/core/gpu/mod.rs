//! Backend GPU **opt-in** (`--features gpu`) — plano em `docs/GPU_PLAN.md`.
//!
//! Regras do plano, codificadas aqui:
//!
//! * a feature é **opt-in** e fica fora do `default`; sem ela o crate é
//!   CPU-only completo;
//! * **fallback obrigatório**: ausência de adapter (ou `AETHER_GPU=0`) degrada
//!   para CPU com aviso, **nunca** `panic`;
//! * **seleção por classe de hardware (opt-in)**: `AETHER_GPU_ADAPTER=<trecho
//!   do nome>` escolhe o adaptador por nome para medir iGPU e dGPU na mesma
//!   máquina; sem a variável vale a política (discreta > integrada > outras);
//! * GPU só para *lote* (G0: JL 1362×, FFT 7,4×, sweep Ising 929×); o laço de
//!   60 Hz, o `record` do F1, o M5 e o solver do E2 **não** passam por aqui.
//!
//! O censo que autoriza (ou mata) cada workload é `examples/gpu_census.rs`.
//!
//! # unsafe
//!
//! O único unsafe do módulo é o Waker no-op de [lock_on] (padrão da
//! biblioteca padrão para executor mínimo). Mesmo precedente de
//! core::spsc_ring; nada de ponteiro solto, nada de I/O.
#![allow(unsafe_code)]

#[cfg(feature = "gpu")]
pub mod block_gibbs;
pub mod fft;
#[cfg(feature = "gpu")]
pub mod hv_scan;
pub mod ising;
pub mod jl;
pub mod jl_tiled;
#[cfg(feature = "gpu")]
pub mod langevin;

#[cfg(feature = "gpu")]
use std::future::Future;
#[cfg(feature = "gpu")]
use std::pin::pin;
#[cfg(feature = "gpu")]
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

/// Motivo de a GPU estar indisponível (telemetria, nunca erro fatal).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuOff {
    /// `AETHER_GPU=0` desligou explicitamente.
    Disabled,
    /// A feature `gpu` não foi compilada.
    NoFeature,
    /// Nenhum adapter (driver ausente, VM, CI sem GPU).
    NoAdapter,
    /// O adapter existe mas o device não pôde ser criado.
    NoDevice,
}

impl GpuOff {
    /// Rótulo estável (uma linha, sem alocação).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Disabled => "AETHER_GPU=0",
            Self::NoFeature => "feature gpu desligada",
            Self::NoAdapter => "nenhum adapter",
            Self::NoDevice => "device indisponível",
        }
    }
}

/// Executa um futuro até completar (micro-executor: sem dependência externa).
#[cfg(feature = "gpu")]
fn block_on<F: Future>(fut: F) -> F::Output {
    fn noop_raw() -> RawWaker {
        fn clone(_: *const ()) -> RawWaker {
            noop_raw()
        }
        fn wake(_: *const ()) {}
        fn wake_by_ref(_: *const ()) {}
        fn drop(_: *const ()) {}
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(noop_raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = pin!(fut);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

/// Fabricante do adaptador de GPU (PCI Vendor ID — `wgpu::AdapterInfo::vendor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuVendor {
    /// NVIDIA (`0x10DE`) — único vendor compatível com runtimes CUDA-only.
    Nvidia,
    /// AMD (`0x1002`) — suportado via Vulkan/DX12 (`wgpu`), incompatível com CUDA.
    Amd,
    /// Intel (`0x8086`) — suportado via Vulkan/DX12 (`wgpu`), incompatível com CUDA.
    Intel,
    /// Apple (`0x106B`) — suportado via Metal (`wgpu`), incompatível com CUDA.
    Apple,
    /// Outro vendor (PCI ID bruto).
    Other(u32),
    /// Sem GPU ativa.
    None,
}

impl GpuVendor {
    /// Decodifica o PCI Vendor ID retornado pelo driver gráfico.
    pub const fn from_pci_id(id: u32) -> Self {
        match id {
            0x10DE => Self::Nvidia,
            0x1002 => Self::Amd,
            0x8086 => Self::Intel,
            0x106B => Self::Apple,
            0 => Self::None,
            other => Self::Other(other),
        }
    }

    /// Rótulo estável para telemetria e relatórios de gate/sonda.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA",
            Self::Amd => "AMD",
            Self::Intel => "Intel",
            Self::Apple => "Apple",
            Self::Other(_) => "Other",
            Self::None => "None",
        }
    }
}

/// Topologia física de memória entre CPU e GPU (decisiva para o modelo `q*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuTopology {
    /// GPU discreta com VRAM dedicada e link PCIe separado da DRAM do host.
    DiscretePcie,
    /// GPU integrada (APU/UMA) compartilhando o mesmo barramento DRAM da CPU.
    IntegratedUma,
    /// Adaptador virtualizado.
    Virtual,
    /// Sem GPU ativa (execução CPU-only).
    CpuOnly,
}

impl GpuTopology {
    /// Rótulo estável para relatórios.
    pub const fn label(self) -> &'static str {
        match self {
            Self::DiscretePcie => "DiscretePcie",
            Self::IntegratedUma => "IntegratedUma",
            Self::Virtual => "Virtual",
            Self::CpuOnly => "CpuOnly",
        }
    }
}

/// Capacidades reais do hardware gráfico para evitar confundir incompatibilidade
/// (ex.: workload CUDA-only rodando em AMD/Intel) com falha algorítmica.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HardwareCaps {
    /// Nome do adaptador, quando disponível.
    pub adapter: Option<String>,
    /// Vendor PCI (`Nvidia`, `Amd`, `Intel`, `Apple`, ...).
    pub vendor: GpuVendor,
    /// Topologia de memória (`DiscretePcie` vs `IntegratedUma`).
    pub topology: GpuTopology,
    /// API gráfica ativa no `wgpu` (`Vulkan`, `Dx12`, `Metal`, `Gl`, `CpuOnly`).
    pub wgpu_backend: &'static str,
    /// Indica se o adaptador suporta runtimes exclusivos NVIDIA CUDA.
    pub cuda_capable: bool,
}

impl HardwareCaps {
    /// Perfil padrão CPU-only (sem GPU ativa ou feature `gpu` desligada).
    pub const fn cpu_only() -> Self {
        Self {
            adapter: None,
            vendor: GpuVendor::None,
            topology: GpuTopology::CpuOnly,
            wgpu_backend: "CpuOnly",
            cuda_capable: false,
        }
    }

    /// Verdadeiro quando a GPU compartilha a mesma DRAM da CPU (APU/iGPU).
    pub const fn is_uma_shared_bus(&self) -> bool {
        matches!(self.topology, GpuTopology::IntegratedUma)
    }

    /// Classe de hardware estável para a matriz de validação (`tools/gpu_hw_matrix.py`).
    /// Um resultado local vale só para a classe medida: GO final exige todas as classes obrigatórias.
    pub const fn hw_class(&self) -> &'static str {
        match (self.topology, self.vendor) {
            (GpuTopology::CpuOnly, _) | (_, GpuVendor::None) => "cpu_only",
            (GpuTopology::Virtual, _) => "virtual",
            (GpuTopology::DiscretePcie, GpuVendor::Nvidia) => "nvidia_pcie",
            (GpuTopology::DiscretePcie, GpuVendor::Amd) => "amd_pcie",
            (GpuTopology::DiscretePcie, GpuVendor::Intel) => "intel_pcie",
            (GpuTopology::IntegratedUma, GpuVendor::Amd) => "amd_uma",
            (GpuTopology::IntegratedUma, GpuVendor::Intel) => "intel_uma",
            (GpuTopology::IntegratedUma, GpuVendor::Apple) => "apple_uma",
            _ => "other",
        }
    }
}

/// Estado do backend para telemetria/diagnóstico.
#[derive(Clone, Debug)]
pub struct GpuStatus {
    /// Há device utilizável?
    pub available: bool,
    /// Nome do adapter (quando há).
    pub adapter: Option<String>,
    /// Motivo, quando indisponível.
    pub off: Option<GpuOff>,
}

impl GpuStatus {
    /// Resumo de uma linha (para log/relatório).
    pub fn summary(&self) -> String {
        match (&self.adapter, self.off) {
            (Some(name), _) => format!("gpu: {name}"),
            (None, Some(off)) => format!("cpu-only: {}", off.label()),
            (None, None) => "cpu-only".to_string(),
        }
    }
}

#[cfg(feature = "gpu")]
mod backend {
    use super::{block_on, GpuOff, GpuStatus};
    use std::sync::Mutex;

    /// (device, queue, nome do adapter) — criados uma vez por processo.
    pub type Gpu = (wgpu::Device, wgpu::Queue, String);

    static CACHE: Mutex<Option<Result<(), GpuOff>>> = Mutex::new(None);

    fn env_disabled() -> bool {
        matches!(std::env::var("AETHER_GPU").as_deref(), Ok("0") | Ok("off"))
    }

    /// Adaptadores utilizáveis na ordem da política, com o seletor opt-in
    /// `AETHER_GPU_ADAPTER` (medição por classe de hardware).
    fn usable_adapters(instance: &wgpu::Instance) -> Vec<wgpu::Adapter> {
        let mut adapters = instance.enumerate_adapters(wgpu::Backends::all());
        // Nunca software (WARP/llvmpipe).
        adapters.retain(|a| a.get_info().device_type != wgpu::DeviceType::Cpu);
        if let Ok(wanted) = std::env::var("AETHER_GPU_ADAPTER") {
            let wanted = wanted.to_lowercase();
            adapters.retain(|a| a.get_info().name.to_lowercase().contains(&wanted));
        }
        // Discreta; depois integrada; o resto.
        adapters.sort_by_key(|a| match a.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu => 0,
            wgpu::DeviceType::IntegratedGpu => 1,
            _ => 2,
        });
        adapters
    }

    /// Liga o backend (uma vez) e devolve o device compartilhado.
    pub fn device() -> Result<Gpu, GpuOff> {
        device_with(false)
    }

    /// Igual a [device], mas com orce_off (teste determinístico do fallback).
    pub fn device_with(force_off: bool) -> Result<Gpu, GpuOff> {
        if force_off || env_disabled() {
            return Err(GpuOff::Disabled);
        }
        let mut slot = CACHE.lock().map_err(|_| GpuOff::NoDevice)?;
        if *slot == Some(Err(GpuOff::NoAdapter)) {
            return Err(GpuOff::NoAdapter);
        }
        if *slot == Some(Err(GpuOff::NoDevice)) {
            return Err(GpuOff::NoDevice);
        }
        // `wgpu::Instance` + adapter são baratos; o device é criado aqui.
        let instance = wgpu::Instance::default();
        let mut adapters = usable_adapters(&instance);
        let Some(adapter) = adapters.drain(..).next() else {
            *slot = Some(Err(GpuOff::NoAdapter));
            return Err(GpuOff::NoAdapter);
        };
        let info = adapter.get_info();
        // Pede os limites que o adapter declara suportar (o default de 128 MiB
        // de binding de storage não comporta bancos HV grandes, ex. 1M átomos).
        let required_limits = adapter.limits();
        let device = block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("aether-gpu"),
                required_limits,
                ..Default::default()
            },
            None,
        ));
        match device {
            Ok((device, queue)) => {
                *slot = Some(Ok(()));
                Ok((device, queue, info.name))
            }
            Err(_) => {
                *slot = Some(Err(GpuOff::NoDevice));
                Err(GpuOff::NoDevice)
            }
        }
    }

    /// `GpuStatus` a partir do device.
    pub fn status() -> GpuStatus {
        status_with(false)
    }

    /// Igual a [status], com `force_off` (teste determinístico).
    pub fn status_with(force_off: bool) -> GpuStatus {
        match device_with(force_off) {
            Ok((_, _, name)) => GpuStatus {
                available: true,
                adapter: Some(name),
                off: None,
            },
            Err(off) => GpuStatus {
                available: false,
                adapter: None,
                off: Some(off),
            },
        }
    }

    /// Inspeciona vendor PCI, topologia (UMA vs PCIe discreta) e suporte CUDA
    /// sem alocar buffers nem disparar shader.
    pub fn caps_with(force_off: bool) -> super::HardwareCaps {
        if force_off || env_disabled() {
            return super::HardwareCaps::cpu_only();
        }
        let instance = wgpu::Instance::default();
        let mut adapters = usable_adapters(&instance);
        let Some(adapter) = adapters.drain(..).next() else {
            return super::HardwareCaps::cpu_only();
        };
        let info = adapter.get_info();
        let vendor = super::GpuVendor::from_pci_id(info.vendor);
        let topology = match info.device_type {
            wgpu::DeviceType::DiscreteGpu => super::GpuTopology::DiscretePcie,
            wgpu::DeviceType::IntegratedGpu => super::GpuTopology::IntegratedUma,
            wgpu::DeviceType::VirtualGpu => super::GpuTopology::Virtual,
            _ => super::GpuTopology::CpuOnly,
        };
        let wgpu_backend = match info.backend {
            wgpu::Backend::Vulkan => "Vulkan",
            wgpu::Backend::Dx12 => "Dx12",
            wgpu::Backend::Metal => "Metal",
            wgpu::Backend::Gl => "Gl",
            wgpu::Backend::BrowserWebGpu => "WebGpu",
            wgpu::Backend::Empty => "Empty",
        };
        let cuda_capable =
            vendor == super::GpuVendor::Nvidia && topology != super::GpuTopology::CpuOnly;
        super::HardwareCaps {
            adapter: Some(info.name),
            vendor,
            topology,
            wgpu_backend,
            cuda_capable,
        }
    }
}

/// Consulta o estado do backend (nunca falha, nunca aloca no caminho quente).
#[cfg(feature = "gpu")]
pub fn status() -> GpuStatus {
    backend::status()
}

/// Estado com `force_off` (teste determinístico do fallback, sem mexer em env).
#[cfg(feature = "gpu")]
pub fn status_with(force_off: bool) -> GpuStatus {
    backend::status_with(force_off)
}

/// Capacidades detalhadas de hardware (vendor, topologia UMA/PCIe, suporte CUDA).
#[cfg(feature = "gpu")]
pub fn caps() -> HardwareCaps {
    backend::caps_with(false)
}

/// Capacidades com `force_off` (teste determinístico do fallback CPU-only).
#[cfg(feature = "gpu")]
pub fn caps_with(force_off: bool) -> HardwareCaps {
    backend::caps_with(force_off)
}

/// Sem a feature: sempre CPU-only, com motivo explícito.
#[cfg(not(feature = "gpu"))]
pub fn status() -> GpuStatus {
    status_with(false)
}

/// Sem a feature: capacidades reportam `CpuOnly` (`cuda_capable = false`).
#[cfg(not(feature = "gpu"))]
pub fn caps() -> HardwareCaps {
    HardwareCaps::cpu_only()
}

/// Sem a feature: capacidades com `force_off` reportam `CpuOnly`.
#[cfg(not(feature = "gpu"))]
pub fn caps_with(_force_off: bool) -> HardwareCaps {
    HardwareCaps::cpu_only()
}

/// Sem a feature: orce_off só troca o rótulo do motivo.
#[cfg(not(feature = "gpu"))]
pub fn status_with(force_off: bool) -> GpuStatus {
    GpuStatus {
        available: false,
        adapter: None,
        off: Some(
            if force_off || matches!(std::env::var("AETHER_GPU").as_deref(), Ok("0") | Ok("off")) {
                GpuOff::Disabled
            } else {
                GpuOff::NoFeature
            },
        ),
    }
}

/// Device compartilhado (só com a feature).
#[cfg(feature = "gpu")]
pub fn device() -> Result<backend::Gpu, GpuOff> {
    backend::device()
}

/// Device com orce_off (teste determinístico do fallback).
#[cfg(feature = "gpu")]
pub fn device_with(force_off: bool) -> Result<backend::Gpu, GpuOff> {
    backend::device_with(force_off)
}
