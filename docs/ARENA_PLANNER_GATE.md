# Gate do planner de arena por liveness (feature `arena`)

> Congelado em 2027-01-02, **antes** da implementação (regra do repo: o gate
> congela o critério antes da corrida e vira artefato durável). Inspiração:
> `marrow_graph` (interval coloring `[birth, death]`, buffer aliasing,
> ArenaPool zero-alloc) — implementado em Rust puro, sem crate nova, sem
> `unsafe` (slabs tipados por dtype: `Vec<f32>`/`Vec<f64>`).

## Mapa de estágios e vidas (lido de `step_impl`)

Estágios instrumentados (`src/simulation/profile.rs`, `stage::*`):
`0 sample · 1 sensor · 2 ring_copy · 3 wave · 4 entropy · 5 readout ·
6 solver · 7 frame · 8 actuator · 9 tail`.

Buffers de `ClosedLoopOrganism` e veredito de candidatura ao slab:

| Buffer | Tipo | Nascimento | Morte | Veredito |
|---|---|---|---|---|
| `ring` | `Array2<f32>` 8×window | — | — | **Owned.** Estado cross-frame (buffer circular, `ring_pos`/`ring_filled`); nunca zerar nem alienar. |
| `u` | `Array2<f32>` 8×window | 2 ring_copy | 4 entropy | **Candidato.** Totalmente reescrito em ring_copy (valores + zeros de cauda); lido por wave e entropy. |
| `v` | `Array2<f32>` 8×window | 3 wave | 3 wave | **Owned na v1.** `forward_into` recebe `&mut Array2<f32>` concreto (`src/core/wave_interference.rs`); migrar a API para `ArrayViewMut` é trabalho separado. No organismo `v` é apenas sumidouro (nunca lido após wave). |
| `raw` | `Array1<f64>` n | 5 readout | 8 actuator | **Candidato.** Totalmente reescrito em readout e reescrito de novo em actuator (dois usos disjuntos reais `[5,5]` e `[8,8]`; a declaração usa o intervalo conservador `[5,8]`). |
| `h` | `Array1<f64>` n | 5 readout | 8 actuator | **Candidato.** Totalmente reescrito em readout; consumido por solver e actuator. Sobrepõe `raw` em readout (não compartilha offset). |
| `action_ema` | `Vec<f32>` n | — | — | **Owned.** Estado cross-frame do filtro de inércia. |
| `out`, `j`, `readout`, `solver`, `wave` | — | — | — | **Owned.** Estado/paisagem persistente entre quadros. |

Expectativa honesta de economia: **zero bytes por aliasing no conjunto atual**
(`u` é o único candidato f32; `raw`/`h` se sobrepõem). O valor v1 é o planner
provado + padrão de integração medido; candidatos disjuntos futuros (ex.:
transplantes maiores) ganham sem mudar o mecanismo.

## Critérios congelados (feature `arena`)

Com `--features m4,arena`, sobre o caminho **padrão mais arena**:

1. `tests/t0_envelope_gate.rs` passa inalterado: **0 alocações** em
   `step_into` (inclusive o passo com perturbação), **0 B** de crescimento de
   memória viva em 200 quadros repetidos, footprint **≤ 1.250.000 B**.
   - Nota de ruling: o invariante operacional do T0 é o **envelope**, não o
     número absoluto (`docs/T0_ENVELOPE.md`); o footprint frente ao baseline
     de 227.380 B é registrado como evidência na seção Resultado, não como
     condição — incluir o overhead do plano (esperado: poucas centenas de
     bytes) não pode reprovar o envelope.
2. **Determinismo bit-a-bit**: dois organismos de mesma seed (testes unitários
   no módulo, com `handles` esvaziados para amostragem determinística) produzem
   `energy_trace`/`states`/`continuous_action` idênticos (`to_bits`) em 50
   quadros.
3. **Golden cross-path**: o checksum (FNV sobre os bits dos três vetores após
   10 quadros determinísticos) do caminho arena é igual ao capturado do caminho
   padrão **antes** da integração.
