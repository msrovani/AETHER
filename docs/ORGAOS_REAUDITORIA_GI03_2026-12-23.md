# Reauditoria GI-03 — órgãos contínuos no HEAD `2e5d8ce` (2026-12-23)

> **Método:** read-only (`rg` em `src/`, leitura dos call sites citados) sobre o
> `HEAD` `2e5d8ce`. Complementa `docs/ORGAOS_AUDITORIA_GI03_2026-12-19.md`
> (que estava sobre `b0b7f07`); não a substitui como evidência histórica.
> **Regra:** execução ≠ utilidade — isto é mapa de fiação, não claim de ganho.

## Tabela (estado no HEAD atual)

| Órgão | Estado | Evidência (`arquivo:linha`) |
|---|---|---|
| **Fast-J (registry)** `fast_j_gain_into` | **DORMENTE** | Definição `src/agent/vertical.rs:224`; únicos chamadores são os testes `:274/:276`. O `SpecialistRegistry` vive no `ConsolidationWorker` (`src/agent/consolidation.rs:183`, accessor `:227`), mas o ganho **nunca é consumido** em produção. |
| **Fast-J (onda)** `fast_g_from_wave` | **LIGADO, só no daemon** | `src/bin/aether_daemon.rs:642` → `src/morphogenesis.rs:767` (`g_buf`, `g_i = 1 − tanh(|Y_i|)`), aplicado como multiplicador do termo hebbiano em `try_evolve_topology` (doc em `morphogenesis.rs:738`). `coupling()` (`morphogenesis.rs:732`) devolve `J` cru; o daemon copia para `j_field` (`aether_daemon.rs:650`) e alimenta o Dreamer (`:678`). Fora do caminho da API. |
| **RenormalizationHierarchy** `64↔16↔4` | LIGADO fora do T0 | `src/agent/graph.rs:261` (`new(GRAPH_MICRO)`), `src/agent/vertical.rs` (`ascend_guarded`, `compression_residual`), importado pela consolidação (`consolidation.rs:24`). |
| **Koopman/SINDy** (G-LAW) | LIGADO fora do T0 | `src/bin/aether_governor.rs:216` (`OnlineKoopmanOperator::lifted`); destilação de lei na consolidação/sono (auditoria de 19/12: `law_distill.rs` via `consolidation.rs` — existência reconfirmada, linhas não relidas nesta passada). |
| **ThermodynamicDreamer** | LIGADO no daemon | `src/bin/aether_daemon.rs:678` (`imagine_futures_into`, lido nesta passada). |
| **Elastic compute** | LIGADO no daemon | `src/bin/aether_daemon.rs:663–678`: `steps_eff` escala pela incerteza epistêmica (teto 30×) e pelo resíduo do quadro (`remaining_us` vs. teto de 16.667 µs). |
| **ActiveInference** (G-ABD) | LIGADO em 2 caminhos | Tool `predict`: `src/agent/tools/predict.rs:168`; `AbdSession::investigate_abstention` em `src/agent/mod.rs:1038`, chamado por `src/api/mod.rs:2382`. |
| **SHopMemory** | LIGADO nos caminhos de agente | `src/agent/latent_reason.rs:129`, `src/agent/working.rs:118`. |
| **UB-01** (I/O de rede sob lock) | **MITIGADO na borda API** (resíduo interno UNKNOWN) | `preload_memory` (`src/api/mod.rs:2190`) e `prefetch_probe_claim` (`:2378`) rodam **antes** do lock do agente; a closure de `investigate_abstention` só clona claim pré-buscado (`:2396`); `agent.run_owned` roda sob `lock_state_agent` próprio (`:2367`, serializa só o agente). O I/O de rede/disco serializa sob `lock_edge` (shard SGDB, cliente `&mut` único: `:1908/:2160/:2191/:2222`) sem segurar agente/estado. Resíduos: `MemoryExpert` dentro de `run_owned` não relido nesta passada; `rx.lock()` (`:655`) durante `recv()` bloqueante do accept-loop (consumidor único). Veredito gravado: `md/L3/mcp/1798061331062005`. |

## Leitura

1. A premissa “órgãos a 0 µs” segue desatualizada, **exceto** pelo ganho Fast-J do
   `SpecialistRegistry`: existe, é testado, mora no worker de consolidação — e
   ninguém o consome. É o único candidato limpo a “religar 1 órgão” do GI-03.
2. Há **dois** Fast-J com nomes parecidos: o de onda (daemon, morfogênese) está
   ligado; o de registry (vertical/consolidação) está dormente. Não confundir.
3. Nenhum destes órgãos roda dentro do oscilador `T0` (correto por construção:
   `N=64`, 0 alloc, sem lock/I/O no hot-path). “Ligado” aqui significa caminho de
   agente/daemon/governor, nunca o núcleo.
4. **UB-01:** mitigado na borda da API (preload/prefetch fora do lock do agente;
   ver tabela). O fechamento formal da ordem `UB-01 → UD-04 → UD-03` ainda exige
   ler `run_owned`/`MemoryExpert` — não feito nesta passada.

## Próximo passo sugerido (decisão do gestor; exige pré-registro)

Experimento único e falsificável: consumir `fast_j_gain_into` no caminho de
consolidação (ganho → especialistas/`ascend_guarded`) com medição **Antes vs.
Depois** (mesma semente/carga, janela ociosa) em identificação de lei ou tarefa
causal held-out — ou remover a API morta. Sem pré-registro, não religar.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
