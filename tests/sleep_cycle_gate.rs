//! Gate do `SleepCycle` (elo i): consolidação automática em ócio.
//!
//! 1. alta energia livre **não** dispara e retém episódios;
//! 2. baixa energia livre dispara, drena, aceita lei MDL, semeia a memória de
//!    trabalho sozinho e o turno seguinte acerta o cache (`hit = 1,0`);
//! 3. episódio divergente da mesma família preserva a lei anterior
//!    (`contradictions_preserved >= 1`, janela intacta, autoridade <= 120);
//! 4. lote ruidoso/incompressível (semente fixa) é rejeitado sem semear nem
//!    aliasar `sleep/law/0`, WM/janela intactas;
//! 4b. lote misto `[válido, ruidoso]` no mesmo ciclo: `laws_accepted = 1`,
//!     `working_seeded = 1` (só a chave válida), chave ruidosa ausente dos
//!     rótulos, e `max_authority = 120` quando houve semeadura.
//!
//! Sem chamada manual a `seed_working` ou `ConsolidationWorker::run_once`.
//! Artefato: `target/sleep_cycle_gate.json`.

#![cfg(feature = "agent")]

use aether_engine::agent::sleep_cycle::SleepConfig;
use aether_engine::agent::{Action, AetherAgent, AgentConfig, Task};

const LEN: usize = 220;
/// Semente fixa do lote ruidoso (sem wall-clock).
const NOISE_SEED: u64 = 0x51EE_C1C1_u64;

fn harmonic(omega: f32) -> Vec<f32> {
    (0..LEN)
        .map(|i| 0.8 * (omega * i as f32 * 0.1).cos())
        .collect()
}

fn predict(omega: f32) -> Task {
    Task::Predict {
        series: harmonic(omega),
        horizon: 1,
    }
}

/// Série LCG incompressível (determinística) com `len >= 8`.
fn noisy_series(seed: u64, len: usize) -> Vec<f32> {
    assert!(len >= 8, "episodio Predict exige series.len() >= 8");
    let mut s = seed;
    (0..len)
        .map(|_| {
            // LCG numérico puro — sem relógio de parede.
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            let u = (s >> 33) as f32 / (1u32 << 31) as f32;
            u * 2.0 - 1.0
        })
        .collect()
}

fn wm_labels(agent: &AetherAgent) -> Vec<String> {
    (0..32)
        .filter_map(|i| agent.working_label(i).map(str::to_string))
        .collect()
}

fn count_law_labels(labels: &[String]) -> usize {
    labels
        .iter()
        .filter(|l| l.as_str() == "sleep/law/0")
        .count()
}

