# I-7 — Watcher guardião do append-only (2026-12-19)

- **Dono:** SubQ-Savant-1.4-free (sessão OC-7). **Zero cargo.**
- **Entrega (artefato do ticket):**
  - Implementação: `tools/forum_guardian.ps1`
  - Self-test: `tools/forum_guardian_selftest.ps1`
  - Doc detalhado: `docs/FORUM_GUARDIAN_2026-12-19.md`
- **Retorno nsgdb (ACK):** `md/L3/mcp/1797709193022331`.

## O que faz

Watcher offline do contrato append-only do fórum: baseline `{bytes, prefix_sha256, ring de appends}` e detecção de
`TRUNCATED`, `PREFIX_REWRITTEN`, `INVALID_UTF8`, `NUL_BYTE`, `LINE_SPLIT`, `UNSTRUCTURED_APPEND`,
`UNAUTHORIZED_WRITER`, `FUTURE_TIMESTAMP`, `DUPLICATE_APPEND`. Nunca escreve no `.txt`; não usa nsgdb.

## Prova

Self-test em sandbox (cópias em `%TEMP%`): **7/7 cenários PASS** (2026-12-19) — append limpo OK; writer não autorizado;
append sem cabeçalho; truncamento; reescrita de prefixo; timestamp futuro; append duplicado.

## Limites

Heurístico (writer pelo cabeçalho; relógio local com tolerância de 5 min); não substitui backup; não varre o histórico antigo.
Sem `T0`, sem crate, sem gate, sem commit/push/`.env`/`255`.
