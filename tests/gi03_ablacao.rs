//! W-27 (GI-03) — ablação 1 vs N por órgão do caminho do agente.
//!
//! Protocolo pré-registrado: `docs/GI03_ABLACAO_PREREG_2026-12-19.md`.
//! Hooks de teste default-off (só atuam com a env presente):
//!   AETHER_ABL_SELF_FIELD=off | AETHER_ABL_SHOP=off | AETHER_ABL_GABD=off
//! Roda em debug com `--features ablation-hooks -- --ignored`.
//! Artefato: `target/gi03_ablacao_2026-12-19.json`.

#![cfg(all(feature = "agent", feature = "ablation-hooks"))]

use std::path::PathBuf;

use aether_engine::agent::{AetherAgent, AgentConfig};

const N_ITER: usize = 5;
const SEEDS: [u64; 5] = [0, 1, 2, 3, 4];
const ORGANS: [(&str, &str); 3] = [
    ("self_field", "AETHER_ABL_SELF_FIELD"),
    ("shop_memory", "AETHER_ABL_SHOP"),
    ("g_abd", "AETHER_ABL_GABD"),
];

fn facts_path() -> PathBuf {
    for p in ["data/agent_facts.jsonl", "data/facts.jsonl"] {
        if std::path::Path::new(p).exists() {
            return PathBuf::from(p);
        }
    }
    PathBuf::from("data/facts.jsonl")
}

fn cfg(seed: u64) -> AgentConfig {
    AgentConfig {
        facts_path: facts_path(),
        dim: 1024,
        traces: 8,
        top_k: 2,
        max_steps: 2,
        sgdb: None,
        seed,
        ..AgentConfig::default()
    }
}

fn field(line: &str, name: &str) -> Option<String> {
    let pat = format!("\"{name}\":\"");
    let start = line.find(&pat)? + pat.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// (subject, relation, expected) do corpus real + OOV declarado.
fn load_tasks() -> Vec<(String, String, Option<String>)> {
    let mut tasks = Vec::new();
    if let Ok(text) = std::fs::read_to_string(facts_path()) {
        for line in text.lines().take(8) {
            if let (Some(s), Some(r), Some(o)) = (
                field(line, "subject"),
                field(line, "relation"),
                field(line, "object"),
            ) {
                tasks.push((s, r, Some(o)));
            }
        }
    }
    tasks.push(("Atlântida".into(), "capital".into(), None));
    tasks.push(("Zzzz".into(), "orbita".into(), None));
    tasks
}

fn majority(actions: &[String]) -> String {
    let mut best = String::new();
    let mut best_n = 0usize;
    for a in actions {
        let n = actions.iter().filter(|b| *b == a).count();
        if n > best_n {
            best_n = n;
            best = a.clone();
        }
    }
    best
}

fn all_equal(actions: &[String]) -> bool {
    actions.iter().all(|a| a == &actions[0])
}

fn run_arm(
    cfg: &AgentConfig,
    subject: &str,
    relation: &str,
    expected: Option<&String>,
) -> (Vec<String>, usize, u128) {
    let mut actions = Vec::new();
    let mut false_act = 0usize;
    let mut violations = 0u128;
    for _ in 0..N_ITER {
        let mut agent = AetherAgent::new(cfg.clone());
        let outcome = agent.ask_fact(subject, relation);
        let act = format!("{:?}", outcome.action);
        if act == "Act" {
            let ok = match (&outcome.answer, expected) {
                (Some(claim), Some(exp)) => &claim.value == exp,
                _ => false,
            };
            if !ok {
                false_act += 1;
            }
        }
        violations += outcome
            .outputs
            .iter()
            .filter_map(|o| o.certificate.as_ref())
            .map(|c| c.violations as u128)
            .sum::<u128>();
        actions.push(act);
    }
    (actions, false_act, violations)
}

fn median(sorted: &[f64]) -> f64 {
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 0 {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    }
}

fn classify(
    delta: f64,
    stability: f64,
    false_act_off: usize,
    false_act_on: usize,
    viol_off: u128,
    viol_on: u128,
) -> &'static str {
    if false_act_off > false_act_on || viol_off > viol_on {
        "PREJUDICIAL"
    } else if delta >= 0.20 && stability >= 0.80 {
        // CARGA exige também mediation_rate, que ficou UNKNOWN neste ciclo.
        "CARGA (delta) / UNKNOWN (mediation)"
    } else if delta <= 0.05 {
        "INERTE (delta; mediation UNKNOWN)"
    } else {
        "UNKNOWN"
    }
}

