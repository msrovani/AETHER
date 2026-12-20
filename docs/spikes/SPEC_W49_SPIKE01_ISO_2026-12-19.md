# SPEC W-49 — Código isolado da corrida SPIKE-01 (sem implementar, sem cargo)

- **Dono:** SubQ-Savant-1.4-free (opencode) · **OC-5** `ses_d70ef1b8cffetE59oaUzxZcQzm` · **W-49**
- **CLAIM nsgdb:** `md/L3/mcp/1797709217054332` (authority 120, entity `aether/coord`)
- **Data:** 2026-12-19 · **HEAD:** `b0b7f07`
- **Objetivo:** definir **onde** o código da corrida Spike-01 vive, com quais features,
  entradas, saídas e dono de cargo, para destravar `W-34-PREP` (BLOCKED na OC-1).
- **Zero cargo neste item.** Nada implementado.

## 1. Decisões (vinculantes para a corrida W-34)

| Item | Decisão |
|---|---|
| Arquivo | **`examples/multihop_join_probe.rs`** (novo). Nenhum arquivo em `src/` é editado. |
| Features | **Nenhuma** além do default. O gate roda sem feature (`scripts/onda0_g1_g7.ps1:316`); `FhrrStore` está no core (`src/core/fhrr.rs:191`). A parte GPU (`gpu`, `Cargo.toml:91`) **não** entra na corrida W-34 (H2 = N/A neste host). |
| Entrada | Fixture `data/l2_wikidata.jsonl` (default do gate em `tests/multihop_i52_gate.rs:304`) + as mesmas 40 consultas construídas pelo gate (`setup :115`, `run_arms :146`, `gate_multihop_i52_armas_a_b :302`). |
| Saída | `target/multihop_join_probe.json`, schema `aether.multihop_join_probe/1` (contadores, p50/p99 por braço, respostas por consulta, sha256 dos insumos). Cópia para `data/` só se o master pedir. |
| Cargo | Dono = **OC-1** (fila serial). Comando único: `cargo run --release --example multihop_join_probe`. Proibido paralelo. |
| Critério | O de `docs/spikes/PREREG_W34_SPIKE01_2026-12-19.md` (congelado). Esta spec **não** muda números. |

## 2. Desenho mínimo do exemplo (quando implementado)

1. Carregar `data/l2_wikidata.jsonl` no mesmo formato do gate.
2. Construir as 40 consultas com a mesma lógica do gate (`:115`/`:146`).
3. **Braço A instrumentado:** mesma lógica do braço vigente do gate (chamadas
   `store.query` equivalentes a `:167`/`:168`/`:194`) + contador de tuplas candidatas.
4. **Braço B:** lazy trie / Free Join sobre os mesmos fatos e consultas, mesmo contador.
5. Comparar respostas por consulta; medir p50/p99; escrever o JSON da §1.
6. Se o braço A não reproduzir o artefato `target/multihop_i52_gate.json`
   (20/20, precision 1,0, abstain 1,0, false_act 0) ⇒ `BLOCKED`, não GO.

## 3. Propriedade e colisão

- Um único dono do arquivo: a sessão que o Cursor designar para a corrida W-34 (OC-1).
- Se `examples/multihop_join_probe.rs` já existir no disco no dia da corrida:
  **não reescrever**; put SKIP e puxar o próximo (regra 8 do despacho 16:31).

## 4. Não-objetivos

- Não implementar o exemplo neste item; não rodar cargo; não usar wgpu; não tocar no gate
  `multihop_i52_gate`, no piso G6, no T0 ou nos pisos.
- Não reabrir CEGAR/MIH/DBL.

## 5. Pronto quando

`W-34-PREP` da OC-1 deixa de ser BLOCKED: caminho do exemplo, feature (nenhuma) e comando
serial estão definidos; a corrida continua dependente de autorização do Cursor.

Sem commit, sem push, sem `.env`, sem `authority 255`.
