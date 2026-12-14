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

`python tools/deps_gate.py` compara `Cargo.toml` com a allowlist e falha em
crate desconhecida. Ele é barato e roda no CI; entradas obsoletas são apenas
reportadas.

## Estado do ambiente (medido 2026-12-14)

| Capacidade | Crate aprovada | Disponibilidade real |
|---|---|---|
| `crypto` (Ed25519) | nenhuma | sem crate no cache local; `openssl` ausente no PATH |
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
