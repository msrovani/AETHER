# Política de dependências (allowlist por feature)

> Decisão de 2026-12-14. O núcleo continua sem dependências novas por padrão;
> capacidade nova entra por **bucket de feature** auditado, nunca no default.

## Regra

1. `Cargo.toml [dependencies]` só pode conter crates presentes em
   `data/dependency_allowlist.json`.
2. Buckets de capacidade (`crypto`, `embed`, `mmap`, `sandbox`) começam
   **vazios**: vazio significa "nenhuma crate aprovada".
3. Uma crate só entra no bucket depois de:
   - proposta com nome, versão, licença, hash/vendor e árvore transitiva;
   - revisão de cadeia de suprimentos (origem, mantenedor, `cargo audit`);
   - feature flag **off** por default;
   - atualização deste documento e da allowlist;
   - sanção HITL (`255`) para a inclusão.
4. Nenhuma crate entra no fecho do `T0` sem o gate do envelope
   (`docs/T0_ENVELOPE.md`).

## Gate

`python tools/deps_gate.py` (job `deps-gate` em todo push/PR) valida:

- dependências diretas de `Cargo.toml` contra `data/dependency_allowlist.json`;
- **todo o fecho transitivo** do `Cargo.lock`: membros do workspace, origem
  (somente crates.io ou path do workspace), checksum e versões resolvidas;
- **advisories conhecidos** (RustSec/OSV relevantes) sobre o lock inteiro, com
  faixa introduzida/corrigida;
- **buckets por feature**: uma crate opcional só é habilitada pela feature do
  seu bucket (`crypto`, `embed`, `mmap`, `sandbox` etc.), e bucket vazio não
  habilita nada.

Entradas **obsoletas** da allowlist são **falha** (fail-closed), não aviso. O
relatório em JSON traz `ok`, `violations`, `advisories` e `stale_allowlist`. O
job `audit` (RustSec) continua no CI agendado.

## Estado do ambiente (medido 2026-12-14; crypto atualizado 2026-12-16)

| Capacidade | Crate aprovada | Disponibilidade real |
|---|---|---|
| `crypto` (Ed25519) | `ed25519-dalek 2.2` | no cache; `api::receipt::{sign,verify}` in-process com a feature `crypto` (opt-in), `openssl` como fallback |
| `embed` (BGE-M3 / Qwen3) | nenhuma | pesos Qwen3-Embedding-0.6B em cache HF; BGE-M3 ausente; runtime Python sem `torch` |
| `mmap` | nenhuma | Windows resolvido por FFI em `src/platform/s0_mmap.rs`; Unix exigiria crate |
| `sandbox` (wasmi) | nenhuma | crate ausente |

## Preferência: sidecar antes de crate

Para modalidades que já têm processo externo (LLM, embedding), a preferência é
o padrão **sidecar** (`LlmPort`): JSON stdin/stdout, sem crate nova no
`Cargo.toml`, autoridade `<= 120`. Só quando o sidecar não serve (ex.: criptografia
que precisa estar no processo do servidor) se propõe uma crate.

## O que não muda

O `T0` continua sem `Vec`/`String`/I/O e com `0 B` em `step_into`; a feature
`default` não ganha dependência nova.
