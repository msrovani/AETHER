//! Gate do PLH no agente: shards `24 × ≤48`, consulta sem varredura linear,
//! `0` alocações no hot query e autoridade `<= 120` (nunca `Act`).

#![cfg(feature = "agent")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use aether_engine::agent::plh::PlhIndex;
use aether_engine::agent::{Action, AetherAgent, AgentConfig, ExpertId};
use aether_engine::core::phase_language::SHARD_CAP;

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

fn facts(n: usize) -> Vec<(String, String, String)> {
    (0..n)
        .map(|i| {
            let relation = if i % 2 == 0 { "r1" } else { "r2" };
            (format!("s{i}"), relation.to_string(), format!("o{i}"))
        })
        .collect()
}

#[test]
fn plh_indexa_e_consulta_por_shard() {
    let world = facts(24);
    let mut index = PlhIndex::new(&world);
    assert_eq!(index.dropped(), 0);
    assert!(index.max_load() <= SHARD_CAP, "load={}", index.max_load());
    for (subject, relation, object) in &world {
        let (value, sim) = index.query(subject, relation).expect("recall");
        assert_eq!(&value, object);
        assert!(sim > 0.0);
    }
    // O núcleo do hot query não aloca.
    let (_, allocs) = count_allocs(|| index.query_pair("s3", "r2").expect("pair"));
    assert_eq!(allocs, 0, "hot_query alocou {allocs} vezes");
}

#[test]
fn plh_respeita_o_teto_do_shard() {
    // 60 fatos no mesmo (sujeito, verbo): o acumulador guarda 48 e descarta 12.
    let world: Vec<(String, String, String)> = (0..60)
        .map(|i| ("same".to_string(), "r".to_string(), format!("o{i}")))
        .collect();
    let index = PlhIndex::new(&world);
    assert_eq!(index.max_load(), SHARD_CAP);
    assert_eq!(index.dropped(), 60 - SHARD_CAP);
}

#[test]
fn agente_usa_o_plh_no_fato_sem_conceder_act() {
    let dir = std::env::temp_dir().join(format!("aether_plh_gate_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("facts.jsonl");
    let world = facts(24);
    let text: String = world
        .iter()
        .map(|(s, r, o)| {
            format!("{{\"subject\":\"{s}\",\"relation\":\"{r}\",\"object\":\"{o}\"}}\n")
        })
        .collect();
    std::fs::write(&path, text).expect("facts");

    let mut agent = AetherAgent::new(AgentConfig {
        facts_path: path,
        ..AgentConfig::default()
    });
    let outcome = agent.ask_fact("s3", "r2");
    assert!(
        outcome.experts_used.contains(&ExpertId::Phase),
        "PLH nao foi consultado: {:?}",
        outcome.experts_used
    );
    assert_eq!(
        outcome.answer.as_ref().map(|c| c.value.as_str()),
        Some("o3")
    );
    assert_ne!(outcome.action, Action::Act, "PLH nao pode conceder Act");
    assert!(outcome.coherence.authority <= 120);
    let _ = std::fs::remove_dir_all(&dir);
}
