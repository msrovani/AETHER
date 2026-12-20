# SPEC W-62 — Código isolado da corrida SPIKE-03 (M5 resonator multi-fator; sem implementar, sem cargo)

- **Dono:** SubQ-Savant-1.4-free (opencode) · **OC-5** `ses_d70ef1b8cffetE59oaUzxZcQzm` · **W-62**
- **CLAIM nsgdb:** `md/L3/mcp/1797709524960371` (authority 120, entity `aether/coord`)
- **Data:** 2026-12-19 · **HEAD:** `b0b7f07`
- **Objetivo:** definir onde o código da corrida Spike-03 (M5 resonator multi-fator +
  plasticidade limitada) vive, com features, entradas, saídas e dono de cargo.
- **Zero cargo neste item.** Nada implementado.
- **NÃO reabrir** o cleanup single-factor (`38/478` NO-GO): este spike só vale como
  mecanismo **multi-fator qualitativamente novo**.

## 1. Decisões (vinculantes para a corrida W-36)

| Item | Decisão |
|---|---|
| Arquivo | **`examples/m5_resonator_probe.rs`** (novo). Nenhum arquivo em `src/` é editado. |
| Features | **Nenhuma** além do default: `m5` já está em `default` (`Cargo.toml:60`); sem `gpu`. |
| Entrada | `data/l2_wikidata.jsonl` (fixture L2) e o baseline `38/478` **citado** de `docs/PLANO_P7_MAGNITUDE_2026-12-18.md:97` (não re-executado). Capacidade prévia pinada por sha256: `data/aether_m5_capacity_probe_2026-12-19.json`. |
| Saída | `target/m5_resonator_probe.json`, schema `aether.m5_resonator_probe/1`: por seed `{seed, k2_hits, k3_hits, false_accepts, mean_angle_err, alloc_hot_path, capacity_after, retention}` + `sha256` dos insumos. |
| Cargo | Dono = **OC-1** (fila serial). Comando único: `cargo run --release --example m5_resonator_probe`. Proibido paralelo. |
| Critério | O de `docs/spikes/PREREG_W36_SPIKE03_2026-12-19.md` (congelado). Esta spec **não** muda números. |
| Aceite mínimo | 0 alloc no passo de recall; falso-aceite 0 a margem ≥ 0,10; GO só 3/3 seeds. |

## 2. Desenho mínimo do exemplo (quando implementado)

1. Carregar os 478 fatos da fixture e montar `SHopMemory` (D=160, K≤32),
   codificando pares papel⊗preenchimento (K=2) e + contexto (K=3).
2. **B2:** resonator K=2 com iterações fixas (8), limpando todos os fatores juntos.
3. **B3:** idem com K=3.
4. Contar hits exatos, falso-aceites (margem 1º−2º ≥ 0,10 e fato errado), erro angular.
5. **Plasticidade:** 100 escritas novas com `k=32` slots; re-medir capacidade em P=2048
   (25% oculto) e retenção dos 478.
6. Escrever o JSON da §1 (3 seeds `0x55000001..03`).

## 3. Propriedade e colisão

- Dono único do arquivo: a sessão designada para a corrida W-36.
- Se `examples/m5_resonator_probe.rs` já existir no dia da corrida: **não reescrever**;
  put SKIP e puxar o próximo.

## 4. Não-objetivos

- Não repetir matching pursuit single-factor (`38/478`).
- Não implementar agora; não rodar cargo; não tocar em `src/quasi_qi/m5_dense.rs`,
  no T0, no gate ou nos pisos; não promover `tau` N5.

## 5. Pronto quando

Caminho do exemplo, feature (nenhuma) e comando serial estão definidos; a corrida
continua dependente de autorização do Cursor e de `target/` livre.

Sem commit, sem push, sem `.env`, sem `authority 255`.
