# EMBEDDED_INTELLIGENCE_ANALYSIS — análise da inteligência embracada no AETHER e seus limites

> **Status:** evidência (síntese de fatos medidos/dados em memória) + plano de
> mitigação (hipótese, autoridade 60). Nada aqui é ação autorizada; o núcleo
> não decide.
> **Data:** 2026-12-12 · **Escopo:** `AETHER` · `org:1/run:0` · entidade
> `aether/fisica`
> **Doutrina:** `AGENTS.md` (coprocessador, não LLM; núcleo não decide; T0
> orçado por contrato; quarentena de autoridade 60/120/255; escopo não vaza)
> **Memória:** fatos registrados em `md/L3/mcp/1797124658603000`
> (estado atual, auth 120), `md/L3/mcp/1797124662306000` (plano, auth 60) e
> `md/L3/mcp/1797124665693000` (status dos gaps, auth 120).

---

## 1. Premissas (base)

1. AETHER é coprocessador, não LLM: linguagem/extração vive na borda; o núcleo
   não tokeniza nem gera token a token.
2. O núcleo não decide: devolve fase/energia/evidência; o host decide o que
   entra no prompt e o que atravessa a borda.
3. T0 = core no-tokens (sem tokenizer, sem prosa, sem pixels/PCM no T0).
4. Orçamento físico como contrato: 81,3 µs/quadro (0,49% de 60 Hz), 0 alloc
   no hot-path, L2 ≤ 1,25 MB, N ≤ 512. Excedente → assíncrono fora do T0 ou
   recusa.
5. Autoridade: hipótese 60; verificado pelo agente 96–120; 255 só HITL.
   Certificado = `violações == 0` (factibilidade, não verdade).
6. Escopo `(organism, run, app)` não vaza.

## 2. O que é a inteligência embracada

Definição: o AETHER não "corpo" no sentido físico-real; é um **loop
físico/cibernético fechado** — o organismo M4 (`src/simulation/closed_loop_organism.rs`)
que amarra quatro estágios, sem tokens:

1. **Sensores:** 3 nós Kuramoto acoplados em `127.0.0.1` (R > 0,95); nós
   `AMBIENTE`, `MOVEL`, `BANCADA`.
2. **Perturbação física:** transiente ondulatório (`ξ ≠ 0` — obstáculo +
   assinatura acústica) injetada no nó `AMBIENTE` (~a cada 3 s).
3. **Propagação → onda:** deslizamento de fase visto no nó `BANCADA` vira
   campo contínuo (projeção fasorial cos/sin) e alimenta o
   `WaveInterferenceBlock` (filtragem por interferência destrutiva; só os
   ~32 modos da janela de 128 amostras).
4. **Colapso termodinâmico:** viés `h(t)` deforma o hamiltoniano; o
   `ThermodynamicIsingSolver` relaxa até `s* ∈ {-1,+1}^N` (decisão discreta
   por relaxamento, com trace de energia H(t)).
5. **Ação contínua:** `continuous_action ∈ [-1,+1]^N` derivado de
   `f_i = h_i + Σ_j J_ij s*_j` (campo médio `tanh(f_i/rms)`) filtrado por
   filtro passa-baixo exponencial (`actuator_tau = 0,1 s`; α ≈ 0,143 em 60 Hz).
   O filtro de inércia derruba o chattering (`continuous_action_delta =
   ‖u_t − u_{t−1}‖`).

O sensor é calibrado como banda: `sensor_noise = 0,35` (piso 0,35 reduz a
interferência; piso 0,03 espalha energia nos 32 modos e o truncamento modal
aumenta a entropia).

## 3. Estado atual (o que já é vivo)

