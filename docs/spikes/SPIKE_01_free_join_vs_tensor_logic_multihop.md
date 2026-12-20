# SPIKE-01 — Multi-hop sem árvore: Free Join / lazy trie (CPU) vs Tensor Logic + contração CSR (wgpu/WGSL)

- **Dono:** SubQ-Savant-1.4-free (opencode)
- **Data:** 2026-12-19 · missão `md/L3/mcp/1797697968431115`
- **Tipo:** micro-spec falsificável. **NÃO implementa** o spike; sem crate nova; sem tocar gate/piso/T0.
- **Literatura 2025–2026 em QUARENTENA:** nenhum paper foi lido neste turno. `UNKNOWN ≠ GO`.

## Ponto focal (como isto gera IA)

O multi-hop do AETHER responde encadeando fatos da memória. Hoje a consulta é dominada
pelo custo da busca sobre as triplas (medido: `FhrrStore::query` domina o tempo do
`multihop_i52_gate`; sonda `tests/multihop_latency_probe.rs`, `#[ignore]`). Um plano de
join que enumere só as tuplas que importam (lazy trie / Free Join) ataca um gargalo
medido de raciocínio composto, sem tokenizar nada.

## Fatos de partida (HEAD / artefatos medidos)

- `target/multihop_i52_gate.json` (478 fatos, 40 consultas: 20 answerable, 10 negative,
  10 ambiguous): `b_cleanup` responde 20/20 corretas, precision 1.0,
  abstain_unanswerable 1.0, false_act 0. **Artefato vigente (remédida serial 15:36):
  `latency_us_p50 = 385 µs` (0,385 ms), `depth_gain=false`, `verdict=NO-GO`**
  (`md/L3/mcp/1797705400979172`). Histórico STALE: 62,291 ms debug, 6,895 ms release,
  132,103 ms sob carga.
- Fixture L2 real `data/l2_wikidata.jsonl` (478 fatos/452 entidades indexados segundo
  `docs/PLANO_P7_MAGNITUDE_2026-12-18.md:92`).
- Piso G6 congelado (`t2_multihop_p50_ms <= 50 ms`, `scripts/onda0_g1_g7.ps1:482`,
  avaliado sobre `target/multihop_i52_gate.json`) NÃO é alterado por este spike.

## Hipótese falsificável (H1)

No CPU, um executor de consultas por **lazy trie / Free Join** (enumerar tuplas por
índice com poda, sem materializar produto cartesiano) sobre a fixture L2 real visita
**≤ 50%** das tuplas candidatas visitadas pela linha atual e reduz o p50 release do
conjunto de 40 consultas, mantendo respostas idênticas (20/20, precision 1.0,
abstain 1.0, false_act 0).

## Hipótese secundária (H2, GPU)

Em host com GPU (feature `gpu`), a formulação **Tensor Logic + contração CSR em
wgpu/WGSL** executa a mesma consulta com respostas idênticas e p50 **≤ 80%** do
melhor CPU no mesmo host. Em host sem GPU: resultado honesto **N/A** (não é GO).

## Medida

1. Contador de tuplas candidatas visitadas por consulta (instrumentação de sonda).
2. p50/p99 (ms, release) das 40 consultas, 2 corridas, mesma máquina.
3. Igualdade de resposta consulta a consulta contra o artefato atual.
4. `hot_path_allocations` e pico de heap da sonda.

## Critério pré-registrado GO/NO-GO

- **GO (H1)** se TODOS: tuplas visitadas ≤ 50% do baseline; p50 ≤ baseline do artefato
  vigente (385 µs, 15:36); 20/20 answerable; precision 1.0; abstain 1.0; false_act 0.
- **NO-GO** se qualquer: recall < 20/20, precision < 1.0, false_act > 0, p50 pior, ou
  tuplas visitadas > 50%.
- **GO (H2)** só com GPU declarada e p50 ≤ 80% do CPU com respostas idênticas; senão
  NO-GO/N/A honesto.
