# C-02s · Pré-registro: teto mais apertado para FIRST_BOUND (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02s
> **Worktree:** `subq-p6-ood` · **Spec apenas: nada implementado, nenhuma seed N6 rodada.**
> Claim: `md/L3/mcp:1797720307190704`
> **Regra:** escrito ANTES da corrida; `UNKNOWN ≠ GO`; N6 NOGO.

## 1. Motivação medida

C-02r (`md/L3/mcp:1797720198546697`): com o teto atual `U_k = remaining × 2^{−c_min}`,
o `break` só é possível na última posição; `first_bound == space_size` sempre. O teto
é frouxo porque assume que **todo** candidato restante tem a massa máxima.

## 2. Mudança única proposta (a implementar em ticket futuro)

```text
U_k = soma_{j > k} 2^{-custo(p_j)}        (massa exata dos candidatos restantes)
first_bound = menor k com best_mass_k > U_k;  se nunca, space_size
```

`U_k` é computável por sufixo em O(n) e **não** olha `task.test`.
O certificado de produção e o `search_n6` não mudam; só o diagnóstico `first_bound`.

## 3. Critério GO/NO-GO (falsificável, congelado)

Rodar o modo diag (default-off) no worktree, 5 seeds `0x4E360001`…`0x4E360005`
(o gerador é determinístico, mas 5 seeds evitam conclusão de um caso só):

- **GO** se, em pelo menos **1** tarefa, `first_bound < space_size`
  **e** `false_act` não aumenta em relação à corrida de referência
  **e** nenhum caminho da métrica lê `task.test`/`test.0`/`test.1`;
- **NO-GO** se `first_bound == space_size` em **todas** as tarefas de todas as seeds
  (o teto novo também é inerte);
- **UNKNOWN** se faltar artefato/seed.

Anti-overfit: critério escrito aqui antes; uma corrida; sem ajuste depois do dado;
mesma configuração para todas as seeds.

## 4. Artefato futuro

`data/n6_c02s_bound_apertado_2026-12-19.json` (`aether.n6_curriculum/1`) com, por
tarefa: `space_size`, `best_mass_final`, `first_bound`, `first_fit`, `false_act`.

## 5. STOP

Parar após a corrida e registrar GO/NOGO/UNKNOWN com número. Se NO-GO, o bound exato
fica documentado como também inerte e a linha de compressão continua NOGO.
Nada de "quase GO"; sem promover N6/τ/pisos.

## 6. O que NÃO muda

E1 congelado (piso, seeds, yoked, `false_act=0`, config, gate da borda), T0,
`search_n6`, `induce_pass2`, `τ` e `induce_pass2_selective`.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
