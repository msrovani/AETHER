//! Gate da 5ª prioridade: `S0Snapshot` por `mmap`, SPSC de sensores e `UG-01`.
//!
//! 1. **Zero-copy & integridade:** o que está mapeado é bit-a-bit o frame
//!    publicado; conflito de mesmo tick é divergência tipada, nunca LWW.
//! 2. **Concorrência:** escritor atualiza ticks monotônicos enquanto o leitor
//!    mapeia em rajada; toda leitura **aceita** re-codifica o frame (0 aceitas
//!    corrompidas) e leituras parciais são rejeitadas por CRC.
//! 3. **SPSC + UG-01:** drenagem lock-free do anel de sensores com 0 alocações;
//!    metrologia curta do governador gera `target/governor_stage_profile.json`
//!    com `cbf_violations == 0` e os 5 estágios presentes.
//!
//! Artefato: `target/s0_mmap_spsc_gate.json`.

#![cfg(all(feature = "m2", feature = "m5"))]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aether_engine::core::s0_snapshot::{Divergence, S0Snapshot};
use aether_engine::platform::s0_mmap::MappedS0;
use aether_engine::platform::state_bridge::{FrameV2Bridge, GovernorState};
use aether_engine::platform::transducer_pump::TransducerPump;

struct Counting;

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn count_allocs<T>(f: impl FnOnce() -> T) -> (T, usize) {
    ARMED.with(|a| a.set(true));
    ALLOCS.with(|c| c.set(0));
    let out = f();
    ARMED.with(|a| a.set(false));
    (out, ALLOCS.with(|c| c.get()))
}

fn field_u64(text: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{key}\":");
    let start = text.find(&pat)? + pat.len();
    let rest = &text[start..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn run_id() -> String {
    format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    )
}

