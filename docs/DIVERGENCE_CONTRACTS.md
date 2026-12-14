# Contratos de divergência (anti-LWW)

> Não existe uma única semântica de "merge". O projeto tem **três** contratos
> distintos; chamá-los pelo mesmo nome foi a fonte de confusão que a auditoria
> de 2026-12 de apontou. Nenhum deles resolve conflito por timestamp.

## 1. `ScopeLedger` — append-only com leitura por argmax

`src/core/knowledge_bridge_f1.rs`

- Escrita: `append` (nunca remove, exceto `forget` explícito).
- Leitura: `cue_scored` correlaciona a consulta apenas com o escopo pedido e
  devolve o **melhor** casamento (argmax) + score.
- Não há merge na leitura: o ledger guarda tudo e o consumidor escolhe.
- Isolamento: `ScopeId` exato; `cross_scope_hits` deve permanecer 0.

## 2. `S0Snapshot::reconcile` — divergência tipada de propriocepção

`src/core/s0_snapshot.rs`

- `OlderTick`: snapshot mais antigo ⇒ rejeitar, não sobrescrever.
- `SameTickDifferentDigest`: mesmo tick, conteúdo diferente ⇒ **contradição
  tipada**, nunca LWW.
- A decisão sobre o que fazer com a divergência é do chamador.

## 3. `FusionLedger::commit_run` — supersede com gist

`src/core/knowledge_fusion.rs`

- Mesma `key`/escopo/camada com payload diferente: o antigo é substituído
  **depois** de virar `Gist` (resumo energético de 8 coeficientes).
- Não é LWW silencioso (o gist preserva a informação), mas também não é
  contradição tipada: é consolidação explícita.

## Regra de nomenclatura

- "merge-on-read" **não** descreve nenhum dos três; não usar.
- Em telemetria, nomear pelo mecanismo: `argmax`, `typed_divergence`,
  `supersede_gist`.

## Testes

`core::knowledge_bridge_f1` (escopo e leitura), `core::s0_snapshot`
(`divergencia_nao_e_lww`), `core::knowledge_fusion`
(`supersede_preserva_gist_e_contradicao`), `tests/f1_knowledge_bridge_gate`,
`tests/f3_fusion_2d_gate`.
