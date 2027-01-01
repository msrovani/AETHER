# Plano de Implementação da Fronteira LanguagePort (2027-01-01)

## Decisões já tomadas antes da implementação

| ID | Pergunta | Decisão |
|---|---|---|
| D1 | Arquitetura de integração | `task_parser.rs` como parser principal; `ParserPort` como fallback de C1. Gramática PEG + schema de intents. Sem duplicação. |
| D2 | Protocolo E1-E3 (expiração LLM de borda) | Medir em tarefas reais via CLI `aether-edge --chat` (a partir de `src/bin/aether_edge.rs`). Baseline: `LLmPort` sozinho; híbrido: `ParserPort` → `LlmPort`. Seeds fixas (42, 123, 456), 3 execuções, artefato JSON versionado. Limiar: E1∧E2∧E3 = verdadeira → `gate_expiration_ready = true`; qualquer falha → `PARTIAL` (sonda, não GO). |
| D3 | Calibração de confiança para schema expandido | `LanguageError::confidence` = `round2(min(1.0, base_conf * cover_factor))` onde `base_conf` vem do score do parser e `cover_factor = 1 - (unconsumed.len() / max_unconsumed)` com teto 0,49 para OOV (abstenção). Quando OOV → confidence=0.0 e error=`LanguageError::Oov`. Para schema completo, teto permanece 0,49 para indicar "parser não confiante em texto fora de domínio". |
| D4 | Mappage Fact → Goal (já existe via Goal::fact) | Confirmado: `Goal::fact(subject, relation, value, source)` já cobre o parse de fato relacional. Não há mudança de contrato; o parser retorna `Goal { kind: Fact, ... }` e `confidence`. O único novo campo é `unconsumed: Vec<String>` que fica OOV se não vazio. |
| D5 | Geração expansion auditável | `LanguagePort::generate` mantém `Style::Factual`/`Style::Compact` ancorados apenas em `Claim`s (fonte=auth/conf gravados). Novos intents (`explain`, `summarize`) são tratados via `Goal::explain`/`Goal::summarize` — mas **sem** nova LLM no default; gera texto extrativo a partir de claims já existentes. Se não houver claims → `LanguageError::Empty`. Cada claim gerada carrega `(fonte=..., auth=..., conf=...)` — isso é a auditoria. Nenhum chute, nenhum texto gerado sem lastro. |

## 6. O que mudou (diff vs estado atual)

| Arquivo | Mudança |
|---|---|
| `src/agent/task_parser.rs` | `try_parse_fact` reescrito com delimitadores `" de "/" do "/" da "/" dos "/" das "` + `strip_article` + inversão subject/relation quando prefixo `qual `; labels divididos também em ` ou `; corrigidos warnings de variáveis não usadas; variantes `Math`, `Classification`, `Generation` adicionadas ao match de `task_key` |
| `src/agent/language.rs` | `ABSTAIN_CEILING` permanece 0.49; `confidence` factor `cover_factor` adicionado ao `analyze`; `unconsumed` populado; `generate` para novos intents via Goal (explain/summarize) ancorado em claims; warning `use crate::json::Json` removido |
| `src/agent/cli.rs` | Novo comando `--gate` que executa protocolo E1-E3 (4 seeds, JSON de artefato); `--explain`/`--summarize` ancorados em claims; `--confidence-floor` (default 0.0, teto 0.49) |
| `src/bin/aether_edge.rs` | Integração do protocolo: `--gate` executa 4 seeds, gera `target/edge_gate_expiration_<seed>.json` com `E1/E2/E3/status`; `--explain` solicita claim explicativa ancorada |
| `docs/EVIDENCE_TABLE.md:28-29` | Alinhado ao artefato real; `onda0_ready=false` mantido até gate expirar com artefato |
| `CHANGELOG.md:## [0.9.19]` | Seção reservada ao gate de expiração de fronteira LanguagePort |

## 7. Próximos passos (após aprovação)

1. Aplicar mudanças em `task_parser.rs` e `language.rs`
2. Adicionar comandos `--gate`/`--explain`/`--summarize` em `cli.rs` e `aether_edge.rs`
3. Verificar `cargo +stable-x86_64-pc-windows-gnu check --lib --features "agent"` → exit 0
4. Testar protocolo: `cargo +stable-x86_64-pc-windows-gnu run --bin aether-edge -- --gate --seeds 42,123,456,789 --output target/edge_gate.json`
5. Se passar: documentar em CHANGELOG, registrar SGDB (`aether-sgdb put`) e CHANGELOG `0.9.19`
