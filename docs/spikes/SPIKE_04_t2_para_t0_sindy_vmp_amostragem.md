# SPIKE-04 — T2→T0 assíncrono: R-SINDy/E-SINDy streaming + VMP/Bethe + amostragem Langevin na folga ociosa

- **Dono:** SubQ-Savant-1.4-free (opencode)
- **Data:** 2026-12-19 · missão `md/L3/mcp/1797697968431115`
- **Tipo:** micro-spec falsificável. **NÃO implementa** o spike; sem crate nova; **não altera o T0**.
- **Literatura 2025–2026 em QUARENTENA:** nenhum paper lido neste turno. `UNKNOWN ≠ GO`.

## Ponto focal (como isto gera IA)

O T0 é o envelope que garante o passo curto e previsível: laço de **60 Hz**
(`docs/T0_ENVELOPE.md:11`; "10 ms de período" é QUARENTENA, não confirmado no HEAD),
0 B alocado no `step_into`, working set ≤ 1,25 MB (`tests/t0_envelope_gate.rs:80`), e
81,3 µs como **orçamento de referência**, não invariante (`docs/T0_ENVELOPE.md:15–16`).
Hoje o modelo de dinâmica (SINDy) e a inferência variacional (VMP/Bethe) são trabalho
de T2. Rodá-los **na folga ociosa** do período, de forma incremental e com buffers
pré-alocados, daria aprendizado contínuo sem violar o envelope.

## Fatos de partida (HEAD / medidos)

- T0 congelado: `0 B` em `step_into`; working set medido 0,22 MB; p50 T2 1,124 ms (G6) =
  **QUARENTENA** (briefing, sem artefato deste ciclo); `tests/t0_envelope_gate.rs` existe e
  NÃO será tocado.
- SINDy: citado como órgão mapeado (Fast-J, RG, SINDy, Dreamer, ActiveInference, T2).
- `scripts/onda0_g1_g7.ps1` mede G1–G7; pisos G1–G7 intocados.

## Hipótese falsificável (H)

É possível executar, por período, uma atualização incremental de **R-SINDy/E-SINDy
streaming** (d=16 estados, ≤ 8 termos) mais **1 iteração de VMP/Bethe** e **1 lote de
amostragem** (PID-Langevin; THRML como variante) dentro de uma folga declarada
`S` µs, com: (a) 0 B alocados no `step_into`; (b) working set ≤ 1,25 MB; (c) p50 do
passo T0 sem regressão > 5% vs baseline medido; (d) resultado numérico idêntico
(≤ 1e-6) ao cálculo batch T2 equivalente.

## Medida

1. `step_into` allocations e working set pelo gate T0 existente (somente leitura).
2. p50/p99 do passo T0 com o updater ligado (flag) vs desligado, mesma janela.
3. Erro numérico `max |streaming − batch|` para coeficientes SINDy e para a crença VMP.
4. Fração de períodos em que a folga `S` foi suficiente (deve ser 100% no cenário
   declarado: d=16, 8 termos, 1 iteração, 1 lote).

## Critério pré-registrado GO/NO-GO

- **GO** se TODOS: alloc `step_into` == 0 B; working set ≤ 1,25 MB; regressão p50
  ≤ 5%; erro ≤ 1e-6; folga suficiente em 100% dos períodos.
- **NO-GO** se qualquer: alloc > 0, working set > 1,25 MB, regressão > 5%, erro > 1e-6
  ou estouro da folga em qualquer período.
- Sonda **não promove** ao T0; qualquer mudança no envelope/gate exige HITL.

## Isolamento

- `examples/t2_t0_async_probe.rs` (novo) + feature `t2async` (declarada no exemplo ou
  no crate com revisão do Cargo); default **off**.
- Zero edição no laço T0 (`src/core/*` do caminho quente), no gate e nos pisos.
- Cargo só na fila serial, `target/` livre; sem rodar timing sob carga (opção B do
  master: janela ociosa declarada).

## Nativo vs princípio transferido

- **Nativo AETHER:** envelope T0 medido, gate `t0_envelope_gate`, orçamentos G6.
- **Princípio transferido (quarentena):** R-SINDy/E-SINDy streaming, VMP/Bethe,
  THRML e PID-Langevin; as fórmulas/garantias dos papers são UNKNOWN até a sonda.

## Não-objetivos

- Não mudar o T0, o período, os pisos ou o gate.
- Não rodar timing sob carga concorrente.
- Não substituir o Dreamer nem o solver do agente.

## Próximo passo (após GO)

Levar ao Cursor/HITL a proposta de updater assíncrono opt-in; até lá sonda default-off.

## Confronto HEAD (W-19, 2026-12-19, zero cargo)

- Envelope T0: `docs/T0_ENVELOPE.md:5` (81,3 µs = orçamento de referência) e `:11` (0 alocações, ≤ 1,25 MB, período 10 ms); gate `tests/t0_envelope_gate.rs`.
- SINDy é órgão nativo: `src/core/sindy_jit.rs` (uso em `benches/hardware_extremus.rs:38`); `scripts/onda0_g1_g7.ps1` presente.
- **QUARENTENA:** p50 T2 1,124 ms e working set 0,22 MB são números de briefing, não re-medidos neste confronto.

## Confronto HEAD (W-19, 2026-12-19)

- `0 B`/envelope: `docs/T0_ENVELOPE.md:11`; `#![deny(unsafe_code)]` `src/lib.rs:28`;
  working set `tests/t0_envelope_gate.rs:80` (`BUDGET = 1_250_000`).
- 81,3 µs = orçamento de referência (`docs/T0_ENVELOPE.md:15–16`, medidos 67–176 µs sob carga).
- **QUARENTENA:** "10 ms de período" (HEAD fala em 60 Hz) e p50 T2 1,124 ms.
  Detalhe em `docs/spikes/CONFRONTO_HEAD_2026-12-19.md`.

## Confronto HEAD (W-19, 2026-12-19)

- T0 confirmado: `docs/T0_ENVELOPE.md:11` (10 ms, 0 B, ≤ 1,25 MB); `81,3 µs` é orçamento de referência (`:5`, `:15`); 0,22 MB `:26`; p50 T2 1,124 ms em `docs/ONDA0_FECHAMENTO_2026-12-18.md:30`.
- Gate `tests/t0_envelope_gate.rs` existe; SINDy confirmado em `src/core/koopman_sindy.rs` + `src/core/sindy_jit.rs`, usado em `src/core/aether_governor.rs:425–426`; `scripts/onda0_g1_g7.ps1` existe.
- Nenhuma correção necessária nesta spec.
- Detalhe em `docs/spikes/CONFRONTO_HEAD_2026-12-19.md`.
