//! Produtor de sensores em thread dedicada → `SpscRingBuffer` → consumidor.
//!
//! Desacopla a amostragem do [`HostTransducer`] do laço de decisão: o produtor
//! roda em uma thread própria (afinidade de E-core quando a feature
//! `affinity` está ligada) e o laço principal só drena o anel, sem I/O
//! bloqueante. O anel é o [`SpscRingBuffer`] auditado do núcleo.
//!
//! `SensorFrame` é `#[repr(align(64))]` (uma linha de cache) e `Copy`: nada a
//! destruir no descarte. O consumidor não aloca.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::core::spsc_ring::{SpscConsumer, SpscProducer, SpscRingBuffer};
use crate::platform::host_transducer::{HostTransducer, WAVE_CHANNELS};

/// Capacidade do anel (potência de dois).
pub const PUMP_CAPACITY: usize = 64;

/// Quadro de sensores: carimbo monotônico + amostras do transdutor.
#[repr(align(64))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SensorFrame {
    /// Nanossegundos desde o início do produtor (monotônico).
    pub stamp_ns: u64,
    /// Jitter absoluto do acordar (ns).
    pub jitter_ns: f32,
    /// Carga relativa `[0,1]`.
    pub load: f32,
    /// Similaridade de identidade `[0,1]`.
    pub identity: f32,
    /// Onda sintetizada.
    pub wave: [f32; WAVE_CHANNELS],
}

/// Extremo consumidor do anel de sensores.
#[derive(Debug)]
pub struct TransducerSink {
    rx: SpscConsumer<SensorFrame, PUMP_CAPACITY>,
}

impl TransducerSink {
    /// Próximo quadro, se houver.
    pub fn try_recv(&mut self) -> Option<SensorFrame> {
        self.rx.try_pop()
    }

    /// Drena tudo o que está no anel, sem alocar.
    pub fn drain(&mut self, mut f: impl FnMut(SensorFrame)) -> usize {
        let mut n = 0;
        while let Some(frame) = self.rx.try_pop() {
            f(frame);
            n += 1;
        }
        n
    }

    /// Quadros pendentes (estimativa).
    pub fn len(&self) -> usize {
        self.rx.len()
    }

    /// `true` se não há quadro pendente.
    pub fn is_empty(&self) -> bool {
        self.rx.is_empty()
    }
}

/// Produtor dedicado; `stop` no `Drop`.
#[derive(Debug)]
pub struct TransducerPump {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl TransducerPump {
    /// Cria o anel e a thread produtora; devolve o pump e o consumidor.
    pub fn start(seed: u64) -> std::io::Result<(Self, TransducerSink)> {
        let (tx, rx) = SpscRingBuffer::<SensorFrame, PUMP_CAPACITY>::new().split();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let join = std::thread::Builder::new()
            .name("aether-transducer".into())
            .spawn(move || producer(tx, flag, seed))?;
        Ok((
            Self {
                stop,
                join: Some(join),
            },
            TransducerSink { rx },
        ))
    }

    /// Sinaliza parada e espera a thread.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for TransducerPump {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(feature = "affinity")]
fn pin_producer() {
    if let Some(ids) = core_affinity::get_core_ids() {
        if let Some(id) = ids.last() {
            let _ = core_affinity::set_for_current(*id);
        }
    }
}

#[cfg(not(feature = "affinity"))]
fn pin_producer() {}

fn producer(mut tx: SpscProducer<SensorFrame, PUMP_CAPACITY>, stop: Arc<AtomicBool>, seed: u64) {
    pin_producer();
    let Ok(mut transducer) = HostTransducer::new(seed) else {
        return;
    };
    let base = Instant::now();
    let mut wave = [0.0f32; WAVE_CHANNELS];
    let mut spin = 0u32;
    while !stop.load(Ordering::Acquire) {
        if transducer.sample_wave_into(&mut wave).is_err() {
            break;
        }
        let sample = transducer.sample();
        let frame = SensorFrame {
            stamp_ns: base.elapsed().as_nanos() as u64,
            jitter_ns: sample.jitter_ns,
            load: sample.load,
            identity: sample.identity,
            wave,
        };
        loop {
            match tx.try_push(frame) {
                Ok(()) => break,
                Err(_) => {
                    if stop.load(Ordering::Acquire) {
                        return;
                    }
                    spin = spin.wrapping_add(1);
                    if spin < 64 {
                        std::hint::spin_loop();
                    } else {
                        std::thread::yield_now();
                        spin = 0;
                    }
                }
            }
        }
        // 200 µs é o passo nominal; no Windows o sleep pode esticar. O anel
        // absorve o jitter e o consumidor nunca bloqueia.
        std::thread::sleep(Duration::from_micros(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_nao_trava_com_anel_cheio() {
        let (mut pump, _sink) = TransducerPump::start(42).expect("start pump");
        // Espera o producer encher o anel sem ninguém consumir.
        std::thread::sleep(Duration::from_millis(40));
        let t0 = Instant::now();
        pump.stop();
        assert!(t0.elapsed() < Duration::from_secs(2));
    }
}
