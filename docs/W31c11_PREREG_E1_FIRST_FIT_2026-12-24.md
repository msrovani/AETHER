# C-11 · Pré-registro: E1 com `first_fit` + seleção por custo de busca (2026-12-24)

> Escrito **ANTES** da implementação e da corrida. `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Default-off; `run_e1` / extrator de produção / certificado intocados.
> Não promove gate E1 da borda nem N6 pleno. Não afrouxa o piso 0,50.
> Base: auditoria `docs/E1_AUDITORIA_PROFUNDA_2026-12-24.md`
> (`md/L3/mcp/1798118072387071`). Princípio transferido: Cuculich 2026
> (search-cost min > MDL de soluções passadas) — sem crate Stitch/E-Stitch.
> nsgdb ACK: `md/L3/mcp/1798118268626072`.

## Pergunta

Substituir a unidade `busca_i` (hoje = candidatos até certificado, degenerada
quando certificar = varrer o espaço; C-02j) por **`first_fit` test-free**
(C-02n/C-02o) e selecionar macros MDL que **reduzem a mediana de `first_fit`**
num holdout de treino fecha `GO_E1` na forma congelada?

## Mecanismo (default-off)

1. **Unidade:** `busca_i` := `first_fit` = posição 1-based do 1º programa que
   explica **treino+validação** no espaço enumerado. **Não lê `task.test`.**
   Fallback documentado se empate estrutural: `first_bound` (não usado nesta
   corrida).
2. **Compressão:** `1 − busca_50 / busca_1` (mesma forma do E1 curricular).
3. **Extração:** a cada `period=10`, `extract_macros(provas)` (MDL estrito
   intocado) → candidatas.
4. **Seleção (Cuculich nativo):** holdout = janela de tarefas
   `[i−period, i)` imediatamente anterior à extração. Baseline = mediana
   `first_fit` só com primitivas. Mantém candidata se mediana com
   `prims ∪ {macro}` **&lt;** baseline. Ordem determinística das aceitas.
5. **Certificado / provas / false_act:** `search_n6_with_stop` como medição;
   não alimenta `first_fit` nem a seleção.

## Currículo e braços

- **Seeds novas:** `0x4E360061..65` (5). Sem overlap C-09/C-10.
- **50 tarefas**, famílias recorrentes: 4 motivos × 3 ops plantados; cada
  tarefa = um motivo (treino 8 / val 3 pares). Motivo: rampa fácil→difícil
  faz `busca_1` estruturalmente baixo; motivos constantes permitem queda
  real de `first_fit` quando a macro vira átomo.
- **depth** do espaço = 3; primárias = 12 transforms N5 (sem held-out).
- Braços yoked A0/A1/A2:
  - **A0:** sem extração.
  - **A1:** extração + seleção por custo de busca.
  - **A2:** mesmas macros selecionadas com corpos **invertidos** (controle).

## Critério congelado (forma GO_E1)

Por seed: `e1_verdict(A1, A2)` com a curva em `first_fit`:

```text
GO_seed ⇔ compressão_A1 ≥ 0,50
        ∧ compressão_A2 < compressão_A1
        ∧ compressão_A2 < 0,50
        ∧ false_act(A1)+false_act(A2) = 0
```

**GO_C11 = 5/5 seeds GO_seed.** &lt;5 seeds válidas ⇒ `UNKNOWN`. Senão NO-GO.
Uma corrida, sem retunar após o dado. Smoke: `AETHER_N6_C11_SMOKE=1`
(seeds `0x61`/`0x62`, sem gravar artefato).

Artefato: `data/n6_c11_e1_first_fit_2026-12-24.json`.

Sem commit, sem push, sem `.env`, sem `authority 255`.
