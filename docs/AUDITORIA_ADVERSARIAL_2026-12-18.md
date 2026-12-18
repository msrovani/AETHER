# Auditoria Adversarial — Ondas 1–3 + Hardening Pré-Commit (`0.9.13`)

**Data:** 2026-12-18  
**Versão:** `0.9.13` (patch; `1.0.0` segue bloqueada sem sanção HITL explícita).

## Bússola — Decisões HITL

1. **Autoridade `255` HITL em ambos os canais** (`aether-api` e MCP); `put` padrão permanece em `120` (quarentena/aprendizado).
2. **CVE:** mitigação por `cfg` serial (sem upgrade de `dalek`).
3. **Cap de `remember`:** `<= 120` sem segredo HITL.
4. **Multicast LAN:** mantido.
5. **Searx (`search.lumy.live`):** mantido.

## Resumo do que foi fechado

- **Onda 1 (Segurança / Fronteiras):** autoridade server-side em `verdict`/`decision`, HITL fail-closed (`>= 200` exige segredo do servidor; `local_trust` default `false` só em loopback), mitigação SSRF em `tools/http.rs` e isolamento de escopo em `sgdb` e `api`.
- **Onda 2 (Concorrência / Crash-consistency):** `SharedFrame` com seqlock atômico e escritor único (e `Unsupported` explícito fora do Windows), outbox `.tmp`/`.bak` sem janela de perda, sandbox de `fs.rs` sem seguir symlink + cap de 1 MiB, escrita de `stdin` com timeout e parser JSON único rejeitando chaves duplicadas.
- **Onda 3 (Gates honestos e propriedades):** `tests/properties_gate.rs` determinístico, revisão de gates (`sgdb_transport_guard_gate`, `api_integrity`, `api_backpressure_gate`, `t0_envelope_gate`, `e3_transplant_gate`, `f1_knowledge_bridge_gate`, `gpu_*_gate`, `b1/b2_gate`) e hardening de scripts/ferramentas (`scripts/*`, `tools/*`).
- **Pacote pré-commit 1–7:** `tools/deps_gate.py` + `data/dependency_allowlist.json` + `.github/workflows/ci.yml` em modo serial, `src/platform/job_object.rs` (Job Object no Windows para filhos do dashboard/transducer), ajustes em `aether-decision/src/pyo3_impl.rs`, e limpeza de `tests/agent_learn_gate.rs` para `AETHER_SGDB_SERVER_BIN` + `#[ignore]`.

## Validação

- Suíte de testes e gates executados localmente durante as ondas 1–3 e pacote pré-commit 1–7 (incluindo `properties_gate`, `sgdb_transport_guard_gate`, `api_integrity` e `deps_gate.py`).
- Release `0.9.13` versionada em `Cargo.toml` e registrada em `CHANGELOG.md`.

## Dívida residual conhecida

- `tests/agent_learn_gate.rs` (`replay_de_episodio_no_sgdb`): marcado com `#[ignore]` e parametrizado via `AETHER_SGDB_SERVER_BIN` (antes tinha caminho fixo `C:\Users\msrov\...`); requer binário `mcp_server` para rodar em integração.
- Lints pré-existentes de `clippy` fora do escopo desta auditoria permanecem para limpeza dedicada.
