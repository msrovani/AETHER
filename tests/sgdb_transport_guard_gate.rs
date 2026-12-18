//! Gate **T2/T3** — guarda de spawn stdio do SGDB (sem shell, sem `-Command`,
//! inclusive por caminho completo) e timeout real do `StdioTransport` contra
//! processo filho mudo.

#![cfg(feature = "sgdb")]

use std::time::{Duration, Instant};

use aether_engine::json::Json;
use aether_engine::knowledge::sgdb::client::open_transport;
use aether_engine::knowledge::sgdb::{SgdbError, StdioTransport, Transport};

#[test]
fn t2_stdio_rejeita_shells_duros() {
    let cfg = aether_engine::knowledge::sgdb::SgdbConfig::default();
    for spec in [
        "stdio:sh -c echo hi",
        "stdio:bash -c 'echo hi'",
        "stdio:cmd /c echo hi",
        "stdio:cmd.exe /c dir",
        "stdio:pwsh -NoProfile -Command dir",
        "stdio:zsh",
    ] {
        let err = open_transport(spec, &cfg).expect_err(spec);
        assert!(
            err.to_string().contains("shell não permitido"),
            "{spec}: {err}"
        );
    }
}

#[test]
fn t2_stdio_rejeita_path_completo_de_shell() {
    let cfg = aether_engine::knowledge::sgdb::SgdbConfig::default();
    for spec in [
        "stdio:/bin/sh -c echo",
        "stdio:/usr/bin/bash -c echo",
        r"stdio:C:\Windows\System32\cmd.exe /c dir",
        r"stdio:C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe -Command dir",
        r"stdio:C:\Tools\PowerShell\7\pwsh.exe -Command dir",
        "stdio:/usr/local/bin/pwsh -Command dir",
    ] {
        let err = open_transport(spec, &cfg).expect_err(spec);
        assert!(
            err.to_string().contains("shell não permitido")
                || err.to_string().contains("só aceita"),
            "{spec}: {err}"
        );
    }
}

#[test]
fn t2_stdio_rejeita_powershell_fora_do_shape() {
    let cfg = aether_engine::knowledge::sgdb::SgdbConfig::default();
    for spec in [
        "stdio:powershell -Command dir",
        "stdio:powershell -NoProfile -Command Get-Date",
        "stdio:powershell -EncodedCommand AAAA",
        "stdio:powershell -NoProfile -ExecutionPolicy Bypass -File x.ps1",
        "stdio:powershell.exe -File x.ps1",
    ] {
        let err = open_transport(spec, &cfg).expect_err(spec);
        assert!(
            err.to_string().contains("só aceita") || err.to_string().contains("não permitido"),
            "{spec}: {err}"
        );
    }
}

/// Auxiliar mudo (spawnado pelo próprio teste `t3_stdio_transport_timeout_em_child_mudo`).
#[test]
#[ignore = "auxiliar interno de processo mudo para testar timeout de StdioTransport"]
fn mute_child_helper() {
    if std::env::var("AETHER_TEST_MUTE_CHILD").as_deref() == Ok("1") {
        std::thread::sleep(Duration::from_secs(10));
    }
}

#[test]
fn t3_stdio_transport_timeout_em_child_mudo() {
    // Spawna o próprio binário de teste executando o helper mudo (zero deps externas).
    let exe = std::env::current_exe().expect("current_exe");
    std::env::set_var("AETHER_TEST_MUTE_CHILD", "1");
    let args = vec![
        "--exact".to_string(),
        "mute_child_helper".to_string(),
        "--ignored".to_string(),
        "--nocapture".to_string(),
    ];
    let mut transport = StdioTransport::spawn(exe.to_str().expect("utf8 exe"), &args)
        .expect("spawn child mudo")
        .with_timeout(Duration::from_millis(150));

    let req = Json::obj([
        ("jsonrpc", Json::str("2.0")),
        ("id", Json::num(1.0)),
        ("method", Json::str("ping")),
    ]);
    let t0 = Instant::now();
    let res = transport.call(&req);
    let elapsed = t0.elapsed();
    std::env::remove_var("AETHER_TEST_MUTE_CHILD");

    assert!(
        matches!(res, Err(SgdbError::Timeout)),
        "esperado SgdbError::Timeout em child mudo, veio: {res:?}"
    );
    assert!(
        elapsed < Duration::from_secs(3),
        "timeout demorou demais: {elapsed:?}"
    );
    // Drop mata e recolhe o child mudo sem pendurar.
    drop(transport);
}
