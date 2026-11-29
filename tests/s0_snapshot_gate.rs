//! Fase 4 — gate do contrato `S0Snapshot v1`.
//!
//! Verifica: bytes dourados exatos (layout congelado), CRC-32 que rejeita
//! corrupção, digest SHA-256 determinístico, **zero alocação** no encode/decode,
//! monotonicidade de `tick` e divergência tipada **sem LWW**.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use aether_engine::core::s0_snapshot::{
    crc32_ieee, Divergence, S0Snapshot, SnapshotError, FLAGS_OFFSET, FLAG_DEGRADED_LOCKED,
    NICHE_ROLE_OFFSET, SNAPSHOT_AUTH_TIERS, SNAPSHOT_BYTES, SNAPSHOT_CRC_SPAN,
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

/// Refaz o CRC para isolar a regra que se quer testar da checagem de CRC.
fn rehash(buf: &mut [u8; SNAPSHOT_BYTES]) {
    let crc = crc32_ieee(&buf[..SNAPSHOT_CRC_SPAN]);
    buf[SNAPSHOT_CRC_SPAN..].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn s0_campos_do_reservado_e_erros_tipados() {
    // ------------------- campos carvados do reservado (compatível com v1)
    assert_eq!(NICHE_ROLE_OFFSET, 37);
    assert_eq!(FLAGS_OFFSET, 38);
    let zero = S0Snapshot::at(1).encode();
    assert_eq!(
        zero[NICHE_ROLE_OFFSET..FLAGS_OFFSET + 2],
        [0u8; 3],
        "campos novos zerados preservam o frame dourado"
    );
    assert_eq!(
        gold().encode(),
        {
            let mut s = gold();
            s.niche_role = 0;
            s.flags = 0;
            s.encode()
        },
        "frame de campos zerados é idêntico ao congelado"
    );
    let mut carvado = gold();
    carvado.niche_role = 2;
    carvado.flags = FLAG_DEGRADED_LOCKED;
    let frame = carvado.encode();
    assert_eq!(frame[NICHE_ROLE_OFFSET], 2);
    assert_eq!(frame[37..40], [2, 1, 0], "niche_role + flags LE");
    assert_eq!(
        S0Snapshot::from_le_bytes(&frame).expect("frame valido"),
        carvado
    );
    assert_eq!(S0Snapshot::decode(&frame), Some(carvado));
    assert_ne!(
        carvado.content_digest(),
        gold().content_digest(),
        "campos novos entram no digest de conteúdo"
    );

    // ------------------------------------------ rejeições com motivo
    let base = gold().encode();
    let mut bad = base;
    bad[0] = b'X';
    assert_eq!(
        S0Snapshot::from_le_bytes(&bad),
        Err(SnapshotError::Magic { found: *b"XES0" })
    );
    let mut bad = base;
    bad[4] = 2;
    assert_eq!(
        S0Snapshot::from_le_bytes(&bad),
        Err(SnapshotError::Version { found: 2 })
    );
    let mut bad = base;
    bad[6] = 79;
    assert_eq!(
        S0Snapshot::from_le_bytes(&bad),
        Err(SnapshotError::Length { found: 79 })
    );
    let mut bad = base;
    bad[24] ^= 0x01;
    assert!(matches!(
        S0Snapshot::from_le_bytes(&bad),
        Err(SnapshotError::Crc { .. })
    ));
    let mut bad = base;
    bad[33] = 90;
    rehash(&mut bad);
    assert_eq!(
        S0Snapshot::from_le_bytes(&bad),
        Err(SnapshotError::AuthLadder {
            found: [90, 120, 128, 200]
        })
    );
    let mut bad = base;
    bad[NICHE_ROLE_OFFSET] = 3;
    rehash(&mut bad);
    assert_eq!(
        S0Snapshot::from_le_bytes(&bad),
        Err(SnapshotError::NicheRole { found: 3 })
    );
    assert_eq!(S0Snapshot::decode(&bad), None, "decode herda a validação");

    // ------------------------------------------------ zero-alloc mantido
    let (_, new_allocs) = count_allocs(|| S0Snapshot::from_le_bytes(&frame));
    assert_eq!(new_allocs, 0, "from_le_bytes alocou {new_allocs} vezes");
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
