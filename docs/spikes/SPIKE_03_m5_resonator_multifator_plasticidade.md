# SPIKE-03 — M5 Resonator multi-fator + plasticidade limitada (D=160, 0 alloc)

- **Dono:** SubQ-Savant-1.4-free (opencode)
- **Data:** 2026-12-19 · missão `md/L3/mcp/1797697968431115`
- **Tipo:** micro-spec falsificável. **NÃO implementa** o spike; sem crate nova; sem tocar gate/piso/T0.
- **Literatura 2025–2026 em QUARENTENA:** nenhum paper lido neste turno. `UNKNOWN ≠ GO`.

## Ponto focal (como isto gera IA)

A memória associativa densa (M5) é o substrato de "lembrar sem tokenizar". O cleanup
single-factor já foi medido e é **NO-GO (38/478)** na fixture L2 real. Um **resonator
multi-fator** limpa vários fatores simultaneamente (papel ⊗ preenchimento ⊗ contexto),
o que é o caso real de um fato estruturado. Plasticidade limitada evita que escritas
novas sobrescrevam a capacidade já medida.

## Fatos de partida (HEAD / medidos)

- `SHopMemory` em `src/quasi_qi/m5_dense.rs:180`; `SHOP_MAX_K=32`; custo **O(P·D)**.
- Capacidade M5 medida (D=160, λ=32, 40 iters, 25% oculto): P=512/1024/2048 com taxa
  1,000 e erro 0,0000 rad → capacidade ≥ 2048 (maior testada).
- Cleanup single-factor: 38/478 no codebook semântico (NO-GO) — **não repetir** matching
  pursuit single-factor.
- Fixture L2: `data/l2_wikidata.jsonl` (478 fatos, 452 entidades), D=160.

## Hipótese falsificável (H)

Com D=160 e a fixture L2, um resonator multi-fator (K=2: papel e preenchimento; K=3 com
contexto) recupera **≥ 2× o baseline single-factor** (≥ 76/478 fatos exatos) com
**0 alocações** no passo de recall, erro angular médio ≤ 0,15 rad nos fatores corretos
e **zero falso-aceite** (fato errado aceito acima do limiar de margem).

## Plasticidade limitada (h)

Escrita atualiza no máximo `k=32` slots (os de menor erro) com passo normalizado; após
100 escritas novas, a capacidade medida em P=2048 continua ≥ 0,9 (25% oculto) e a taxa
de recuperação dos 478 fatos originais cai ≤ 5%.

## Medida

1. Fatos exatos recuperados (478) por K=1 (só como referência do NO-GO), K=2, K=3.
2. Alocações no passo de recall (deve ser 0) e working set.
3. Erro angular por fator e margem 1º−2º (AUC do falso-aceite).
4. Capacidade em P=2048 após a sequência de plasticidade.

## Critério pré-registrado GO/NO-GO

- **GO** se TODOS: K=2 ou K=3 com ≥ 76/478 exatos; 0 alloc; erro médio ≤ 0,15 rad;
  falso-aceite 0 a margem pré-fixada; capacidade pós-plasticidade ≥ 0,9; perda dos
  originais ≤ 5%.
- **NO-GO** se qualquer: ≤ 38/478 (mesma faixa do single-factor), alloc > 0, falso-aceite
  > 0, ou capacidade < 0,9 após plasticidade.
- Sonda **não promove** ao T0/gate.

## Isolamento

- `examples/m5_resonator_probe.rs` (novo) + `data/l2_wikidata.jsonl`; D=160 fixo.
- Zero edição em `src/quasi_qi/m5_dense.rs` e nos gates; se precisar de API nova, só no
  exemplo ou atrás de feature declarada.
- Cargo só na fila serial, `target/` livre.

## Nativo vs princípio transferido

- **Nativo AETHER:** `SHopMemory`, D=160, K=32, O(P·D), capacidade 2048, fixture L2.
- **Princípio transferido (quarentena):** resonator networks multi-fator e plasticidade
  limitada/bounded; a regra exata dos papers é UNKNOWN até a sonda.

## Não-objetivos

- Não repetir o matching pursuit single-factor (38/478 NO-GO).
- Não mexer no T0 nem no default do M5.
- Não declarar memória "exponencial" sem a capacidade medida.

## Próximo passo (após GO)

Proposta ao Cursor/HITL de flag opt-in `m5_resonator`; até lá sonda.

## Confronto HEAD (W-19, 2026-12-19, zero cargo)

- `src/quasi_qi/m5_dense.rs`: `SHopMemory` `:180`, `SHOP_MAX_K=32` `:149`, custo `O(P·D)` `:4`.
- Fixture `data/l2_wikidata.jsonl`: 452 entidades distintas (confere); 478 é o `n_facts` do gate multihop, não o total do arquivo.
- **DIVERGE:** `data/aether_m5_capacity.json` já registra `max_patterns_recalled=16384`; "capacidade ≥ 2048 (maior testada)" está stale.
- **QUARENTENA:** 38/478 do cleanup vem do worktree `subq-p6-ood` (`data/aether_plh_cleanup_rules.json` ausente no main).

## Confronto HEAD (W-19, 2026-12-19)

- `SHopMemory` `src/quasi_qi/m5_dense.rs:180`, `SHOP_MAX_K=32` `:149`, `SHOP_DIM=160` `:147`; loops de recall `:248–273` consistentes com custo `O(K·D)`.
- **Número STALE:** "capacidade ≥ 2048 (maior testada)". `data/aether_m5_capacity.json` registra `max_patterns_recalled=16384`; os 2048 vêm da sonda de hoje (`data/aether_m5_capacity_probe_2026-12-19.json`) e não ampliam o registrado.
- 38/478 single-factor continua NO-GO (não reabrir). Fixture: `data/l2_wikidata.jsonl` tem 861 linhas; `478` = `n_facts` do gate.
- Detalhe em `docs/spikes/CONFRONTO_HEAD_2026-12-19.md`.

## Confronto HEAD (W-19, 2026-12-19)

- `SHopMemory` `src/quasi_qi/m5_dense.rs:180`; `SHOP_MAX_K=32` `:149`; `O(P·D)` `:4`; `SHOP_DIM=160` `:147`.
- Capacidade: artefato `data/aether_m5_capacity_probe_2026-12-19.json` presente no disco.
- `38/478`: `docs/PLANO_P7_MAGNITUDE_2026-12-18.md:97` (semântico, p=0,0213); fixture descrita em `:92`.
- **Nota:** `data/aether_plh_cleanup_rules.json` NÃO existe no main (só no worktree `subq-p6-ood`);
  o número 38/478 vem do plano, não de artefato local. Detalhe em
  `docs/spikes/CONFRONTO_HEAD_2026-12-19.md`.
