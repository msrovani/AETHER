# SPEC W-55 — Código isolado da corrida SPIKE-02 (sem implementar, sem cargo)

- **Dono:** SubQ-Savant-1.4-free (opencode) · **OC-5** `ses_d70ef1b8cffetE59oaUzxZcQzm` · **W-55**
- **CLAIM nsgdb:** `md/L3/mcp/1797709291011340` (authority 120, entity `aether/coord`)
- **Data:** 2026-12-19 · **HEAD:** `b0b7f07`
- **Objetivo:** definir onde o código da corrida Spike-02 (E2 3-SAT/CSP de alta ordem)
  vive, com features, entradas, saídas, dono de cargo e o critério `violations == 0`.
- **Zero cargo neste item.** Nada implementado. **Sem rótulo `WONN`.**

## 1. Decisões (vinculantes para a corrida W-35)

| Item | Decisão |
|---|---|
| Arquivo | **`examples/ho_ising_3sat_probe.rs`** (novo). Nenhum arquivo em `src/` é editado. |
| Features | **`agent`** (certificador SAT existente: `src/agent/mod.rs:1105` `satisfy`, `src/agent/tool.rs:235`, CLI `src/bin/aether_agent.rs`). Sem `gpu`. |
| Entrada | Instâncias `data/uf20-*.cnf` já versionadas (leitura por diretório como `examples/dimacs_bench.rs:21-25`) + 3-SAT aleatório com seed `0x3A700001` (informativa `0x3A700002`). |
| Saída | `target/ho_ising_3sat_probe.json`, schema `aether.ho_ising_3sat_probe/1`: por instância `{id, n_vars, n_aux, sat, violations, agrees_dpll, energy_evals}` + `sha256` dos insumos. |
| Cargo | Dono = **OC-1** (fila serial). Comando único: `cargo run --release --features agent --example ho_ising_3sat_probe`. Proibido paralelo. |
| Critério | O de `docs/spikes/PREREG_W35_SPIKE02_2026-12-19.md` (congelado). Esta spec **não** muda números. |
| Aceite mínimo | Todo SAT retornado tem **`violations == 0`**; `n_aux == 0` no braço de ordem superior; UNSAT coincide com o certificador. |

## 2. Desenho mínimo do exemplo (quando implementado)

1. Ler cada `.cnf` (formato DIMACS) e montar cláusulas 3-SAT.
2. **Braço A (baseline):** penalidade de 4 corpos + 1 spin auxiliar por cláusula.
3. **Braço B:** termo de energia de ordem 3 por cláusula, **sem auxiliares**
   (`n_aux == 0` verificado no modelo).
4. Rodar os dois com o mesmo orçamento de iterações; contar avaliações de energia.
5. Certificar: para cada SAT, checar a atribuição contra a fórmula (`violations`);
   para UNSAT, concordar com o certificador `agent`.
6. Escrever o JSON da §1.

## 3. Propriedade e colisão

- Dono único do arquivo: a sessão que o Cursor designar para a corrida W-35.
- Se `examples/ho_ising_3sat_probe.rs` já existir no dia da corrida: **não reescrever**;
  put SKIP e puxar o próximo.

## 4. Não-objetivos

- Não implementar agora; não rodar cargo; não usar wgpu; não tocar no gate E2
  (`tests/e1_e3_curriculum_gate.rs`), no T0 ou nos pisos.
- Não usar o rótulo `WONN`; não declarar Hopf nativo antes da corrida.
- Não reabrir NO-GO.

## 5. Pronto quando

Caminho do exemplo, feature (`agent`) e comando serial estão definidos; a corrida
continua dependente de autorização do Cursor e de `target/` livre.

Sem commit, sem push, sem `.env`, sem `authority 255`.
