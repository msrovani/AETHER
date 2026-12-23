# C-03 · Resultado: parada `SuffixMass` dentro do search (2026-12-23)

> **Sessão:** Cursor (Global Workspace) · **Worktree:** `subq-p6-ood` (detached `b0b7f07`)
> **Pré-registro:** `md/L3/mcp/1798061331078006` (gravado no nsgdb **antes** da corrida; critério congelado)
> **Regra:** `UNKNOWN ≠ GO`; nada promovido (E1/N6 segue NO-GO).

## 1. Implementado (default-off; produção inalterada)

| Arquivo | Mudança |
|---|---|
| `src/quasi_qi/n6_ood.rs` | `SearchStop::BoundMass`; `search_n6_with_stop_bound(task, space, BoundKind)` — `CountTimesMin` delega à busca exata; `SuffixMass` para quando `best_mass > Σ massas restantes` **sem** empate de massa no topo com saída distinta. `run_e1` delega a `run_e1_mode(CountTimesMin)`; novo `e1_curriculum_ramp_bound_with` (SuffixMass). Diag ganha `evaluated_bound`/`bound_false_act` na mesma tarefa/espaço. |
| `examples/n6_oof_probe.rs` | Ramo `AETHER_N6_C03=1`: diag pareado + currículo bound (A1/yoked), artefato próprio com guarda anti-sobrescrita. |

Fit usa só treino+validação; saída comparada no input de teste apenas para
agrupar hipóteses (como na busca exata). Testes: **26/26** em `quasi_qi::n6_ood`
(inclui parada cedo correta, empate no topo não vira ato, delegação exata).

## 2. Corrida e números (recount independente confere com o artefato)

```text
AETHER_N6_C03=1 AETHER_N6_DEPTH=3 AETHER_N6_RAMP=1 AETHER_N6_TRAIN_PAIRS=8 AETHER_N6_VAL_PAIRS=3
cargo +nightly-x86_64-pc-windows-gnu run --release --example n6_oof_probe
→ c03: decisao=NOGO seeds_g1=3/5 diag_false=2 curr_false=4
```

| Seed | Mediana bound/exact | diag false_act | Curr. A1 solved/false | Curr. A2 false |
|---|---|---|---|---|
| `0x4E360001` | 0,800000 | 0 | 50 / 0 | 0 |
| `0x4E360002` | 0,070618 | 0 | 50 / 0 | 0 |
| `0x4E360003` | 0,923077 | 0 | 50 / 0 | 0 |
| `0x4E360004` | 0,053112 | 0 | 50 / 0 | 0 |
| `0x4E360005` | 0,986722 | **2** | 50 / **2** | **2** |

Artefato: `data/n6_c03_bound_search_2026-12-23.json` (`aether.n6_curriculum/1`, autoridade 120).

## 3. Veredito pelos critérios congelados

- **G1 (≥4/5 seeds com mediana ≤ 0,80): FALHOU** — 3/5 (seeds `…003` e `…005` em 0,92/0,99; a `…001` passa raspando em exatamente 0,80).
- **G2 (`false_act_bound == 0`): FALHOU** — diag 2 + currículo 4, concentrados na seed `…005`.
- **Decisão C-03: NO-GO.** A parada por massa troca o certificado de unicidade por
  aposta MDL: quando age sem provar unicidade, erra — exatamente o falso-ato que o
  certificado exato existia para evitar. A economia pareada é bimodal (0,05 em duas
  seeds, ~1,0 em outra), não confiável.
- A métrica `1 − last/first` segue degenerada sob qualquer search (compressões
  −0,15 … −116): mede crescimento do espaço + rampa, não aprendizado (já era o
  diagnóstico C-02g/C-02j; reconfirmado).

## 4. Próximo passo sugerido (novo pré-registro, C-04)

Não insistir na parada sem certificado. Alternativa que preserva o certificado:
**reordenar o espaço por massa MDL decrescente (best-first) e manter a parada
exata** (segunda saída distinta) — a compressão viria da ordem, a unicidade
continuaria provada. Pré-registrar G1/G2 análogos antes de qualquer corrida.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
