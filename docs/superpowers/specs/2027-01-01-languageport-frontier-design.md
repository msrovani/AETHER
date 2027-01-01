# Fronteira `LanguagePort` — design (2027-01-01)

> **Status:** direção aprovada pelo dono ("concordo contigo: ataque a fronteira lp").
> Não é GO de AGI, não é sanção `255`, não autoriza bump `1.0.0`.
> Linha ativa: `0.9.18`. Toolchain de verificação neste host: `stable-x86_64-pc-windows-gnu`.

## 1. Intenção e por quê

O AETHER tem núcleo pós-token auditável (memória, solver com certificado, abstenção calibrada, P2P edge), mas sua fronteira de linguagem ainda é estreita: `src/agent/language.rs` (`ParserPort`, C1) cobre 5 intents fechados (`ask`, `recall`, `verify`, `sat`, `optimize`) com OOV tipado, e `src/agent/task_parser.rs` é uma PEG de 5 regras (`Fact`, `Math`, `Classification`, `Recall`, `Unknown`). `docs/LANGUAGE_PORT.md:10-13` nomeia o buraco: **linguagem livre**, que o núcleo não pode fazer porque não tokeniza.

A intenção é atacar essa fronteira **sem mudar o núcleo**: ampliar a competência linguística mensurável na borda, com geração extrativa auditável e abstenção calibrada, e submeter a expiração da dependência do LLM de borda (`E1 ∧ E2 ∧ E3` em tarefas reais) a um gate congelado antes da corrida. O alvo é competência geral em domínios estruturados **com evidência**, não uma reivindicação de AGI.

## 2. Goals

1. **Ampliar cobertura do `LanguagePort` sem tokenização no núcleo**: estender `ParserPort::analyze` (`src/agent/language.rs`) e `GoalSchema` por gramática PEG composta, integrando `src/agent/task_parser.rs` como adapter, com OOV tipado (`LanguageError::Oov`), resíduo `unconsumed` e confiança calibrada (`ABSTAIN_CEILING = 0.49`).
2. **Um único caminho de entrada**: `adapt_text` (`src/agent/language.rs:25`), `task_parser.rs` e `ParserPort` deixam de ser gramáticas paralelas; nenhum texto não compreendido é absorvido em silêncio.
3. **Geração extrativa auditável**: `LanguagePort::generate` (`Style::Factual` / `Style::Compact`) ancorada apenas em `Claim`s verificáveis, com citação `(fonte=..., auth=..., conf=...)`; sem evidência retorna `LanguageError::Empty`.
4. **Gate de expiração congelado antes da corrida**: medir `E1` (≥30% menos candidatos com mesmo acerto), `E2` (≥30% menos candidatos em B após A→B, 0 falso-act), `E3` (ECE ≤0,1 e arrependimento menor que política fixa) em **tarefas reais**, com baseline LLM-only e híbrido yoked, seeds fixas e artefato JSON versionado.
5. **Porta 2 preservada**: `LlmPort` (`src/agent/llm.rs`) segue opcional, autoridade `≤ 120`, fato extraído em quarentena `96..=120`, nunca `255`.

## 3. Non-goals

- Não declarar AGI, QI psicométrico, MMLU/GSM8K/Arena ou selo "quasi-QI".
- Não alterar as 8 constraints nem relaxar `#![deny(unsafe_code)]` do núcleo.
- Não promover `1.0.0` nem emitir autoridade `255` sem sanção HITL explícita (`x-aether-hitl`).
- Não reabrir NO-GOs permanentes (`docs/ESTRADA_MESTRE_AGI_2026-12-19.md:117-119`): `P1/X4`, `P7`, cleanup S-Hop single-factor `38/478`, `CEGAR`, `MIH`, `DBL`/`junction.rs`, warm-start bSB, whitening diagonal, `P2`/`R1`, JEPA/LCM/Coconut/BLT/V-JEPA/SAM2 com gradiente, p-bits.
- Não reabrir gates M0–M5 congelados; não adicionar dependência nova sem revisão de cadeia de suprimentos + HITL; não baixar ou treinar modelos.

## 4. Anti-goals (falha mesmo se "funcionar")