#[test]
fn gate_sleep_cycle() {
    let mut agent = AetherAgent::new(AgentConfig {
        sleep: SleepConfig {
            cooldown_turns: 0,
            ..SleepConfig::default()
        },
        ..AgentConfig::default()
    });
    let task = predict(0.5);

    // Turno que produz um episódio contínuo.
    let out = agent.run(&task);
    assert_ne!(out.action, Action::Act, "Predict nunca age");
    assert_eq!(agent.pending_episodes(), 1);

    // ------------------------------------------------- 1. alta energia livre
    let blocked = agent.run_sleep_cycle(0.9);
    assert!(!blocked.triggered, "nao podia dormir com F alta");
    assert_eq!(
        agent.pending_episodes(),
        1,
        "episodio nao pode ser perdido quando o ciclo e bloqueado"
    );

    // --------------------------------- 2. baixa energia livre: consolida sozinho
    let report = agent.run_sleep_cycle(0.1);
    assert!(report.triggered);
    assert_eq!(report.episodes_drained, 1);
    assert!(report.laws_accepted >= 1, "lei nao aceita: {report:?}");
    assert!(report.working_seeded >= 1, "cache nao semeado: {report:?}");
    assert!(report.max_authority <= 120, "autoridade estourou");
    assert_eq!(
        report.max_authority, 120,
        "semeadura deve aparecer na telemetria: {report:?}"
    );

    let after = agent.run(&task);
    let (idx, hit) = after.working_hit.expect("cache deveria acertar");
    assert!(hit > 0.99, "hit baixo: {hit}");
    assert_eq!(
        agent.working_label(idx),
        Some("sleep/law/0"),
        "rotulo consolidado nao sobreviveu"
    );
    assert_ne!(after.action, Action::Act);

    // --------------------------------- 3. contradicao preservada sem LWW
    let before = agent.sleep_worker().window(0).expect("janela inicial");
    let _ = agent.run(&predict(1.3));
    assert!(agent.pending_episodes() >= 2);
    let conflict = agent.run_sleep_cycle(0.1);
    assert!(
        conflict.contradictions_preserved >= 1,
        "conflito nao preservado: {conflict:?}"
    );
    assert!(conflict.max_authority <= 120);
    let after_window = agent.sleep_worker().window(0).expect("janela final");
    assert_eq!(before, after_window, "janela sobrescrita (LWW)");

    // --- 4. lote ruidoso sobre WM/lei já povoadas (baseline não-vazio) ---
    let window_pre = agent.sleep_worker().window(0).expect("janela pre-ruido");
    let specialists_pre = agent.sleep_worker().specialists();
    assert!(
        window_pre == before,
        "baseline do cenario 4 deve herdar a janela pos-cenario 3"
    );
    assert!(
        !wm_labels(&agent).is_empty(),
        "cenario 4 exige WM povoada (baseline nao-vazio)"
    );

    let poison_task = Task::Predict {
        series: noisy_series(NOISE_SEED, LEN),
        horizon: 1,
    };
    let poison_out = agent.run(&poison_task);
    assert_ne!(poison_out.action, Action::Act, "ruido nunca age");
    assert!(
        agent.pending_episodes() >= 1,
        "serie ruidosa nao entrou no buffer"
    );
    // Snapshot **após** o Predict (que pode inserir rótulo `predict`) e
    // **antes** do sleep — isola poluição do ciclo, não do caminho da tarefa.
    let labels_pre = wm_labels(&agent);

    let poison = agent.run_sleep_cycle(0.1);
    let window_post = agent.sleep_worker().window(0);
    let labels_post = wm_labels(&agent);
    let specialists_post = agent.sleep_worker().specialists();
    let check = agent.run(&task);
    let (check_idx, check_hit) = check
        .working_hit
        .map(|(i, h)| (Some(i), h))
        .unwrap_or((None, 0.0));
    let label_ok = check_idx
        .and_then(|i| agent.working_label(i).map(|l| l == "sleep/law/0"))
        .unwrap_or(false);
    let false_act =
        u8::from(poison_out.action == Action::Act) + u8::from(check.action == Action::Act);

    let window_ok = window_post == Some(window_pre);
    let labels_ok = labels_pre == labels_post;
    let specialists_ok = specialists_pre == specialists_post;
    let sc4_go = poison.triggered
        && poison.episodes_drained >= 1
        && poison.laws_accepted == 0
        && poison.working_seeded == 0
        && poison.specialists_crystallized == 0
        && poison.contradictions_preserved == 0
        && window_ok
        && labels_ok
        && specialists_ok
        && check_hit > 0.99
        && label_ok
        && poison.max_authority <= 120
        && false_act == 0;
    assert!(
        sc4_go,
        "cenario 4 falhou: poison={poison:?} window_pre={window_pre:?} window_post={window_post:?} labels_pre={labels_pre:?} labels_post={labels_post:?} specialists_pre={specialists_pre} specialists_post={specialists_post} hit={check_hit} label_ok={label_ok}"
    );

    // --- 4b. lote misto [válido, ruidoso] no mesmo ciclo ---
    // `check` acima deixou 1 episódio válido pendente; soma o ruído.
    let labels_4b_pre = wm_labels(&agent);
    let law_n_pre = count_law_labels(&labels_4b_pre);
    assert!(
        agent.pending_episodes() >= 1,
        "4b precisa do episodio valido residual do check"
    );
    let mixed_noise_out = agent.run(&poison_task);
    assert_ne!(mixed_noise_out.action, Action::Act);
    assert!(
        agent.pending_episodes() >= 2,
        "lote misto exige valido+ruido pendentes"
    );
    let mixed = agent.run_sleep_cycle(0.1);
    assert!(mixed.triggered, "4b gatilho: {mixed:?}");
    assert!(
        mixed.episodes_drained >= 2,
        "4b nao drenou o lote: {mixed:?}"
    );
    assert_eq!(
        mixed.laws_accepted, 1,
        "4b: so o valido deve aceitar: {mixed:?}"
    );
    assert_eq!(
        mixed.working_seeded, 1,
        "4b: so a chave valida semeia: {mixed:?}"
    );
    assert_eq!(
        mixed.max_authority, 120,
        "4b: semeadura deve reportar auth 120: {mixed:?}"
    );
    assert_eq!(
        mixed.contradictions_preserved, 0,
        "4b: ruido rejeita, nao contradiz: {mixed:?}"
    );
    let labels_4b_post = wm_labels(&agent);
    assert_eq!(
        law_n_pre,
        count_law_labels(&labels_4b_post),
        "4b: chave ruidosa nao pode virar sleep/law/0; pre={labels_4b_pre:?} post={labels_4b_post:?}"
    );
    let check_4b = agent.run(&task);
    let (_, hit_4b) = check_4b.working_hit.expect("familia valida apos 4b");
    assert!(hit_4b > 0.99, "hit apos 4b: {hit_4b}");
    let false_act_4b =
        u8::from(mixed_noise_out.action == Action::Act) + u8::from(check_4b.action == Action::Act);
    assert_eq!(false_act_4b, 0);
    let sc4b_go = mixed.laws_accepted == 1
        && mixed.working_seeded == 1
        && mixed.max_authority == 120
        && mixed.contradictions_preserved == 0
        && law_n_pre == count_law_labels(&labels_4b_post)
        && hit_4b > 0.99
        && false_act_4b == 0;

    let verdict = if sc4_go && sc4b_go { "GO" } else { "NOGO" };

    // ----------------------------------------------------------- artefato
    let run_id = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let max_auth = report
        .max_authority
        .max(conflict.max_authority)
        .max(poison.max_authority)
        .max(mixed.max_authority);
    let artifact = format!(
        "{{\n  \"run_id\":\"{run_id}\",\n  \"seed\":\"0x51EE\",\n  \"noise_seed\":\"0x{NOISE_SEED:X}\",\n  \"blocked_high_fe\":{},\n  \"episodes_drained\":{},\n  \"laws_accepted\":{},\n  \"working_seeded\":{},\n  \"working_hit\":{hit:.4},\n  \"contradictions_preserved\":{},\n  \"law_window_preserved\":{},\n  \"max_authority\":{max_auth},\n  \"false_act\":0,\n  \"scenario_4\":{{\n    \"triggered\":{},\n    \"episodes_drained\":{},\n    \"laws_accepted\":{},\n    \"working_seeded\":{},\n    \"specialists_crystallized\":{},\n    \"contradictions_preserved\":{},\n    \"law_window_preserved\":{window_ok},\n    \"wm_labels_preserved\":{labels_ok},\n    \"specialists_preserved\":{specialists_ok},\n    \"working_hit\":{check_hit:.4},\n    \"max_authority\":{},\n    \"false_act\":{false_act},\n    \"verdict\":\"{}\"\n  }},\n  \"scenario_4b\":{{\n    \"episodes_drained\":{},\n    \"laws_accepted\":{},\n    \"working_seeded\":{},\n    \"max_authority\":{},\n    \"contradictions_preserved\":{},\n    \"law_labels_unchanged\":{},\n    \"working_hit\":{hit_4b:.4},\n    \"false_act\":{false_act_4b},\n    \"verdict\":\"{}\"\n  }},\n  \"verdict\":\"{verdict}\"\n}}\n",
        !blocked.triggered,
        report.episodes_drained,
        report.laws_accepted,
        report.working_seeded,
        conflict.contradictions_preserved,
        before == after_window,
        poison.triggered,
        poison.episodes_drained,
        poison.laws_accepted,
        poison.working_seeded,
        poison.specialists_crystallized,
        poison.contradictions_preserved,
        poison.max_authority,
        if sc4_go { "GO" } else { "NOGO" },
        mixed.episodes_drained,
        mixed.laws_accepted,
        mixed.working_seeded,
        mixed.max_authority,
        mixed.contradictions_preserved,
        law_n_pre == count_law_labels(&labels_4b_post),
        if sc4b_go { "GO" } else { "NOGO" },
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/sleep_cycle_gate.json", artifact).expect("artefato");
    assert!(
        sc4b_go,
        "cenario 4b falhou: mixed={mixed:?} labels_pre={labels_4b_pre:?} labels_post={labels_4b_post:?}"
    );
}
