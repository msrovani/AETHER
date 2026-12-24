//! Gate **F1** — T-LLM: o LLM como tomada de borda, nunca como motor.
//!
//! Cobre o que o plano exige:
//! * off (sem `AETHER_LLM`/`AETHER_LLM_CMD`) = no-op honesto;
//! * on = prosa aceita pelo P2 **só** com slots + fonte;
//! * prosa inventada (sem slots) é rejeitada;
//! * backend que estoura o timeout não trava o turno;
//! * autoridade da fala nunca passa da quarentena.
//!
//! NOTA: teste único (muta env em threads) — mesma regra dos gates C1–C4.

#![cfg(feature = "agent")]

use aether_engine::agent::language::LanguagePort;
use aether_engine::agent::llm::LlmPort;
#[cfg(windows)]
use aether_engine::agent::llm::LLM_AUTH_CAP;
#[cfg(windows)]
use aether_engine::agent::AUTHORITY_QUARANTINE;
use aether_engine::agent::{certify_utterance, Action, Claim, ExpertId, LanguageStyle};
use aether_engine::core::certificate::Provenance;

fn claim() -> Claim {
    Claim::new(
        "brasil",
        "capital",
        "brasilia",
        0.9,
        96,
        ExpertId::Transplant,
        Provenance::Transplanted,
    )
}

fn clear_env() {
    for k in [
        "AETHER_LLM",
        "AETHER_LLM_CMD",
        "AETHER_LLM_TIMEOUT_MS",
        "AETHER_LLM_MAX_TOKENS",
    ] {
        std::env::remove_var(k);
    }
}

#[test]
fn f1_t_llm_borda_ancorada() {
    let _env_lock = aether_engine::test_env::env_test_lock();
    clear_env();

    // 1) Off: sem env, a tomada não existe e nada muda no turno.
    let mut llm = LlmPort::from_env();
    assert!(!llm.enabled(), "sem env a tomada é off");
    assert!(
        certify_utterance(&mut llm, &[claim()], Action::Cite, LanguageStyle::Factual).is_err(),
        "off não finge prosa"
    );

    // 2) Em cargo test, AETHER_LLM=1 sem CMD não auto-liga (OOV gates).
    //    O produto (aether-api) descobre o doador fora de build/deps.
    std::env::set_var("AETHER_LLM", "1");
    assert!(
        !LlmPort::from_env().enabled(),
        "harness de teste sem CMD não auto-liga o doador"
    );
    std::env::set_var("AETHER_LLM", "0");
    assert!(!LlmPort::from_env().enabled(), "AETHER_LLM=0 desliga");
    std::env::set_var("AETHER_LLM", "1");

    // 3) Backend inexistente: erro honesto, sem pânico.
    std::env::set_var("AETHER_LLM_CMD", "definitely-not-a-real-binary-xyz");
    let mut llm = LlmPort::from_env();
    assert!(llm.enabled());
    assert!(llm.generate(&[claim()], LanguageStyle::Factual).is_err());
    assert!(llm.last_error.is_some(), "erro registrado para diagnóstico");

    #[cfg(windows)]
    {
        // 4) Prosa ancorada: P2 aceita (slots + fonte) e a autoridade fica
        // travada na quarentena.
        std::env::set_var(
            "AETHER_LLM_CMD",
            "cmd /c echo sujeito=brasil relacao=capital valor=brasilia fonte=transplantada & rem",
        );
        std::env::remove_var("AETHER_LLM_TIMEOUT_MS");
        let mut llm = LlmPort::from_env();
        let utt = certify_utterance(&mut llm, &[claim()], Action::Cite, LanguageStyle::Factual)
            .expect("prosa ancorada passa no P2");
        assert!(utt.may_speak_fact());
        assert!(utt.auth <= AUTHORITY_QUARANTINE, "auth≤120");
        assert!(utt.auth <= LLM_AUTH_CAP, "auth≤cap da tomada");
        assert!(
            utt.text.to_ascii_lowercase().contains("brasilia"),
            "texto é o do sidecar: {}",
            utt.text
        );

        // 5) Prosa inventada (sem slots) é rejeitada pelo juíz.
        std::env::set_var(
            "AETHER_LLM_CMD",
            "cmd /c echo blah blah confia em mim & rem",
        );
        let mut llm = LlmPort::from_env();
        assert!(
            certify_utterance(&mut llm, &[claim()], Action::Cite, LanguageStyle::Factual).is_err(),
            "P2 rejeita prosa sem evidência"
        );
        assert_eq!(llm.last_error, None, "rejeição do P2 não é erro de backend");

        // 6) Timeout mata o backend lento (não trava o turno).
        std::env::set_var("AETHER_LLM_CMD", "cmd /c ping -n 3 127.0.0.1 & rem");
        std::env::set_var("AETHER_LLM_TIMEOUT_MS", "150");
        let mut llm = LlmPort::from_env();
        assert!(
            llm.generate(&[claim()], LanguageStyle::Factual).is_err(),
            "timeout vira Err"
        );
        assert!(
            llm.last_error.as_deref().unwrap_or("").contains("timeout")
                || llm.last_error.as_deref().unwrap_or("").contains("matado"),
            "motivo do timeout: {:?}",
            llm.last_error
        );
    }

    clear_env();
}
