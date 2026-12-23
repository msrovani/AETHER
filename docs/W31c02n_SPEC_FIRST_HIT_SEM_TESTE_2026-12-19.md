# C-02n · Espec: FIRST_HIT sem usar o teste (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02n
> **Worktree:** `subq-p6-ood` · **Spec only; nada editado, nada corrido.**
> Claim: `md/L3/mcp/1797714695057611`
> **Motivo (C-05h):** o `first_hit` do C-02k compara `p.apply(test.0)` com o vencedor —
> **usa o teste**. Nenhuma spec nova pode usar `test` na métrica de compressão.
> **Regra:** `UNKNOWN ≠ GO`; N6 NOGO; r6 não autorizada.

## 1. Proibição explícita

Na métrica de compressão é **proibido** usar `task.test` (entrada **ou** saída), direta
ou indiretamente: nada de `p.apply(&task.test.0)`, nada de agrupar hipóteses pela saída
de teste, nada de τ escolhido olhando o teste.

## 2. Métrica primária (test-free): `first_fit`

```text
scan_i   = varredura do espaço n6_space(átomos_i, depth) na ordem atual
first_fit_i = posição (1-based) do PRIMEIRO programa p com
              p explica TODOS os pares de treino e validação
              (se nenhum, first_fit_i = |espaço_i|)
norm_ff_i = first_fit_i / |espaço_i|
M_ff(seed) = mediana{ norm_ff_i : i com ao menos 1 programa consistente }
compressao_ff(seed) = 1 - M_ff(seed)
```

Observação: todos os programas consistentes produzem a mesma saída em treino+validação
por definição; não há como (nem por que) separá-los por saída sem o teste. O agrupamento
por saída do `search_n6` atual fica **fora** desta métrica.

## 3. Métrica secundária (test-free, executável): `first_bound`

Parada antecipada por limite de massa MDL, sem oráculo:

```text
m(p)      = 2^{-custo(p)}                     (massa MDL da spec)
c_min     = min custo no espaço
M_k       = maior massa de um grupo consistente visto até a posição k
U_k       = (|espaço| - k) * 2^{-c_min}       (teto do que ainda pode aparecer)
first_bound_i = menor k com M_k > U_k; se nunca, |espaço|
```

É executável em tempo real e não olha o teste. Reportar separado de `first_fit`.

## 4. Critério (esqueleto; a corrida exige pré-registro próprio)

- Por seed: `compressao_ff >= 0,50` **e** `compressao_ff_yoked < compressao_ff_aprendida`
  **e** `compressao_ff_yoked < 0,50` **e** `false_act = 0` **e** tarefas com fit ≥ 40/50.
- Currículo GO só 5/5; UNKNOWN se amostra insuficiente.
- Yoked obrigatório (C-02l). Piso é de sonda, não gate E1.

## 5. Auditoria anti-vazamento (exigível no gate futuro)

1. `grep` do código da métrica: **zero** ocorrências de `task.test`/`test.0`/`test.1`.
2. Teste de permutação: trocar o gabarito de teste não pode mudar `first_fit` nem `first_bound`.
3. Red Team confirma que τ não vê o teste.

## 6. Gap de implementação (não feito aqui)

`TaskDiag` (`n6_ood.rs:268`) não grava `first_fit`, `first_bound` nem `space_size`
(`space.len()` descartado em `:496`); o modo diag não tem braço yoked
(`n6_oof_probe.rs:65–69`). Qualquer edição exige ticket próprio.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