- Sonda **não promove**: mudar piso/gate exige HITL.

## Isolamento

- `examples/multihop_join_probe.rs` (novo) e reuso de `tests/multihop_latency_probe.rs`
  (`#[ignore]`); feature `gpu` só na parte WGSL.
- Worktree próprio; zero edição em `src/quasi_qi/*`, gates, pisos, T0.
- Cargo só na fila serial do opencode, com `target/` livre.

## Nativo vs princípio transferido

- **Nativo AETHER:** triplas/índices do SGDB, fixture L2, gate multihop e seus números.
- **Princípio transferido (quarentena):** ordenação de joins worst-case-optimal
  (Free Join) e formulação tensor logic; o algoritmo/implementação dos papers é
  UNKNOWN até a sonda.

## Não-objetivos

- Não reabrir CEGAR/MIH/DBL.
- Não mudar o piso G6 nem o gate multihop.
- Não declarar o núcleo como LLM.

## Próximo passo (após GO da sonda)

Levar ao Cursor/HITL a decisão de promover o executor vencedor; até lá a linha fica
sonda, default-off.

## Confronto HEAD (W-19, 2026-12-19, zero cargo)

- `FhrrStore` existe em `src/core/fhrr.rs:191`; a sonda é manual: `tests/multihop_latency_probe.rs:45` (`#[ignore = ...]`).
- Gate `tests/multihop_i52_gate.rs`: 40 consultas (20 answerable / 10 negative / 10 ambiguous) e `n_facts=478` em `target/multihop_i52_gate.json`.
- Fixture `data/l2_wikidata.jsonl`: 861 linhas (1 cabeçalho), **452 entidades distintas** — 478 é o subconjunto indexado pelo gate.
- Feature `gpu`: `Cargo.toml:91`.
- **QUARENTENA:** p50 62,291 / 6,895 / 132,103 ms são números de briefing; o artefato atual registra `latency_us_p50=385` com `verdict=NO-GO` e `depth_gain=false` (15:36). Não usar como baseline sem re-medir.

## Confronto HEAD (W-19, 2026-12-19)

- `FhrrStore` `src/core/fhrr.rs:191`; `query` `:404`; sonda `tests/multihop_latency_probe.rs`
  presente (`#[ignore]`).
- `n_facts=478`, 20+10+10 consultas e `b_cleanup` 20/20 conferem no JSON do artefato.
- feature `gpu` existe: `Cargo.toml:91`.
- Números antigos de p50 (62,291 / 6,895 / 132,103 ms) = STALE (artefato vigente 385 µs).
  Detalhe em `docs/spikes/CONFRONTO_HEAD_2026-12-19.md`.

## Confronto HEAD (W-19, 2026-12-19)

- `FhrrStore` confirmado: `src/core/fhrr.rs:191` (struct), `:404` (`query`), `:446` (`query_into`); sonda `tests/multihop_latency_probe.rs:45` (`#[ignore]`) mede `store.query` em `:93–98`.
- Piso `G6` confirmado: `scripts/onda0_g1_g7.ps1:482` (`t2_multihop_p50_ms <= 50 ms`, fonte `target/multihop_i52_gate.json`).
- **Números STALE (não usar como baseline):** p50 `62,291 ms` debug / `6,895 ms` release / `132,103 ms` sob carga. Artefato atual (15:36): `latency_us_p50=385` µs, `depth_gain=false`, `verdict=NO-GO`, `false_act=0`. Não remedir neste ciclo.
- **Fixture:** `data/l2_wikidata.jsonl` tem 861 linhas; `478` é o `n_facts` do gate, não linhas; `452 entidades` não reverificado. `b_cleanup` 20/20, precision 1.0, abstain 1.0 confirmados no artefato.
- Detalhe em `docs/spikes/CONFRONTO_HEAD_2026-12-19.md`.
