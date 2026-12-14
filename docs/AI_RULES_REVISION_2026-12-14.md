# Revisão das regras de IA — registro de custódia (2026-12-14)

> **Mandato:** aprovação do usuário (dono do projeto) para as 9 revisões propostas.
> **Limite de autoridade:** aprovação em chat **não** cunha `255`. A escada do
> projeto exige que sanção humana chegue pelo segredo do servidor
> (`x-aether-hitl` / `AETHER_HITL_TOKEN`). Tudo que não exige `255` foi
> aplicado com autoridade de desenvolvimento (`<= 120`); o que exige `255`
> fica implementado atrás do gate e pendente do token.

## 0. Cadeia de custódia

Cada regra pode viver em até cinco elos, do mais forte ao mais fraco:

1. `AGENTS.md` (instrução do projeto);
2. `ARCHITECTURE.md` e `docs/` (doutrina e planos);
3. constantes e checagens em `src/` (a regra executável);
4. gates em `tests/` (a prova);
5. memória durável `neural-sgdb` (evidência com autoridade).

Uma revisão só está "aplicada" quando todos os elos que a executam foram
atualizados. Este documento registra o estado elo a elo.

## 1. Estado por revisão

| # | Revisão | Elos | Status | Autoridade |
|---|---|---|---|---|
| 1 | Allowlist auditada de dependências por feature (`crypto`, `embed`, `mmap`) | `AGENTS.md`, `Cargo.toml`, CI | **Política registrada**; adicionar crate exige revisão de cadeia de suprimentos | `255` para promover |
| 2 | Mecanismo real da 2ª cadeia de corroboração | `src/agent/provenance.rs`, gates | **Aberto** — a regra de `128` está certa; falta o produtor da 2ª raiz por domínio | `<= 200` |
| 3 | Supervisor de mitose (spawn + `ScopeId` + reconciliação) | `src/platform/mitosis.rs`, `src/bin`, SGDB | **Plano feito**; spawn não implementado | `<= 200` |
| 4 | `T0` como envelope, não o número `81,3 µs` | `ARCHITECTURE.md`, `docs/` | **Aplicado** (documento) | `<= 120` |
| 5 | `PolicyMemory` separada da memória factual | `src/agent/policy.rs`, gate | **Implementado** (gate HITL por token) + serialização JSON; recarga de arquivo capa em `200` e exige re-sanção | `255` só com token |
| 6| Camada de sonda exploratória separada de gate de claim | `AGENTS.md` | **Aplicado** (doutrina) | `<= 120` |
| 7 | Resolução canônica de escopo | `src/api/mod.rs` | **Parcial** — `/agent` já usa token/corpo; função única pendente | `<= 120` |
| 8 | Tipos unificados de divergência (anti-LWW) | `ARCHITECTURE.md` | **Aplicado** (documento); unificação de tipos pendente | `<= 120` |
| 9 | Métrica de aquisição no lugar de `ACQ 100` | `docs/`, `src/agent/scorecard.rs` | **Parcial** — registrada a métrica; scorecard não trocado | `<= 120` |

## 2. O que foi aplicado agora

- `AGENTS.md`: sonda exploratória vs gate de claim; política de dependências;
  `PolicyMemory`; envelope do `T0`; divergência unificada; métrica de aquisição.
- `ARCHITECTURE.md`: `81,3 µs` explicitado como **orçamento de referência**, com
  o invariante operacional sendo o envelope de 10 ms + `0 B` em `step_into` +
  working set `<= 1,25 MB`.
- `src/agent/policy.rs` + `tests/policy_memory_gate.rs`: política `120` sem
  token, `255` apenas com `hitl_ok`, e política sancionada imutável por
  proposta.

## 3. O que depende do token HITL

- Gravar uma `PolicyMemory` com autoridade `255`.
- Promover qualquer regra ou memória a `255` no `neural-sgdb`.
- Adicionar dependência criptográfica/embedding à allowlist (também exige
  revisão de cadeia de suprimentos).

Sem o segredo do servidor, o estado máximo é `120` e a promoção é recusada —
o mesmo contrato da `Authority::hitl(token_ok)`.

### 3.1 Revisão pós-HITL (2026-12-14)

Com o canal HITL configurado no servidor e a sanção explícita do dono:

| Item | Estado agora |
|---|---|
| Promoção da revisão a `255` na memória | **FEITO** — `md/L3/mcp/1797255850774001`, autoridade `255` |
| `PolicyMemory` sancionada | **FEITO no tipo** — `sanction(.., hitl_ok=true) = 255`, gate 4/4; serialização JSON existe, mas **recarregar de arquivo capa em `200`** (texto não confiável) e exige re-sanção pelo canal HITL |
| Dependência criptográfica/embedding | **AINDA BLOQUEADO** — não há crate Ed25519/encoder no cache local; HITL não supre o artefato. Requer rede + revisão de cadeia de suprimentos |

O token do `.env` **não foi lido nem exibido** em nenhuma etapa.

## 4. Invariantes que a revisão não toca

Abstenção calibrada, memória-como-evidência, isolamento de escopo, anti-LWW,
`255` exclusivo de HITL, determinismo do `T0` e a ausência de
backprop/tokenizer/transformer no núcleo.