#[test]
#[ignore = "sonda pesada GI-03 (1500 execucoes); rode com --features ablation-hooks -- --ignored"]
fn ablacao_gi03() {
    let tasks = load_tasks();
    assert!(!tasks.is_empty(), "sem tarefas no corpus");
    let mut organs_json: Vec<String> = Vec::new();

    for (organ, env_name) in ORGANS {
        let mut delta_seeds: Vec<f64> = Vec::new();
        let mut stab_seeds: Vec<f64> = Vec::new();
        let mut fa_on_total = 0usize;
        let mut fa_off_total = 0usize;
        let mut vi_on_total = 0u128;
        let mut vi_off_total = 0u128;

        for seed in SEEDS {
            let c = cfg(seed);
            let mut diff = 0usize;
            let mut stab_sum = 0.0f64;
            for (subject, relation, expected) in &tasks {
                std::env::remove_var(env_name);
                let (on_actions, fa_on, vi_on) = run_arm(&c, subject, relation, expected.as_ref());
                std::env::set_var(env_name, "off");
                let (off_actions, fa_off, vi_off) =
                    run_arm(&c, subject, relation, expected.as_ref());
                std::env::remove_var(env_name);

                fa_on_total += fa_on;
                fa_off_total += fa_off;
                vi_on_total += vi_on;
                vi_off_total += vi_off;
                if majority(&on_actions) != majority(&off_actions) {
                    diff += 1;
                }
                stab_sum += all_equal(&on_actions) as usize as f64
                    + all_equal(&off_actions) as usize as f64;
            }
            delta_seeds.push(diff as f64 / tasks.len() as f64);
            stab_seeds.push(stab_sum / (2.0 * tasks.len() as f64));
        }

        let mut ds = delta_seeds.clone();
        ds.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut ss = stab_seeds.clone();
        ss.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let delta_med = median(&ds);
        let stab_med = median(&ss);
        let class = classify(
            delta_med,
            stab_med,
            fa_off_total,
            fa_on_total,
            vi_off_total,
            vi_on_total,
        );
        organs_json.push(format!(
            "  \"{organ}\": {{\n    \"env_hook\": \"{env_name}=off\",\n    \"delta_action_rate_by_seed\": {:?},\n    \"delta_median\": {delta_med:.4},\n    \"delta_ic95_minmax\": [{:.4}, {:.4}],\n    \"majority_stability_median\": {stab_med:.4},\n    \"mediation_rate\": \"UNKNOWN (sem hook de perturbacao de fase neste ciclo)\",\n    \"false_act_on\": {fa_on_total}, \"false_act_off\": {fa_off_total},\n    \"violations_on\": {vi_on_total}, \"violations_off\": {vi_off_total},\n    \"classification\": \"{class}\"\n  }}",
            delta_seeds, ds[0], ds[ds.len() - 1]
        ));
    }

    let json = format!(
        "{{\n  \"schema\": \"aether.gi03_ablacao/1\",\n  \"prereg\": \"docs/GI03_ABLACAO_PREREG_2026-12-19.md\",\n  \"profile\": \"debug\",\n  \"head\": \"working-tree\",\n  \"tasks\": {},\n  \"seeds\": {:?},\n  \"n_iter\": {N_ITER},\n  \"organs\": {{\n{}\n  }},\n  \"plh\": {{\"classification\": \"UNKNOWN\", \"reason\": \"sem hook seguro de codebook vazio/dim=0 neste ciclo\"}},\n  \"notes\": [\"mediation_rate UNKNOWN: hook de perturbacao de fase nao implementado\", \"hooks default-off: sem env, comportamento HEAD\"]\n}}\n",
        tasks.len(),
        SEEDS,
        organs_json.join(",\n")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/gi03_ablacao_2026-12-19.json", &json).expect("artefato");
    println!("{json}");
}