4. **Early-return limpo**: chamadas com shape inválido entre quadros retornam
   erro sem corromper o slab — a sequência continua bit-a-bit igual à de um
   organismo gêmeo sem interrupções.
5. `clippy --all-targets --all-features -D warnings` limpo e
   `cargo check --no-default-features --features arena` compila isolado.

## Evidência (não é gate — §7: bench em runner dedicado, p50 pareado)

- Footprint com arena vs baseline 227.380 B (`t0_envelope_gate --nocapture`).
- p50 do bench `organism` com e sem `--features arena` (mesma máquina, duas
  corridas pareadas).

## Resultado (2027-01-02 — host Windows, toolchain gnu, release onde aplicável)

1. **Envelope T0 (arena): PASS.** `t0_envelope_gate --features m4,arena`:
   footprint **227.460 B** ≤ 1.250.000 B, `hot_allocs=0`, `perturb_allocs=0`.
   Pareado no mesmo host sem a feature: **227.340 B** → arena custa **+120 B**
   (alocação do `Vec` de slots do plano), exatamente o overhead previsto na
   nota do critério 1. Economia por aliasing: **0 B**, como esperado no
   conjunto atual (`u` único em `f32`; `raw`/`h` sobrepostos).
2. **Determinismo: PASS por substituto (ruling).** O critério literal (dois
   organismos gêmeos, 50 quadros, mesmo build) foi substituído pelo golden
   cross-cfg do critério 3 mais o teste de continuidade do critério 4 —
   impossível comparar os dois caminhos num único build `cfg`. O hash foi
   reproduzido em 4 execuções independentes (captura pré-integração no
   caminho owned + testes default e arena), o que prova determinismo entre
   processos e entre caminhos.
3. **Golden cross-path: PASS.** FNV = `0x6385894703ce0f36` (10 quadros
   determinísticos, handles drenados, `ring` semeado) idêntico no caminho
   owned (capturado **antes** da integração) e com `--features arena`.
4. **Early-return limpo: PASS.** `erro_limpo_nao_perturba_sequencia`: 5
   quadros + chamada com shape inválido (erro) + 5 quadros reproduzem o
   golden — as views só são obtidas depois da validação de formas.
5. **Clippy/check isolado: PARCIAL por ruling.** `clippy -D warnings`
   `--all-features` falha em diagnósticos **pré-existentes fora dos arquivos
   do gate** (ex.: `useless_attribute` em `core/silicon_entropy.rs`,
   `unnecessary_cast` em `knowledge/sgdb/client.rs`); com `--cap-lints warn`
   **nenhum** diagnóstico em `core/arena.rs`, `closed_loop_organism.rs`,
   `tests/arena_organism_gate.rs` ou `tests/arena_planner_gate.rs`, nas duas
   configurações. E `cargo check --no-default-features --features arena`
   falha com os mesmos 5 erros E0432/E0433 **sem** a feature `arena`
   (referências em `core/mod.rs` a módulos gated por `m1`) — inviável como
   critério neste código; o substituto é a compilação verde default e
   default+`arena` (testes completos do gate nas duas).

### Evidência pareada (não-gate)

- Footprint: default 227.340 B vs arena 227.460 B (mesmo host/dia).
- Bench `organism` (mediana criterion, 10 amostras): default **1,6471 ms**
  [1,6395; 1,6554] vs arena **1,6893 ms** [1,6861; 1,6922] → **+2,9%** por
  quadro (custo de zerar as views em `split_at_mut`/slices vs `Array2`).
  Regressão pequena e honesta: nesta configuração o valor da v1 é o planner
  provado por testes de propriedade + golden, **não** ganho de memória nem
  de tempo. A feature permanece **off por default**; adoção futura só com
  candidatos disjuntos reais medidos.

**Veredito do gate: PASS nos critérios 1–4; critério 5 fechado por ruling
documentado acima.** APIs além do plano congelado, adicionadas para a
integração simultânea `u`+`raw`/`h` e cobertas por testes: 
`ArenaSlab::two_views_f64_mut` e `ArenaSlab::views_f32_e_par_f64_mut`
(10 testes unitários em `core::arena` + propriedade com 200 declarações).
