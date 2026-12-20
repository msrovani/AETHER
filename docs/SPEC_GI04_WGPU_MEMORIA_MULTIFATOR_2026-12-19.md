# SPEC GI-04 — wgpu fora do T0 + memória multi-fator com mitose (só desenho)

- **Dono:** SubQ-Savant-1.4-free (opencode) · **W-38** de `docs/LISTA_TRABALHO_2026-12-19.md`
- **CLAIM nsgdb:** `md/L3/mcp/1797706882904208` (authority 120)
- **Data:** 2026-12-19 · **HEAD:** `b0b7f07` · **Tipo:** spec de desenho. **NÃO implementa**, não promove gate.
- **Invariantes:** T0 permanece **N=64**; sem crate nova; sem `target-cpu=native` novo; sem editar `src/`.
- **Literatura 2025–2026 em QUARENTENA:** nenhum paper lido. `UNKNOWN ≠ GO`. Spec ≠ gate.

## Ponto focal

O AETHER já tem dois mecanismos nativos que se cruzam: o backend **wgpu opcional**
(feature `gpu`, fora do T0) e a **mitose celular determinística** (partição em escopos filhos
para caber no orçamento L2). GI-04 desenha como uma **memória multi-fator** pode crescer por
mitose e usar GPU sem tocar o envelope T0 — capacidade real sem perder o passo curto.

## Fatos de partida (HEAD `b0b7f07`)

- wgpu é dependência opcional: `Cargo.toml:91` (`gpu = ["dep:wgpu", "dep:bytemuck"]`);
  `src/lib.rs:23` descreve "wgpu, feature `gpu` (opcional, fora do T0)".
- Critério de entrada GPU: `src/core/gpu_gate.rs:3` (só entra se a *roofline* de banda
  justificar); `:56` `bytes()`, `:61` `projected_us()`, `:197` teste
  `reflexo_sub_200us_nao_justifica_wgpu`.
- Adaptador/device: `src/core/gpu/mod.rs:237` (`type Gpu`), `:247` `usable_adapters`,
  `:281` (device criado fora do caminho quente).
- Buffers persistentes e bind groups: padrão em `src/core/gpu/block_gibbs.rs:232`.
- Mitose: `src/platform/mitosis.rs:17` (`L2_BUDGET_BYTES = 1_250_000`), `:19`
  (`MIN_DENSITY_FLOOR = 0.15`), `:21` (`MAX_CHILDREN = 16`), `:23` (`SHARD_CAP = 48`),
  `:42` `MitosisPlan`, `:70` `covers()`, `:90` `supervise`, `:124` `plan`,
  `:192` `spawn_children`; testes `:284`, `:353`, `:383`.
- Memória M5 (base da célula): `src/quasi_qi/m5_dense.rs:147` (`SHOP_DIM = 160`),
  `:149` (`SHOP_MAX_K = 32`), `:180` (`SHopMemory`), `:4` (custo `O(P·D)`).

## Desenho A — wgpu (sempre fora do T0)

- **A1 posição:** GPU nunca dentro de `step_into`. É T1/T2 (uma chamada de motor fora do laço);
  o T0 continua N=64, 0 B de alocação, sem locks.
- **A2 entrada:** só com roofline favorável (`gpu_gate.rs`) — decisão por bytes/tempo
  projetado, não por entusiasmo. Host sem GPU = **N/A** honesto, nunca GO.
- **A3 ciclo de vida:** instância/adaptador/device uma vez por processo; buffers, pipelines e
  bind groups criados na inicialização (`block_gibbs.rs` como padrão) e reutilizados;
  **nenhuma criação de buffer no caminho quente**.
- **A4 transferência:** staging + `map_async` apenas entre passos; sem I/O no hot path.
- **A5 determinismo:** ordem de redução fixa; comparação CPU×GPU por tolerância `f32`
  declarada, nunca por igualdade bit-a-bit sem teste.
- **A6 fallback:** CPU sempre disponível; feature `gpu` default **off**.

## Desenho B — memória multi-fator com mitose

- **B1 célula:** `SHopMemory` (D=160, K=32, `O(P·D)`) com K fatores (ex.: papel,
  preenchimento, contexto) e cleanup conjunto (resonator; ver `SPIKE_03`).
- **B2 saturação:** predicado `MitosisInput` (`working_bytes`, `coupling_density`, `facts`,
  `shards`, `local_order`); `plan()` determinístico decide o split.
- **B3 partição:** `supervise()` gera `ChildShard` com `ScopeId` `run+1+i` disjunto;
  `covers()` garante sem perda; `MAX_CHILDREN 16`; `SHARD_CAP 48` fatos por shard.
- **B4 sem realocação:** shards pré-alocados; escrita nova vai ao shard com folga;
  autoridade de escrita **120** (128 só com ≥2 cadeias disjuntas; **255 nunca**).
- **B5 GPU:** contagem de fases / cleanup multi-fator é candidato T2 a wgpu **se** a
  roofline justificar (D=160 × K padrões × P fatos).
- **B6 invariantes:** a mitose não muda o T0; o T0 não muda a mitose.

## Critérios falsificáveis da corrida futura (este item NÃO corre)

- **G1 (gpu):** na carga de referência (P=2048, D=160, K=32), `projected_us` wgpu ≤ 80% do
  CPU no `gpu_gate` com dados reais; senão NO-GO.
- **G2 (multi-fator):** resonator ≥ 2× o single-factor na fixture L2 (critério detalhado em
  `SPIKE_03`); senão NO-GO.
- **G3 (mitose):** após o split, capacidade somada ≥ capacidade original, 0 fatos perdidos
  (`covers` verdadeiro) e working set de cada filho ≤ 1,25 MB; senão NO-GO.
- **G4 (T0):** 0 B alocados no `step_into` com tudo ligado e regressão de p50 ≤ 5%; senão NO-GO.
- Todos os números ficam **QUARENTENA** até existir artefato da corrida.

## Nativo vs princípio transferido

- **Nativo AETHER:** roofline do `gpu_gate`, feature `gpu`, buffers persistentes, plano/
  supervisor de mitose, `SHopMemory`.
- **Princípio transferido (quarentena):** metáfora biológica de mitose, resonator
  multi-fator, tensor cores e afins — nomes/resultados de papers = UNKNOWN até artefato.

## Riscos / kill switch

Ligar GPU no T0; crate nova; `target-cpu=native` novo; spawn de processos; `authority 255`;
commit/push/.env. Qualquer um ⇒ **parar** e reportar. GPU sem GPU no host = N/A.

## Não-objetivos

- Não implementar neste ciclo; não promover N5/`tau`; não remédir P6 v4; não editar `src/`.

## Próximo passo

Depois desta spec: `W-34`…`W-37` (corridas dos spikes) e uma sonda wgpu/mitose futura com
pré-registro próprio na fila serial (target livre) e HITL para crate/config se necessário.

Sem commit, sem push, sem `.env`, sem `authority 255`.
