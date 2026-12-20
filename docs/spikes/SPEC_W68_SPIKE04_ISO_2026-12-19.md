# SPEC W-68 — Código isolado da corrida SPIKE-04 (T2→T0 assíncrono; envelope T0 intacto)

- **Dono:** SubQ-Savant-1.4-free (opencode) · **OC-5** `ses_d70ef1b8cffetE59oaUzxZcQzm` · **W-68**
- **CLAIM nsgdb:** `md/L3/mcp/1797709554258376` (authority 120, entity `aether/coord`)
- **Data:** 2026-12-19 · **HEAD:** `b0b7f07`
- **Objetivo:** definir onde o código da corrida Spike-04 (updater assíncrono na folga do
  período T0) vive, com features, entradas, saídas e dono de cargo.
- **Sem implementar.** O T0 **não** é alterado. Timing só em **janela ociosa declarada**
  (opção B do master).

## 1. Decisões (vinculantes para a corrida W-37)

| Item | Decisão |
|---|---|
| Arquivo | **`examples/t2_t0_async_probe.rs`** (novo). Nenhum arquivo em `src/` é editado. |
| Features | **Nenhuma**, sem editar `Cargo.toml`: o updater é ligado por `AETHER_T2ASYNC=1` lido **pelo próprio exemplo**; default off. |
| Entrada | Sintética: estado de 16 dimensões, ≤ 8 termos SINDy; sem fixture externa. Baseline = braço A medido na mesma janela. |
| Saída | `target/t2_t0_async_probe.json`, schema `aether.t2_t0_async_probe/1`: `{t0_alloc_bytes, t0_working_set_b, p50_off_us, p50_on_us, regression_pct, max_err_sindy, max_err_vmp, slack_sufficient_frac, load_note, runs}`. |
| Cargo | Dono = **OC-1** (fila serial). Comando único: `cargo run --release --example t2_t0_async_probe`. Proibido paralelo. |
| Janela | Só em janela ociosa **declarada**; se houver `cargo`/`rustc` alheio ou carga alta: **BLOCKED**, não NO-GO. |
| Critério | O de `docs/spikes/PREREG_W37_SPIKE04_2026-12-19.md` (congelado). Esta spec **não** muda números. |
| Aceite mínimo | 0 B no `step_into`, working set ≤ 1 250 000 B, regressão p50 ≤ 5%, erro ≤ 1e-6, folga 100%, determinismo 2×. |

## 2. Desenho mínimo do exemplo (quando implementado)

1. Construir o passo T0 de referência (sem updater) e medir p50 por K quadros.
2. Ativar o updater (`AETHER_T2ASYNC=1`): 1 atualização SINDy streaming, 1 iteração
   VMP/Bethe e 1 lote Langevin por período, com buffers pré-alocados.
3. Medir de novo p50/p99, alocações e working set pelo mesmo instrumento.
4. Comparar cada estimador incremental com o cálculo batch equivalente (erro máximo).
5. Escrever o JSON da §1 com a carga da máquina anotada.

## 3. Propriedade e colisão

- Dono único do arquivo: a sessão designada para a corrida W-37.
- Se `examples/t2_t0_async_probe.rs` já existir no dia da corrida: **não reescrever**;
  put SKIP e puxar o próximo.

## 4. Não-objetivos

- Não editar `tests/t0_envelope_gate.rs`, o laço T0 (`src/core/*` do caminho quente),
  os pisos ou o gate.
- Não medir timing sob carga; não usar “melhor-de-3”.
- Não promover nada (T0 é congelado).

## 5. Pronto quando

Caminho do exemplo, ausência de feature (env do exemplo) e comando serial estão definidos;
a corrida continua dependente de autorização do Cursor, de janela ociosa e de `target/` livre.

Sem commit, sem push, sem `.env`, sem `authority 255`.
