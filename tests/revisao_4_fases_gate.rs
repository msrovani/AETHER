//! Gate da revisão das 4 fases (W1–W3). Não promove F4/P6/E1/N6.

#![cfg(feature = "agent")]

use aether_engine::agent::experts::{fold_label, load_facts};
use aether_engine::agent::language::{GoalSchema, ParserPort};
use aether_engine::agent::{run_trio_turn, Action, AetherAgent, AgentConfig, Task, TrioOpts};
use std::path::PathBuf;

#[test]
fn casefold_brasil_e_brasil() {
    assert_eq!(fold_label("Brasil"), fold_label("brasil"));
    let mut agent = AetherAgent::new(AgentConfig::default());
    let a = agent.run(&Task::Fact {
        subject: "Brasil".into(),
        relation: "capital".into(),
    });
    let b = agent.run(&Task::Fact {
        subject: "brasil".into(),
        relation: "capital".into(),
    });
    assert_eq!(
        a.answer.as_ref().map(|c| c.value.as_str()),
        Some("Brasília")
    );
    assert_eq!(
        b.answer.as_ref().map(|c| c.value.as_str()),
        Some("Brasília")
    );
    assert_ne!(a.action, Action::Act);
    assert_ne!(b.action, Action::Act);
}

#[test]
fn corpus_p36_franca_portugal() {
    let facts = load_facts(&PathBuf::from("data/facts.jsonl"));
    assert!(facts
        .iter()
        .any(|(s, r, o)| s == "França" && r == "capital" && o == "Paris"));
    assert!(facts
        .iter()
        .any(|(s, r, o)| s == "Portugal" && r == "capital" && o == "Lisboa"));
    let mut agent = AetherAgent::new(AgentConfig::default());
    let fr = agent.run(&Task::Fact {
        subject: "França".into(),
        relation: "capital".into(),
    });
    let pt = agent.run(&Task::Fact {
        subject: "Portugal".into(),
        relation: "capital".into(),
    });
    assert_eq!(fr.answer.as_ref().map(|c| c.value.as_str()), Some("Paris"));
    assert_eq!(pt.answer.as_ref().map(|c| c.value.as_str()), Some("Lisboa"));
}

#[test]
fn atlantida_abstem() {
    let mut agent = AetherAgent::new(AgentConfig::default());
    let out = agent.run(&Task::Fact {
        subject: "Atlântida".into(),
        relation: "capital".into(),
    });
    assert_eq!(out.action, Action::Abstain);
    // Chat com goal fechado também abstém — doador não pode comer o abstain.
    let turn = run_trio_turn("qual a capital da Atlântida", &TrioOpts::default());
    assert_eq!(turn.verdict, "abstain");
}

#[test]
fn chat_capital_propose_sem_promote() {
    let turn = run_trio_turn(
        "qual a capital do Brasil",
        &TrioOpts {
            learn: true,
            ..TrioOpts::default()
        },
    );
    assert_eq!(turn.verdict, "propose");
    let ev = turn.evidence.to_text();
    assert!(!ev.contains("hitl_promote_enqueued\":true"));
    assert!(turn.content.to_lowercase().contains("bras"));
}

#[test]
fn parafrase_nao_zera_goal() {
    let mut parser = ParserPort::new();
    let report = parser.analyze("me diga a capital do Brasil", &GoalSchema::agent_default());
    let goal = report.goal.as_ref().expect("sujeito+relação fecham o goal");
    assert_eq!(goal.relation.as_deref(), Some("capital"));
    assert!(!report.is_oov());
    let turn = run_trio_turn("me diga a capital do Brasil", &TrioOpts::default());
    assert_eq!(turn.verdict, "propose");
    assert!(turn.content.to_lowercase().contains("bras"));
}

#[test]
fn dois_mais_dois_nao_e_capital() {
    let mut parser = ParserPort::new();
    let report = parser.analyze("2+2", &GoalSchema::agent_default());
    assert_eq!(
        report.goal.as_ref().and_then(|g| g.relation.as_deref()),
        Some("resultado")
    );
    assert_ne!(
        report.goal.as_ref().and_then(|g| g.relation.as_deref()),
        Some("capital")
    );
}

#[test]
fn dois_mais_dois_responde_4() {
    let turn = run_trio_turn("2+2", &TrioOpts::default());
    assert_ne!(turn.verdict, "abstain", "{}", turn.content);
    assert!(
        turn.content.contains('4'),
        "2+2 deve responder 4, veio: {}",
        turn.content
    );
    let quanto = run_trio_turn("quanto é 2+2", &TrioOpts::default());
    assert!(
        quanto.content.contains('4'),
        "quanto é 2+2 deve responder 4, veio: {}",
        quanto.content
    );
}

#[test]
fn pergunta_geral_alem_de_capital() {
    let agua = run_trio_turn("o que é água", &TrioOpts::default());
    assert!(
        agua.content.to_lowercase().contains("h2o"),
        "o que é água deve citar H2O, veio: {}",
        agua.content
    );
    let idioma = run_trio_turn("qual o idioma do Brasil", &TrioOpts::default());
    assert!(
        idioma.content.to_lowercase().contains("portugu"),
        "idioma do Brasil deve citar português, veio: {}",
        idioma.content
    );
    let python = run_trio_turn("o que é Python", &TrioOpts::default());
    assert!(
        python.content.to_lowercase().contains("linguagem"),
        "o que é Python deve citar linguagem, veio: {}",
        python.content
    );
    let aberto = run_trio_turn("quem descobriu a america", &TrioOpts::default());
    // Sem doador (cargo test): abstém. Com doador no produto: propose ≤ 96.
    if aberto.verdict == "abstain" {
        assert!(
            aberto.content.to_lowercase().contains("não sei") || aberto.content.contains("não sei")
        );
    } else {
        assert_eq!(aberto.verdict, "propose");
        assert!(!aberto.content.trim().is_empty());
        assert!(!aberto.content.to_lowercase().contains("authority\":255"));
    }
}

#[test]
fn sat_n65_abstem_no_agente() {
    let mut agent = AetherAgent::new(AgentConfig::default());
    let out = agent.satisfy(65, Vec::new());
    assert_eq!(out.action, Action::Abstain);
}

#[test]
fn parser_e_stopword_regressao() {
    let mut parser = ParserPort::new();
    let report = parser.analyze("qual e a capital do Brasil", &GoalSchema::agent_default());
    assert!(report.goal.is_some());
}