| Dimensão | Estado | Evidência |
|---|---|---|
| Loop M4 | vivo; estágios medidos (N=64): solver 57,5 µs; readout 10,9; entropia 4,6; wave 3,9; actuator 2,6; ring 1,8; total 81,3 µs | `docs/AUDIT_CORE_EXTREMO_2026-11-24.md` §3 |
| Determinismo | bit-a-bit; `dot_f64` 16 acumuladores; sem intrinsics; `deny(unsafe_code)` | `src/core/thermodynamic_solver.rs:464-519` |
| Autocognição | SelfField (E4): `observe_j_stability`, `topo_stability_ema`, `observe_hierarchy`; gates `self_field_introspection_gate` | `src/core/self_field.rs:533-590` |
| G-ISO | **implementado** (`src/quasi_qi/giso.rs`): política = verificação por instância antes de transplantar; autoridade 120 base, 128 apenas com 2 cadeias independentes, nunca 255; no organismo real: 0 transplantes, 18 abstenções (distância 0,410 > tau 0,25 ⇒ NO-GO de transferência no regime medido) | memória `md/L3/mcp/1796866721616002`, `src/quasi_qi/giso.rs`, `src/quasi_qi/rg_shadow.rs` |
| G-LAW | **parcial**: `LawRecord` + `ORGANISM_LAW_AUTH = 120` + `stage_law` (SINDy → Law no SGDB); gate `g_law_distill_gate` | `src/knowledge/sgdb/ledger.rs:570-584`, `tests/g_law_distill_gate.rs` |
| G-MORPH | **pontos**: `new_basin_count`/`take` em `MorphogeneticField`; gate `g_morph_basin_gate` | `src/morphogenesis.rs:363`, memória SB-5 |
| G-ABD | **pontos de integração mapeados** (não laço fechado): `abstain` terminal; SelfField E4; `LyapunovCbf`/`EmaActuator` ← `epistemic_uncertainty`; pontos `daemon.rs:588-605`, `self_field.rs:533-546` | memória (POSICIONAMENTO CORRIGIDO), audit |
| L6 (LinUCB) | RG macro como feature do router (gate `linucb_rg_signature_gate`) | memória SB-3 |
| Fios de otimização aprovados (F1–F7, F16, F17, F18) | energia incremental (F1, SC-1), single FFT na entropia (F2, SC-2), `step_into` zero-alloc (F3), readout vetorizado com `UNROLL=16` (F16), presolve trail/pq zero-alloc (F17, SC-3), busy_work no boot + outbox em batches (F18, SC-4) | `docs/REGRAS_IMPL_SAT_2026-11-24.md` (SC-1…SC-4), `CHANGELOG.md` Sprint C |

## 4. Limites (itens do item 4, com status atualizado)

| # | Limite | Diagnóstico | Status |
|---|---|---|---|
| 4.1a | Solver domina o orçamento (57,5 de 81,3 µs) | O(8N)×O(N) no polish; energia 2–3× por quadro | F1, F2, F3, F16 (UNROLL=16), F17, F18 implementados (Sprint C); F5 (lazy-update do `descend`) pendente |
| 4.1b | Teto rígido: N≤512, L2 1,25 MB, 0 alloc | Contrato inegociável | — (regra) |
| 4.1c | E2 pendente (8,2–21 µs vs 4,07) | G3b não fechado | Pendente (fora do T0 ou ≤4,07 µs) |
| 4.2 | Motores cognitivos fora do laço (RG, Koopman/SINDy, Dreamer, AIF, CBF = 0 µs no ciclo) | Gap de integração | Pendente (F1) |
| 4.2a | G-ABD: `abstain` terminal; incerteza não é decisória | Laço abstain→hipótese→ação epistêmica ausente | Pontos mapeados (SelfField, LyapunovCbf/EmaActuator) |
| 4.2b | G-LAW: pipeline episódio→lei não conectado | `stage_law` existe; gate `g_law_distill_gate` pendente de conexão | Parcial |
| 4.2c | G-ISO: transferência | Implementado (`giso.rs`); NO-GO medido no organismo | Implementado; transferência não confirmada |
| 4.2d | G-MORPH: readout de conceito | `new_basin_count`/`take` existem | Pontos; gate `g_morph_basin_gate` |
| 4.3 | Modalidades fora do T0 (Core no-tokens) | Texto/pixels/PCM fora; cada modalidade é take enumerada | Por design (T-SENSOR, S*, V*, T-CODE, T-NL) |
| 4.4 | Autoridade/quarentena | 60/96–120/255; `violations==0` | Por design (invariante) |
| 4.5 | Escopo vazamento; colisão multicast (ARGH, SO_REUSEADDR) | Dois daemons colidem em 239.255.42.99:7777 | A8 parcial: `--multicast-port` (F17) ainda não existe |
| 4.6 | sensor_noise calibrado (0,35) e trade-off inércia×estabilidade | Constante de calibração; `actuator_tau=0,1 s` (~7× menos chattering) | Calibração medida; τ por A/B (`calibrate_tau`) |