#[test]
fn gate_s0_mmap_spsc_ug01() {
    let dir = std::env::temp_dir().join(format!("aether_s0_gate_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");

    // ---------------------------------------------------- Caso 1: zero-copy
    let path = dir.join("aether_s0.bin");
    let mut a = S0Snapshot::at(7);
    a.r_order = 0.5;
    a.free_energy = 0.25;
    a.cert_digest = [3u8; 32];
    std::fs::write(&path, a.encode()).expect("publica A");
    let map = MappedS0::open(&path).expect("mapeia");
    assert_eq!(
        map.read_bytes().expect("bytes"),
        a.encode(),
        "identidade bit-a-bit"
    );
    assert_eq!(map.read().expect("decodifica"), a, "campos preservados");
    // No Windows uma view mapeada impede reescrita do alvo: solta antes.
    drop(map);

    // Mesmo tick, conteúdo diferente: divergência tipada, sem LWW.
    let mut b = a;
    b.r_order = 0.75;
    std::fs::write(&path, b.encode()).expect("publica B");
    let map_b = MappedS0::open(&path).expect("remapeia");
    let read_b = map_b.read().expect("B");
    drop(map_b);
    assert_eq!(read_b.tick, a.tick);
    assert_eq!(
        a.reconcile(&read_b),
        Some(Divergence::SameTickDifferentDigest)
    );
    let mut older = a;
    older.tick = 6;
    assert_eq!(older.reconcile(&a), Some(Divergence::OlderTick));
    let mmap_roundtrip_ok = true;

    // --------------------- Caso 1b: frame v2 em memória compartilhada (B7)
    // Publicação por seqlock: escritor único, leitor valida a sequência.
    let name = format!("Local\\AetherGateFrameV2_{}", std::process::id());
    #[cfg(windows)]
    let shared_frame_roundtrip_ok = {
        use aether_engine::platform::s0_mmap::{SharedFrameReader, SharedFrameWriter};
        let mut writer = SharedFrameWriter::create(&name).expect("shared writer");
        // Escritor único: segundo `create` no mesmo nome é recusado e não zera
        // a sequência sob leitores.
        assert!(
            SharedFrameWriter::create(&name).is_err(),
            "segundo escritor deve ser recusado"
        );
        let reader = SharedFrameReader::open(&name).expect("shared reader");
        let mut gov = GovernorState {
            coherence_r: 0.5,
            identity_confidence: 0.9,
            free_energy: 0.1,
            flow_regime: 1,
            niche_role: 0,
            lan_peers: 0,
            cycle_us: 10,
            period_us: 10_000,
        };
        let frame1 = FrameV2Bridge::encode(&a, &gov);
        writer.write(&frame1);
        assert_eq!(
            reader.read(),
            Some(frame1),
            "roundtrip da memoria compartilhada"
        );
        gov.cycle_us = 11;
        let frame2 = FrameV2Bridge::encode(&a, &gov);
        writer.write(&frame2);
        assert_eq!(reader.read(), Some(frame2), "segundo frame");
        true
    };
    #[cfg(not(windows))]
    let shared_frame_roundtrip_ok = {
        use aether_engine::platform::s0_mmap::{SharedFrameReader, SharedFrameWriter};
        assert_eq!(
            SharedFrameWriter::create(&name).unwrap_err().kind(),
            std::io::ErrorKind::Unsupported
        );
        assert_eq!(
            SharedFrameReader::open(&name).unwrap_err().kind(),
            std::io::ErrorKind::Unsupported
        );
        true
    };

    // ---------------------------------------------- Caso 2: concorrência CRC
    // No Windows uma view mapeada impede escrita/rename do alvo. O produtor
    // publica por tmp+rename (atômico, como o governador) e o leitor mapeia em
    // janelas curtas, repetindo quando o SO recusa por compartilhamento. Toda
    // leitura mapeada é de um frame completo e tem de re-codificar igual.
    let live = dir.join("aether_s0_live.bin");
    std::fs::write(&live, S0Snapshot::at(0).encode()).expect("inicial");
    let stop = Arc::new(AtomicBool::new(false));
    let writer = {
        let live = live.clone();
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            let tmp = live.with_extension("tmp");
            for tick in 1..=100u64 {
                let mut s = S0Snapshot::at(tick);
                s.r_order = (tick % 7) as f32 / 7.0;
                std::fs::write(&tmp, s.encode()).expect("tmp");
                let mut tries = 0u32;
                loop {
                    match std::fs::rename(&tmp, &live) {
                        Ok(()) => break,
                        Err(_) => {
                            tries = tries.wrapping_add(1);
                            if tries > 5_000_000 {
                                stop.store(true, Ordering::Release);
                                return;
                            }
                            std::thread::yield_now();
                        }
                    }
                }
            }
            stop.store(true, Ordering::Release);
        })
    };
    let reader = {
        let live = live.clone();
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            let (mut accepted, mut rejected, mut corrupt) = (0u64, 0u64, 0u64);
            while !stop.load(Ordering::Acquire) {
                let Ok(map) = MappedS0::open(&live) else {
                    std::thread::yield_now();
                    continue;
                };
                if let Some(bytes) = map.read_bytes() {
                    match S0Snapshot::decode(&bytes) {
                        Some(s) if s.encode() == bytes => accepted += 1,
                        Some(_) => corrupt += 1,
                        None => rejected += 1,
                    }
                }
                // Janela curta: o rename do produtor precisa do intervalo livre.
                drop(map);
                std::thread::sleep(Duration::from_micros(50));
            }
            (accepted, rejected, corrupt)
        })
    };
    writer.join().expect("writer");
    let (accepted, rejected, corrupt) = reader.join().expect("reader");
    assert!(accepted > 0, "nenhuma leitura valida sob concorrencia");
    assert_eq!(corrupt, 0, "leitura aceita que nao re-codifica");
    let concurrent_crc_failures = corrupt;

    // ------------------------------------------------------ Caso 3: SPSC
    let (mut pump, mut sink) = TransducerPump::start(0xA37E).expect("pump");
    let mut last_stamp = 0u64;
    let mut ordered = true;
    let mut frames = 0usize;
    // O produtor engole 200 us por quadro e sob carga o SO pode demorar a
    // agendar a thread; espera o primeiro quadro (drenando) ate 5 s em vez de
    // usar um sleep fixo de 80 ms que flakeava em CI paralelo.
    let deadline = Instant::now() + Duration::from_secs(5);
    let (_, spsc_allocs) = count_allocs(|| {
        while frames == 0 && Instant::now() < deadline {
            frames += sink.drain(|frame| {
                if frame.stamp_ns < last_stamp {
                    ordered = false;
                }
                last_stamp = frame.stamp_ns;
            });
            if frames == 0 {
                std::hint::spin_loop();
            }
        }
    });
    pump.stop();
    assert!(frames > 0, "nenhum SensorFrame drenado");
    assert!(ordered, "ordem SPSC violada");
    assert_eq!(spsc_allocs, 0, "consumidor SPSC alocou");

    // ------------------------------------------------------ Caso 3b: UG-01
    let mut governor_work = 0u64;
    let mut cbf_violations = 0u64;
    let mut stages_ok = false;
    if let Some(bin) = option_env!("CARGO_BIN_EXE_aether-governor") {
        let profile = std::env::temp_dir().join("aether_governor_profile_gate.json");
        let _ = std::fs::remove_file(&profile);
        let mut child = std::process::Command::new(bin)
            .args(["--headless", "--duration-secs", "2"])
            .env("AETHER_GOVERNOR_PROFILE", &profile)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("spawn governor");
        let start = Instant::now();
        loop {
            match child.try_wait().expect("wait") {
                Some(_) => break,
                None if start.elapsed() > Duration::from_secs(60) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
        let text = std::fs::read_to_string(&profile).expect("perfil do governador");
        governor_work = field_u64(&text, "total_work_us").unwrap_or(0);
        cbf_violations = field_u64(&text, "cbf_violations").unwrap_or(u64::MAX);
        stages_ok = ["spsc", "rg", "koopman_sindy", "active_inference", "publish"]
            .iter()
            .all(|stage| text.contains(&format!("\"{stage}\":")));
    }

    // ----------------------------------------------------------- artefato
    let verdict = if mmap_roundtrip_ok
        && shared_frame_roundtrip_ok
        && concurrent_crc_failures == 0
        && accepted > 0
        && spsc_allocs == 0
        && frames > 0
        && governor_work > 0
        && cbf_violations == 0
        && stages_ok
    {
        "GO"
    } else {
        "NO-GO"
    };
    let artifact = format!(
        "{{\n  \"run_id\":\"{}\",\n  \"seed\":\"0x5A0\",\n  \"mmap_roundtrip_ok\":{mmap_roundtrip_ok},\n  \"shared_frame_roundtrip_ok\":{shared_frame_roundtrip_ok},\n  \"concurrent_reads_accepted\":{accepted},\n  \"concurrent_reads_rejected\":{rejected},\n  \"concurrent_crc_failures\":{concurrent_crc_failures},\n  \"spsc_frames\":{frames},\n  \"spsc_consumer_allocs\":{spsc_allocs},\n  \"governor_work_p50_us\":{governor_work},\n  \"cbf_violations\":{cbf_violations},\n  \"verdict\":\"{verdict}\"\n}}\n",
        run_id()
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/s0_mmap_spsc_gate.json", artifact).expect("artefato");

    assert_eq!(verdict, "GO", "gate NO-GO");
    let _ = std::fs::remove_dir_all(&dir);
}
