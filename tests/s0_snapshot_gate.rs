//! Fase 4 — gate do contrato `S0Snapshot v1`.
//!
//! Verifica: bytes dourados exatos (layout congelado), CRC-32 que rejeita
//! corrupção, digest SHA-256 determinístico, **zero alocação** no encode/decode,
//! monotonicidade de `tick` e divergência tipada **sem LWW**.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use aether_engine::core::s0_snapshot::{
    Divergence, S0Snapshot, SNAPSHOT_AUTH_TIERS, SNAPSHOT_BYTES, SNAPSHOT_CRC_SPAN,
};

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ARMED.with(|a| a.get()) {
            ALLOCS.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.alloc(layout) }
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
    let before = ALLOCS.with(|c| c.get());
    let out = f();
    let after = ALLOCS.with(|c| c.get());
    ARMED.with(|a| a.set(false));
    (out, after - before)
}

/// Bytes dourados de `S0Snapshot::at(1)` (todos os campos zerados, digest zero).
const GOLDEN_FRAME_HEX: &str = "414553300100500001000000000000000000000000000000000000000000000000\
607880c8000000000000000000000000000000000000000000000000000000000000000000000000000000b6f11d0a";

fn gold() -> S0Snapshot {
    let mut s = S0Snapshot::at(42);
    s.r_order = 0.87;
    s.free_energy = 0.041;
    s.self_field_err = 0.12;
    s.contradictions = 2;
    s.flow_regime = 1;
    s.cert_digest = [7u8; 32];
    s
}

#[test]
fn s0_contrato_congelado() {
    // -------------------------------------------------- layout congelado
    assert_eq!(SNAPSHOT_BYTES, 80);
    assert_eq!(SNAPSHOT_CRC_SPAN, 76);
    assert_eq!(SNAPSHOT_AUTH_TIERS, [96, 120, 128, 200]);
    let frame = S0Snapshot::at(1).encode();
    assert_eq!(frame.len(), SNAPSHOT_BYTES);
    assert_eq!(frame[33..37], [96, 120, 128, 200], "escada no frame");
    assert_eq!(frame[37..40], [0u8; 3], "reservado zerado");
    assert_eq!(frame[72..76], [0u8; 4], "reservado zerado");
    assert_eq!(
        frame.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        GOLDEN_FRAME_HEX,
        "layout mudou: bytes dourados divergem"
    );

    // ------------------------------------------------------- CRC/digest
    let s = gold();
    let buf = s.encode();
    assert_eq!(S0Snapshot::decode(&buf), Some(s));
    let mut bad = buf;
    bad[24] ^= 0x08;
    assert_eq!(
        S0Snapshot::decode(&bad),
        None,
        "CRC deve rejeitar corrupção"
    );
    assert_eq!(S0Snapshot::decode(&buf[..79]), None, "tamanho inválido");
    let mut wrong_magic = buf;
    wrong_magic[0] = b'X';
    assert_eq!(S0Snapshot::decode(&wrong_magic), None, "magic inválido");
    assert_eq!(
        s.content_digest(),
        s.content_digest(),
        "digest determinístico"
    );
    let mut other = s;
    other.contradictions += 1;
    assert_ne!(s.content_digest(), other.content_digest());

    // -------------------------------------------------------- zero-alloc
    let (_, encode_allocs) = count_allocs(|| {
        let mut sink = 0u8;
        for _ in 0..64 {
            let f = s.encode();
            sink ^= f[0];
        }
        sink
    });
    assert_eq!(encode_allocs, 0, "encode alocou {encode_allocs} vezes");
    let (_, digest_allocs) = count_allocs(|| s.content_digest());
    assert_eq!(digest_allocs, 0, "digest alocou {digest_allocs} vezes");
    let (_, decode_allocs) = count_allocs(|| S0Snapshot::decode(&buf));
    assert_eq!(decode_allocs, 0, "decode alocou {decode_allocs} vezes");

    // ------------------------------------------------- divergência (sem LWW)
    let mut prev = gold();
    // tick monotônico: aceito
    let mut next = prev;
    next.tick += 1;
    assert_eq!(next.reconcile(&prev), None);
    // tick atrasado: rejeitado (não sobrescreve)
    let mut older = prev;
    older.tick = prev.tick.saturating_sub(1);
    assert_eq!(older.reconcile(&prev), Some(Divergence::OlderTick));
    // mesmo tick, conteúdo diferente: contradição tipada
    let mut divergent = prev;
    divergent.r_order = 0.5;
    assert_eq!(
        divergent.reconcile(&prev),
        Some(Divergence::SameTickDifferentDigest),
        "divergência não pode virar LWW"
    );
    prev.tick += 1;
    assert_eq!(prev.reconcile(&next), None, "tick maior aceito");
}