## 5. Plano de mitigação (mapeamento)

| Limite | Ação | Gate / evidência |
|---|---|---|
| 4.1a | energia incremental no solver (F1, **feito** SC-1); lazy-update no descend (F5, **pendente**); single FFT (F2, **feito** SC-2); readout vetorizado (F16, **feito** com UNROLL=16) | `E6-mod2`, `E6-mod2b`, medido A/B com `hot_path_bytes = 0`, bit-a-idência do trace H(t); F5: gate MEASURED com h adversarial |
| 4.1b/4.1c | nada dentro do contrato; E2 ≤ 4,07 µs (G3b); o que exceder roda fora do T0 | Gates `E6-mod*` (0 alloc, teto N≤512) e G3b |
| 4.2 | fibração do M4: RG/SINDy/Dreamer/AIF/CBF entram no laço sem alterar 81,3 µs (custo só se importar) | F1–F7; laço abdutivo cabe nos ~16,5 ms livres ou assíncrono (A4) |
| 4.2a | G-ABD: ciclo abstain → hipótese (auth 60/96) → ação epistêmica de menor custo → re-observar → registrar desfecho; anti-loop via `max_probes_per_window`/`cost_ceiling` | G-ABD: false-act=0; artefato JSON; sem loop |
| 4.2b | pipeline episódio → Koopman/SINDy → artefato `Law` no SGDB (quarentena ≤120 até gate de predição); deduzir o 1.001º caso | G-LAW: gate `g_law_distill_gate` + gate de predição |
| 4.2c | transferência zero-shot por isomorfismo; `abstain` quando distância estrutural > limiar | G-ISO: benchmark cross-domínio versionado; política já em `giso.rs` |
| 4.2d | readout de bacia estável (ρ, energia) → tipar conceito → consolidação L2/SGDB + expert no MoE; homeostase | G-MORPH: sem runaway de densidade; gate `g_morph_basin_gate` |
| 4.5 | A8: federação de micro-organismos N=64/128, portas multicast segregadas (`--multicast-port`, F17), `ScopeId` isolado, precheck de duplicatas (F10) | Gates `federation-isolation.ps1` |

Ordem: F1–F7 → G-ABD/G-LAW/G-ISO/G-MORPH → A8.

## 6. Fontes e chaves de memória

- `docs/POSICIONAMENTO_AETHER.md`, `docs/AUDIT_CORE_EXTREMO_2026-11-24.md`
- `src/simulation/closed_loop_organism.rs`, `src/core/kuramoto_field.rs`,
  `src/core/wave_interference.rs`, `src/core/thermodynamic_solver.rs`,
  `src/core/self_field.rs`, `src/morphogenesis.rs`, `src/quasi_qi/giso.rs`,
  `src/quasi_qi/rg_shadow.rs`, `src/knowledge/sgdb/ledger.rs`
- Memória: `md/L3/mcp/1797124658603000` (estado, auth 120),
  `md/L3/mcp/1797124662306000` (plano, auth 60),
  `md/L3/mcp/1797124665693000` (status dos gaps, auth 120)
