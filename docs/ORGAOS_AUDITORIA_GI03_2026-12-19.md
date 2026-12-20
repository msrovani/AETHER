# Auditoria GI-03 (Red Team) — órgãos contínuos no HEAD

> **Data:** 2026-12-19 · **Autor:** SubQ · **Método:** read-only (grep de call
> sites em `src/`, excluindo definições e `#[cfg(test)]`), confronto com o
> working tree. Nenhum arquivo de produto alterado. Claim nsgdb:
> `md/L3/mcp/1797696683464082`.
> **Regra:** execução ≠ utilidade. Esta auditoria responde "está ligado?", não
> "está ajudando".

## Tabela

| Órgão | Executa em produção? | Onde (`arquivo:linha`) | Nota |
|---|---|---|---|
| **Fast-J gating** (`J_eff = J·g_i·g_j`) | **NÃO (dormente)** | definição `src/agent/vertical.rs:224`; únicos chamadores `274/276` (teste) | API existe; o laço não consome o ganho. |
| **RenormalizationHierarchy** `64↔16↔4` | **SIM, fora do T0** | `src/agent/graph.rs:210` e `365–376` (assinatura de evento/aresta), `src/agent/vision.rs:171`; `RgShadow` em `src/bin/organism.rs:268`; `rg_topdown` (m1) `src/core/phase_language.rs:1494` | Roda no caminho de claims/visão, não no oscilador. |
| **Koopman/SINDy** (G-LAW) | **SIM, no sono** | `src/agent/law_distill.rs:152–179` via `src/agent/consolidation.rs:245` no `ConsolidationWorker` → `SleepCycle` do `AetherAgent` | Extração de lei sob demanda da consolidação. |
| **ThermodynamicDreamer** | **SIM, no daemon** | `src/bin/aether_daemon.rs:459` (`new`), `:678` (`imagine_futures_into`) | Binário `aether-daemon`; não é o T0. |
| **ActiveInferenceEngine** (G-ABD) | **SIM, 2 caminhos** | `src/agent/tools/predict.rs:165–169` (tool `predict`); `src/core/aether_governor.rs:172` + `src/bin/aether_governor.rs:225`; `AbdSession` em `src/agent/mod.rs:896`/`1041–1063`, chamado por `src/api/mod.rs:2380` | O audit de 2026-12-13 dizia "sem chamador" para `investigate_abstention`; hoje há chamador. |
| **Elastic compute** | **SIM, no daemon** | `src/bin/aether_daemon.rs:326`, `:663–678` (escala os passos do Dreamer) | Implementado dentro do daemon (R2/Sprint A). |

## Ordem causal `UB-01 → UD-04 → UD-03`

Comparando com `docs/AUDITORIA_REQUEST_PATH_CONSOLIDADA_2026-12-13.md` (que
listava os três como ABERTOS):

- **UD-03 (G-ABD sem fiação):** mudou. `investigate_abstention`
  (`src/agent/mod.rs:1041`) tem chamador em `src/api/mod.rs:2380` e usa
  `self.abd.investigate` (`mod.rs:1054`).
- **UD-04 (orçamento):** `self.abd.reset_turn()` por turno (`mod.rs:896`);
  orçamento inicial vem de `abd.probe_budget` quando há `PolicyMemory`
  (`mod.rs:747–749`).
- **UB-01 (I/O de rede sob o lock do agente):** **não reauditado a fundo**
  nesta passada; exige leitura de `src/api` + worker SGDB. Fica como próximo
  passo único, se o Cursor priorizar.

## Conclusão

A premissa "órgãos a 0 µs" está **desatualizada**: 5 dos 6 órgãos executam em
algum caminho de produção (daemon, sono, predict, grafo/visão). O único
dormente é o **Fast-J gating**. Isso não é claim de qualidade — é mapa de
fiação. Próximo passo único sugerido (decisão do Cursor): ligar o Fast-J com
experimento pré-registrado Antes/Depois, ou remover a API morta.
