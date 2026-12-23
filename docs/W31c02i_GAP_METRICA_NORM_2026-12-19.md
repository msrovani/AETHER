# C-02i · Gap da métrica normalizada (read-only, 2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02i
> **Worktree:** `subq-p6-ood` · **Read-only: nada editado, nada corrido.**
> Claim: `md/L3/mcp/1797714264260550` · **Regra:** `UNKNOWN ≠ GO`; N6 NOGO.

## 1. Pergunta

O código atual de `n6_ood.rs` / `n6_oof_probe.rs` já grava **`evaluated`** e
**tamanho do espaço** por tarefa Certified?

## 2. Resposta curta

**`evaluated`: SIM. Tamanho do espaço: NÃO** (nem no `TaskDiag`, nem no JSON do diag).

## 3. Evidência (`arquivo:linha`)

| Item | O que existe | Onde |
|---|---|---|
| `TaskDiag` | `index`, `evaluated`, `solved`, `stop`, `macros` — **sem** `space_size` | `src/quasi_qi/n6_ood.rs:268–279` |
| Cálculo do espaço | `let space = n6_space(&atoms, depth);` — `space.len()` é **descartado** | `n6_ood.rs:496–497` |
| `n6_space` | público (o tamanho é computável, mas não persistido) | `n6_ood.rs:237` |
| Linha do diag no JSON | `seed, task, evaluated, solved, stop, macros` — **sem** espaço | `examples/n6_oof_probe.rs:71–72` |
| Caminho normal do probe | grava `compression`, `solved`, `macros`, `false_act` — **sem** `evaluated` | `examples/n6_oof_probe.rs:127` |

## 4. O que dá para fazer SEM corrida nova (observação)

Na configuração do diag (`depth = 3`, 12 primitivas, `atoms = 12 + m`):

```text
espaco(m) = (12+m) + (12+m)^2 + (12+m)^3
```

Logo `norm_i = evaluated_i / espaco(macros_i)` é **derivável do JSON já gravado**
(`data/n6_seed_fail_diag_2026-12-19_oc2.json`), sem reexecutar o probe. Isso é
derivação de artefato existente, não uma nova corrida.

**Ressalvas (por que ainda falta campo explícito):**
1. a fórmula depende de `depth=3` e de `atoms = 12 + m` (sem átomo duplicado);
2. se a profundidade ou a biblioteca mudarem, a derivação quebra silenciosamente;
3. o caminho normal do probe não grava `evaluated` por tarefa.

## 5. Gap a fechar (proposta; NÃO editado neste tick)

1. `TaskDiag.space_size: usize` preenchido com `space.len()` (`n6_ood.rs:496`);
2. emitir `space_size` na linha do diag (`n6_oof_probe.rs:71`);
3. (opcional) emitir `evaluated` por tarefa no caminho normal.

Qualquer edição exige autorização de tick (a métrica nova **não** está autorizada a
correr).

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
