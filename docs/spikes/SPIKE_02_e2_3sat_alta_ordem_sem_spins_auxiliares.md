# SPIKE-02 — E2 3-SAT/CSP: Ising/Hopf de ordem superior sem spins auxiliares de quadratização

- **Dono:** SubQ-Savant-1.4-free (opencode)
- **Data:** 2026-12-19 · missão `md/L3/mcp/1797697968431115`
- **Tipo:** micro-spec falsificável. **NÃO implementa** o spike; sem crate nova; sem tocar gate/piso/T0.
- **Literatura 2025–2026 em QUARENTENA:** nenhum paper lido neste turno. `UNKNOWN ≠ GO`.
- **Rótulo proibido:** `WONN` (sem fonte primária confirmada).

## Ponto focal (como isto gera IA)

O raciocínio simbólico do AETHER resolve SAT/CSP com certificado (`violations == 0`).
Uma cláusula 3-SAT na energia padrão exige quadratização (spins auxiliares) para virar
Ising de 2 corpos. Se um termo de **ordem superior** (3 corpos de fase / acoplamento
Hopf) representar a cláusula sem auxiliares, o espaço de busca cresce menos e o
certificado continua auditável.

## Fatos de partida (HEAD)

- `src/core/thermodynamic_solver.rs`: Ising de **2 corpos** no HEAD.
- `src/core/kuramoto_field.rs`: Kuramoto, **sem Hopf** no HEAD.
- Solver SAT do agente já emite certificado (`aether-agent sat`, violations=0 nos gates).
- Conjunto de teste já usado por sonda: 129 instâncias SATLIB uf20 + 3-SAT aleatório.
- E2 é gate existente (`tests/e1_e3_curriculum_gate.rs`); este spike **não** o altera.

## Hipótese falsificável (H)

Existe uma codificação de cláusula 3-SAT em termo de energia de ordem 3 (produto triplo
de fases; variante Hopf = osciladores com acoplamento triplo) tal que, nas 129 uf20 +
3-SAT aleatório, um solver de energia de ordem superior **sem nenhum spin auxiliar**
devolve SAT com `violations == 0` (certificado) e UNSAT certificado pelo DPLL atual,
com taxa de acerto **igual** ao solver atual em todas as instâncias.

## Medida

1. `n_vars` do modelo == n_vars da instância (prova de zero auxiliares).
2. `violations` de cada SAT retornado (checagem direta da fórmula).
3. Acertos SAT/UNSAT vs DPLL atual (129+ instâncias).
4. Avaliações de energia até achar modelo satisfatório (mesmo orçamento de iterações
   para as duas codificações), e `0 alloc` no passo de energia.

## Critério pré-registrado GO/NO-GO

- **GO** se TODOS: (a) zero spins auxiliares em todas as instâncias; (b) todo SAT
  retornado tem `violations == 0`; (c) todo UNSAT coincide com o DPLL; (d) acerto
  total == DPLL (sem perder nenhuma); (e) média de avaliações de energia ≤ a da
  codificação quadratizada com o mesmo orçamento.
- **NO-GO** se qualquer: aceitar `violations > 0` (unsound), precisar de auxiliar,
  divergir do DPLL, ou custar mais avaliações.
- Sonda **não promove** ao gate E2 nem ao T0.

## Isolamento

- `examples/ho_ising_3sat_probe.rs` (novo) + fixture uf20 já usada; zero edição em
  `src/core/*`, `src/quasi_qi/*`, gates e pisos.
- Cargo só na fila serial, `target/` livre. Sem feature nova no crate: sonda em exemplo.

## Nativo vs princípio transferido

- **Nativo AETHER:** solver SAT certificado, gate E2, uf20, memória de fase (M5).
- **Princípio transferido (quarentena):** Ising de ordem superior sem quadratização e
  acoplamento Hopf; nomes/resultados dos papers são UNKNOWN até a sonda.

## Não-objetivos

- Não substituir `thermodynamic_solver` nem `kuramoto_field` no HEAD.
- Não rotular como WONN nem como "Hopf nativo" antes da sonda.
- Não mexer no T0.

## Próximo passo (após GO)

Subir ao Cursor/HITL a proposta de módulo opt-in; até lá é sonda fora do gate.

## Confronto HEAD (W-19, 2026-12-19, zero cargo)

- Ising de 2 corpos: `src/core/thermodynamic_solver.rs:44` (`IsingLandscape::j` é `[B, N, N]`, `h` é `[B, N]`).
- `src/core/kuramoto_field.rs`: 0 ocorrências de `Hopf`.
- Certificado SAT: `src/agent/cli.rs:54`; gate E2: `tests/e1_e3_curriculum_gate.rs`.
- **QUARENTENA:** "129 instâncias uf20" só aparece em `data/aether_latent_reasoner_probe_2026-12-19.json:5` (`instances:129`); `examples/latent_reasoner_probe.rs` não está no main (uf20 no main: `examples/dimacs_curriculum.rs:1`, `examples/dimacs_transfer.rs:1`). Rótulo `WONN` continua proibido.

## Confronto HEAD (W-19, 2026-12-19)

- Ising de 2 corpos confirmado: `src/core/thermodynamic_solver.rs:6` (energia par a par) e `IsingLandscape` `:77–82` (`j [B,N,N]`, `h [B,N]`).
- Kuramoto sem termo Hopf: `grep Hopf` em `src/core/kuramoto_field.rs` = 0 ocorrências (ausência do termo, não prova matemática).
- Certificado SAT: `src/core/certificate.rs` existe (convenção de soma `:207`). Gate E2: `tests/e1_e3_curriculum_gate.rs` existe.
- **NÃO LOCALIZADA no main tree:** a sonda das 129 instâncias (`examples/latent_reasoner_probe.rs` está só no worktree `subq-p6-ood`, untracked). Referência em quarentena até haver caminho no main.
- Detalhe em `docs/spikes/CONFRONTO_HEAD_2026-12-19.md`.

## Confronto HEAD (W-19, 2026-12-19)

- Ising de 2 corpos: `src/core/thermodynamic_solver.rs:44` (`j: [B, N, N]`, `h: [B, N]`).
- Kuramoto sem Hopf: `src/core/kuramoto_field.rs:249` (`KuramotoPhaseNode`); zero `Hopf` em `src/core`.
- Solver SAT: `src/bin/aether_agent.rs`; gate E2: `tests/e1_e3_curriculum_gate.rs`.
- **QUARENTENA:** "129 instâncias uf20 + 3-SAT aleatório" — uf20 existe no HEAD
  (`src/quasi_qi/mod.rs:79`, `tests/branching_policy_gate.rs:84`, `examples/dimacs_bench.rs:8`), mas a
  contagem 129 veio da sonda do worktree (`examples/latent_reasoner_probe.rs` ausente no main).
  Detalhe em `docs/spikes/CONFRONTO_HEAD_2026-12-19.md`.