- Aumentar cobertura relaxando OOV ou absorvendo texto não reconhecido em silêncio.
- Fato de LLM promovido a `255` ou entrando no grafo sem quarentena.
- Escolher limiar do gate depois da corrida, ou alçar `PROBE` a `DONE` sem HITL (`docs/EVIDENCE_TABLE.md:19-22`).
- Gerar texto fluente sem lastro em `Claim` / evidência auditável.

## 5. Constraints verificáveis

| Constraint | Verificação |
|---|---|
| Zero tokenização no núcleo | PEG/schemas na borda; sem BPE/vocabulário em `src/core/` |
| Zero Transformers / zero backprop global | `src/core/` inalterado; física contínua |
| Zero alocação no hot path | `t0_envelope_gate`: `0 B` em `step_into`, working set ≤1,25 MB |
| Zero `unsafe` fora do codec | `#![deny(unsafe_code)]`; função-level allow só nas exceções auditadas |
| Zero runtime async | porta síncrona, sem `tokio` |
| Porta 1 + Porta 2 (`docs/ADR_POST_TOKEN.md:47-55`) | núcleo 255 HITL; LLM ≤120, quarentena 96–120 |
| `ADR-013` (`docs/ADR_AGENT.md:253-260`) | linguagem é porta plugável, `parser` + `template` como default |
| Evidence discipline | critério congelado antes da corrida; `probe ≠ gate`; retratação in-place |
| Build/test reais | `cargo +stable-x86_64-pc-windows-gnu check/test --all-targets --features "jepa_donor dashboard multi_agent"` |

## 6. Abordagens consideradas

| Abordagem | O que faz | Trade-off |
|---|---|---|
| **A. Expandir a porta existing (recomendada)** | Compor `ParserPort::analyze` + PEG de `task_parser.rs`, ampliar intents/slots, ligar geração extrativa e medir E1–E3 em tarefas reais | Sem dependência nova, núcleo intacto, testável com GNU. Não entrega fluência open-domain; entrega cobertura estruturada + confiança mensurável |
| **B. Tornar `LlmPort` o default** | Fluência e open-domain imediatos | Tokenização/custo na borda, competência deslocada para fora do núcleo, risco de fato de LLM sem quarentena; depende de modelo externo |
| **C. Reescrever o núcleo para linguagem conceitual (LCM/JEPA/SSM sem token)** | Alinhado à premissa pós-token | Pesquisa longa, NO-GOs explícitos, sem gate falsificável pronto; abre frentes simultâneas sem artefato |

**Escolhida: A.** É a única que avança competência geral mensurável sem violar as duas portas nem os NO-GOs congelados.

## 7. Decisões já tomadas

- Atacar a fronteira `LanguagePort` mantendo o núcleo pós-token e as 8 constraints intactos (dono, 2027-01-01).
- LLM de borda continua adaptador opcional `≤ 120`; nenhuma reivindicação de AGI.
- A régua de progresso é o gate `E1 ∧ E2 ∧ E3` em tarefas reais, com artefato antes de qualquer promoção de claim.

## 8. O que fica a cargo do construtor (plano)

- Inventariar intents/slots atuais de `ParserPort::analyze` e `task_parser.rs` e desenhar a composição sem gramáticas duplicadas.
- Definir e **congelar antes da corrida** o protocolo do gate E1–E3: conjunto de tarefas reais, baseline LLM-only, híbrido yoked, seeds, limiares, piso de cobertura útil e critério de abstenção.
- Definir pontos de wiring (`src/agent/language.rs`, `src/agent/task_parser.rs`, `src/agent/cli.rs`, `src/agent/bus.rs`, `src/agent/nl_out.rs`), sem tocar no hot path T0.
- Estratégia de testes: unidade do parser/gerador, propriedades de OOV e teto de confiança, gate integration com artefato JSON, e comandos GNU de verificação.
- Documentação e memória: `docs/EVIDENCE_TABLE.md` (promoção de claim só com HITL), `CHANGELOG.md`, nota de release `0.9.19` quando houver artefato, e registro SGDB com autoridade `120` no escopo canônico.
